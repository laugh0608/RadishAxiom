//! 测试内按实际捕获的键记录已完成的聚合。只比较结果，不向引擎返回值或改变 Budget。
use crate::{
    declarations::{Label, ValueType},
    json::Value,
    replay::{
        Budget, array,
        engine::{Engine, Val},
        get, text,
    },
};
use std::{cell::RefCell, mem::size_of};

// 同一请求里表达式对象唯一，位置也唯一，含所属契约、输入引用、运算和结果类型。
// 只借用本引擎值池的下标，不持有行、文本或整数副本。位置和下标不带出请求。
struct Entry {
    key: usize,
    success: Option<(usize, usize)>, // 结果值下标、命中数
}

struct Site {
    expression: *const Value,
    entries: Vec<Entry>,
    stats: Stats,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Stats {
    pub op: &'static str,
    pub excluded: Option<&'static str>,
    pub calls: usize,
    pub distinct: usize,
    pub complete: usize,
    // 到达时已有成功结果，仍可能在当前扫描中耗尽预算。repeated 只收本次也成功的调用。
    pub seen_success: usize,
    pub repeated: usize,
    pub rows: usize,
    pub matches: usize,
    pub adds: usize,
    pub repeated_rows: usize,
    pub repeated_adds: usize,
    pub repeated_cells: usize,
    pub repeated_digits: usize,
    pub key_comparisons: usize,
    pub shifts: usize,
    // 仅计当前表达式索引的 Vec 容量字节，不计引擎值池、统计结构和分配器元数据。
    pub index_bytes: usize,
}

#[derive(Default)]
struct Trial {
    sites: Vec<Site>,
    reports: Vec<Vec<Stats>>,
    running: bool,
}

thread_local! {
    static ACTIVE: RefCell<Option<Trial>> = const { RefCell::new(None) };
}

pub(crate) fn observe<T>(action: impl FnOnce() -> T) -> (T, Vec<Vec<Stats>>) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            ACTIVE.take();
        }
    }
    ACTIVE.with_borrow_mut(|state| {
        assert!(state.is_none());
        *state = Some(Trial::default());
    });
    let _reset = Reset;
    let result = action();
    let trial = ACTIVE.take().unwrap();
    assert!(!trial.running);
    (result, trial.reports)
}

pub(in crate::replay) struct Request;
pub(in crate::replay) fn new_request() -> Request {
    ACTIVE.with_borrow_mut(|state| {
        if let Some(trial) = state {
            assert!(!trial.running && trial.sites.is_empty());
            trial.running = true;
        }
    });
    Request
}

impl Drop for Request {
    fn drop(&mut self) {
        ACTIVE.with_borrow_mut(|state| {
            if let Some(trial) = state {
                let sites = std::mem::take(&mut trial.sites);
                trial
                    .reports
                    .push(sites.into_iter().map(|s| s.stats).collect());
                trial.running = false;
            }
        });
    }
}

fn field<'a>(e: &'a Value, index: &str) -> Option<&'a str> {
    if text(e, "op") != "field" {
        return None;
    }
    let row = get(e, "record");
    (text(row, "op") == "bound" && text(row, "index") == index).then(|| text(e, "field"))
}

// 只识别 forall 输入行 → match lookup → some 中的直接等式。此处尚未压入扫描行。
// 扫描时 bound(0) 是当前行，bound(1) 是 lookup 结果，bound(2) 才是外层行。
fn capture(
    engine: &Engine<'_>,
    e: &Value,
    env: &[usize],
    anchor: &str,
    path: &[String],
) -> Result<usize, &'static str> {
    let [outer, _] = env else {
        return Err("环境");
    };
    let [root, body, some, values, _, side] = path else {
        return Err("位置");
    };
    if root != "expression"
        || body != "body"
        || some != "some"
        || values != "values"
        || side != "right"
    {
        return Err("位置");
    }
    let table = get(e, "table");
    let name = text(table, "name");
    let contract = array(get(engine.ir, "contracts"))
        .iter()
        .find(|c| text(c, "id") == anchor)
        .ok_or("契约")?;
    let def = get(contract, "definition");
    if text(def, "role") != "guarantee" {
        return Err("契约");
    }
    let expr = get(def, "expression");
    if text(table, "kind") != "input"
        || text(expr, "op") != "forall_rows"
        || text(get(expr, "table"), "kind") != "input"
        || text(get(expr, "table"), "name") != name
    {
        return Err("输入表");
    }
    let branch = get(expr, "body");
    if text(branch, "op") != "match_option" || text(get(branch, "subject"), "op") != "lookup" {
        return Err("分支");
    }
    let lookup = get(branch, "subject");
    let output = get(lookup, "table");
    if text(output, "kind") != "output" {
        return Err("查找表");
    }
    let group = engine.node_definition(engine.interfaces[&("output", text(output, "name"))]);
    if text(group, "kind") != "group" {
        return Err("非分组输出");
    }
    let pred = get(e, "predicate");
    if text(pred, "op") != "eq" {
        return Err("复合谓词");
    }
    let key = field(get(pred, "left"), "0").ok_or("扫描字段")?;
    let ([bound], [group_key]) = (array(get(lookup, "keys")), array(get(group, "keys"))) else {
        return Err("复合键");
    };
    if field(get(pred, "right"), "2") != Some(key)
        || field(bound, "0") != Some(key)
        || text(group_key, "source_field") != key
    {
        return Err("捕获字段");
    }
    let input = engine.table_type(engine.interfaces[&("input", name)]);
    let fields = &engine.records[&input.record_type.as_str()].fields;
    let public = |name| {
        fields
            .iter()
            .find(|f| f.name == name && f.label == Label::Public)
            .map(|f| &f.value_type)
    };
    if !matches!(public(key), Some(ValueType::Text))
        || text(get(e, "result_type"), "kind") != "int"
        || !matches!(input.capacity.as_str().parse::<usize>(), Ok(0..=100))
    {
        return Err("类型或容量");
    }
    if text(e, "op") == "sum_where" {
        let value = field(get(e, "value"), "0").ok_or("非直接取值")?;
        if !matches!(public(value), Some(ValueType::Int { .. })) {
            return Err("求和类型");
        }
    }
    Ok(engine.field(*outer, key))
}

fn key_at<'a>(engine: &'a Engine<'_>, id: usize) -> &'a str {
    let Val::Text(value) = &engine.values[id] else {
        unreachable!()
    };
    value
}

pub(in crate::replay) struct Call {
    site: usize,
    entry: Option<usize>,
    pub rows: usize,
    pub matches: usize,
    pub adds: usize,
    cells: usize,
    digits: usize,
}

pub(in crate::replay) fn enter(
    engine: &Engine<'_>,
    e: &Value,
    env: &[usize],
    anchor: &str,
    path: &[String],
    budget: &Budget,
) -> Option<Call> {
    ACTIVE.with_borrow_mut(|state| {
        let trial = state.as_mut()?;
        assert!(trial.running);
        let capture = capture(engine, e, env, anchor, path);
        let sites = &mut trial.sites;
        let site = sites
            .iter()
            .position(|s| std::ptr::eq(s.expression, e))
            .unwrap_or_else(|| {
                let op = if text(e, "op") == "count_where" {
                    "count"
                } else {
                    "sum"
                };
                sites.push(Site {
                    expression: e,
                    entries: vec![],
                    stats: Stats {
                        op,
                        excluded: capture.err(),
                        ..Stats::default()
                    },
                });
                sites.len() - 1
            });
        let Site { entries, stats, .. } = &mut sites[site];
        stats.calls += 1;
        assert_eq!(stats.excluded, capture.err());
        let entry = capture.ok().map(|key| {
            let index = match entries.binary_search_by(|old| {
                stats.key_comparisons += 1;
                key_at(engine, old.key).cmp(key_at(engine, key))
            }) {
                Ok(index) => index,
                Err(index) => {
                    stats.shifts += entries.len() - index;
                    entries.insert(index, Entry { key, success: None });
                    stats.distinct += 1;
                    stats.index_bytes = entries.capacity() * size_of::<Entry>();
                    index
                }
            };
            stats.seen_success += usize::from(entries[index].success.is_some());
            index
        });
        Some(Call {
            site,
            entry,
            rows: 0,
            matches: 0,
            adds: 0,
            cells: budget.usage.value_cells,
            digits: budget.usage.digit_work,
        })
    })
}

impl Call {
    pub(in crate::replay) fn success(&mut self, engine: &Engine<'_>, result: usize, b: &Budget) {
        ACTIVE.with_borrow_mut(|state| {
            let site = &mut state.as_mut().unwrap().sites[self.site];
            let stats = &mut site.stats;
            stats.complete += 1;
            let Some(index) = self.entry else { return };
            let slot = &mut site.entries[index].success;
            if let Some((prior, matches)) = *slot {
                let (Val::Int(a), Val::Int(b_value)) =
                    (&engine.values[prior], &engine.values[result])
                else {
                    unreachable!()
                };
                assert_eq!((a, matches), (b_value, self.matches));
                stats.repeated += 1;
                stats.repeated_rows += self.rows;
                stats.repeated_adds += self.adds;
                stats.repeated_cells += b.usage.value_cells - self.cells;
                stats.repeated_digits += b.usage.digit_work - self.digits;
            } else {
                *slot = Some((result, self.matches));
            }
        });
    }
}

// 即使本次扫描被预算截断，也统计已经开始的行、成功谓词命中和完成的加法。
impl Drop for Call {
    fn drop(&mut self) {
        ACTIVE.with_borrow_mut(|state| {
            let stats = &mut state.as_mut().unwrap().sites[self.site].stats;
            stats.rows += self.rows;
            stats.matches += self.matches;
            stats.adds += self.adds;
        });
    }
}

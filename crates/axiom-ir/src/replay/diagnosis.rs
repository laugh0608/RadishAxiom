//! 本机逐行解释。只观察求值器本次实际走过的分支，不重新解释表达式。
use super::{
    Budget, ReplayError, ReplayInput, ReplayLimits, ReplayProfile, ReplayResource as R,
    ReplayStage, ReplayUsage, Result, TargetReplayObservation, Trace, array,
    engine::{Cause, Detail, Engine, Observation, Val},
    get, text,
};
use crate::{
    declarations::{Label, ValueType},
    integer::Integer,
    json::Value,
};
use std::{cmp::Ordering, fmt, ptr};

#[cfg(test)]
mod join_projection;
#[cfg(test)]
mod lighting;

pub struct DiagnosedReplay {
    pub observation: TargetReplayObservation,
    pub diagnosis: RowDiagnosis,
    /// 至少一张输入表有行。是否合法、是否通过前提仍由本次观察决定。
    pub(crate) has_input_rows: bool,
    /// 首个拒绝前提在规范 IR 的 contracts 数组中的下标。仅供同一候选的本机诊断。
    pub(crate) rejected_assumption: Option<usize>,
    /// 只保留未违反范围目标时写入本次观察的 instances。拒绝或越界时没有此项。
    pub(crate) range_instances: Option<usize>,
    /// 当前观察直接记录的 join-match 数量。依赖失败不推测为当前节点的错连。
    pub(crate) join_matches: Option<usize>,
    /// 仅供本机解释，保留原观察的原因或适用性，不改变删行时比较的诊断身份。
    pub reason: Option<&'static str>,
    /// 缺行时若能从实际选择定位，记录直接筛掉该输入行的节点。
    pub excluded_by_filter: Option<String>,
    /// 包含额外诊断开销。observation.usage() 仍只计原规范观察。
    pub usage: ReplayUsage,
}

impl Observation<'_> {
    pub(super) fn join_matches(&self, causes: &[Cause<'_>]) -> Option<usize> {
        let detail = match self {
            Self::Holds { detail } | Self::Violated { detail } => detail,
            Self::Input { .. } | Self::Pre { .. } => return None,
        };
        let index = match detail {
            Detail::Totality { cause, .. }
            | Detail::Cardinality { cause, .. }
            | Detail::Coverage { cause, .. }
            | Detail::GroupConservation { cause, .. }
            | Detail::Guarantee { cause, .. } => *cause,
            Detail::RangeHolds | Detail::RangeViolation => None,
        }?;
        match causes[index] {
            Cause::JoinMatch { matches, .. } => Some(matches),
            _ => None,
        }
    }

    pub(super) fn reason(&self) -> Option<&'static str> {
        let detail = match self {
            Self::Input { reason, .. } | Self::Pre { reason, .. } => return Some(reason),
            Self::Holds { detail } | Self::Violated { detail } => detail,
        };
        match detail {
            Detail::Coverage { ready: false, .. }
            | Detail::Cardinality { ready: false, .. }
            | Detail::GroupConservation { ready: false, .. } => {
                Some("来源或局部求值失败，关系检查不适用")
            }
            Detail::Coverage { direction, .. } => Some(direction.unwrap_or("双向键匹配均成立")),
            Detail::Cardinality { reason, .. }
            | Detail::GroupConservation { reason, .. }
            | Detail::Guarantee { reason, .. } => *reason,
            _ => None,
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum RowDiagnosis {
    /// 输入或前置拒绝、未违反、求值故障或其他目标，具体原因见原观察。
    NotApplicable,
    /// 保证为假，但无法在当前支持范围内给出可靠的逐行解释。
    Unavailable,
    Explained(Box<RowViolation>),
}

#[derive(Debug, Eq, PartialEq)]
pub struct RowViolation {
    pub obligation: String,
    pub contract: String,
    pub path: [&'static str; 4],
    pub input: String,
    pub key_field: String,
    pub key: String,
    pub output: String,
    pub issue: RowIssue,
}

#[derive(Debug, Eq, PartialEq)]
pub enum RowIssue {
    MissingRow,
    /// 从输出行查回指定输入时没有匹配键。键取自输出，不能虚构输入行。
    MissingInputKey,
    /// 实际查到行，但该分支只允许查不到行。
    UnexpectedRow,
    /// lookup 返回的整数字段与外层输入行的整数字段直接比较。
    FieldMismatch {
        input_field: String,
        output_field: String,
        expected: Integer,
        actual: Integer,
    },
    ValueMismatch {
        field: String,
        /// 契约中整数减法的两个输入字段，依次为被减数和减数。
        operands: [(String, Integer); 2],
        expected: Integer,
        actual: Integer,
    },
    /// 嵌套查找中关联输入表的枚举字段与输出行实际枚举字段不符。
    LookupEnumMismatch {
        reference_input: String,
        reference_key_field: String,
        reference_key: String,
        reference_field: String,
        output_field: String,
        enum_type: String,
        expected: String,
        actual: String,
    },
    /// 嵌套查找中外层输入行引用了另一输入表缺失的键（无外键 assume 时）。
    MissingReferenceRow {
        reference_input: String,
        reference_key_field: String,
        reference_key: String,
    },
    /// 按分组键查输出汇总表时缺少对应分组行（如 AX-B03 single-group 错误）。
    MissingGroupRow {
        group_field: String,
        group_key: String,
    },
    /// 输出汇总行的聚合字段与 `count_where` / `sum_where` 期望数学值不符。
    AggregateMismatch {
        group_field: String,
        group_key: String,
        output_field: String,
        aggregate_op: &'static str,
        expected: Integer,
        actual: Integer,
    },
}

impl fmt::Display for RowViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "义务 {}，契约 {}", self.obligation, self.contract)?;
        let [root, body, arm, branch] = self.path;
        writeln!(f, "路径 {root}/{body}/{arm}/{branch}")?;
        let (kind, table) = if self.issue == RowIssue::MissingInputKey {
            ("输出", &self.output)
        } else {
            ("输入", &self.input)
        };
        write!(
            f,
            "{kind} {table:?} 的 {:?} = {:?}，",
            self.key_field, self.key
        )?;
        match &self.issue {
            RowIssue::MissingRow => write!(f, "输出 {:?} 缺少该键对应的行", self.output),
            RowIssue::MissingInputKey => write!(f, "在输入 {:?} 中找不到该键", self.input),
            RowIssue::UnexpectedRow => write!(
                f,
                "输出 {:?} 列出了该键对应的行，当前分支要求该行缺席",
                self.output
            ),
            RowIssue::FieldMismatch {
                input_field,
                output_field,
                expected,
                actual,
            } => write!(
                f,
                "{input_field:?} = {}\n输出 {:?} 的 {output_field:?} 应为 {}，实际为 {}",
                expected.as_str(),
                self.output,
                expected.as_str(),
                actual.as_str()
            ),
            RowIssue::ValueMismatch {
                field,
                operands: [(x, a), (y, b)],
                expected,
                actual,
            } => {
                write!(
                    f,
                    "{x:?} = {}，{y:?} = {}\n输出 {:?} 的 {field:?} 应为 {}，实际为 {}",
                    a.as_str(),
                    b.as_str(),
                    self.output,
                    expected.as_str(),
                    actual.as_str()
                )
            }
            RowIssue::LookupEnumMismatch {
                reference_input,
                reference_key_field,
                reference_key,
                reference_field,
                output_field,
                enum_type,
                expected,
                actual,
            } => write!(
                f,
                "关联输入 {reference_input:?} 的 {reference_key_field:?} = {reference_key:?}，{reference_field:?} = {enum_type}::{expected}\n输出 {:?} 的 {output_field:?} 应为 {enum_type}::{expected}，实际为 {enum_type}::{actual}",
                self.output,
                enum_type = enum_type.escape_debug(),
                expected = expected.escape_debug(),
                actual = actual.escape_debug(),
            ),
            RowIssue::MissingReferenceRow {
                reference_input,
                reference_key_field,
                reference_key,
            } => write!(
                f,
                "在关联输入 {reference_input:?} 中找不到 {reference_key_field:?} = {reference_key:?}"
            ),
            RowIssue::MissingGroupRow {
                group_field,
                group_key,
            } => write!(
                f,
                "输出 {:?} 缺少分组键 {group_field:?} = {group_key:?} 对应的汇总行",
                self.output
            ),
            RowIssue::AggregateMismatch {
                group_field,
                group_key,
                output_field,
                aggregate_op,
                expected,
                actual,
            } => write!(
                f,
                "输出 {:?} 分组 {group_field:?} = {group_key:?} 的 {output_field:?}（{aggregate_op}）应为 {}，实际为 {}",
                self.output,
                expected.as_str(),
                actual.as_str()
            ),
        }
    }
}

/// 只供已识别的差值保证对照。缺行时没有执行等式，不补造操作数。
pub(crate) struct ComparedRow {
    pub key: String,
    pub check: RowCheck,
}

pub(crate) enum RowCheck {
    Required(Option<Comparison>),
    Forbidden { present: bool },
}

pub(crate) struct Comparison {
    pub actual: Integer,
    pub expected: Integer,
}

/// 在公开的单键保证上，按已识别的输入、查找字段及输出核对实际键集。
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct KeyLookup<'a> {
    pub input: &'a str,
    pub key: &'a str,
    pub output: &'a str,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum TableReview {
    Keys,
    InputRows,
    OutputRows { include_matches: bool },
}

#[derive(Eq, PartialEq)]
pub(crate) struct OutputKeys {
    pub source: String,
    pub input_rows: usize,
    pub output_rows: usize,
    pub outside: Vec<String>,
    /// 仅在跨输入对照时需要区分原先查不到的键已命中、还是未再输出。
    pub matched: Vec<String>,
}

#[derive(Default)]
pub(crate) struct ComparedTable {
    pub rows: Vec<ComparedRow>,
    pub keys: Option<OutputKeys>,
}

pub(crate) fn compare_table(
    input: ReplayInput<'_>,
    limits: ReplayLimits,
    original: &DiagnosedReplay,
    lookup: KeyLookup<'_>,
    review: TableReview,
) -> Result<ComparedTable> {
    let mut table = ComparedTable::default();
    let replay = super::run(
        ReplayProfile::MapFilterV0_1,
        input,
        limits,
        Trace::Comparison {
            lookup,
            table: &mut table,
            review,
        },
    )?;
    if replay.observation.canonical_bytes() != original.observation.canonical_bytes()
        || replay.diagnosis != original.diagnosis
    {
        return Err(ReplayError::BindingMismatch);
    }
    Ok(table)
}

// 普通诊断只冻结首个 false 的现场，后续故障仍优先。变更对照另记每行的
// 表达式引用和值索引，等全图和保证求值成功且通过公开字段检查后才读取值。
#[derive(Clone, Copy)]
enum Event<'a> {
    NoneArm(&'a Value),
    SomeArm(&'a Value),
    Equality(&'a Value, usize, usize),
}

pub(super) struct RowTrace<'a> {
    event: Option<Event<'a>>,
    root: Option<&'a Value>,
    first: Option<(usize, Option<Event<'a>>)>,
    rows: Option<Vec<(usize, Option<Event<'a>>)>>,
    suppressed: usize,
}

impl<'a> RowTrace<'a> {
    pub(super) fn new(compare: bool) -> Self {
        Self {
            event: None,
            root: None,
            first: None,
            rows: compare.then(Vec::new),
            suppressed: 0,
        }
    }

    pub(super) fn suppress(&mut self) {
        self.suppressed += 1;
    }

    pub(super) fn resume(&mut self) {
        self.suppressed = self.suppressed.saturating_sub(1);
    }

    pub(super) fn none(&mut self, expr: &'a Value) {
        self.event = Some(Event::NoneArm(expr));
    }

    pub(super) fn some(&mut self, expr: &'a Value) {
        self.event = Some(Event::SomeArm(expr));
    }

    pub(super) fn equality(&mut self, expr: &'a Value, left: usize, right: usize, equal: bool) {
        if self.rows.is_some() || (!equal && !matches!(self.event, Some(Event::Equality(..)))) {
            self.event = Some(Event::Equality(expr, left, right));
        }
    }

    pub(super) fn finish_row(&mut self, root: &'a Value, row: usize, holds: bool) {
        let event = self.event.take();
        // 同一目标只记录顶层 forall_rows。全部行都通过时也需要定位实际查找分支。
        self.root.get_or_insert(root);
        if !holds && self.first.is_none() {
            self.first = Some((row, event));
        }
        if let Some(rows) = &mut self.rows {
            // 顶层 forall_rows 每个已计入 Rows 的行至多一个索引。
            // 规范观察含 usage，额外诊断的开销统一在观察固定后计入。
            rows.push((row, event));
        }
    }
}

pub(crate) fn boolean(v: &Value, expected: bool) -> bool {
    text(v, "op") == "literal_bool" && matches!(get(v,"value"), Value::Bool(b) if *b == expected)
}

pub(crate) fn bound_field<'a>(expr: &'a Value, index: &str) -> Option<&'a str> {
    if text(expr, "op") != "field" {
        return None;
    }
    let record = get(expr, "record");
    (text(record, "op") == "bound" && text(record, "index") == index).then(|| text(expr, "field"))
}

/// 只识别以当前行的一个字段为键的直接查找。两种方向共用同一绑定检查。
pub(crate) fn row_lookup<'a>(branch: &'a Value, kind: &str) -> Option<(&'a str, &'a str)> {
    if text(branch, "op") != "match_option" {
        return None;
    }
    let lookup = get(branch, "subject");
    if text(lookup, "op") != "lookup" || text(get(lookup, "table"), "kind") != kind {
        return None;
    }
    let [key] = array(get(lookup, "keys")) else {
        return None;
    };
    Some((text(get(lookup, "table"), "name"), bound_field(key, "0")?))
}

/// 逐输出行查回输入且只要求命中。是否为同名单主键由调用方按接口声明核对。
pub(crate) fn output_key_lookup(root: &Value) -> Option<KeyLookup<'_>> {
    if text(root, "op") != "forall_rows" || text(get(root, "table"), "kind") != "output" {
        return None;
    }
    let body = get(root, "body");
    let (input, key) = row_lookup(body, "input")?;
    (boolean(get(body, "none"), false) && boolean(get(body, "some"), true)).then_some(KeyLookup {
        input,
        output: text(get(root, "table"), "name"),
        key,
    })
}

impl<'a> Engine<'a> {
    /// 只沿已求值的 input → filter 和可选的后续 map 查找。filter 保留原行索引，
    /// 不根据缺行反推筛选结果，也不对输入重新求值。
    pub(super) fn excluded_by_filter(
        &self,
        diagnosis: &RowDiagnosis,
        b: &mut Budget,
    ) -> Result<Option<String>> {
        let RowDiagnosis::Explained(row) = diagnosis else {
            return Ok(None);
        };
        if row.issue != RowIssue::MissingRow {
            return Ok(None);
        }
        let Some((index, _)) = self.trace.as_ref().and_then(|t| t.first) else {
            return Ok(None);
        };
        let input = self.interfaces[&("input", row.input.as_str())];
        let out = self.interfaces[&("output", row.output.as_str())];
        let output = self.node_definition(out);
        let id = match text(output, "kind") {
            "filter" => out,
            "map" => text(output, "source"),
            _ => return Ok(None),
        };
        let filter = self.node_definition(id);
        if text(filter, "kind") != "filter"
            || text(filter, "source") != input
            || !self.computed[id].ok
        {
            return Ok(None);
        }
        for &selected in self.computed[id].selected.iter() {
            b.step()?;
            if selected == index {
                return Ok(None);
            }
        }
        Ok(Some(b.copy(id)?))
    }

    pub(super) fn active_trace(&mut self, anchor: &str) -> Option<&mut RowTrace<'a>> {
        self.trace.as_mut().filter(|t| {
            t.suppressed == 0
                && (t.first.is_none() || t.rows.is_some())
                && anchor == self.target_anchor
        })
    }

    // 不能仅凭输出标签推断控制路径上没有敏感输入。
    fn public_fields(&self, b: &mut Budget) -> Result<bool> {
        for record in self.records.values() {
            b.charge(R::EvaluationSteps, record.fields.len())?;
            if record.fields.iter().any(|f| f.label != Label::Public) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn diagnose(
        &self,
        result: &Observation<'_>,
        obligation: &str,
        b: &mut Budget,
    ) -> Result<RowDiagnosis> {
        let Observation::Violated {
            detail:
                Detail::Guarantee {
                    reason: Some("false"),
                    ..
                },
        } = result
        else {
            return Ok(RowDiagnosis::NotApplicable);
        };
        b.stage = ReplayStage::Diagnosis;
        let Some(RowTrace {
            root: Some(root),
            first: Some((row, Some(event))),
            ..
        }) = &self.trace
        else {
            return Ok(RowDiagnosis::Unavailable);
        };
        let table = get(root, "table");
        let body = get(root, "body");
        if let Some(KeyLookup { input, output, key }) = output_key_lookup(root) {
            if !matches!(event, Event::NoneArm(e) if ptr::eq(*e, body))
                || self
                    .table_type(self.interfaces[&("input", input)])
                    .primary_key
                    != [key]
                || self
                    .table_type(self.interfaces[&("output", output)])
                    .primary_key
                    != [key]
                || !self.public_fields(b)?
            {
                return Ok(RowDiagnosis::Unavailable);
            }
            b.step()?;
            let Val::Text(value) = &self.values[self.field(*row, key)] else {
                return Ok(RowDiagnosis::Unavailable);
            };
            return Ok(RowDiagnosis::Explained(Box::new(RowViolation {
                obligation: b.copy(obligation)?,
                contract: b.copy(self.target_anchor)?,
                path: ["expression", "body", "none", "value"],
                input: b.copy(input)?,
                output: b.copy(output)?,
                key_field: b.copy(key)?,
                key: b.text_copy(value)?,
                issue: RowIssue::MissingInputKey,
            })));
        }
        if text(table, "kind") != "input" {
            return Ok(RowDiagnosis::Unavailable);
        }
        if text(body, "op") == "match_option" {
            if row_lookup(body, "input").is_some() {
                return self.diagnose_nested_lookup(table, body, *row, *event, obligation, b);
            }
            if row_lookup(body, "output").is_some() {
                return self.diagnose_group_lookup(table, body, *row, *event, obligation, b);
            }
            return Ok(RowDiagnosis::Unavailable);
        }
        if text(body, "op") != "if" {
            return Ok(RowDiagnosis::Unavailable);
        }
        if !self.public_fields(b)? {
            return Ok(RowDiagnosis::Unavailable);
        }
        let input = text(table, "name");
        let node = self.interfaces[&("input", input)];
        let [key_field] = self.table_type(node).primary_key.as_slice() else {
            return Ok(RowDiagnosis::Unavailable);
        };
        b.step()?;
        let Val::Text(key) = &self.values[self.field(*row, key_field)] else {
            return Ok(RowDiagnosis::Unavailable);
        };
        for arm in ["then", "else"] {
            let branch = get(body, arm);
            let Some((output, field)) = row_lookup(branch, "output") else {
                continue;
            };
            if field != key_field {
                continue;
            }
            // 同一棵 IR 树的同一出现位置。结构相同的条件、兄弟分支或子比较不能代替它。
            let (selected, issue) = match event {
                Event::NoneArm(e) if ptr::eq(*e, branch) && boolean(get(branch, "none"), false) => {
                    ("none", RowIssue::MissingRow)
                }
                Event::SomeArm(e)
                    if ptr::eq(*e, branch)
                        && boolean(get(branch, "some"), false)
                        && boolean(get(branch, "none"), true) =>
                {
                    ("some", RowIssue::UnexpectedRow)
                }
                Event::Equality(e, left, right) if ptr::eq(*e, get(branch, "some")) => {
                    let Some(issue) = self.mismatch(*row, e, *left, *right, b)? else {
                        return Ok(RowDiagnosis::Unavailable);
                    };
                    ("some", issue)
                }
                _ => continue,
            };
            return Ok(RowDiagnosis::Explained(Box::new(RowViolation {
                obligation: b.copy(obligation)?,
                contract: b.copy(self.target_anchor)?,
                path: ["expression", "body", arm, selected],
                input: b.copy(input)?,
                key_field: b.copy(key_field)?,
                key: b.text_copy(key)?,
                output: b.copy(output)?,
                issue,
            })));
        }
        Ok(RowDiagnosis::Unavailable)
    }

    /// 识别 `forall_rows(input) -> match_option(lookup(ref_input)) -> match_option(lookup(output))`
    /// 嵌套查找保证，并定位缺失关联输入、输出缺行、多余行或枚举字段不符。
    fn diagnose_nested_lookup(
        &self,
        table: &Value,
        body: &Value,
        row: usize,
        event: Event<'_>,
        obligation: &str,
        b: &mut Budget,
    ) -> Result<RowDiagnosis> {
        let Some((ref_input, ref_source_field)) = row_lookup(body, "input") else {
            return Ok(RowDiagnosis::Unavailable);
        };
        let inner = get(body, "some");
        if text(inner, "op") != "match_option" {
            return Ok(RowDiagnosis::Unavailable);
        }
        let inner_lookup = get(inner, "subject");
        if text(inner_lookup, "op") != "lookup"
            || text(get(inner_lookup, "table"), "kind") != "output"
        {
            return Ok(RowDiagnosis::Unavailable);
        }
        let [out_key_expr] = array(get(inner_lookup, "keys")) else {
            return Ok(RowDiagnosis::Unavailable);
        };
        // 在外层 some 内，bound(0) 是 ref_input 行，bound(1) 是外层 input 行。
        let Some(out_key_field) = bound_field(out_key_expr, "1") else {
            return Ok(RowDiagnosis::Unavailable);
        };
        if !self.public_fields(b)? {
            return Ok(RowDiagnosis::Unavailable);
        }
        let input = text(table, "name");
        let output = text(get(inner_lookup, "table"), "name");
        let input_node = self.interfaces[&("input", input)];
        let ref_node = self.interfaces[&("input", ref_input)];
        let [key_field] = self.table_type(input_node).primary_key.as_slice() else {
            return Ok(RowDiagnosis::Unavailable);
        };
        let [ref_pk] = self.table_type(ref_node).primary_key.as_slice() else {
            return Ok(RowDiagnosis::Unavailable);
        };
        if out_key_field != key_field {
            return Ok(RowDiagnosis::Unavailable);
        }
        b.step()?;
        let Val::Text(key) = &self.values[self.field(row, key_field)] else {
            return Ok(RowDiagnosis::Unavailable);
        };
        let Val::Text(ref_key) = &self.values[self.field(row, ref_source_field)] else {
            return Ok(RowDiagnosis::Unavailable);
        };

        let (path, issue) = match event {
            Event::NoneArm(e) if ptr::eq(e, body) && boolean(get(body, "none"), false) => (
                ["expression", "body", "none", "value"],
                RowIssue::MissingReferenceRow {
                    reference_input: b.copy(ref_input)?,
                    reference_key_field: b.copy(ref_pk)?,
                    reference_key: b.text_copy(ref_key)?,
                },
            ),
            Event::NoneArm(e) if ptr::eq(e, inner) && boolean(get(inner, "none"), false) => {
                (["expression", "body", "some", "none"], RowIssue::MissingRow)
            }
            Event::SomeArm(e)
                if ptr::eq(e, inner)
                    && boolean(get(inner, "some"), false)
                    && boolean(get(inner, "none"), true) =>
            {
                (
                    ["expression", "body", "some", "some"],
                    RowIssue::UnexpectedRow,
                )
            }
            Event::Equality(e, left, right) if ptr::eq(e, get(inner, "some")) => {
                let Some(issue) =
                    self.lookup_enum_mismatch(e, left, right, ref_input, ref_pk, ref_key, b)?
                else {
                    return Ok(RowDiagnosis::Unavailable);
                };
                (["expression", "body", "some", "some"], issue)
            }
            _ => return Ok(RowDiagnosis::Unavailable),
        };
        Ok(RowDiagnosis::Explained(Box::new(RowViolation {
            obligation: b.copy(obligation)?,
            contract: b.copy(self.target_anchor)?,
            path,
            input: b.copy(input)?,
            key_field: b.copy(key_field)?,
            key: b.text_copy(key)?,
            output: b.copy(output)?,
            issue,
        })))
    }

    /// 识别 `forall_rows(input) -> match_option(lookup(output, [bound(0).group_field]))`
    /// 汇总保证（如 AX-B03），定位缺失分组行或 `count_where` / `sum_where` 聚合不符。
    fn diagnose_group_lookup(
        &self,
        table: &Value,
        body: &Value,
        row: usize,
        event: Event<'_>,
        obligation: &str,
        b: &mut Budget,
    ) -> Result<RowDiagnosis> {
        let Some((output, group_field)) = row_lookup(body, "output") else {
            return Ok(RowDiagnosis::Unavailable);
        };
        if !self.public_fields(b)? {
            return Ok(RowDiagnosis::Unavailable);
        }
        let input = text(table, "name");
        let input_node = self.interfaces[&("input", input)];
        let output_node = self.interfaces[&("output", output)];
        let [key_field] = self.table_type(input_node).primary_key.as_slice() else {
            return Ok(RowDiagnosis::Unavailable);
        };
        let [out_pk] = self.table_type(output_node).primary_key.as_slice() else {
            return Ok(RowDiagnosis::Unavailable);
        };
        b.step()?;
        let Val::Text(key) = &self.values[self.field(row, key_field)] else {
            return Ok(RowDiagnosis::Unavailable);
        };
        let Val::Text(group_key) = &self.values[self.field(row, group_field)] else {
            return Ok(RowDiagnosis::Unavailable);
        };

        let some = get(body, "some");
        let (path, issue) = match event {
            Event::NoneArm(e) if ptr::eq(e, body) && boolean(get(body, "none"), false) => {
                let issue = if group_field == key_field && out_pk == key_field {
                    RowIssue::MissingRow
                } else {
                    RowIssue::MissingGroupRow {
                        group_field: b.copy(group_field)?,
                        group_key: b.text_copy(group_key)?,
                    }
                };
                (["expression", "body", "none", "value"], issue)
            }
            Event::Equality(e, left, right) => {
                let is_direct = ptr::eq(e, some);
                let is_conjunct = text(some, "op") == "and"
                    && array(get(some, "values")).iter().any(|v| ptr::eq(v, e));
                if !is_direct && !is_conjunct {
                    return Ok(RowDiagnosis::Unavailable);
                }
                let Some(issue) =
                    self.aggregate_mismatch(e, left, right, group_field, group_key, b)?
                else {
                    return Ok(RowDiagnosis::Unavailable);
                };
                (
                    [
                        "expression",
                        "body",
                        "some",
                        if is_conjunct { "and" } else { "eq" },
                    ],
                    issue,
                )
            }
            _ => return Ok(RowDiagnosis::Unavailable),
        };
        Ok(RowDiagnosis::Explained(Box::new(RowViolation {
            obligation: b.copy(obligation)?,
            contract: b.copy(self.target_anchor)?,
            path,
            input: b.copy(input)?,
            key_field: b.copy(key_field)?,
            key: b.text_copy(key)?,
            output: b.copy(output)?,
            issue,
        })))
    }

    fn aggregate_mismatch(
        &self,
        eq: &Value,
        left: usize,
        right: usize,
        group_field: &str,
        group_key: &str,
        b: &mut Budget,
    ) -> Result<Option<RowIssue>> {
        let (l, r) = (get(eq, "left"), get(eq, "right"));
        let agg_op = |expr: &Value| -> Option<&'static str> {
            match text(expr, "op") {
                "count_where" => Some("count_where"),
                "sum_where" => Some("sum_where"),
                _ => None,
            }
        };
        // 在 match_option.some 内，bound(0) 是查到的输出汇总行。eq 规范顺序不固定。
        let (output_field, aggregate_op, actual_id, expected_id) =
            if let (Some(field), Some(op)) = (bound_field(l, "0"), agg_op(r)) {
                (field, op, left, right)
            } else if let (Some(op), Some(field)) = (agg_op(l), bound_field(r, "0")) {
                (field, op, right, left)
            } else {
                return Ok(None);
            };
        let (Val::Int(actual), Val::Int(expected)) =
            (&self.values[actual_id], &self.values[expected_id])
        else {
            return Ok(None);
        };
        b.charge(
            R::ValueCells,
            actual.as_str().len() + expected.as_str().len(),
        )?;
        Ok(Some(RowIssue::AggregateMismatch {
            group_field: b.copy(group_field)?,
            group_key: b.text_copy(group_key)?,
            output_field: b.copy(output_field)?,
            aggregate_op,
            expected: expected.clone(),
            actual: actual.clone(),
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn lookup_enum_mismatch(
        &self,
        eq: &Value,
        left: usize,
        right: usize,
        ref_input: &str,
        ref_pk: &str,
        ref_key: &str,
        b: &mut Budget,
    ) -> Result<Option<RowIssue>> {
        // 在内层 some 内，0 是输出行，1 是关联输入行，2 是外层输入行。eq 规范顺序不代表期望方向。
        let (l, r) = (get(eq, "left"), get(eq, "right"));
        let (output_field, ref_field, actual, expected) =
            if let (Some(out_f), Some(ref_f)) = (bound_field(l, "0"), bound_field(r, "1")) {
                (out_f, ref_f, left, right)
            } else if let (Some(out_f), Some(ref_f)) = (bound_field(r, "0"), bound_field(l, "1")) {
                (out_f, ref_f, right, left)
            } else {
                return Ok(None);
            };
        let (Val::Enum(actual_ty, actual_idx), Val::Enum(expected_ty, expected_idx)) =
            (&self.values[actual], &self.values[expected])
        else {
            return Ok(None);
        };
        if actual_ty != expected_ty {
            return Ok(None);
        }
        let enum_def = self.enums[actual_ty];
        let expected_member = &enum_def.members[*expected_idx];
        let actual_member = &enum_def.members[*actual_idx];
        Ok(Some(RowIssue::LookupEnumMismatch {
            reference_input: b.copy(ref_input)?,
            reference_key_field: b.copy(ref_pk)?,
            reference_key: b.text_copy(ref_key)?,
            reference_field: b.copy(ref_field)?,
            output_field: b.copy(output_field)?,
            enum_type: b.copy(&enum_def.name)?,
            expected: b.copy(expected_member)?,
            actual: b.copy(actual_member)?,
        }))
    }

    /// P1 限制 map 直接投影全部源键，filter 只删行。沿这条链定位实际来源，
    /// 输入侧保证没有遍历输出，按相同标量规则归并两张有序表。输出侧保证
    /// 则直接读回它实际执行的查找分支，不从另一条保证的观察推算。
    pub(super) fn output_keys(
        &self,
        lookup: KeyLookup<'_>,
        review: TableReview,
        b: &mut Budget,
    ) -> Result<Option<OutputKeys>> {
        b.stage = ReplayStage::Diagnosis;
        if !self.public_fields(b)? {
            return Ok(None);
        }
        let port = |kind, name| {
            self.interfaces
                .get(&(kind, name))
                .copied()
                .ok_or(ReplayError::BindingMismatch)
        };
        let input = port("input", lookup.input)?;
        let output = port("output", lookup.output)?;
        let [key] = self.table_type(output).primary_key.as_slice() else {
            return Ok(None);
        };
        let record = self.records[self.table_type(input).record_type.as_str()];
        if self.table_type(input).primary_key != [lookup.key]
            || !record
                .fields
                .iter()
                .any(|f| f.name == lookup.key && f.value_type == ValueType::Text)
        {
            return Ok(None);
        }
        let mut source = output;
        let port = loop {
            b.step()?;
            let node = self.node_definition(source);
            match text(node, "kind") {
                "input" => break text(node, "port"),
                "map" | "filter" => source = text(node, "source"),
                _ => return Ok(None),
            }
        };
        let (left, right) = (&self.computed[input], &self.computed[output]);
        if !left.ok || !right.ok {
            return Err(ReplayError::BindingMismatch);
        }
        let mut keys = OutputKeys {
            source: b.copy(port)?,
            input_rows: left.rows.len(),
            output_rows: right.rows.len(),
            outside: Vec::new(),
            matched: Vec::new(),
        };
        if let TableReview::OutputRows { include_matches } = review {
            if key != lookup.key {
                return Ok(None);
            }
            self.collect_output_lookups(&right.rows, key, include_matches, &mut keys, b)?;
        } else if source != input {
            let mut rows = left.rows.iter().peekable();
            'output: for &row in right.rows.iter() {
                b.step()?;
                let id = self.field(row, key);
                let Val::Text(value) = &self.values[id] else {
                    return Ok(None);
                };
                while let Some(&&other) = rows.peek() {
                    b.step()?;
                    match self.scalar_cmp(self.field(other, lookup.key), id, b)? {
                        Ordering::Less => {
                            rows.next();
                        }
                        Ordering::Equal => continue 'output,
                        Ordering::Greater => break,
                    }
                }
                b.charge(R::ValueCells, 1)?;
                keys.outside.push(b.text_copy(value)?);
            }
        }
        Ok(Some(keys))
    }

    // 先按本次被量化的表核对行号。空表没有执行 body，也不应沿用上次的分支。
    fn visit_traced_rows(
        &self,
        expected: &[usize],
        b: &mut Budget,
        mut visit: impl FnMut(&'a Value, usize, Event<'a>, &mut Budget) -> Result<()>,
    ) -> Result<()> {
        let Some(RowTrace {
            rows: Some(rows),
            root,
            ..
        }) = &self.trace
        else {
            return Err(ReplayError::BindingMismatch);
        };
        if rows.len() != expected.len() {
            return Err(ReplayError::BindingMismatch);
        }
        if rows.is_empty() {
            return Ok(());
        }
        let body = get(root.ok_or(ReplayError::BindingMismatch)?, "body");
        b.charge(R::ValueCells, rows.len())?;
        for (&(row, event), &actual) in rows.iter().zip(expected) {
            b.step()?;
            if row != actual {
                return Err(ReplayError::BindingMismatch);
            }
            visit(body, row, event.ok_or(ReplayError::BindingMismatch)?, b)?;
        }
        Ok(())
    }

    fn collect_output_lookups(
        &self,
        output: &[usize],
        key: &str,
        include_matches: bool,
        keys: &mut OutputKeys,
        b: &mut Budget,
    ) -> Result<()> {
        self.visit_traced_rows(output, b, |body, row, event, b| {
            // 命中与未命中都必须来自同一位置的 match_option。
            let list = match event {
                Event::SomeArm(e) if ptr::eq(e, body) && boolean(get(e, "some"), true) => {
                    if !include_matches {
                        return Ok(());
                    }
                    &mut keys.matched
                }
                Event::NoneArm(e) if ptr::eq(e, body) && boolean(get(e, "none"), false) => {
                    &mut keys.outside
                }
                _ => return Err(ReplayError::BindingMismatch),
            };
            let Val::Text(value) = &self.values[self.field(row, key)] else {
                return Err(ReplayError::BindingMismatch);
            };
            b.charge(R::ValueCells, 1)?;
            list.push(b.text_copy(value)?);
            Ok(())
        })
    }

    pub(super) fn compared_rows(
        &self,
        lookup: KeyLookup<'_>,
        out: &mut Vec<ComparedRow>,
        b: &mut Budget,
    ) -> Result<()> {
        let input = self.interfaces[&("input", lookup.input)];
        self.visit_traced_rows(&self.computed[input].rows, b, |body, row, event, b| {
            let (then, otherwise) = (get(body, "then"), get(body, "else"));
            // 必须对应本行实际执行的查找分支。条件比较不代表查到了输出行。
            let check = match event {
                Event::NoneArm(e) if ptr::eq(e, otherwise) => {
                    RowCheck::Forbidden { present: false }
                }
                Event::SomeArm(e) if ptr::eq(e, otherwise) => RowCheck::Forbidden { present: true },
                Event::NoneArm(e) if ptr::eq(e, then) => RowCheck::Required(None),
                Event::Equality(e, left, right) if ptr::eq(e, get(then, "some")) => {
                    let (Val::Int(actual), Val::Int(expected)) =
                        (&self.values[left], &self.values[right])
                    else {
                        return Err(ReplayError::BindingMismatch);
                    };
                    b.charge(R::ValueCells, actual.as_str().len())?;
                    b.charge(R::ValueCells, expected.as_str().len())?;
                    RowCheck::Required(Some(Comparison {
                        actual: actual.clone(),
                        expected: expected.clone(),
                    }))
                }
                _ => return Err(ReplayError::BindingMismatch),
            };
            let Val::Text(key) = &self.values[self.field(row, lookup.key)] else {
                return Err(ReplayError::BindingMismatch);
            };
            b.charge(R::ValueCells, 1)?;
            out.push(ComparedRow {
                key: b.text_copy(key)?,
                check,
            });
            Ok(())
        })
    }

    fn mismatch(
        &self,
        row: usize,
        eq: &Value,
        left: usize,
        right: usize,
        b: &mut Budget,
    ) -> Result<Option<RowIssue>> {
        // 在 some 内，0 是 lookup 返回的行，1 是外层输入行。eq 的规范顺序不表示期望值方向。
        let (l, r) = (get(eq, "left"), get(eq, "right"));
        let (field, sub, actual, expected) = if let Some(name) = bound_field(l, "0") {
            (name, r, left, right)
        } else if let Some(name) = bound_field(r, "0") {
            (name, l, right, left)
        } else {
            return Ok(None);
        };
        if let Some(input_field) = bound_field(sub, "1") {
            let (Val::Int(expected), Val::Int(actual)) =
                (&self.values[expected], &self.values[actual])
            else {
                return Ok(None);
            };
            for n in [expected, actual] {
                b.charge(R::ValueCells, n.as_str().len())?;
            }
            return Ok(Some(RowIssue::FieldMismatch {
                input_field: b.copy(input_field)?,
                output_field: b.copy(field)?,
                expected: expected.clone(),
                actual: actual.clone(),
            }));
        }
        if text(sub, "op") != "int_sub" {
            return Ok(None);
        }
        let (Some(x), Some(y)) = (
            bound_field(get(sub, "left"), "1"),
            bound_field(get(sub, "right"), "1"),
        ) else {
            return Ok(None);
        };
        b.charge(R::EvaluationSteps, 2)?;
        let (Val::Int(a), Val::Int(c), Val::Int(actual), Val::Int(expected)) = (
            &self.values[self.field(row, x)],
            &self.values[self.field(row, y)],
            &self.values[actual],
            &self.values[expected],
        ) else {
            return Ok(None);
        };
        for n in [a, c, actual, expected] {
            b.charge(R::ValueCells, n.as_str().len())?;
        }
        Ok(Some(RowIssue::ValueMismatch {
            field: b.copy(field)?,
            operands: [(b.copy(x)?, a.clone()), (b.copy(y)?, c.clone())],
            expected: expected.clone(),
            actual: actual.clone(),
        }))
    }
}

//! 本机逐行解释。只观察求值器本次实际走过的分支，不重新解释表达式。
use super::{
    Budget, ReplayResource as R, ReplayStage, ReplayUsage, Result, TargetReplayObservation, array,
    engine::{Detail, Engine, Observation, Val},
    get, text,
};
use crate::{declarations::Label, integer::Integer, json::Value};
use std::{fmt, ptr};

pub struct DiagnosedReplay {
    pub observation: TargetReplayObservation,
    pub diagnosis: RowDiagnosis,
    /// 至少一张输入表有行。是否合法、是否通过前提仍由本次观察决定。
    pub(crate) has_input_rows: bool,
    /// 首个拒绝前提在规范 IR 的 contracts 数组中的下标。仅供同一候选的本机诊断。
    pub(crate) rejected_assumption: Option<usize>,
    /// 仅供本机解释，保留原观察的原因或适用性，不改变删行时比较的诊断身份。
    pub reason: Option<&'static str>,
    /// 缺行时若能从实际选择定位，记录直接筛掉该输入行的节点。
    pub excluded_by_filter: Option<String>,
    /// 包含额外诊断开销。observation.usage() 仍只计原规范观察。
    pub usage: ReplayUsage,
}

impl Observation<'_> {
    pub(super) fn reason(&self) -> Option<&'static str> {
        let detail = match self {
            Self::Input { reason, .. } | Self::Pre { reason, .. } => return Some(reason),
            Self::Holds { detail } | Self::Violated { detail } => detail,
        };
        match detail {
            Detail::Coverage { ready: false, .. } | Detail::Cardinality { ready: false, .. } => {
                Some("来源或局部求值失败，关系检查不适用")
            }
            Detail::Coverage { direction, .. } => Some(direction.unwrap_or("双向键匹配均成立")),
            Detail::Cardinality { reason, .. } | Detail::Guarantee { reason, .. } => *reason,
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
}

impl fmt::Display for RowViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "义务 {}，契约 {}", self.obligation, self.contract)?;
        let [root, body, arm, branch] = self.path;
        writeln!(f, "路径 {root}/{body}/{arm}/{branch}")?;
        write!(
            f,
            "输入 {:?} 的 {:?} = {:?}，",
            self.input, self.key_field, self.key
        )?;
        match &self.issue {
            RowIssue::MissingRow => write!(f, "输出 {:?} 缺少该键对应的行", self.output),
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
        }
    }
}

// 只保留原 IR 中的表达式引用和求值器的值索引。每行结束时丢弃无关事件，
// 第一个 false 冻结现场，但严格求值仍会继续，后续故障优先于该现场。
enum Event<'a> {
    NoneArm(&'a Value),
    Unequal(&'a Value, usize, usize),
}

#[derive(Default)]
pub(super) struct RowTrace<'a> {
    event: Option<Event<'a>>,
    first: Option<(&'a Value, usize)>,
}

impl<'a> RowTrace<'a> {
    pub(super) fn none(&mut self, expr: &'a Value) {
        self.event = Some(Event::NoneArm(expr));
    }

    pub(super) fn unequal(&mut self, expr: &'a Value, left: usize, right: usize) {
        self.event = Some(Event::Unequal(expr, left, right));
    }

    pub(super) fn finish_row(&mut self, root: &'a Value, row: usize, holds: bool) {
        if holds {
            self.event = None;
        } else {
            self.first = Some((root, row));
        }
    }
}

pub(crate) fn bound_field<'a>(expr: &'a Value, index: &str) -> Option<&'a str> {
    if text(expr, "op") != "field" {
        return None;
    }
    let record = get(expr, "record");
    (text(record, "op") == "bound" && text(record, "index") == index).then(|| text(expr, "field"))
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
        let Some((_, index)) = self.trace.as_ref().and_then(|t| t.first) else {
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
        self.trace
            .as_mut()
            .filter(|t| t.first.is_none() && anchor == self.target_anchor)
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
            first: Some((root, row)),
            event: Some(event),
        }) = &self.trace
        else {
            return Ok(RowDiagnosis::Unavailable);
        };
        let table = get(root, "table");
        let body = get(root, "body");
        if text(table, "kind") != "input" || text(body, "op") != "if" {
            return Ok(RowDiagnosis::Unavailable);
        }
        // 限定公开字段。不能仅凭输出标签推断控制路径上没有敏感输入。
        for record in self.records.values() {
            b.charge(R::EvaluationSteps, record.fields.len())?;
            if record.fields.iter().any(|f| f.label != Label::Public) {
                return Ok(RowDiagnosis::Unavailable);
            }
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
            if text(branch, "op") != "match_option" {
                continue;
            }
            let lookup = get(branch, "subject");
            if text(lookup, "op") != "lookup" || text(get(lookup, "table"), "kind") != "output" {
                continue;
            }
            let [lookup_key] = array(get(lookup, "keys")) else {
                continue;
            };
            if bound_field(lookup_key, "0") != Some(key_field.as_str()) {
                continue;
            }
            // 同一棵 IR 树的同一出现位置。结构相同的条件、兄弟分支或子比较不能代替它。
            let (selected, issue) = match event {
                Event::NoneArm(e)
                    if ptr::eq(*e, branch)
                        && text(get(branch, "none"), "op") == "literal_bool"
                        && matches!(get(get(branch, "none"), "value"), Value::Bool(false)) =>
                {
                    ("none", RowIssue::MissingRow)
                }
                Event::Unequal(e, left, right) if ptr::eq(*e, get(branch, "some")) => {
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
                output: b.copy(text(get(lookup, "table"), "name"))?,
                issue,
            })));
        }
        Ok(RowDiagnosis::Unavailable)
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

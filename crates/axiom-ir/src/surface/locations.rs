//! 伴随位置只供诊断，永不参与内容身份、求值或证据。
mod conflict;
mod precondition;
pub use conflict::TerminalPreview;
pub use precondition::{PreconditionDiagnostic, PreconditionFailure};

use super::{
    Compiled, JSON,
    ast::{LookupForm, Op, Span},
    position,
};
use crate::{
    json::Value,
    obligations::ObligationSubject,
    replay::{
        DiagnosedReplay, ReducedWitness, ReferenceState, ReplayError, ReplayLimits, RowDiagnosis,
        RowIssue, RowViolation, preview::PreconditionKind,
    },
};
use std::collections::BTreeMap;

pub(super) struct Mark {
    pub span: Span,
    pub repeated: bool,
    pub lookup: Option<LookupForm>,
}

#[derive(Debug)]
struct Origin {
    span: Span,
    unique: bool,
    lookup: Option<LookupForm>,
    operator: Option<Op>,
}

#[derive(Debug, Default)]
pub(super) struct Locations {
    pub program: Span,
    pub precondition: Option<Span>,
    pub traced_assumption: Option<(String, PreconditionKind)>,
    pub fields: BTreeMap<String, Span>,
    pub prepared: BTreeMap<String, Span>,
    pub group_key: Option<String>,
    pub join_condition: Option<Span>,
    anchors: BTreeMap<String, BTreeMap<String, Origin>>,
    conflict_positions: BTreeMap<usize, (usize, usize)>,
}

impl Locations {
    // 缺行时得到的是契约查找所用的输入字段，不一定是输出主键或实际分组键。
    fn related_field<'a>(&self, issue: &'a RowIssue) -> Option<&'a str> {
        match issue {
            RowIssue::MissingGroupRow { group_field, .. }
                if self.group_key.as_ref() == Some(group_field) =>
            {
                Some(group_field)
            }
            RowIssue::ValueMismatch { field, .. } => Some(field),
            RowIssue::FieldMismatch { output_field, .. }
            | RowIssue::LookupEnumMismatch { output_field, .. }
            | RowIssue::AggregateMismatch { output_field, .. } => Some(output_field),
            _ => None,
        }
    }

    pub fn record(&mut self, id: &str, span: &Span, value: &Value, marks: &[Mark]) {
        let paths = self.anchors.entry(id.to_owned()).or_default();
        paths.insert(
            String::new(),
            Origin {
                span: span.clone(),
                unique: true,
                lookup: None,
                operator: None,
            },
        );
        collect(value, "", marks, paths, true);
    }

    fn span(&self, subject: ObligationSubject) -> Option<&Span> {
        match subject {
            ObligationSubject::Document | ObligationSubject::Program => Some(&self.program),
            ObligationSubject::Node { id, path } | ObligationSubject::Contract { id, path } => {
                Some(&self.anchors.get(&id)?.get(&path.join("/"))?.span)
            }
            ObligationSubject::Field { name, .. } => self.fields.get(&name),
        }
    }

    fn equality_path(row: &RowViolation) -> Option<String> {
        // and 和 eq 是诊断中的算子名。合取下标属于规范 values 数组。
        Some(match (row.path, row.conjunct_index) {
            (["expression", "body", "some", "and"], Some(i)) => {
                format!("expression/body/some/values/{i}")
            }
            (["expression", "body", "some", "eq"], None) => "expression/body/some".to_owned(),
            (["expression", "body", "then" | "else" | "some", "some"], None) => row.path.join("/"),
            _ => return None,
        })
    }

    fn equality(&self, row: &RowViolation) -> Option<&Span> {
        let path = Self::equality_path(row)?;
        let origin = self.anchors.get(&row.contract)?.get(&path)?;
        (origin.unique && matches!(origin.operator, Some(Op::Eq))).then_some(&origin.span)
    }

    // 减法的期望值来自输入行，实际值来自输出行。按原文区间恢复顺序，
    // 不能从规范 eq 左右顺序或两个值的大小推断。
    fn difference_values<'a>(
        &self,
        row: &RowViolation,
        expected: &'a str,
        actual: &'a str,
    ) -> Option<(&'a str, &'a str)> {
        let paths = self.anchors.get(&row.contract)?;
        let path = Self::equality_path(row)?;
        let l = paths.get(&format!("{path}/left")).filter(|o| o.unique)?;
        let r = paths.get(&format!("{path}/right")).filter(|o| o.unique)?;
        let (sub, field) = match (l.operator, r.operator) {
            (Some(Op::Sub), None) => (l, r),
            (None, Some(Op::Sub)) => (r, l),
            _ => return None,
        };
        if sub.span.end <= field.span.start {
            Some((expected, actual))
        } else if field.span.end <= sub.span.start {
            Some((actual, expected))
        } else {
            None
        }
    }

    // 前提和保证共用同一套来源检查。隐式分支只有方法名区间，
    // 查找总是回指从表名到右括号的完整调用。
    fn lookup_call(&self, contract: &str, form: LookupForm, arm: &str) -> Option<&Span> {
        let paths = self.anchors.get(contract)?;
        let unique = |path: &str| paths.get(path).filter(|o| o.unique);
        unique("expression/body")?;
        unique(arm)?;
        let call = unique("expression/body/subject")?;
        (call.lookup == Some(form) || call.lookup == Some(LookupForm::Explicit))
            .then_some(&call.span)
    }
}

fn collect(
    v: &Value,
    path: &str,
    marks: &[Mark],
    paths: &mut BTreeMap<String, Origin>,
    unique: bool,
) {
    match v {
        Value::Object(members) => {
            // 外层查找被合并时，其内部的每条等式都可能来自多处。兄弟子句不受影响。
            let mut unique = unique;
            if let Some((_, op, offset)) = members
                .iter()
                .find(|(key, _, offset)| matches!(key.as_str(), "op" | "kind") && *offset != 0)
            {
                let mark = &marks[*offset - 1];
                unique &= !mark.repeated;
                paths.insert(
                    path.to_owned(),
                    Origin {
                        span: mark.span.clone(),
                        unique,
                        lookup: mark.lookup,
                        operator: match op {
                            Value::String(s) if s == "eq" => Some(Op::Eq),
                            Value::String(s) if s == "le" => Some(Op::Le),
                            Value::String(s) if s == "int_sub" => Some(Op::Sub),
                            _ => None,
                        },
                    },
                );
            }
            for (key, child, _) in members {
                collect(
                    child,
                    &if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{path}/{key}")
                    },
                    marks,
                    paths,
                    unique,
                );
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                collect(child, &format!("{path}/{index}"), marks, paths, unique);
            }
        }
        _ => {}
    }
}

#[derive(Debug, Clone)]
pub struct Location {
    pub line: usize,
    pub column: usize,
    pub bytes: Span,
}

/// 保证位置以外的本机提示。失败等式有多个来源时不再标出其他位置。
#[derive(Debug, Default)]
pub struct FailureLocations<'a> {
    /// 允许连同位置展示的行详情。规范逐行诊断另供缩减比较。
    pub row: Option<&'a RowViolation>,
    pub lookup: Option<Location>,
    /// 最外层输出查找中实际失败的减法比较，按源码左右排列。
    pub values: Option<(&'a str, &'a str)>,
    pub equality: Option<Location>,
    pub implementation: Option<Location>,
    pub prepared: Option<Location>,
}

impl Location {
    fn at(source: &str, span: &Span) -> Self {
        let (line, column) = position(source, span.start);
        Self {
            line,
            column,
            bytes: span.clone(),
        }
    }
}

impl Compiled {
    /// 只接受当前完整 P2 的目标。调用者替换源码或 IR 时拒绝使用原位置。
    pub fn locate(
        &self,
        source: &str,
        ir_id: &str,
        obligation: &str,
    ) -> Result<Location, &'static str> {
        if ir_id != self.document.document_id() || !self.same_source(source) {
            return Err("源码或 IR 身份变化，请重新翻译");
        }
        let target = self
            .obligations
            .obligations()
            .iter()
            .find(|o| o.id() == obligation)
            .ok_or("完整义务 ID 不属于本候选")?;
        let span = self
            .locations
            .span(target.subject(JSON).map_err(|_| "无法读取义务位置")?)
            .ok_or("没有对应的源码区间")?;
        Ok(Location::at(source, span))
    }

    fn same_source(&self, source: &str) -> bool {
        source.len() <= super::SOURCE_LIMIT
            && self.source_digest == crate::obligations::raw_digest(source.as_bytes())
    }

    fn matches_preview(&self, replay: &DiagnosedReplay) -> bool {
        replay.preview_binding.as_ref().is_some_and(|binding| {
            binding.source_digest == self.source_digest
                && binding.observation_digest == replay.observation.artifact_digest()
                && binding
                    .reference_clause
                    .as_ref()
                    .map(|(row, _)| row.as_ref())
                    == replay.diagnosis.reference_clause()
        })
    }

    /// IR 删行结果没有原文身份。用初次预览的源码和生成器重新执行末轮输入，
    /// 同时核对原失败与末轮观察。这里只复核现场，不证明删行历史或最小性。
    pub fn preview_reduced_reference(
        &self,
        source: &str,
        initial: &DiagnosedReplay,
        reduced: &ReducedWitness,
        limits: ReplayLimits,
    ) -> Result<DiagnosedReplay, ReplayError> {
        let mismatch = ReplayError::BindingMismatch;
        let Some((_, generator)) = initial
            .preview_binding
            .as_ref()
            .and_then(|b| b.reference_clause.as_ref())
        else {
            return Err(mismatch);
        };
        if !self.same_source(source)
            || !self.matches_preview(initial)
            || initial.diagnosis != reduced.replay.diagnosis
        {
            return Err(mismatch);
        }
        let (last, _) = self.preview(&reduced.world, generator, limits)?;
        if last.diagnosis != initial.diagnosis
            || last.observation.canonical_bytes() != reduced.replay.observation.canonical_bytes()
        {
            return Err(mismatch);
        }
        Ok(last)
    }

    fn local(&self, source: &str, span: &Span) -> Result<Location, &'static str> {
        if !self.same_source(source) {
            return Err("源码身份变化，请重新翻译");
        }
        Ok(Location::at(source, span))
    }

    pub fn join_condition(&self, source: &str) -> Result<Location, &'static str> {
        self.local(
            source,
            self.locations
                .join_condition
                .as_ref()
                .ok_or("本候选没有连接")?,
        )
    }

    /// 只接受当前保证的逐行解释。无法唯一回指失败等式时，调用者只标保证。
    pub fn failure_locations<'a>(
        &self,
        source: &str,
        replay: &'a DiagnosedReplay,
    ) -> Result<FailureLocations<'a>, &'static str> {
        let RowDiagnosis::Explained(row) = &replay.diagnosis else {
            return Ok(FailureLocations::default());
        };
        let goal = self.guarantee().map_err(|_| "本候选没有保证")?;
        // 多式的原文位置不能从无源码的重放恢复。下标须来自这次带源码的预览。
        if !self.same_source(source)
            || ((replay.preview_binding.is_some() || replay.diagnosis.reference_clause().is_some())
                && !self.matches_preview(replay))
            || replay.observation.outcome() != crate::replay::ReplayOutcome::TargetViolated
            || replay.reason != Some("false")
            || row.obligation != goal.id()
            || !matches!(goal.subject(JSON).map_err(|_| "无法读取保证位置")?,
                ObligationSubject::Contract { id, path } if id == row.contract && path.is_empty())
        {
            return Err("源码、保证或契约与本次诊断不一致");
        }

        let mut locations = FailureLocations {
            row: Some(row),
            ..Default::default()
        };
        // 只检查实际执行的分支。缺行时，未执行的 some 即使重复也不影响调用。
        let call = match (&row.issue, row.path) {
            (RowIssue::MissingRow, ["expression", "body", "none", "value"]) => {
                Some((LookupForm::MustFind, "expression/body/none"))
            }
            (RowIssue::UnexpectedRow, ["expression", "body", "some", "value"]) => {
                Some((LookupForm::MustMiss, "expression/body/some"))
            }
            (
                RowIssue::ValueMismatch {
                    expected, actual, ..
                },
                ["expression", "body", "some", op],
            ) if op == "eq" || (op == "and" && row.reference.is_some()) => {
                let form = match (op, row.conjunct_index) {
                    ("eq", None) => LookupForm::MustFind,
                    ("and", Some(_)) => LookupForm::Explicit,
                    _ => return Ok(FailureLocations::default()),
                };
                let Some(values) =
                    self.locations
                        .difference_values(row, expected.as_str(), actual.as_str())
                else {
                    return Ok(FailureLocations::default());
                };
                locations.values = Some(values);
                Some((form, "expression/body/some"))
            }
            _ => None,
        };
        if let Some((form, arm)) = call {
            if row.conjunct_index.is_some() && form != LookupForm::Explicit {
                return Ok(FailureLocations::default());
            }
            let Some(span) = self.locations.lookup_call(&row.contract, form, arm) else {
                return Ok(FailureLocations::default());
            };
            locations.lookup = Some(Location::at(source, span));
        }
        match &row.issue {
            RowIssue::ValueMismatch { .. }
            | RowIssue::FieldMismatch { .. }
            | RowIssue::LookupEnumMismatch { .. }
            | RowIssue::AggregateMismatch { .. } => {
                let Some(span) = self.locations.equality(row) else {
                    if locations.lookup.is_some() {
                        return Ok(FailureLocations::default());
                    }
                    return Ok(locations);
                };
                locations.equality = Some(Location::at(source, span));
            }
            RowIssue::MissingRow => {
                let filter = match row.reference.as_ref().map(|r| &r.state) {
                    Some(ReferenceState::Filtered { node }) => Some(node),
                    Some(ReferenceState::Missing) => None,
                    Some(ReferenceState::Hit { .. }) => return Ok(FailureLocations::default()),
                    None => replay.excluded_by_filter.as_ref(),
                };
                if let Some(id) = filter {
                    let origin = self
                        .locations
                        .anchors
                        .get(id)
                        .and_then(|paths| paths.get("predicate"))
                        .ok_or("原型诊断与当前实现位置不一致")?;
                    if !origin.unique {
                        return Ok(FailureLocations::default());
                    }
                    locations.implementation = Some(Location::at(source, &origin.span));
                }
                return Ok(locations);
            }
            RowIssue::MissingGroupRow { .. } => {}
            RowIssue::MissingInputKey
            | RowIssue::UnexpectedRow
            | RowIssue::MissingReferenceRow { .. } => return Ok(locations),
        }
        if let Some(field) = self.locations.related_field(&row.issue) {
            let span = self
                .locations
                .fields
                .get(field)
                .ok_or("原型诊断与当前实现位置不一致")?;
            locations.implementation = Some(Location::at(source, span));
            locations.prepared = self
                .locations
                .prepared
                .get(field)
                .map(|s| Location::at(source, s));
        }
        Ok(locations)
    }

    /// 只标出分组键或求和字段的直接上游，不推断错误归因。
    pub fn prepared_location(
        &self,
        source: &str,
        replay: &DiagnosedReplay,
    ) -> Result<Option<Location>, &'static str> {
        Ok(self.failure_locations(source, replay)?.prepared)
    }

    pub fn implementation_location(
        &self,
        source: &str,
        diagnosis: &DiagnosedReplay,
    ) -> Result<Option<Location>, &'static str> {
        Ok(self.failure_locations(source, diagnosis)?.implementation)
    }
}

#[cfg(test)]
mod lookup_preconditions;
#[cfg(test)]
mod output_references;
#[cfg(test)]
mod tests;

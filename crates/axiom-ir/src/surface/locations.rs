//! 伴随位置只供诊断，永不参与内容身份、求值或证据。
use super::{
    Compiled, JSON,
    ast::{Expr, Kind, Op, Span},
    position,
};
use crate::{
    json::Value,
    obligations::ObligationSubject,
    replay::{DiagnosedReplay, ReplayOutcome, RowDiagnosis, RowIssue, RowViolation},
};
use std::collections::BTreeMap;

pub(super) struct Mark {
    pub span: Span,
    pub repeated: bool,
}

#[derive(Debug)]
struct Origin {
    span: Span,
    comparison: Option<Op>,
}

#[derive(Debug, Default)]
pub(super) struct Locations {
    pub program: Span,
    pub precondition: Option<Span>,
    pub traced_assumption: Option<String>,
    pub fields: BTreeMap<String, Span>,
    pub prepared: BTreeMap<String, Span>,
    pub group_key: Option<String>,
    pub join_condition: Option<Span>,
    anchors: BTreeMap<String, BTreeMap<String, Origin>>,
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
                comparison: None,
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

    fn equality(&self, row: &RowViolation) -> Option<&Span> {
        // and 和 eq 是诊断中的算子名。合取下标属于规范 values 数组。
        let path = match (row.path, row.conjunct_index) {
            (["expression", "body", "some", "and"], Some(i)) => {
                format!("expression/body/some/values/{i}")
            }
            (["expression", "body", "some", "eq"], None) => "expression/body/some".to_owned(),
            (["expression", "body", "then" | "else" | "some", "some"], None) => row.path.join("/"),
            _ => return None,
        };
        let origin = self.anchors.get(&row.contract)?.get(&path)?;
        matches!(origin.comparison, Some(Op::Eq)).then_some(&origin.span)
    }

    // 只接入遍历一张输入表的直接比较。否定、分支、查找中的假值未必导致拒绝。
    pub fn record_assumption(&mut self, id: String, expr: &Expr) {
        fn direct(e: &Expr, row: &str) -> bool {
            match &e.kind {
                Kind::Binary(Op::And, a, b) => direct(a, row) && direct(b, row),
                Kind::Binary(Op::Eq | Op::Le, a, b) => {
                    // 至少一侧读取当前行。另一侧可为枚举成员或布尔值，保持字符串字面量遮盖。
                    let sides = [a, b];
                    sides
                        .iter()
                        .any(|x| matches!(&x.kind, Kind::Member(owner, _) if owner.text == row))
                        && sides
                            .iter()
                            .all(|x| matches!(x.kind, Kind::Member(..) | Kind::Bool(_)))
                }
                _ => false,
            }
        }
        self.precondition = Some(expr.span.clone());
        if let Kind::Forall { row, body, .. } = &expr.kind
            && direct(body, &row.text)
        {
            self.traced_assumption = Some(id);
        }
    }

    pub fn condition(&self, contract: &str, conjunct: Option<usize>) -> Option<(&Span, bool)> {
        let path = match conjunct {
            None => "expression/body".to_owned(),
            Some(i) => format!("expression/body/values/{i}"),
        };
        let paths = self.anchors.get(contract)?;
        let origin = paths.get(&path)?;
        let op = origin.comparison?;
        // 规范化可能交换等式两侧。标记随操作数移动，按原始区间恢复观察值顺序。
        let left = &paths.get(&format!("{path}/left"))?.span;
        let right = &paths.get(&format!("{path}/right"))?.span;
        if left.end <= right.start {
            Some((&origin.span, false))
        } else if matches!(op, Op::Eq) && right.end <= left.start {
            Some((&origin.span, true))
        } else {
            None
        }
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
                        comparison: match op {
                            Value::String(s) if unique && s == "eq" => Some(Op::Eq),
                            Value::String(s) if unique && s == "le" => Some(Op::Le),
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
pub struct FailureLocations {
    pub equality: Option<Location>,
    pub implementation: Option<Location>,
    pub prepared: Option<Location>,
}

/// 仅用于当前源码的本机预览。值按源码左右顺序展示，文本已加引号和转义。
#[derive(Debug)]
pub struct PreconditionFailure<'a> {
    pub condition: Location,
    pub key: &'a str,
    pub left: &'a str,
    pub right: &'a str,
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

    fn local(&self, source: &str, span: &Span) -> Result<Location, &'static str> {
        if !self.same_source(source) {
            return Err("源码身份变化，请重新翻译");
        }
        Ok(Location::at(source, span))
    }

    pub fn precondition_location(&self, source: &str) -> Result<Location, &'static str> {
        self.local(
            source,
            self.locations
                .precondition
                .as_ref()
                .ok_or("本候选没有前提")?,
        )
    }

    /// 无唯一来源时连同行键和两侧值一起隐藏，只保留前提位置。
    pub fn precondition_failure<'a>(
        &self,
        source: &str,
        replay: &'a DiagnosedReplay,
    ) -> Result<Option<PreconditionFailure<'a>>, &'static str> {
        let Some(f) = &replay.precondition else {
            return Ok(None);
        };
        if !self.same_source(source)
            || f.source_digest != self.source_digest
            || replay.observation.artifact_digest() != f.observation_digest
            || replay.observation.outcome() != ReplayOutcome::PreRejected
            || replay.reason != Some("false")
            || self.locations.traced_assumption.as_ref() != Some(&f.contract)
        {
            return Err("源码、前提或观察与本次诊断不一致");
        }
        let Some((span, swapped)) = self.locations.condition(&f.contract, f.conjunct) else {
            return Ok(None);
        };
        let (left, right) = if swapped {
            (&f.right, &f.left)
        } else {
            (&f.left, &f.right)
        };
        Ok(Some(PreconditionFailure {
            condition: Location::at(source, span),
            key: &f.key,
            left,
            right,
        }))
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
    pub fn failure_locations(
        &self,
        source: &str,
        replay: &DiagnosedReplay,
    ) -> Result<FailureLocations, &'static str> {
        let RowDiagnosis::Explained(row) = &replay.diagnosis else {
            return Ok(FailureLocations::default());
        };
        let goal = self.guarantee().map_err(|_| "本候选没有保证")?;
        if !self.same_source(source)
            || row.obligation != goal.id()
            || !matches!(goal.subject(JSON).map_err(|_| "无法读取保证位置")?,
                ObligationSubject::Contract { id, path } if id == row.contract && path.is_empty())
        {
            return Err("源码、保证或契约与本次诊断不一致");
        }

        let mut locations = FailureLocations::default();
        match &row.issue {
            RowIssue::ValueMismatch { .. }
            | RowIssue::FieldMismatch { .. }
            | RowIssue::LookupEnumMismatch { .. }
            | RowIssue::AggregateMismatch { .. } => {
                let Some(span) = self.locations.equality(row) else {
                    return Ok(locations);
                };
                locations.equality = Some(Location::at(source, span));
            }
            RowIssue::MissingRow => {
                if let Some(id) = &replay.excluded_by_filter {
                    let origin = self
                        .locations
                        .anchors
                        .get(id)
                        .and_then(|paths| paths.get("predicate"))
                        .ok_or("原型诊断与当前实现位置不一致")?;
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
mod tests;

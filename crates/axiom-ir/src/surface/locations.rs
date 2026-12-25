//! 伴随位置只供诊断，永不参与内容身份、求值或证据。
use super::{Compiled, JSON, ast::Span, position};
use crate::{json::Value, obligations::ObligationSubject};
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub(super) struct Locations {
    pub program: Span,
    pub precondition: Option<Span>,
    pub fields: BTreeMap<String, Span>,
    pub prepared: BTreeMap<String, Span>,
    pub group_key: Option<String>,
    pub join_condition: Option<Span>,
    anchors: BTreeMap<String, BTreeMap<String, Span>>,
}

impl Locations {
    // 缺行时得到的是契约查找所用的输入字段，不一定是输出主键或实际分组键。
    fn related_field<'a>(&self, issue: &'a crate::replay::RowIssue) -> Option<&'a str> {
        use crate::replay::RowIssue;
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

    pub fn record(&mut self, id: &str, span: &Span, value: &Value, marks: &[Span]) {
        let paths = self.anchors.entry(id.to_owned()).or_default();
        paths.insert(String::new(), span.clone());
        collect(value, "", marks, paths);
    }

    fn span(&self, subject: ObligationSubject) -> Option<&Span> {
        match subject {
            ObligationSubject::Document | ObligationSubject::Program => Some(&self.program),
            ObligationSubject::Node { id, path } | ObligationSubject::Contract { id, path } => {
                self.anchors.get(&id)?.get(&path.join("/"))
            }
            ObligationSubject::Field { name, .. } => self.fields.get(&name),
        }
    }
}

fn collect(v: &Value, path: &str, marks: &[Span], paths: &mut BTreeMap<String, Span>) {
    match v {
        Value::Object(members) => {
            for (key, child, offset) in members {
                if matches!(key.as_str(), "op" | "kind") && *offset != 0 {
                    paths.insert(path.to_owned(), marks[*offset - 1].clone());
                }
                collect(
                    child,
                    &if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{path}/{key}")
                    },
                    marks,
                    paths,
                );
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                collect(child, &format!("{path}/{index}"), marks, paths);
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

impl Compiled {
    /// 只接受当前完整 P2 的目标。调用者替换源码或 IR 时拒绝使用原位置。
    pub fn locate(
        &self,
        source: &str,
        ir_id: &str,
        obligation: &str,
    ) -> Result<Location, &'static str> {
        if ir_id != self.document.document_id()
            || source.len() > super::SOURCE_LIMIT
            || self.source_digest != crate::obligations::raw_digest(source.as_bytes())
        {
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
        let (line, column) = position(source, span.start);
        Ok(Location {
            line,
            column,
            bytes: span.clone(),
        })
    }

    fn local(&self, source: &str, span: &Span) -> Result<Location, &'static str> {
        if source.len() > super::SOURCE_LIMIT
            || self.source_digest != crate::obligations::raw_digest(source.as_bytes())
        {
            return Err("源码身份变化，请重新翻译");
        }
        let bytes = span.clone();
        let (line, column) = position(source, bytes.start);
        Ok(Location {
            line,
            column,
            bytes,
        })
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

    pub fn join_condition(&self, source: &str) -> Result<Location, &'static str> {
        self.local(
            source,
            self.locations
                .join_condition
                .as_ref()
                .ok_or("本候选没有连接")?,
        )
    }

    /// 只标出分组键或求和字段的直接上游，不推断错误归因。
    pub fn prepared_location(
        &self,
        source: &str,
        replay: &crate::replay::DiagnosedReplay,
    ) -> Result<Option<Location>, &'static str> {
        use crate::replay::RowDiagnosis;
        let RowDiagnosis::Explained(row) = &replay.diagnosis else {
            return Ok(None);
        };
        self.locate(source, self.document.document_id(), &row.obligation)?;
        let Some(field) = self.locations.related_field(&row.issue) else {
            return Ok(None);
        };
        self.locations
            .prepared
            .get(field)
            .map(|s| self.local(source, s))
            .transpose()
    }

    /// 仅对有行级解释的当前目标返回另一个相关位置。保留保证本身的位置。
    pub fn implementation_location(
        &self,
        source: &str,
        diagnosis: &crate::replay::DiagnosedReplay,
    ) -> Result<Option<Location>, &'static str> {
        use crate::replay::{RowDiagnosis, RowIssue};
        let RowDiagnosis::Explained(row) = &diagnosis.diagnosis else {
            return Ok(None);
        };
        self.locate(source, self.document.document_id(), &row.obligation)?;
        let bytes = match &row.issue {
            RowIssue::MissingRow => {
                let Some(id) = &diagnosis.excluded_by_filter else {
                    return Ok(None);
                };
                self.locations
                    .anchors
                    .get(id)
                    .and_then(|paths| paths.get("predicate"))
            }
            issue => {
                let Some(field) = self.locations.related_field(issue) else {
                    return Ok(None);
                };
                self.locations.fields.get(field)
            }
        }
        .ok_or("原型诊断与当前实现位置不一致")?;
        let (line, column) = position(source, bytes.start);
        Ok(Some(Location {
            line,
            column,
            bytes: bytes.clone(),
        }))
    }
}

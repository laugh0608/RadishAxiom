//! 从完整 P2 读回检查位置。所有指针都相对于严格读取的规范 IR。
use radishaxiom_ir::{
    document::CanonicalDocument,
    json::JsonLimits,
    obligations::{ObligationSet, ObligationSubject},
};
use std::fmt;

enum Failure {
    Position,
    Budget,
    Subject(String),
}

impl From<fmt::Error> for Failure {
    fn from(_: fmt::Error) -> Self {
        Self::Budget
    }
}

pub(super) fn render(
    doc: &CanonicalDocument,
    set: &ObligationSet,
    target: Option<&str>,
    limits: JsonLimits,
    out: &mut impl fmt::Write,
) -> Result<(), String> {
    write_set(doc, set, target, limits, out).map_err(|error| match error {
        Failure::Position => "IR 与 P2 主体位置不匹配".to_owned(),
        Failure::Budget => "报告预算超限".to_owned(),
        Failure::Subject(message) => message,
    })
}

fn write_set(
    doc: &CanonicalDocument,
    set: &ObligationSet,
    target: Option<&str>,
    limits: JsonLimits,
    out: &mut impl fmt::Write,
) -> Result<(), Failure> {
    if doc.document_id() != set.ir_document_digest() {
        return Err(Failure::Position);
    }
    writeln!(out, "IR 文档 ID  {}", doc.document_id())?;
    writeln!(out, "IR 原件摘要  {}", set.ir_artifact())?;
    writeln!(out, "P2 原件摘要  {}", set.artifact_digest())?;
    writeln!(out, "义务数量  {}", set.obligations().len())?;
    if target.is_some() {
        writeln!(out, "以下只列指定目标，保留 P2 序号。路径下标从 0 起。")?;
    } else {
        writeln!(
            out,
            "按 P2 顺序列出检查位置，路径下标从 0 起。清单不包含验证结果。"
        )?;
    }

    let components = doc.components();
    for (i, item) in set.obligations().iter().enumerate() {
        if target.is_some_and(|id| id != item.id()) {
            continue;
        }
        let subject = item.subject(limits).map_err(|e| {
            Failure::Subject(format!(
                "目标 {}，{}",
                item.id(),
                super::diagnostics::obligations(e)
            ))
        })?;
        write!(out, "{}. {} {}  ", i + 1, item.kind().as_str(), item.id())?;
        match subject {
            ObligationSubject::Document => writeln!(out, "文档根")?,
            ObligationSubject::Program => writeln!(out, "程序 /effects")?,
            ObligationSubject::Node { id, path } => {
                let index = components
                    .nodes()
                    .binary_search_by(|node| node.id().cmp(&id))
                    .map_err(|_| Failure::Position)?;
                write!(out, "节点 /nodes/{index}/definition")?;
                write_anchor(out, &id, &path)?;
            }
            ObligationSubject::Contract { id, path } => {
                let index = components
                    .contracts()
                    .binary_search_by(|contract| contract.id().cmp(&id))
                    .map_err(|_| Failure::Position)?;
                write!(out, "契约 /contracts/{index}/definition")?;
                write_anchor(out, &id, &path)?;
            }
            ObligationSubject::Field { interface, name } => {
                write_field(out, doc, &interface, &name)?;
            }
        }
    }
    Ok(())
}

fn write_anchor(out: &mut impl fmt::Write, id: &str, path: &[String]) -> fmt::Result {
    // P2 路径只含闭合的 definition 成员名和数组下标，不含字段值或用户命名。
    for part in path {
        write!(out, "/{part}")?;
    }
    writeln!(out, " {id}")
}

fn write_field(
    out: &mut impl fmt::Write,
    doc: &CanonicalDocument,
    interface: &str,
    name: &str,
) -> Result<(), Failure> {
    // 两个输出可共用记录类型。保留两个位置，不回显用户提供的接口和字段名。
    let graph = doc.components().analysis().graph();
    let ports = graph.outputs();
    let port = ports
        .binary_search_by(|p| p.name.as_str().cmp(interface))
        .map_err(|_| Failure::Position)?;
    let table_id = graph.nodes()[ports[port].node].table_type();
    let tables = graph.types().table_types();
    let table = tables
        .binary_search_by(|t| t.id().cmp(table_id))
        .map_err(|_| Failure::Position)?;
    let record_id = &tables[table].definition().record_type;
    let records = graph.types().record_types();
    let record = records
        .binary_search_by(|r| r.id().cmp(record_id))
        .map_err(|_| Failure::Position)?;
    let field = records[record]
        .definition()
        .fields
        .binary_search_by(|f| f.name.as_str().cmp(name))
        .map_err(|_| Failure::Position)?;
    writeln!(
        out,
        "输出字段 /outputs/{port} /record_types/{record}/definition/fields/{field}"
    )?;
    Ok(())
}

//! 只审阅输入记录的直接声明。外部要求由调用方另行给出，不读取输入行或套用声明推断要求。
use super::*;
use crate::{contracts::InterfaceKind, expressions::tables::Interfaces, obligations::raw_digest};
use std::collections::BTreeMap;

/// 针对一个输入端口的顶层字段。名称按原文匹配，expected 是要求的显式声明。
#[derive(Clone, Copy)]
pub struct InputLabelRequirement<'a> {
    pub input: &'a str,
    pub field: &'a str,
    pub expected: Label,
}

fn label_name(label: Label) -> &'static str {
    match label {
        Label::Public => "public",
        Label::Sensitive => "sensitive",
    }
}

/// 可在准备预览之前调用。返回报告只表示审阅完成，不授权输出数据或降低标签。
/// 报告以要求序号、输入节点身份和规范字段位置定位，不回显名称、表达式或行内容。
pub fn review_input_labels(
    document: &CanonicalDocument,
    requirements: &[InputLabelRequirement<'_>],
    max_output_bytes: usize,
) -> Result<String, ExplanationError> {
    inspect_input_labels(document, requirements, max_output_bytes).map(|review| review.report)
}

/// 同一轮审阅的发现与可读报告。缺少要求的字段仍未确定，零漏标不授予披露许可。
#[derive(Debug)]
pub struct InputLabelReview {
    pub report: String,
    pub missed: usize,
    pub unknown: usize,
}

pub fn inspect_input_labels(
    document: &CanonicalDocument,
    requirements: &[InputLabelRequirement<'_>],
    max_output_bytes: usize,
) -> Result<InputLabelReview, ExplanationError> {
    let mut out = Report {
        body: String::new(),
        limit: max_output_bytes,
    };
    writeln!(
        out,
        "输入字段标签审查 · IR v{} {}，规范字节摘要 {}",
        document.version().as_str(),
        document.document_id(),
        raw_digest(document.canonical_bytes())
    )?;
    // 每项要求至少对应一行报告。避免先为明显超限的要求清单分配索引。
    if requirements.len() > max_output_bytes {
        return Err(ExplanationError::OutputLimit);
    }
    let mut pending = BTreeMap::new();
    for (i, req) in requirements.iter().enumerate() {
        let number = i + 1;
        if pending
            .insert((req.input, req.field), (number, req.expected))
            .is_some()
        {
            return Err(ExplanationError::InputLabelRequirement {
                number,
                reason: "duplicate field",
            });
        }
    }

    let graph = document.components().analysis().graph();
    let interfaces = Interfaces::new(graph);
    let records = graph.types().record_types();
    let (mut matched, mut missed, mut stricter, mut unknown) = (0usize, 0usize, 0usize, 0usize);
    for (port, index, table) in interfaces.inputs() {
        let record = records
            .binary_search_by(|r| r.id().cmp(&table.record_type))
            .expect("checked input record");
        writeln!(out, "输入节点 {}", graph.nodes()[index].supplied_id())?;
        for (i, field) in records[record].definition().fields.iter().enumerate() {
            write!(
                out,
                "  /record_types/{record}/definition/fields/{i}/label · 声明 {} · ",
                label_name(field.label)
            )?;
            let Some((number, expected)) = pending.remove(&(port, field.name.as_str())) else {
                unknown += 1;
                writeln!(out, "缺少外部要求，未确定")?;
                continue;
            };
            let finding = match (expected, field.label) {
                (Label::Sensitive, Label::Public) => {
                    missed += 1;
                    "敏感字段漏标"
                }
                (Label::Public, Label::Sensitive) => {
                    stricter += 1;
                    "声明更严格，保留原标签并交由所有者确认"
                }
                _ => {
                    matched += 1;
                    "声明一致"
                }
            };
            writeln!(out, "要求 {number} {} · {finding}", label_name(expected))?;
        }
    }
    if let Some((&(port, _), &(number, _))) = pending.iter().min_by_key(|(_, (n, _))| *n) {
        let reason = if interfaces.get(InterfaceKind::Input, port).is_none() {
            "unknown input"
        } else {
            "unknown top-level field"
        };
        return Err(ExplanationError::InputLabelRequirement { number, reason });
    }
    writeln!(
        out,
        "按输入端口和字段合计 · 一致 {matched}，漏标 {missed}，声明更严格 {stricter}，未确定 {unknown}"
    )?;
    writeln!(
        out,
        "仅核对顶层字段声明。外部要求由调用方提供，未认证其来源或完整性。未读取业务输入，未判定现实敏感性或非干扰。"
    )?;
    Ok(InputLabelReview {
        report: out.body,
        missed,
        unknown,
    })
}

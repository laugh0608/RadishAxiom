//! 从同一候选的 P2 目标回读规范 IR。不解析源码，不根据输入或候选名推断表达式。
mod expression;
use super::*;
use crate::{
    json::JsonLimits,
    nodes::NodeKind,
    obligations::{GenerationError, ObligationSubject, raw_digest},
};
use expression::write_expression;

fn position(entries: &[Value], id: &str) -> Result<usize, ExplanationError> {
    entries
        .binary_search_by(|entry| text(entry, "id").cmp(id))
        .map_err(|_| ExplanationError::Binding("IR position"))
}

/// 给定位清单补充目标的绑定环境、前提与直接来源。只接受集合中的完整 ID。
/// 路径以规范 IR 为准，绝不将原输入数组下标或候选语法的位置当成规范位置。
pub fn explain_obligation_context(
    document: &CanonicalDocument,
    set: &ObligationSet,
    target: &str,
    limits: JsonLimits,
    max_output_bytes: usize,
) -> Result<String, ExplanationError> {
    if document.document_id() != set.ir_document_digest()
        || raw_digest(document.canonical_bytes()) != set.ir_artifact()
    {
        return Err(ExplanationError::Binding("IR / P2"));
    }
    let items = set.obligations();
    let index = items
        .binary_search_by(|o| o.id().cmp(target))
        .map_err(|_| ExplanationError::Binding("目标不属于本候选，请使用清单中的完整义务 ID"))?;
    let item = &items[index];
    let subject = item.subject(limits).map_err(|e| match e {
        GenerationError::Json(e) => ExplanationError::Json(e),
        _ => ExplanationError::Binding("P2 subject"),
    })?;
    let mut out = Report {
        body: String::new(),
        limit: max_output_bytes,
    };
    writeln!(
        out,
        "\n义务定位 · {} {} · 只读规范 IR，未求值，未定位源码。",
        item.kind().as_str(),
        target
    )?;
    let rule = match item.kind() {
        ObligationKind::Noninterference => {
            "比较公开等价输入下的行存在性、公开值与故障，需要两个世界。"
        }
        ObligationKind::GroupConservation => "按分组节点的直接来源核对各组聚合与全局守恒。",
        ObligationKind::RowCoverage => {
            "按节点的直接来源核对键。筛选看谓词选中的键，映射看源键，连接看左键，分组看分组键。"
        }
        other => requirement(other),
    };
    writeln!(out, "{rule}")?;
    if matches!(
        subject,
        ObligationSubject::Document | ObligationSubject::Program
    ) {
        return Ok(out.body);
    }

    let public = public_fields(document);
    if !public {
        writeln!(
            out,
            "含非公开字段，仅列结构位置与依赖，省略名称、表达式和取值。"
        )?;
    }
    let ir = json::parse(document.canonical_bytes(), limits).map_err(ExplanationError::Json)?;
    let nodes = array(get(&ir, "nodes"));
    let analysis = document.components().analysis();
    let graph = analysis.graph();
    // 图分析保留原下标。经已核验的节点身份换到规范顺序，包括 normalize_document 的调用者。
    let positions = graph
        .nodes()
        .iter()
        .map(|node| position(nodes, node.supplied_id()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut needed = vec![false; nodes.len()];
    let contracts = array(get(&ir, "contracts"));
    let mut selected = None;
    match subject {
        ObligationSubject::Node { id, .. } => {
            let i = graph
                .nodes()
                .iter()
                .position(|n| n.supplied_id() == id)
                .ok_or(ExplanationError::Binding("target node"))?;
            needed[i] = true;
        }
        ObligationSubject::Field { interface, .. } => {
            let port = graph
                .outputs()
                .iter()
                .find(|p| p.name == interface)
                .ok_or(ExplanationError::Binding("target output"))?;
            needed[port.node] = true;
        }
        ObligationSubject::Contract { id, .. } => {
            let contract = analysis
                .contracts()
                .iter()
                .find(|c| c.supplied_id() == id)
                .ok_or(ExplanationError::Binding("target contract"))?;
            for port in contract.interfaces() {
                needed[port.node] = true;
                write!(out, "接口 {:?}", port.kind)?;
                if public {
                    write!(out, " {:?}", port.name)?;
                }
                writeln!(out, " → /nodes/{}", positions[port.node])?;
            }
            let i = position(contracts, &id)?;
            selected = Some(i);
            write_contract(&mut out, contracts, i, public)?;
        }
        ObligationSubject::Document | ObligationSubject::Program => unreachable!(),
    }
    // 节点目标同样要核对输入前提。assume 自身的范围位置不能再次当作已成立的假设。
    if item.kind() != ObligationKind::FieldOrigin {
        for (i, entry) in contracts.iter().enumerate() {
            let d = get(entry, "definition");
            if Some(i) != selected && text(d, "kind") == "formula" && text(d, "role") == "assume" {
                write_contract(&mut out, contracts, i, public)?;
            }
        }
    }

    // 只沿上述接口或节点回溯。共享上游只列一次，深图不递归。
    for &i in graph.topological_order().iter().rev() {
        if needed[i] {
            for &source in graph.nodes()[i].predecessors() {
                needed[source] = true;
            }
        }
    }
    for &i in graph.topological_order() {
        if !needed[i] {
            continue;
        }
        let node = &graph.nodes()[i];
        let position = positions[i];
        let path = format!("/nodes/{position}/definition");
        let d = get(&nodes[position], "definition");
        writeln!(out, "\n{path}  {} {}", text(d, "kind"), node.supplied_id())?;
        let mut sources = Vec::new();
        for (j, &source) in node.predecessors().iter().enumerate() {
            let edge = if node.kind() == NodeKind::LookupJoin {
                ["left", "right"][j]
            } else {
                "source"
            };
            let origin = format!("/nodes/{}", positions[source]);
            writeln!(out, "  {path}/{edge} → {origin}")?;
            sources.push(origin);
        }
        if public {
            // 投影的初始环境为 [left, right]，栈尾是 bound 0。
            sources.reverse();
            write_node(&mut out, &ir, &path, d, node.kind(), &mut sources)?;
        }
    }
    Ok(out.body)
}

fn write_contract(
    out: &mut Report,
    entries: &[Value],
    index: usize,
    public: bool,
) -> Result<(), ExplanationError> {
    let entry = &entries[index];
    let d = get(entry, "definition");
    let path = format!("/contracts/{index}/definition");
    let formula = text(d, "kind") == "formula";
    let role = if formula {
        text(d, "role")
    } else {
        "noninterference"
    };
    writeln!(out, "\n{path}  {role} {}", text(entry, "id"))?;
    if public && formula {
        if let Some(summary) = claims::formula(d, out) {
            summary?;
        }
        write_expression(
            out,
            &format!("{path}/expression"),
            get(d, "expression"),
            &mut Vec::new(),
        )?;
    }
    Ok(())
}

fn write_node(
    out: &mut Report,
    ir: &Value,
    path: &str,
    d: &Value,
    kind: NodeKind,
    sources: &mut Vec<String>,
) -> Result<(), ExplanationError> {
    match kind {
        NodeKind::Input => writeln!(out, "  {path}/port  {:?}", text(d, "port"))?,
        NodeKind::Filter => {
            let predicate = get(d, "predicate");
            if let Some(summary) = claims::predicate(predicate, out) {
                summary?;
            }
            write_expression(out, &format!("{path}/predicate"), predicate, sources)?;
        }
        NodeKind::Map | NodeKind::LookupJoin => {
            if kind == NodeKind::LookupJoin {
                for (i, pair) in array(get(d, "pairs")).iter().enumerate() {
                    writeln!(
                        out,
                        "  {path}/pairs/{i}  left.{:?} = right.{:?}",
                        text(pair, "left"),
                        text(pair, "right")
                    )?;
                }
            }
            for (i, field) in array(get(d, "fields")).iter().enumerate() {
                writeln!(out, "  {path}/fields/{i}/name  {:?}", text(field, "name"))?;
                write_expression(
                    out,
                    &format!("{path}/fields/{i}/expression"),
                    get(field, "expression"),
                    sources,
                )?;
            }
        }
        NodeKind::Group => {
            let tables = array(get(ir, "table_types"));
            let table = position(tables, text(d, "table_type"))?;
            let records = array(get(ir, "record_types"));
            let record = position(
                records,
                text(get(&tables[table], "definition"), "record_type"),
            )?;
            let fields = array(get(get(&records[record], "definition"), "fields"));
            for (i, k) in array(get(d, "keys")).iter().enumerate() {
                writeln!(
                    out,
                    "  {path}/keys/{i}  {:?} ← {:?}",
                    text(k, "name"),
                    text(k, "source_field")
                )?;
            }
            for (i, a) in array(get(d, "aggregates")).iter().enumerate() {
                let op = text(a, "kind");
                write!(out, "  {path}/aggregates/{i}  {:?} ← {op}", text(a, "name"))?;
                if op == "sum" {
                    write!(out, " {:?}", text(a, "field"))?;
                }
                let field = fields
                    .binary_search_by(|f| text(f, "name").cmp(text(a, "name")))
                    .map_err(|_| ExplanationError::Binding("aggregate field"))?;
                expression::write_range(out, get(&fields[field], "type"))?;
                writeln!(
                    out,
                    "  /record_types/{record}/definition/fields/{field}/type"
                )?;
            }
        }
    }
    Ok(())
}

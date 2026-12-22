//! 多输出的局部映射与整图求值。局部总性恢复时，保证可能仍引用另一个节点的故障。
use super::*;

fn write_ports(item: &Mapping<'_>, out: &mut Report) -> fmt::Result {
    for (i, name) in item.outputs.iter().enumerate() {
        if i > 0 {
            write!(out, "、")?;
        }
        write!(out, "{name:?}")?;
    }
    Ok(())
}

fn write_map(label: &str, item: &Mapping<'_>, out: &mut Report) -> fmt::Result {
    let checks = &item.checks;
    let op = if item.map.addition {
        "加法"
    } else {
        "减法"
    };
    write!(
        out,
        "  {label}映射 {} · {op}，范围 {}，输出 ",
        item.map.id, checks.map_range.target
    )?;
    write_ports(item, out)?;
    writeln!(out)?;
    if let Some(fault) = item.fault {
        writeln!(
            out,
            "    行键 {:?} 越界，见观察 {}。总性 {} 违反。",
            fault.key, fault.digest, checks.totality
        )?;
        writeln!(
            out,
            "    键与容量 {} 不适用，行覆盖 {} 不适用。",
            checks.keys, checks.coverage
        )?;
    } else if let Some(n) = checks.map_range.instances {
        writeln!(
            out,
            "    到达 {n} 次，未越界。总性 {} 未违反。",
            checks.totality
        )?;
        writeln!(
            out,
            "    键与容量 {} 唯一且未超容量，行覆盖 {} 双向匹配。",
            checks.keys, checks.coverage
        )?;
    }
    Ok(())
}

fn write_guarantee(
    label: &str,
    item: &Formula<'_>,
    review: &Review<'_>,
    out: &mut Report,
) -> Result<(), ExplanationError> {
    let g = item.guarantee;
    let formula = &item.range;
    g.write_observation(label, out)?;
    let n = formula
        .instances
        .ok_or(ExplanationError::Binding("guarantee range count"))?;
    if let Some(first) = &review.first {
        write!(
            out,
            "    {label}保证未执行，首个程序故障来自映射 {}（输出 ",
            first.node
        )?;
        write_ports(&review.by_node[first.node], out)?;
        writeln!(
            out,
            "，行键 {:?}），范围观察 {}。保证内减法 {} 到达 {n} 次。",
            first.witness.key, first.witness.digest, formula.target
        )?;
    } else {
        let value = if g.replay.reason == Some("false") {
            "假"
        } else {
            "真"
        };
        writeln!(
            out,
            "    {label}保证已执行，结果为{value}。保证内减法 {} 到达 {n} 次。",
            formula.target
        )?;
        g.write_input_observation(None, out)?;
    }
    Ok(())
}

pub(super) fn write(
    before: &Review<'_>,
    after: &Review<'_>,
    out: &mut Report,
) -> Result<bool, ExplanationError> {
    let count = after.by_contract.len();
    match (&before.first, &after.first) {
        (Some(a), Some(b)) => {
            let first = if a.node == b.node {
                "首个故障仍在同一映射"
            } else {
                "首个故障已转到另一映射"
            };
            writeln!(
                out,
                "全图仍有程序故障，{first}。两侧各 {count} 条保证均未执行。"
            )?;
        }
        (Some(_), None) => writeln!(out, "全图恢复求值，候选的 {count} 条保证均已执行。")?,
        (None, Some(_)) => writeln!(out, "候选新增程序故障，{count} 条保证均未执行。")?,
        (None, None) => return Ok(false),
    }
    for (label, side) in [("原始", before), ("候选", after)] {
        let maps = &side.by_node;
        let faults = maps.values().filter(|m| m.fault.is_some()).count();
        writeln!(
            out,
            "{label}按节点核对 {} 处输出映射，其中 {faults} 处越界。",
            maps.len()
        )?;
        for item in maps.values() {
            write_map(label, item, out)?;
        }
    }
    for (id, old) in &before.by_contract {
        let new = &after.by_contract[id];
        let (a, b) = (&before.by_node[old.node], &after.by_node[new.node]);
        writeln!(out, "\n保证对照 {id}")?;
        let changed_in_range = a.fault.is_none()
            && b.fault.is_none()
            && a.map.addition != b.map.addition
            && !a.both_inactive(b);
        let status = match (a.fault, b.fault) {
            (Some(_), None) => "映射恢复",
            (None, Some(_)) => "映射新增越界",
            (Some(_), Some(_)) => "映射仍越界",
            (None, None) if a.both_inactive(b) => "算式未触发",
            (None, None) if changed_in_range => "算式改变，两侧均未越界",
            (None, None) => "映射仍可求值",
        };
        writeln!(
            out,
            "{status} · 输出 {:?}，来源节点 {}。原始映射 {}，候选映射 {}。",
            old.rule.output, a.map.source, old.node, new.node
        )?;
        write_guarantee("原始", old, before, out)?;
        write_guarantee("候选", new, after, out)?;
        if changed_in_range {
            writeln!(out, "  至少一侧未执行保证，无法对照两侧的实际净额。")?;
        }
    }
    Ok(true)
}

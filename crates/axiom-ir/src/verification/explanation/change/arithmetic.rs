//! 同一输入上的直接算术变更。故障侧没有可用于逐行比较的输出。
use super::*;
use crate::replay::diagnosis::bound_field;
use ObligationKind::{KeyCardinality, NumericRange, RowCoverage, Totality};
use ReplayOutcome::{TargetNotViolated, TargetViolated};

struct AmountMap<'a> {
    id: &'a str,
    source: &'a str,
    index: usize,
}

// 只把同一组字段的直接加法与契约所要求的减法配对。加法的规范顺序可能相反。
fn amount_map<'a>(
    ir: &'a Value,
    rule: &claims::Difference<'_>,
    add: bool,
) -> Option<AmountMap<'a>> {
    let [port] = array(get(ir, "outputs")) else {
        return None;
    };
    if text(port, "name") != rule.output {
        return None;
    }
    let id = text(port, "node");
    let node = array(get(ir, "nodes"))
        .iter()
        .find(|n| text(n, "id") == id)?;
    let map = get(node, "definition");
    if text(map, "kind") != "map" {
        return None;
    }
    let [first, second] = array(get(map, "fields")) else {
        return None;
    };
    let (index, amount, key) = if text(first, "name") == rule.result {
        (0, first, second)
    } else {
        (1, second, first)
    };
    if text(amount, "name") != rule.result
        || text(key, "name") != rule.key
        || bound_field(get(key, "expression"), "0")? != rule.key
    {
        return None;
    }
    let (x, op, y) = claims::arithmetic(get(amount, "expression"))?;
    let matches = if add {
        op == "+" && ((x, y) == rule.operands || (y, x) == rule.operands)
    } else {
        op == "-" && (x, y) == rule.operands
    };
    matches.then(|| AmountMap {
        id,
        source: text(map, "source"),
        index,
    })
}

struct RangeCheck<'a> {
    target: &'a str,
    instances: Option<usize>,
}

struct Checks<'a> {
    map_range: RangeCheck<'a>,
    formula_range: RangeCheck<'a>,
    totality: &'a str,
    keys: &'a str,
    coverage: &'a str,
}

// 两侧的节点和 P2 目标均可不同。只在各自预览内按 subject 绑定，再按职责对照。
fn checks<'a>(
    p: &'a VerificationPreview<'_>,
    contract: &str,
    map: &AmountMap<'_>,
) -> Result<Checks<'a>, ExplanationError> {
    let mut map_range = None;
    let mut formula_range = None;
    let mut totality = None;
    let mut keys = None;
    let mut coverage = None;
    let field = map.index.to_string();
    for (o, t) in p.pending_targets() {
        if !matches!(
            o.kind(),
            NumericRange | Totality | KeyCardinality | RowCoverage
        ) {
            continue;
        }
        let def =
            json::parse(o.canonical_definition(), p.ir_limits).map_err(ExplanationError::Json)?;
        let s = get(&def, "subject");
        let id = text(s, "id");
        if o.kind() == NumericRange {
            let path = array(get(s, "path")).iter().map(string);
            let item = RangeCheck {
                target: o.id(),
                instances: t.replay.range_instances,
            };
            if text(s, "kind") == "node-path"
                && id == map.id
                && path.clone().eq(["fields", field.as_str(), "expression"])
            {
                map_range = Some(item);
            } else if text(s, "kind") == "contract-path"
                && id == contract
                && path.eq(["expression", "body", "then", "some", "right"])
            {
                formula_range = Some(item);
            }
        } else if text(s, "kind") == "node" && id == map.id {
            match o.kind() {
                Totality => totality = Some(o.id()),
                KeyCardinality => keys = Some(o.id()),
                RowCoverage => coverage = Some(o.id()),
                _ => {}
            }
        }
    }
    let (Some(map_range), Some(formula_range), Some(totality), Some(keys), Some(coverage)) =
        (map_range, formula_range, totality, keys, coverage)
    else {
        return Err(ExplanationError::Binding("arithmetic targets"));
    };
    Ok(Checks {
        map_range,
        formula_range,
        totality,
        keys,
        coverage,
    })
}

// 两项关系检查不适用时同样是 TargetNotViolated，须读取本侧的实际观察。
fn relations_hold(
    p: &VerificationPreview<'_>,
    checks: &Checks<'_>,
) -> Result<bool, ExplanationError> {
    for (o, t) in p.pending_targets() {
        let flags = if o.id() == checks.keys {
            ["unique", "capacity"]
        } else if o.id() == checks.coverage {
            ["forward", "backward"]
        } else {
            continue;
        };
        let result = p.read_result(o, &t.replay)?;
        let obs = get(&result, "observation");
        if !matches!(get(obs, "ready"), Value::Bool(true))
            || !flags
                .iter()
                .all(|field| matches!(get(obs, field), Value::Bool(true)))
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn write_change(
    contract: &str,
    left: (&Value, &Guarantee<'_>),
    right: (&Value, &Guarantee<'_>),
    faults: &[range::RangeFault<'_>],
    out: &mut Report,
) -> Result<bool, ExplanationError> {
    let [fault] = faults else { return Ok(false) };
    let state = |g: &Guarantee<'_>| (g.replay.observation.outcome(), g.replay.reason);
    let ((failed_ir, failed), (good_ir, good), repaired) = match (state(left.1), state(right.1)) {
        ((TargetViolated, Some("program-fault")), (TargetNotViolated, None)) => (left, right, true),
        ((TargetNotViolated, None), (TargetViolated, Some("program-fault"))) => {
            (right, left, false)
        }
        _ => return Ok(false),
    };
    let Some(rule) = claims::difference(failed.definition) else {
        return Ok(false);
    };
    let (Some(add), Some(sub)) = (
        amount_map(failed_ir, &rule, true),
        amount_map(good_ir, &rule, false),
    ) else {
        return Ok(false);
    };
    if add.source != sub.source
        || !same_primary_key(
            good.preview.document().components().analysis().graph(),
            rule.input,
            rule.output,
            rule.key,
        )
    {
        return Ok(false);
    }
    let bad = checks(failed.preview, contract, &add)?;
    let ok = checks(good.preview, contract, &sub)?;
    let violations = [bad.map_range.target, bad.totality, failed.target];
    if fault.target != bad.map_range.target
        || bad.formula_range.instances != Some(0)
        || ![bad.totality, bad.keys, bad.coverage, failed.target]
            .iter()
            .all(|id| fault.linked.contains(id))
        || !failed.preview.pending_targets().all(|(o, t)| {
            let expected = if violations.contains(&o.id()) {
                TargetViolated
            } else {
                TargetNotViolated
            };
            t.replay.observation.outcome() == expected
        })
        || !good
            .preview
            .pending_targets()
            .all(|(_, t)| t.replay.observation.outcome() == TargetNotViolated)
        || !relations_hold(good.preview, &ok)?
    {
        return Ok(false);
    }

    // 在成功侧重放实际查找。不能用越界数学值或手算结果替代候选产出的值。
    let table = good.replay_table(rule.lookup(), TableReview::InputRows)?;
    let Some(keys) = table.keys else {
        return Ok(false);
    };
    if keys.source != rule.input || !keys.outside.is_empty() {
        return Ok(false);
    }
    let Some(row) = table.rows.iter().find(|r| r.key == fault.key) else {
        return Ok(false);
    };
    let RowCheck::Required(Some(c)) = &row.check else {
        return Ok(false);
    };
    let (Some(mapped), Some(compared)) = (ok.map_range.instances, ok.formula_range.instances)
    else {
        return Ok(false);
    };
    if c.actual != c.expected || mapped == 0 || mapped != keys.output_rows || compared != mapped {
        return Ok(false);
    }
    let (bad_label, ok_label) = if repaired {
        ("原始", "候选")
    } else {
        ("候选", "原始")
    };
    good.write_lookup_scope(&rule, ok_label, &keys, out)?;
    writeln!(
        out,
        "{bad_label}加法越界，未产生输出值。{ok_label}按减法计算，保证查到同一键，{:?} = {:?} 的 {:?} 要求 {}，实际 {}。",
        rule.key,
        fault.key,
        rule.result,
        c.expected.as_str(),
        c.actual.as_str()
    )?;
    for (kind, a, b, x, y) in [
        (
            "映射范围",
            bad.map_range.target,
            ok.map_range.target,
            "越界",
            "未违反",
        ),
        ("映射总性", bad.totality, ok.totality, "违反", "未违反"),
        ("键与容量", bad.keys, ok.keys, "不适用", "唯一且未超容量"),
        ("行覆盖", bad.coverage, ok.coverage, "不适用", "双向匹配"),
        (
            "业务保证",
            failed.target,
            good.target,
            "program-fault",
            "求值为真",
        ),
    ] {
        writeln!(out, "  {kind} · {bad_label} {a} {x}，{ok_label} {b} {y}。")?;
    }
    writeln!(
        out,
        "  保证内减法 · {bad_label} {} 未执行，{ok_label} {} 到达 {compared} 次。{ok_label}映射减法到达 {mapped} 次。",
        bad.formula_range.target, ok.formula_range.target
    )?;
    if repaired {
        writeln!(
            out,
            "实现修正 · 同一输入下，候选消除了映射越界，满足原保证。"
        )?;
    } else {
        writeln!(out, "候选新增映射越界，原程序未违反该保证，候选新增违反。")?;
    }
    Ok(true)
}

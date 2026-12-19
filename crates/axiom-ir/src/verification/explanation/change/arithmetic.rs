//! 同一输入上的直接算术变更。故障侧没有可用于逐行比较的输出。
mod outputs;

use super::*;
use crate::replay::diagnosis::bound_field;
use ObligationKind::{KeyCardinality, NumericRange, RowCoverage, Totality};
use ReplayOutcome::{TargetNotViolated, TargetViolated};
use range::RangeFault;
use std::collections::btree_map::Entry;

struct AmountMap<'a> {
    id: &'a str,
    source: &'a str,
    index: usize,
    addition: bool,
}

// 只把同一组字段的直接加法与契约所要求的减法配对。加法的规范顺序可能相反。
fn amount_map<'a>(ir: &'a Value, rule: &claims::Difference<'_>) -> Option<AmountMap<'a>> {
    let port = array(get(ir, "outputs"))
        .iter()
        .find(|p| text(p, "name") == rule.output)?;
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
    let addition = match op {
        "+" if (x, y) == rule.operands || (y, x) == rule.operands => true,
        "-" if (x, y) == rule.operands => false,
        _ => return None,
    };
    Some(AmountMap {
        id,
        source: text(map, "source"),
        index,
        addition,
    })
}

struct RangeCheck<'a> {
    target: &'a str,
    instances: Option<usize>,
}

struct Checks<'a> {
    map_range: RangeCheck<'a>,
    totality: &'a str,
    keys: &'a str,
    coverage: &'a str,
}

#[derive(Default)]
struct NodeTargets<'a> {
    fields: BTreeMap<String, RangeCheck<'a>>,
    totality: Option<&'a str>,
    keys: Option<&'a str>,
    coverage: Option<&'a str>,
}

// P2 按节点产生映射目标，按契约产生公式目标。每份预览独立读一次，
// 两个端口共用映射时只取一次节点目标，不能共用保证内的减法目标。
#[derive(Default)]
struct Targets<'a> {
    nodes: BTreeMap<String, NodeTargets<'a>>,
    formulas: BTreeMap<String, RangeCheck<'a>>,
}

impl<'a> Targets<'a> {
    fn read(p: &'a VerificationPreview<'_>) -> Result<Self, ExplanationError> {
        let mut targets = Self::default();
        for (o, t) in p.pending_targets() {
            if !matches!(
                o.kind(),
                NumericRange | Totality | KeyCardinality | RowCoverage
            ) {
                continue;
            }
            let def = json::parse(o.canonical_definition(), p.ir_limits)
                .map_err(ExplanationError::Json)?;
            let s = get(&def, "subject");
            let id = text(s, "id").to_owned();
            let kind = text(s, "kind");
            if o.kind() == NumericRange {
                let path = array(get(s, "path"));
                let item = RangeCheck {
                    target: o.id(),
                    instances: t.replay.range_instances,
                };
                match (kind, path) {
                    ("node-path", [fields, index, expr])
                        if string(fields) == "fields" && string(expr) == "expression" =>
                    {
                        targets
                            .nodes
                            .entry(id)
                            .or_default()
                            .fields
                            .insert(string(index).to_owned(), item);
                    }
                    ("contract-path", _)
                        if path.iter().map(string).eq([
                            "expression",
                            "body",
                            "then",
                            "some",
                            "right",
                        ]) =>
                    {
                        targets.formulas.insert(id, item);
                    }
                    _ => {}
                }
            } else if kind == "node" {
                let node = targets.nodes.entry(id).or_default();
                match o.kind() {
                    Totality => node.totality = Some(o.id()),
                    KeyCardinality => node.keys = Some(o.id()),
                    RowCoverage => node.coverage = Some(o.id()),
                    _ => {}
                }
            }
        }
        Ok(targets)
    }

    fn take_map(&mut self, map: &AmountMap<'_>) -> Result<Checks<'a>, ExplanationError> {
        let mut node = self
            .nodes
            .remove(map.id)
            .ok_or(ExplanationError::Binding("map targets"))?;
        let (Some(map_range), Some(totality), Some(keys), Some(coverage)) = (
            node.fields.remove(&map.index.to_string()),
            node.totality,
            node.keys,
            node.coverage,
        ) else {
            return Err(ExplanationError::Binding("arithmetic targets"));
        };
        Ok(Checks {
            map_range,
            totality,
            keys,
            coverage,
        })
    }
}

// 两项关系检查不适用时同样是 TargetNotViolated，须读取本侧的实际观察。
fn relations_hold(
    p: &VerificationPreview<'_>,
    checks: &Checks<'_>,
) -> Result<bool, ExplanationError> {
    for (id, flags) in [
        (checks.keys, ["unique", "capacity"]),
        (checks.coverage, ["forward", "backward"]),
    ] {
        let Some((o, PreviewStep::Solve(t))) = p.step(id) else {
            return Err(ExplanationError::Binding("map relation"));
        };
        if t.replay.observation.outcome() != TargetNotViolated {
            return Ok(false);
        }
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

type Side<'a> = (
    &'a Value,
    &'a BTreeMap<&'a str, Guarantee<'a>>,
    &'a [RangeFault<'a>],
);

struct Mapping<'a> {
    map: AmountMap<'a>,
    outputs: BTreeSet<&'a str>,
    checks: Checks<'a>,
    fault: Option<&'a RangeFault<'a>>,
}

impl Mapping<'_> {
    fn both_inactive(&self, other: &Self) -> bool {
        self.checks.map_range.instances == Some(0) && other.checks.map_range.instances == Some(0)
    }

    fn comparable(&self, other: &Self) -> bool {
        if self.map.source != other.map.source {
            return false;
        }
        if self.map.id == other.map.id {
            return true;
        }
        if self.map.addition == other.map.addition {
            return false;
        }
        let good = match (self.fault, other.fault) {
            (Some(_), None) => other,
            (None, Some(_)) => self,
            // 另一张表可能阻止保证执行。这里仅核对两侧实际到达的次数。
            (None, None) => {
                return self.checks.map_range.instances == other.checks.map_range.instances;
            }
            (Some(_), Some(_)) => return false,
        };
        !good.map.addition && good.checks.map_range.instances.is_some_and(|n| n > 0)
    }
}

struct Formula<'a> {
    guarantee: &'a Guarantee<'a>,
    rule: claims::Difference<'a>,
    node: &'a str,
    range: RangeCheck<'a>,
}

struct FirstFault<'a> {
    node: &'a str,
    witness: &'a RangeFault<'a>,
}

struct Review<'a> {
    by_node: BTreeMap<&'a str, Mapping<'a>>,
    by_contract: BTreeMap<&'a str, Formula<'a>>,
    // 取自本侧每一条保证的故障引用，不能用本保证查找的输出代替。
    first: Option<FirstFault<'a>>,
}

fn review((ir, contracts, faults): Side<'_>) -> Result<Option<Review<'_>>, ExplanationError> {
    let Some(g) = contracts.values().next() else {
        return Ok(None);
    };
    let p = g.preview;
    if array(get(ir, "outputs")).len() != contracts.len() {
        return Ok(None);
    }
    let mut targets = Targets::read(p)?;
    let mut by_contract = BTreeMap::new();
    let mut by_node = BTreeMap::new();
    let mut violations = BTreeSet::new();
    for (&contract, g) in contracts {
        let Some(rule) = claims::difference(g.definition) else {
            return Ok(None);
        };
        let Some(map) = amount_map(ir, &rule) else {
            return Ok(None);
        };
        if !same_primary_key(
            p.document().components().analysis().graph(),
            rule.input,
            rule.output,
            rule.key,
        ) {
            return Ok(None);
        }
        let node = map.id;
        let mapping = match by_node.entry(node) {
            Entry::Occupied(slot) => slot.into_mut(),
            Entry::Vacant(slot) => {
                let checks = targets.take_map(&map)?;
                let fault = faults.iter().find(|f| f.target == checks.map_range.target);
                if let Some(f) = fault {
                    if !map.addition
                        || ![checks.totality, checks.keys, checks.coverage]
                            .iter()
                            .all(|id| f.linked.contains(id))
                    {
                        return Ok(None);
                    }
                    violations.extend([f.target, checks.totality]);
                } else if checks.map_range.instances.is_none() || !relations_hold(p, &checks)? {
                    return Ok(None);
                }
                slot.insert(Mapping {
                    map,
                    outputs: BTreeSet::new(),
                    checks,
                    fault,
                })
            }
        };
        // 一个输出只对应一条差值保证。允许不同输出引用同一映射。
        if !mapping.outputs.insert(rule.output) {
            return Ok(None);
        }
        let range = targets
            .formulas
            .remove(contract)
            .ok_or(ExplanationError::Binding("arithmetic formula"))?;
        match (faults.is_empty(), g.replay.reason, range.instances) {
            (false, Some("program-fault"), Some(0)) | (true, Some("false"), Some(_)) => {
                violations.insert(g.target);
            }
            (true, None, Some(_)) => {}
            _ => return Ok(None),
        }
        by_contract.insert(
            contract,
            Formula {
                guarantee: g,
                rule,
                node,
                range,
            },
        );
    }
    // 拒绝输入、前提不成立、映射以外的其他违反都不能据此诊断成算术修正。
    if !p.pending_targets().all(|(o, t)| {
        let expected = if violations.contains(o.id()) {
            TargetViolated
        } else {
            TargetNotViolated
        };
        t.replay.observation.outcome() == expected
    }) {
        return Ok(None);
    }
    let first = by_node.values().find_map(|m| {
        let f = m.fault?;
        contracts
            .values()
            .all(|g| f.linked.contains(&g.target))
            .then_some(FirstFault {
                node: m.map.id,
                witness: f,
            })
    });
    if !faults.is_empty() && first.is_none() {
        return Ok(None);
    }
    Ok(Some(Review {
        by_node,
        by_contract,
        first,
    }))
}

pub(super) fn write_change(
    left: Side<'_>,
    right: Side<'_>,
    out: &mut Report,
) -> Result<bool, ExplanationError> {
    let Some(before) = review(left)? else {
        return Ok(false);
    };
    let Some(after) = review(right)? else {
        return Ok(false);
    };
    for (id, old) in &before.by_contract {
        let Some(new) = after.by_contract.get(id) else {
            return Err(ExplanationError::Binding("arithmetic contract"));
        };
        if !before.by_node[old.node].comparable(&after.by_node[new.node]) {
            return Ok(false);
        }
    }
    if before.by_contract.len() > 1 {
        return outputs::write(&before, &after, out);
    }
    write_single(&before, &after, out)
}

fn write_single(
    before: &Review<'_>,
    after: &Review<'_>,
    out: &mut Report,
) -> Result<bool, ExplanationError> {
    let (failed, good, repaired) = if before.first.is_some() {
        (before, after, true)
    } else {
        (after, before, false)
    };
    let Some(fault) = failed.first.as_ref().map(|f| f.witness) else {
        return Ok(false);
    };
    let (Some(a), Some(b)) = (
        failed.by_contract.values().next(),
        good.by_contract.values().next(),
    ) else {
        return Ok(false);
    };
    if b.guarantee.replay.observation.outcome() != TargetNotViolated {
        return Ok(false);
    }
    let (bad, ok, rule) = (
        &failed.by_node[a.node].checks,
        &good.by_node[b.node].checks,
        &b.rule,
    );
    let (failed, good) = (a.guarantee, b.guarantee);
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
    let (Some(mapped), Some(compared)) = (ok.map_range.instances, b.range.instances) else {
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
    good.write_lookup_scope(rule, ok_label, &keys, out)?;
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
        a.range.target, b.range.target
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

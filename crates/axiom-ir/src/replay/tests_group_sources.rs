//! 仅检查三份公开用量样例。不向规范观察添加原行、映射结果或额外的保证。
use super::*;
use ObligationKind::{ContractGuarantee, GroupConservation, KeyCardinality, Totality};
use ReplayOutcome::{InputRejected, TargetNotViolated, TargetViolated};
use std::collections::BTreeMap;

type Events = BTreeMap<String, (String, u32)>;
type Totals = BTreeMap<String, (u32, u32)>;

fn field(e: &Engine<'_>, row: usize, name: &str) -> String {
    match &e.values[e.field(row, name)] {
        Val::Text(s) => s.clone(),
        Val::Int(n) => n.as_str().into(),
        _ => panic!("unexpected usage field"),
    }
}

fn events(e: &Engine<'_>, rows: &[usize]) -> Events {
    let mut items = Events::new();
    for &row in rows {
        let id = field(e, row, "event_id");
        let account = field(e, row, "account_id");
        let units = field(e, row, "units").parse().unwrap();
        assert!(items.insert(id, (account, units)).is_none());
    }
    items
}

// 仅用于这三份样例中的 count、sum 与单文本分组键。独立按账户累加。
fn summarize(items: &Events) -> Totals {
    let mut totals = Totals::new();
    for (account, units) in items.values() {
        let (count, sum) = totals.entry(account.clone()).or_default();
        *count += 1;
        *sum += units;
    }
    totals
}

fn ready(obs: &Value) {
    assert_eq!(text(obs, "kind"), "group-conservation");
    for k in ["ready", "per_group", "global"] {
        assert!(matches!(get(obs, k), Value::Bool(true)));
    }
}

#[test]
fn compare_original_events_immediate_source_and_output_by_key() {
    // 两个布尔值分别是合并账户、用量改 1 后是否仍满足同一份原表保证。
    for (case, merged_holds, unit_holds) in [
        ("base", false, false),
        ("unit-one-only", false, true),
        ("zero-unit-event", false, false),
        ("balanced", false, true),
        ("split-balanced", false, false),
        ("second-only", false, false),
        ("already-all", true, false),
        ("boundary", true, true),
    ] {
        let mut common = None;
        for (variant, holds) in [
            ("correct", true),
            ("wrong-single-group", merged_holds),
            ("wrong-unit-sum", unit_holds),
        ] {
            let (doc, set, world, _) = load_case(&format!("ax-b03-{variant}-{case}"));
            let ir = json::parse(doc.canonical_bytes(), limits().ir_json).unwrap();
            let [contract] = array(get(&ir, "contracts")) else {
                panic!("expected one guarantee")
            };
            let expr = get(get(contract, "definition"), "expression");
            let table = get(expr, "table");
            assert_eq!(
                (text(table, "kind"), text(table, "name")),
                ("input", "usage_events")
            );
            // 对照保证中两次聚合的实际引用，不能只看外层 forall 的表。
            let comparisons = array(get(get(get(expr, "body"), "some"), "values"));
            let mut reads = Vec::new();
            for eq in comparisons {
                for operand in [get(eq, "left"), get(eq, "right")] {
                    let op = text(operand, "op");
                    if matches!(op, "count_where" | "sum_where") {
                        let source = get(operand, "table");
                        assert_eq!(
                            (text(source, "kind"), text(source, "name")),
                            ("input", "usage_events")
                        );
                        reads.push(op);
                    }
                }
            }
            reads.sort_unstable();
            assert_eq!(reads, ["count_where", "sum_where"]);
            let contract_bytes = encoded(contract);
            if let Some((ref first_world, ref first_contract)) = common {
                assert_eq!(&world, first_world);
                assert_eq!(&contract_bytes, first_contract);
            } else {
                common = Some((world.clone(), contract_bytes));
            }

            let target = set
                .obligations()
                .iter()
                .find(|o| o.kind() == GroupConservation)
                .unwrap();
            let observation = replay_v03(&doc, &set, target.id(), &world, limits()).unwrap();
            assert_eq!(observation.outcome(), TargetNotViolated);
            let result = json::parse(observation.result_bytes(), limits().ir_json).unwrap();
            let obs = get(&result, "observation");
            ready(obs);

            // 在测试内用同一份世界和守恒目标读取现有计算表，不把数组下标当行身份。
            let def = json::parse(target.canonical_definition(), limits().ir_json).unwrap();
            let mut b = Budget::new(limits());
            let mut e = Engine::new(&doc, &ir, &def, GroupConservation, &mut b).unwrap();
            assert!(
                e.records
                    .values()
                    .flat_map(|r| &r.fields)
                    .all(|f| f.label == crate::declarations::Label::Public)
            );
            let (j, root) = Json::parse(&world, &mut b).unwrap();
            assert_eq!(e.run(&j, root, &mut b).unwrap().1, TargetNotViolated);
            let group = e.interfaces[&("output", "account_usage")];
            assert_eq!(group, text(obs, "node"));
            assert_eq!(group, e.target_anchor);
            let source = text(e.node_definition(group), "source");
            let input = e.interfaces[&("input", "usage_events")];
            if variant == "correct" {
                assert_eq!(source, input);
            } else {
                let map = e.node_definition(source);
                assert_eq!((text(map, "kind"), text(map, "source")), ("map", input));
            }
            let table = &e.computed[group];
            assert!(table.ready && table.ok);
            assert_eq!(table.selected, e.computed[source].rows);
            let original = events(&e, &e.computed[input].rows);
            let direct = events(&e, &table.selected);
            assert!(original.keys().eq(direct.keys()));
            let mut changed = Vec::new();
            for (id, (account, units)) in &original {
                let expected = match variant {
                    "wrong-single-group" => ("ALL".to_owned(), *units),
                    "wrong-unit-sum" => (account.clone(), 1),
                    _ => (account.clone(), *units),
                };
                assert_eq!(direct[id], expected);
                if direct[id] != original[id] {
                    changed.push(id.as_str());
                }
            }
            let mut output = Totals::new();
            for &row in table.rows.iter() {
                let account = field(&e, row, "account_id");
                let count = field(&e, row, "event_count").parse().unwrap();
                let sum = field(&e, row, "total_units").parse().unwrap();
                assert!(output.insert(account, (count, sum)).is_none());
            }
            assert_eq!(output, summarize(&direct));
            assert_eq!(
                output.values().map(|v| v.0).sum::<u32>() as usize,
                direct.len()
            );
            assert_eq!(
                output.values().map(|v| v.1).sum::<u32>(),
                direct.values().map(|v| v.1).sum::<u32>()
            );
            let original_groups = summarize(&original);
            assert_eq!(output == original_groups, holds);
            if variant == "wrong-unit-sum" && matches!(case, "balanced" | "split-balanced") {
                assert_eq!(changed, ["E1", "E2"]);
                assert_eq!(original_groups.values().map(|v| v.1).sum::<u32>(), 2);
                assert_eq!(output.values().map(|v| v.1).sum::<u32>(), 2);
                assert_eq!(output == original_groups, case == "balanced");
            }

            let diag = diagnose_target(
                ReplayProfile::MapFilterJoinGroupV0_3,
                provided(&doc, &set, guarantee(&set), &world, &generator()),
                limits(),
            )
            .unwrap();
            assert_eq!(
                diag.observation.outcome(),
                if holds {
                    TargetNotViolated
                } else {
                    TargetViolated
                }
            );
            assert_eq!(diag.reason, (!holds).then_some("false"));
            if variant == "wrong-unit-sum" && case == "second-only" {
                let RowDiagnosis::Explained(row) = &diag.diagnosis else {
                    panic!("expected mismatch")
                };
                assert_eq!(row.key, "E1");
                assert_eq!(changed, ["E2"]);
                assert!(
                    matches!(&row.issue, RowIssue::AggregateMismatch { expected, actual, .. }
                    if expected.as_str() == "5" && actual.as_str() == "2")
                );
            }
            if case == "boundary" {
                assert!(original.is_empty() && direct.is_empty() && output.is_empty());
            }
            println!(
                "{case} {variant} · 原表 {original:?} · 直接来源 {direct:?} · 输出 {output:?} · 保证 {:?}",
                diag.observation.outcome()
            );
        }
    }
}

#[test]
fn group_readiness_is_distinct_from_valid_input_and_output_capacity() {
    for (case, cause) in [
        ("group-upstream-dep-fault", "dependency"),
        ("group-agg-overflow-all-siblings", "range"),
        ("group-composite-capacity-exceeded", "capacity"),
        ("group-empty-aggregates", "none"),
        ("ax-b03-correct-invalid", "duplicate-key"),
    ] {
        let (doc, set, world, _) = load_case(case);
        let replay = |id| replay_v03(&doc, &set, id, &world, limits()).unwrap();
        let gc = replay(obligations_of_kind(&set, GroupConservation)[0]);
        let business = replay(obligations_of_kind(&set, ContractGuarantee)[0]);
        let result = json::parse(gc.result_bytes(), limits().ir_json).unwrap();
        if cause == "duplicate-key" {
            assert_eq!(
                (gc.outcome(), business.outcome()),
                (InputRejected, InputRejected)
            );
            assert_eq!(text(&result, "reason"), cause);
            continue;
        }
        assert_eq!(gc.outcome(), TargetNotViolated);
        let obs = get(&result, "observation");
        if cause == "none" {
            ready(obs);
            assert_eq!(business.outcome(), TargetNotViolated);
            continue;
        }
        assert_eq!(business.outcome(), TargetViolated);
        let failure = json::parse(business.result_bytes(), limits().ir_json).unwrap();
        assert_eq!(text(get(&failure, "witness"), "reason"), "program-fault");
        if cause == "capacity" {
            ready(obs);
            for kind in [Totality, KeyCardinality] {
                assert!(obligations_of_kind(&set, kind).iter().any(|id| {
                    let r = replay(id);
                    if r.outcome() != TargetViolated {
                        return false;
                    }
                    let body = json::parse(r.result_bytes(), limits().ir_json).unwrap();
                    text(get(&body, "witness"), "node") == text(obs, "node")
                }));
            }
        } else {
            assert!(matches!(get(obs, "ready"), Value::Bool(false)));
            let Value::Object(fields) = obs else {
                unreachable!()
            };
            assert!(
                !fields
                    .iter()
                    .any(|(k, _, _)| matches!(k.as_str(), "global" | "per_group"))
            );
            let fault = get(obs, "cause");
            assert_eq!(text(fault, "kind"), cause);
            if cause == "dependency" {
                assert_eq!(text(get(fault, "cause"), "kind"), "range");
            }
        }
    }
}

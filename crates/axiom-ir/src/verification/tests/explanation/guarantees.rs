//! 两个输出沿用相同的订单规则。只在本机组合现有图，不向 AX-B01 基准添加用例。
use super::*;
use ReplayOutcome::{TargetNotViolated, TargetViolated};

mod faults;

fn paired<'a>(first: &str, second: &str, world: &'a [u8]) -> VerificationPreview<'a> {
    paired_with(first, &hand(second).0, world)
}

fn paired_with<'a>(
    first: &str,
    second: &CanonicalDocument,
    world: &'a [u8],
) -> VerificationPreview<'a> {
    let budget = limits().obligations.ir_json;
    let mut ir = json::parse(hand(first).0.canonical_bytes(), budget).unwrap();
    let mut other = json::parse(second.canonical_bytes(), budget).unwrap();
    let nodes = array_mut(member_mut(&mut ir, "nodes"));
    for node in array_mut(member_mut(&mut other, "nodes")).drain(..) {
        if !nodes.iter().any(|n| text(n, "id") == text(&node, "id")) {
            nodes.push(node);
        }
    }
    let mut output = array_mut(member_mut(&mut other, "outputs")).pop().unwrap();
    *member_mut(&mut output, "name") = Value::String("net_copy".into());
    array_mut(member_mut(&mut ir, "outputs")).push(output);

    let mut entry = array_mut(member_mut(&mut other, "contracts"))
        .drain(..)
        .find(|c| text(get(c, "definition"), "role") == "guarantee")
        .unwrap();
    let def = member_mut(&mut entry, "definition");
    let body = member_mut(member_mut(def, "expression"), "body");
    for arm in ["then", "else"] {
        let lookup = member_mut(member_mut(body, arm), "subject");
        *member_mut(member_mut(lookup, "table"), "name") = Value::String("net_copy".into());
    }
    let id = content_id(
        &IrVersion::V0_2.domain(ContentKind::Contract),
        &encoded(def),
    );
    *member_mut(&mut entry, "id") = Value::String(id);
    array_mut(member_mut(&mut ir, "contracts")).push(entry);
    let doc = normalize_document(&encoded(&ir), budget).unwrap();
    preview_verification(doc.canonical_bytes(), world, &generator(), None, limits()).unwrap()
}

fn overflow_worlds() -> [Vec<u8>; 2] {
    let (_, _, w) = hand(AX_B01[1]);
    let both = String::from_utf8(selected(&w, &[0, 1]))
        .unwrap()
        .replace(r#""value":"10""#, r#""value":"60000""#)
        .replace(r#""value":"20""#, r#""value":"99996""#);
    let b = selected(both.as_bytes(), &[1]);
    [both.into_bytes(), b]
}

#[test]
fn two_maps_with_the_same_amount_path_keep_separate_range_witnesses() {
    let [both, b] = overflow_worlds();
    // 两个 map 都做加法，但第二张表先筛掉了零净额的 a，故第一处越界分别在 a、b。
    let mixed = partial::mixed(&b);
    let [all, one] = [&both, &b].map(|world| paired_with(AX_B01[1], mixed.document(), world));
    let report = all.explain_input_changes(&[&one], 64_000).unwrap();
    inputs::check_series(&report, &[&all, &one]);
    let summary = report.split_once("\n保证 sha256:").unwrap().0;
    let (first, second) = summary.split_once("输入 2 · ").unwrap();
    assert_eq!(first.matches(r#"行键 "a""#).count(), 1);
    assert_eq!(first.matches(r#"行键 "b""#).count(), 1);
    assert_eq!(second.matches(r#"行键 "b""#).count(), 2);
    assert!(!second.contains("数学结果 120000"));
    for (preview, part, other) in [(&all, first, second), (&one, second, first)] {
        let mut counts = Vec::new();
        for (o, t) in preview.pending_targets() {
            if o.kind() != ObligationKind::NumericRange
                || t.replay.observation.outcome() != TargetViolated
            {
                continue;
            }
            let result = json::parse(
                t.replay.observation.result_bytes(),
                limits().obligations.ir_json,
            )
            .unwrap();
            let anchor = text(get(get(&result, "witness"), "location"), "anchor");
            let digest = t.replay.observation.artifact_digest();
            assert!(part.contains(&format!(
                "范围见证来自观察 {digest} · numeric-range {} · {anchor}/fields/0/expression",
                o.id()
            )));
            assert!(!other.contains(digest));
            counts.push(
                part.matches(&format!("指向范围见证所在的观察 {digest}"))
                    .count(),
            );
        }
        // 各自的总性、键容量及覆盖指向各自的越界。两条保证均引用全图首个程序故障。
        counts.sort();
        assert_eq!(counts, [3, 5]);
        assert_eq!(part.matches("program-fault，指向范围见证").count(), 2);
    }
}

// 从实际 P4-B 观察读取契约，独立于对照报告用来匹配两侧的 P2 subject。
pub(super) fn observed<'a>(p: &'a VerificationPreview<'_>) -> Vec<(String, &'a str, &'a str)> {
    p.pending_targets()
        .filter(|(o, _)| o.kind() == ObligationKind::ContractGuarantee)
        .map(|(o, t)| {
            let obs = &t.replay.observation;
            let result = json::parse(obs.result_bytes(), limits().obligations.ir_json).unwrap();
            let detail = match obs.outcome() {
                TargetViolated => "witness",
                TargetNotViolated => "observation",
                _ => panic!("expected an admitted input"),
            };
            (
                text(get(&result, detail), "contract").to_owned(),
                o.id(),
                obs.artifact_digest(),
            )
        })
        .collect()
}

fn target_for_output<'a>(p: &'a VerificationPreview<'_>, output: &str) -> &'a str {
    p.pending_targets()
        .find_map(|(o, t)| {
            if o.kind() != ObligationKind::ContractGuarantee {
                return None;
            }
            match &t.replay.diagnosis {
                RowDiagnosis::Explained(row) if row.output == output => Some(o.id()),
                _ => None,
            }
        })
        .unwrap_or_else(|| panic!("missing explained target for output {output:?}"))
}

#[test]
fn dual_output_reductions_keep_target_specific_diagnoses() {
    let [correct, add, drop_zero] = AX_B01;
    let (_, _, world) = hand(correct);
    let original = paired(add, drop_zero, &world);
    let g = generator();
    let mut target_ids = Vec::new();

    for output in ["net_orders", "net_copy"] {
        let target = target_for_output(&original, output);
        target_ids.push(target);
        let (_, PreviewStep::Solve(before)) = original.step(target).unwrap() else {
            panic!("expected a concrete guarantee target")
        };
        let RowDiagnosis::Explained(original_row) = &before.replay.diagnosis else {
            panic!("expected a row diagnosis for {output}")
        };
        assert_eq!(original_row.output, output);
        assert_eq!(original_row.key, "a");
        match output {
            "net_orders" => assert!(matches!(
                &original_row.issue,
                RowIssue::ValueMismatch {
                    expected, actual, ..
                } if expected.as_str() == "0" && actual.as_str() == "20"
            )),
            "net_copy" => assert!(matches!(original_row.issue, RowIssue::MissingRow)),
            _ => unreachable!(),
        }

        let run = reduce_witness(
            ReplayProfile::MapFilterV0_1,
            ReplayInput {
                document: original.document(),
                obligations: original.obligations(),
                obligation_id: target,
                generator: &g,
                world: ReplayWorldInput::Provided(original.world_bytes()),
            },
            ReductionLimits {
                replay: replay_limits(),
                max_attempts: 3,
                max_candidate_bytes: 32_000,
            },
        )
        .unwrap();
        assert_eq!(run.attempts, 3);
        let reduced = run.reduced.as_ref().expect("expected a reduced witness");
        assert_eq!(reduced.removed_rows, 2);
        assert_eq!(reduced.world, selected(original.world_bytes(), &[0]));
        assert_eq!(reduced.replay.diagnosis, run.original.diagnosis);

        let smaller = paired(add, drop_zero, &reduced.world);
        assert_eq!(smaller.steps().len(), 24);
        assert_eq!(smaller.pending_targets().count(), 18);
        let (_, PreviewStep::Solve(after)) = smaller.step(target).unwrap() else {
            panic!("expected the reduced guarantee target")
        };
        assert_eq!(after.replay.diagnosis, reduced.replay.diagnosis);
        assert_ne!(
            after.replay.observation.artifact_digest(),
            before.replay.observation.artifact_digest()
        );
        assert_eq!(
            after.replay.observation.canonical_bytes(),
            reduced.replay.observation.canonical_bytes()
        );
        let violating_targets: Vec<_> = smaller
            .pending_targets()
            .filter(|(_, t)| t.replay.observation.outcome() == TargetViolated)
            .map(|(o, _)| o.id())
            .collect();
        assert_eq!(violating_targets.len(), 2);
        assert!(violating_targets.contains(&target));
        assert!(violating_targets.iter().all(|id| {
            smaller
                .step(id)
                .is_some_and(|(o, _)| o.kind() == ObligationKind::ContractGuarantee)
        }));

        let report = original.explain_input_changes(&[&smaller], 64_000).unwrap();
        inputs::check_series(&report, &[&original, &smaller]);
        let section = inputs::target_section(&report, target);
        let (_, reduced_section) = section.split_once("  输入 2 ·").unwrap();
        assert!(reduced_section.contains("首处诊断与上次相同"));
        assert!(reduced_section.contains(r#""b" 已不在本次输入表 "orders" 中，本次未检查该键"#));
    }

    assert_eq!(target_ids.len(), 2);
    assert_ne!(target_ids[0], target_ids[1]);
}

#[test]
fn one_repaired_guarantee_does_not_clear_the_other() {
    let [correct, add, drop_zero] = AX_B01;
    let (_, _, w) = hand(correct);
    let before = paired(add, drop_zero, &w);
    let old = observed(&before);
    assert_eq!(old.len(), 2);
    assert_eq!(before.steps().len(), 24);
    for (first, second, repaired, total) in [
        (correct, drop_zero, "net_orders", 24),
        (add, correct, "net_copy", 21),
    ] {
        let after = paired(first, second, &w);
        let new = observed(&after);
        assert_eq!(new.len(), 2);
        // 修复漏行后共用筛选节点，少三项目标。两条保证在 P2 中也恰好交换了位置。
        if repaired == "net_copy" {
            assert_ne!(old[0].0, new[0].0);
        }
        assert_eq!(after.steps().len(), total);
        let report = before.explain_change(&after, 64_000).unwrap();
        for expected in [
            "前提未变",
            "保证未变",
            "接口未变",
            "类型及字段标签未变",
            "候选仍有 1 项违反",
        ] {
            assert!(report.contains(expected));
        }
        assert_eq!(report.matches("保证对照 ").count(), 2);
        assert_eq!(report.matches("实现修正").count(), 1);
        assert_eq!(report, before.explain_change(&after, report.len()).unwrap());
        assert!(matches!(
            before.explain_change(&after, report.len() - 1),
            Err(ExplanationError::OutputLimit)
        ));
        let (a, b) = report.split_once("候选规范与实现").unwrap();
        for (p, section) in [
            (&before, a.split_once("原始义务与观察").unwrap().1),
            (&after, b),
        ] {
            let pending = p.steps().len() - 6;
            assert_eq!(p.pending_targets().count(), pending);
            assert!(section.contains(&format!("{pending} 项缺少实际后端结果")));
            assert!(section.contains(&format!("具体输入独立复核 0/{pending}")));
            for (o, step) in p.steps() {
                assert!(section.contains(o.id()));
                if let PreviewStep::Solve(t) = step {
                    assert!(section.contains(t.replay.observation.artifact_digest()));
                    if o.kind() != ObligationKind::ContractGuarantee {
                        assert_eq!(t.replay.observation.outcome(), TargetNotViolated);
                    }
                }
            }
        }
        let summary = report.split_once("仅限本次输入").unwrap().0;
        for (contract, target, digest) in &old {
            let (_, next, updated) = new.iter().find(|(id, _, _)| id == contract).unwrap();
            assert_ne!(target, next);
            let (_, PreviewStep::Solve(t)) = before.step(target).unwrap() else {
                panic!()
            };
            let RowDiagnosis::Explained(row) = &t.replay.diagnosis else {
                panic!()
            };
            assert_eq!(row.contract, *contract);
            let section = summary
                .split_once(&format!("保证对照 {contract}\n"))
                .unwrap()
                .1
                .split("\n保证对照 ")
                .next()
                .unwrap();
            assert!(section.contains(&format!("原始目标 {target}，观察 {digest}")));
            assert!(section.contains(&format!("候选目标 {next}，观察 {updated}")));
            assert!(section.contains(&format!("输出 {:?}", row.output)));
            let (_, PreviewStep::Solve(candidate)) = after.step(next).unwrap() else {
                panic!()
            };
            if row.output == repaired {
                assert_eq!(candidate.replay.observation.outcome(), TargetNotViolated);
                assert!(section.contains("实现修正"));
                assert!(section.contains(if repaired == "net_orders" {
                    "从 20 恢复为 0"
                } else {
                    "的行已恢复"
                }));
            } else {
                assert_eq!(candidate.replay.observation.outcome(), TargetViolated);
                assert!(section.contains("候选仍违反该保证") && !section.contains("实现修正"));
                let RowDiagnosis::Explained(unresolved) = &candidate.replay.diagnosis else {
                    panic!()
                };
                assert_eq!(unresolved.output, row.output);
                assert_eq!(unresolved.issue, row.issue);
            }
        }
        eprintln!("\n## 只修正 {repaired}\n\n```text\n{report}```");
    }
}

#[test]
fn a_new_violation_is_distinct_from_an_untriggered_guarantee() {
    let [correct, add, drop_zero] = AX_B01;
    let (_, _, w) = hand(correct);
    let b = selected(&w, &[1]);
    for input in [&w, &b] {
        let before = paired(add, correct, input);
        let after = paired(correct, drop_zero, input);
        let report = before.explain_change(&after, 64_000).unwrap();
        assert_eq!(report.matches("实现修正").count(), 1);
        assert!(!report.contains("候选仍违反该保证"));
        if input == &w {
            assert!(report.contains("候选新增违反") && report.contains("候选仍有 1 项违反"));
            assert!(report.contains(r#"输出 "net_copy" 缺少该键对应的行"#));
        } else {
            assert!(report.contains("从 25 恢复为 15") && report.contains("原本未触发"));
            assert!(!report.contains("候选新增违反") && !report.contains("候选仍有"));
        }
    }
}

#[test]
fn same_number_of_guarantees_does_not_mean_same_contracts() {
    let [correct, add, drop_zero] = AX_B01;
    let (_, _, world) = hand(correct);
    let before = paired(add, drop_zero, &world);
    let after = paired(correct, correct, &world);
    let report = before.explain_change(&after, 64_000).unwrap();
    assert_eq!(report.matches("实现修正").count(), 2);
    assert!(!report.contains("候选仍有"));

    // 仅把一条保证改成恒真，保留两个端口、两个保证目标和相同的候选实现。
    let budget = limits().obligations.ir_json;
    let mut ir = json::parse(after.document().canonical_bytes(), budget).unwrap();
    let entry = array_mut(member_mut(&mut ir, "contracts"))
        .iter_mut()
        .find(|c| text(get(c, "definition"), "role") == "guarantee")
        .unwrap();
    let def = member_mut(entry, "definition");
    *member_mut(def, "expression") =
        json::parse(br#"{"op":"literal_bool","value":true}"#, budget).unwrap();
    let id = content_id(
        &IrVersion::V0_2.domain(ContentKind::Contract),
        &encoded(def),
    );
    *member_mut(entry, "id") = Value::String(id);
    let doc = normalize_document(&encoded(&ir), budget).unwrap();
    let weakened =
        preview_verification(doc.canonical_bytes(), &world, &generator(), None, limits()).unwrap();
    assert_eq!(observed(&weakened).len(), 2);
    let report = before.explain_change(&weakened, 64_000).unwrap();
    assert!(report.contains("保证有变化") && report.contains("接口未变"));
    assert!(report.contains("归因未确定") && !report.contains("实现修正"));
    assert!(!report.contains("保证对照 "));
}

#[test]
fn rejected_inputs_faults_and_different_scopes_do_not_supply_a_repair() {
    let [correct, add, drop_zero] = AX_B01;
    let (doc, _, w) = hand(correct);
    let original = paired(add, drop_zero, &w);
    let single =
        preview_verification(doc.canonical_bytes(), &w, &generator(), None, limits()).unwrap();
    let report = original.explain_change(&single, 64_000).unwrap();
    assert!(report.contains("保证有变化") && report.contains("接口有变化"));
    assert!(!report.contains("保证对照 ") && !report.contains("实现修正"));
    let b = selected(&w, &[1]);
    assert!(matches!(
        original.explain_change(&paired(correct, correct, &b), 64_000),
        Err(ExplanationError::Binding("comparison world"))
    ));

    let replace = |v: &str| {
        std::str::from_utf8(&w)
            .unwrap()
            .replace(r#""value":"20""#, &format!(r#""value":"{v}""#))
            .into_bytes()
    };
    for (input, reason) in [
        (selected(&w, &[0, 0]), "duplicate-key"),
        (replace("4"), "输入未通过前置条件检查"),
        (replace("100000"), "program-fault"),
    ] {
        let before = paired(add, drop_zero, &input);
        let fixed = paired(correct, correct, &input);
        let report = before.explain_change(&fixed, 64_000).unwrap();
        assert!(report.contains(reason) && report.contains("归因未确定"));
        assert!(!report.contains("实现修正") && !report.contains("原本未触发"));
    }
}

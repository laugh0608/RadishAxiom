use super::*;
use crate::{document::normalize_document, normalization::content_id, version::ContentKind};

const PROFILE: ReplayProfile = ReplayProfile::MapFilterV0_1;

fn budget() -> ReductionLimits {
    ReductionLimits {
        replay: limits(),
        max_attempts: 3,
        max_candidate_bytes: 32_000,
    }
}

// 小型手算输入的独立对照，直接选取原行。生产路径使用 P4-B 平坦解析与编码。
pub(crate) fn selected(world: &[u8], indices: &[usize]) -> Vec<u8> {
    let mut v = json::parse(world, limits().ir_json).unwrap();
    let rows = array_mut(member_mut(&mut array_mut(&mut v)[0], "rows"));
    *rows = indices.iter().map(|&i| copy(&rows[i])).collect();
    encoded(&v)
}

#[test]
fn filter_only_ir_keeps_its_existing_missing_row_diagnosis() {
    // 直接返回 filter 的库存 IR 没有 .rax 调用位置，原有缺行重放仍应可用。
    let (d, _, w) = hand("stock-baseline");
    let (d, s) = diagnosis::changed_guarantee(&d, |body| {
        *body = copy(get(body, "then"));
    });
    let g = generator();
    let input = provided(&d, &s, guarantee(&s), &w, &g);
    let run = reduce_witness(PROFILE, input, budget()).unwrap();
    let RowDiagnosis::Explained(row) = run.original.diagnosis else {
        panic!("直接筛选遗漏了库存行")
    };
    assert_eq!(row.issue, RowIssue::MissingRow);
    assert_eq!(row.key, "A");
    assert!(run.original.excluded_by_filter.is_some());
    assert_eq!(run.attempts, 1);
    assert!(run.reduced.is_none());
}

#[test]
fn field_mismatch_keeps_the_key_and_both_values_when_reduced() {
    let (d, s, w) = hand("stock-value-equality");
    let g = generator();
    let input = provided(&d, &s, guarantee(&s), &w, &g);
    let result = reduce_witness(PROFILE, input, budget()).unwrap();
    let reduced = result.reduced.unwrap();
    assert_eq!(reduced.world, selected(&w, &[0]));
    assert_eq!(reduced.removed_rows, 2);
    assert_eq!(reduced.replay.diagnosis, result.original.diagnosis);
    assert_ne!(
        reduced.replay.observation.artifact_digest(),
        result.original.observation.artifact_digest()
    );
    let RowDiagnosis::Explained(row) = reduced.replay.diagnosis else {
        panic!()
    };
    assert_eq!(row.key, "A");
    assert!(
        matches!(row.issue, RowIssue::FieldMismatch { expected, actual, .. }
        if expected.as_str() == "7" && actual.as_str() == "0")
    );
}

#[test]
fn both_wrong_candidates_keep_only_the_original_failing_order() {
    let g = generator();
    for name in ["ax-b01-wrong-add", "ax-b01-wrong-drop-zero"] {
        let (d, s, w) = hand(name);
        let input = provided(&d, &s, guarantee(&s), &w, &g);
        let result = reduce_witness(PROFILE, input, budget()).unwrap();
        let ReplayWorldInput::Provided(bytes) = result.original_input.world else {
            panic!("lost original source")
        };
        assert_eq!(bytes, w);
        check_target_replay(
            result.original.observation.canonical_bytes(),
            PROFILE,
            result.original_input,
            limits(),
        )
        .unwrap();

        // 首先试删 a。即使 b 也违反同一义务，也必须恢复 a。再依次试删 b、c。
        let bc = selected(&w, &[1, 2]);
        let ac = selected(&w, &[0, 2]);
        let a = selected(&w, &[0]);
        let without_a = diagnose_target(
            PROFILE,
            ReplayInput {
                world: ReplayWorldInput::Provided(&bc),
                ..input
            },
            limits(),
        )
        .unwrap();
        if name == "ax-b01-wrong-add" {
            assert!(
                matches!(without_a.diagnosis, RowDiagnosis::Explained(ref row) if row.key == "b")
            );
        } else {
            assert_eq!(
                without_a.observation.outcome(),
                ReplayOutcome::TargetNotViolated
            );
        }
        assert_eq!(result.attempts, 3);
        assert_eq!(result.candidate_bytes, bc.len() + ac.len() + a.len());
        let reduced = result.reduced.unwrap();
        assert_eq!(reduced.removed_rows, 2);
        assert_eq!(reduced.world, a);
        assert_eq!(reduced.replay.diagnosis, result.original.diagnosis);
        let RowDiagnosis::Explained(row) = &reduced.replay.diagnosis else {
            panic!()
        };
        assert_eq!(row.key, "a");
        assert_ne!(
            reduced.replay.observation.artifact_digest(),
            result.original.observation.artifact_digest()
        );
        let single = provided(&d, &s, guarantee(&s), &a, &g);
        check_target_replay(
            reduced.replay.observation.canonical_bytes(),
            PROFILE,
            single,
            limits(),
        )
        .unwrap();
        let again = reduce_witness(PROFILE, single, budget()).unwrap();
        assert!(again.reduced.is_none());
        assert_eq!(again.attempts, 1);
        assert_eq!(
            again.original.observation.canonical_bytes(),
            reduced.replay.observation.canonical_bytes()
        );
        eprintln!(
            "{name} 从 3 行缩减至 1 行，试删 {} 次\n{row}",
            result.attempts
        );

        for target in s
            .obligations()
            .iter()
            .filter(|o| o.kind() == ObligationKind::RowCoverage)
        {
            for world in [&w, &a] {
                let coverage =
                    reduce_witness(PROFILE, provided(&d, &s, target.id(), world, &g), budget())
                        .unwrap();
                assert_eq!(
                    coverage.original.observation.outcome(),
                    ReplayOutcome::TargetNotViolated
                );
                assert_eq!(coverage.attempts, 0);
                assert!(coverage.reduced.is_none());
            }
        }
    }
}

#[test]
fn deleting_a_prefix_does_not_skip_or_rewrite_the_next_row() {
    let (d, s, w) = hand("ax-b01-wrong-add");
    let mut v = json::parse(&w, limits().ir_json).unwrap();
    let rows = array_mut(member_mut(&mut array_mut(&mut v)[0], "rows"));
    *member_mut(field_mut(&mut rows[0], "discount_cents"), "value") = Value::String("0".into());
    let key = "b\n\"},],{区";
    *member_mut(field_mut(&mut rows[1], "order_id"), "value") = Value::String(key.into());
    let w = encoded(&v);
    let g = generator();
    let input = provided(&d, &s, guarantee(&s), &w, &g);
    let result = reduce_witness(PROFILE, input, budget()).unwrap();
    let reduced = result.reduced.unwrap();
    assert_eq!(reduced.world, selected(&w, &[1]));
    assert!(matches!(reduced.replay.diagnosis, RowDiagnosis::Explained(ref row) if row.key == key));
    let replayed = reduce_witness(PROFILE, input, budget()).unwrap();
    assert_eq!(replayed.candidate_bytes, result.candidate_bytes);
    assert_eq!(
        replayed
            .reduced
            .unwrap()
            .replay
            .observation
            .canonical_bytes(),
        reduced.replay.observation.canonical_bytes()
    );
}

fn has_b() -> Value {
    json::parse(
        br#"{
            "op":"match_option",
            "subject":{
                "op":"lookup",
                "table":{"kind":"input","name":"orders"},
                "keys":[{"op":"literal_text","value":"b"}]
            },
            "none":{"op":"literal_bool","value":false},
            "some":{"op":"literal_bool","value":true},
            "result_type":{"kind":"bool"}
        }"#,
        limits().ir_json,
    )
    .unwrap()
}

#[test]
fn another_assumption_can_require_an_otherwise_irrelevant_order() {
    let (d, _, w) = hand("ax-b01-wrong-add");
    let mut ir = json::parse(d.canonical_bytes(), limits().ir_json).unwrap();
    let contracts = array_mut(member_mut(&mut ir, "contracts"));
    let mut extra = copy(
        contracts
            .iter()
            .find(|c| text(get(c, "definition"), "role") == "assume")
            .unwrap(),
    );
    let def = member_mut(&mut extra, "definition");
    *member_mut(def, "expression") = has_b();
    let id = content_id(
        &IrVersion::V0_2.domain(ContentKind::Contract),
        &encoded(def),
    );
    *member_mut(&mut extra, "id") = Value::String(id);
    contracts.push(extra);
    let d = normalize_document(&encoded(&ir), limits().ir_json).unwrap();
    let s = obligations(&d);
    let g = generator();
    let result =
        reduce_witness(PROFILE, provided(&d, &s, guarantee(&s), &w, &g), budget()).unwrap();
    let reduced = result.reduced.unwrap();
    assert_eq!(reduced.world, selected(&w, &[0, 1]));
    assert_eq!(reduced.removed_rows, 1);
    let without_b = selected(&w, &[0, 2]);
    assert_eq!(
        replay(&d, &s, guarantee(&s), &without_b, limits())
            .unwrap()
            .outcome(),
        ReplayOutcome::PreRejected
    );
}

#[test]
fn the_same_key_and_amounts_on_another_branch_are_not_the_same_failure() {
    let (d, _, w) = hand("ax-b01-wrong-add");
    let (d, s) = diagnosis::changed_guarantee(&d, |body| {
        *member_mut(body, "condition") = has_b();
        *member_mut(body, "else") = copy(get(body, "then"));
    });
    let g = generator();
    let result =
        reduce_witness(PROFILE, provided(&d, &s, guarantee(&s), &w, &g), budget()).unwrap();
    let ac = selected(&w, &[0, 2]);
    let changed =
        diagnose_target(PROFILE, provided(&d, &s, guarantee(&s), &ac, &g), limits()).unwrap();
    let (RowDiagnosis::Explained(old), RowDiagnosis::Explained(new)) =
        (&result.original.diagnosis, &changed.diagnosis)
    else {
        panic!()
    };
    assert_eq!(old.key, new.key);
    assert_eq!(old.issue, new.issue);
    assert_ne!(old.path, new.path);
    assert_eq!(result.reduced.unwrap().world, selected(&w, &[0, 1]));
}

#[test]
fn a_formula_fault_cannot_replace_a_false_guarantee_or_hide_a_replay_limit() {
    let (d, _, w) = hand("ax-b01-wrong-add");
    let mut world = json::parse(&w, limits().ir_json).unwrap();
    *member_mut(field_mut(row_mut(&mut world), "discount_cents"), "value") =
        Value::String("5".into());
    let w = encoded(&world);
    // 有 b 时，a 的净额错误。删掉 b 时，同一保证改走 5 - 10 越界的分支。
    let (d, s) = diagnosis::changed_guarantee(&d, |body| {
        *member_mut(body, "condition") = has_b();
        let mut branch = copy(get(body, "then"));
        let sub = member_mut(member_mut(&mut branch, "some"), "right");
        let left = copy(get(sub, "left"));
        *member_mut(sub, "left") = copy(get(sub, "right"));
        *member_mut(sub, "right") = left;
        *member_mut(body, "else") = branch;
    });
    let g = generator();
    let input = provided(&d, &s, guarantee(&s), &w, &g);
    let run = reduce_witness(PROFILE, input, budget()).unwrap();
    assert_eq!(run.reduced.unwrap().world, selected(&w, &[0, 1]));
    let fault = replay(&d, &s, guarantee(&s), &selected(&w, &[0, 2]), limits()).unwrap();
    assert_eq!(
        text(get(&result(&fault), "witness"), "reason"),
        "formula-fault"
    );
    let mut l = budget();
    l.replay.output_bytes = run.original.observation.canonical_bytes().len();
    assert!(matches!(
        reduce_witness(PROFILE, input, l),
        Err(ReductionError::Candidate {
            attempt: 2,
            source: ReplayError::ResourceLimit {
                stage: ReplayStage::Output,
                resource: ReplayResource::OutputBytes
            }
        })
    ));
}

#[test]
fn non_witnesses_are_never_edited_and_binding_errors_remain_errors() {
    let g = generator();
    let l = ReductionLimits {
        max_attempts: 0,
        max_candidate_bytes: 0,
        ..budget()
    };
    let (good, correct, w) = hand("ax-b01-correct");
    let (bad, wrong, _) = hand("ax-b01-wrong-add");
    let mut world = json::parse(&w, limits().ir_json).unwrap();
    *member_mut(field_mut(row_mut(&mut world), "discount_cents"), "value") =
        Value::String("11".into());
    let pre = encoded(&world);
    let duplicate = selected(&w, &[0, 0]);
    for (d, s, bytes, expected) in [
        (&good, &correct, &w, ReplayOutcome::TargetNotViolated),
        (&bad, &wrong, &pre, ReplayOutcome::PreRejected),
        (&bad, &wrong, &duplicate, ReplayOutcome::InputRejected),
    ] {
        let r = reduce_witness(PROFILE, provided(d, s, guarantee(s), bytes, &g), l).unwrap();
        assert_eq!(r.original.observation.outcome(), expected);
        assert_eq!((r.attempts, r.candidate_bytes), (0, 0));
        assert!(r.reduced.is_none());
    }
    let (d, s, empty) = hand("two-guarantees");
    let mut unavailable = 0;
    for target in s
        .obligations()
        .iter()
        .filter(|o| o.kind() == ObligationKind::ContractGuarantee)
    {
        let r = reduce_witness(PROFILE, provided(&d, &s, target.id(), &empty, &g), l).unwrap();
        assert_eq!(r.attempts, 0);
        assert!(r.reduced.is_none());
        if r.original.diagnosis == RowDiagnosis::Unavailable {
            unavailable += 1;
        }
    }
    assert_eq!(unavailable, 1);
    let input = provided(&good, &wrong, guarantee(&wrong), &w, &g);
    assert!(matches!(
        reduce_witness(PROFILE, input, l),
        Err(ReductionError::Original(ReplayError::BindingMismatch))
    ));
    let malformed = provided(&bad, &wrong, guarantee(&wrong), b"invalid", &g);
    assert!(matches!(
        reduce_witness(PROFILE, malformed, l),
        Err(ReductionError::Original(ReplayError::WorldFormat { .. }))
    ));
}

#[test]
fn exact_limits_include_rejected_attempts_and_never_publish_partial_work() {
    let (d, s, w) = hand("ax-b01-wrong-add");
    let g = generator();
    let input = provided(&d, &s, guarantee(&s), &w, &g);
    let total =
        selected(&w, &[1, 2]).len() + selected(&w, &[0, 2]).len() + selected(&w, &[0]).len();
    let mut l = ReductionLimits {
        max_attempts: 3,
        max_candidate_bytes: total,
        ..budget()
    };
    let exact = reduce_witness(PROFILE, input, l).unwrap();
    assert_eq!(exact.candidate_bytes, total);
    assert_eq!(exact.reduced.unwrap().world, selected(&w, &[0]));
    l.max_candidate_bytes -= 1;
    assert!(matches!(
        reduce_witness(PROFILE, input, l),
        Err(ReductionError::CandidateBytesLimit { attempt: 3 })
    ));
    for max in [0, 1, 2] {
        l.max_attempts = max;
        assert!(
            matches!(reduce_witness(PROFILE, input, l), Err(ReductionError::AttemptLimit {completed}) if completed == max)
        );
    }
    l.replay.world_bytes = w.len() - 1;
    assert!(matches!(
        reduce_witness(PROFILE, input, l),
        Err(ReductionError::Original(ReplayError::ResourceLimit {
            stage: ReplayStage::World,
            resource: ReplayResource::WorldBytes
        }))
    ));
}

#[test]
fn full_capacity_and_cumulative_preparation_limit() {
    let (d, s, w) = hand("ax-b01-wrong-add");
    let mut v = json::parse(&w, limits().ir_json).unwrap();
    let rows = array_mut(member_mut(&mut array_mut(&mut v)[0], "rows"));
    let first = rows.remove(0);
    rows.clear();
    for i in 0..100 {
        let mut row = copy(&first);
        *member_mut(field_mut(&mut row, "order_id"), "value") = Value::String(format!("id{i:03}"));
        rows.push(row);
    }
    let w = encoded(&v);
    let g = generator();
    let input = provided(&d, &s, guarantee(&s), &w, &g);
    let mut l = ReductionLimits {
        max_attempts: 100,
        max_candidate_bytes: 100 * w.len(),
        ..budget()
    };
    let full = reduce_witness(PROFILE, input, l).unwrap();
    assert_eq!(full.attempts, 100);
    assert_eq!(full.reduced.unwrap().world, selected(&w, &[0]));
    l.replay.evaluation_steps = full.original.usage.evaluation_steps;
    assert!(matches!(
        reduce_witness(PROFILE, input, l),
        Err(ReductionError::Preparation(ReplayError::ResourceLimit {
            stage: ReplayStage::Reduction,
            resource: ReplayResource::EvaluationSteps
        }))
    ));
}

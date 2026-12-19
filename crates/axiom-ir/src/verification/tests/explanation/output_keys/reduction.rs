//! 按具体查找失败缩减，再重建所有目标，检查两表删行的连带影响。
use super::{
    requirement::{check_observations, supplement},
    *,
};
use crate::replay::{ReductionError, RowViolation, WitnessReduction};

const PROFILE: ReplayProfile = ReplayProfile::MapFilterV0_1;

fn check_first_pass(run: &WitnessReduction<'_>, w: &[u8], budget: ReductionLimits) {
    let input = run.original_input;
    // 先分别试删 orders.a、b，首个失败会变成 a、b，因此都要放回。
    // 删 orders.c、other.a、b 时仍在 x 失败。最后删 x 不再违反，须放回。
    let candidates = [
        (&[1, 2][..], &[0, 1, 2][..]),
        (&[0, 2], &[0, 1, 2]),
        (&[0, 1], &[0, 1, 2]),
        (&[0, 1], &[1, 2]),
        (&[0, 1], &[2]),
        (&[0, 1], &[]),
    ]
    .map(|(orders, other)| {
        two_tables(
            &selected(w, orders),
            other_with_settled_x(&selected(w, other)).as_bytes(),
        )
    });
    assert_eq!(run.attempts, candidates.len());
    assert_eq!(
        run.candidate_bytes,
        candidates.iter().map(Vec::len).sum::<usize>()
    );
    for (bound, expected) in [
        (
            ReductionLimits {
                max_attempts: 5,
                ..budget
            },
            ReductionError::AttemptLimit { completed: 5 },
        ),
        (
            ReductionLimits {
                max_candidate_bytes: run.candidate_bytes - 1,
                ..budget
            },
            ReductionError::CandidateBytesLimit { attempt: 6 },
        ),
    ] {
        assert_eq!(reduce_witness(PROFILE, input, bound).err(), Some(expected));
    }
    assert_eq!(run.reduced.as_ref().unwrap().world, candidates[4]);
}

#[test]
fn shrinking_the_reverse_lookup_keeps_x_and_rechecks_the_forward_guarantee() {
    let (doc, _, w) = hand(AX_B01[0]);
    let world = &with_settled_x(&w);
    let base = two_inputs(&doc, world, true);
    let strict = supplement(&base, |_| {});
    let original = &guarantees::observed(&base)[0].0;
    let (contract, target, _) = guarantees::observed(&strict)
        .into_iter()
        .find(|(id, _, _)| id != original)
        .unwrap();
    check_observations(&strict, 2, &[&contract]);
    let input = ReplayInput {
        document: strict.document(),
        obligations: strict.obligations(),
        obligation_id: target,
        generator: &strict.generator,
        world: ReplayWorldInput::Provided(world),
    };
    let budget = ReductionLimits {
        replay: limits().replay,
        max_attempts: 6,
        max_candidate_bytes: 32_000,
    };
    let run = reduce_witness(PROFILE, input, budget).unwrap();
    assert!(
        matches!(run.original_input.world, ReplayWorldInput::Provided(bytes) if bytes == world)
    );
    let old = strict
        .pending_targets()
        .find(|(o, _)| o.id() == target)
        .unwrap()
        .1;
    assert_eq!(
        run.original.observation.canonical_bytes(),
        old.replay.observation.canonical_bytes()
    );
    let RowDiagnosis::Explained(row) = &run.original.diagnosis else {
        panic!("expected a row violation, got {:?}", run.original.diagnosis)
    };
    assert_eq!(
        **row,
        RowViolation {
            obligation: target.into(),
            contract: contract.clone(),
            path: ["expression", "body", "none", "value"],
            input: "orders".into(),
            output: "net_orders".into(),
            key_field: "order_id".into(),
            key: "x".into(),
            issue: RowIssue::MissingInputKey,
        }
    );
    assert!(
        row.to_string()
            .contains(r#"输出 "net_orders" 的 "order_id" = "x"，在输入 "orders" 中找不到该键"#)
    );
    assert!(run.original.excluded_by_filter.is_none());

    check_first_pass(&run, &w, budget);
    let reduced = run.reduced.unwrap();
    assert_eq!(reduced.removed_rows, 3);
    assert_eq!(reduced.replay.diagnosis, run.original.diagnosis);
    let next = ReplayInput {
        world: ReplayWorldInput::Provided(&reduced.world),
        ..input
    };
    let second = reduce_witness(PROFILE, next, budget).unwrap();
    assert_eq!(second.attempts, 3);
    assert_eq!(
        second.original.observation.canonical_bytes(),
        reduced.replay.observation.canonical_bytes()
    );
    let last = second.reduced.unwrap();
    assert_eq!(last.removed_rows, 2);
    let x = other_with_settled_x(&selected(&w, &[2]));
    assert_eq!(last.world, two_tables(&selected(&w, &[]), x.as_bytes()));
    assert_eq!(last.replay.diagnosis, run.original.diagnosis);
    let single = ReplayInput {
        world: ReplayWorldInput::Provided(&last.world),
        ..input
    };
    let unchanged = reduce_witness(PROFILE, single, budget).unwrap();
    assert_eq!(unchanged.attempts, 1);
    assert!(unchanged.reduced.is_none());

    // 缩减只保留所选目标的诊断。重新预览全部目标，第一轮另有原保证缺行。
    let mut digest = run.original.observation.artifact_digest();
    for (witness, failed) in [
        (&reduced, &[contract.as_str(), original.as_str()][..]),
        (&last, &[contract.as_str()]),
    ] {
        let p = preview_verification(
            strict.document().canonical_bytes(),
            &witness.world,
            &generator(),
            None,
            limits(),
        )
        .unwrap();
        check_observations(&p, 2, failed);
        let replay = &p
            .pending_targets()
            .find(|(o, _)| o.id() == target)
            .unwrap()
            .1
            .replay;
        assert_eq!(
            replay.observation.canonical_bytes(),
            witness.replay.observation.canonical_bytes()
        );
        assert_ne!(digest, witness.replay.observation.artifact_digest());
        digest = witness.replay.observation.artifact_digest();
        let amounts = computed_net_orders(p.document(), p.obligations(), &witness.world).1;
        assert_eq!(amounts, [("x".to_owned(), "8".to_owned())].into());
        let from_orders = two_inputs(&doc, &witness.world, false);
        let fixed = supplement(&from_orders, |_| {});
        check_observations(&fixed, 2, &[]);
        let report = p.explain_change(&fixed, 64_000).unwrap();
        assert!(report.contains(r#"候选不再列出输出键 "x""#));
        assert_eq!(report.matches("实现修正").count(), failed.len());
        for key in ["a", "b"] {
            assert_eq!(
                report.contains(&format!(r#""order_id" = "{key}" 的行已恢复"#)),
                failed.contains(&original.as_str())
            );
        }
        eprintln!(
            "本轮删去 {} 行，输出 {amounts:?}，14 项义务中有 {} 项本机观察违反\n{row}",
            witness.removed_rows,
            failed.len()
        );
    }
}

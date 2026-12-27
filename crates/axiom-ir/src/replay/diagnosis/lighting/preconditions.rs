//! 手算输入时序。前提见证只用于当前源码，不能参与保证违例解释或删行。
use super::*;
use crate::replay::{ReductionLimits, reduce_witness};

const FIRST: &str = "c.first <= c.peak";
const LAST: &str = "c.peak <= c.last";
const BOTH: &str = "c.first <= c.peak and c.peak <= c.last";

#[test]
fn first_rejection_in_row_then_canonical_clause_order() {
    // 反转书写顺序，覆盖第一行通过、两行交错失败、一行同时违反两条及末次比较为真。
    let src = ORIGINAL.replace(BOTH, &format!("{LAST}\n    and {FIRST}"));
    let p = compile(&src).unwrap();
    let g = generator();
    let ticks = [0, 2, 5];
    let rows = ticks.map(|x| ticks.map(|y| ticks.map(|z| [x, y, z])));
    let rows = rows.as_flattened().as_flattened();
    let mut rejected = 0;
    for &a in rows {
        for &b in rows {
            let world = p
                .input_world(sheet(&[cue("A", a), cue("B", b)]).as_bytes())
                .unwrap();
            let (r, out) = p.preview(&world, &g, limits()).unwrap();
            let actual = p.precondition_failure(&src, &r).unwrap();
            let expected = [("A", a), ("B", b)].into_iter().find_map(|(k, [x, y, z])| {
                if x > y {
                    Some((k, FIRST, x, y))
                } else if y > z {
                    Some((k, LAST, y, z))
                } else {
                    None
                }
            });
            let Some((key, expression, left, right)) = expected else {
                assert!(
                    actual.is_none()
                        && matches!(r.observation.outcome(), TargetViolated | TargetNotViolated)
                );
                continue;
            };
            rejected += 1;
            assert_eq!(r.observation.outcome(), PreRejected);
            assert_eq!(r.reason, Some("false"));
            assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
            assert!(out.is_empty() && r.join_matches.is_none() && r.excluded_by_filter.is_none());
            let f = actual.unwrap();
            assert_eq!(f.key, format!("{key:?}"));
            assert_eq!(&src[f.condition.bytes], expression);
            assert_eq!(f.left, left.to_string());
            assert_eq!(f.right, right.to_string());
        }
    }
    let n = ticks.len();
    let ordered = n * (n + 1) * (n + 2) / 6;
    assert_eq!(rejected, rows.len().pow(2) - ordered.pow(2));
}

#[test]
fn only_local_preview_uses_the_comparison_and_its_remaining_budget() {
    // 第一行单独运行会违反保证，第二行不满足前提。
    let p = compile(ORIGINAL).unwrap();
    let w = p
        .input_world(sheet(&[cue("A", [1, 2, 5]), cue("B", [1, 4, 3])]).as_bytes())
        .unwrap();
    let g = generator();
    let input = provided(&p, &w, &g);
    let (r, _) = p.preview(&w, &g, limits()).unwrap();
    let plain = inspect(input, limits()).unwrap();
    assert_eq!(
        r.observation.canonical_bytes(),
        plain.observation.canonical_bytes()
    );
    assert_eq!(r.observation.usage(), &plain.usage);
    assert!(plain.precondition.is_none());
    let reduced = reduce_witness(
        MapFilterV0_1,
        input,
        ReductionLimits {
            replay: limits(),
            max_attempts: 0,
            max_candidate_bytes: 0,
        },
    )
    .unwrap();
    assert_eq!(
        reduced.original.observation.canonical_bytes(),
        r.observation.canonical_bytes()
    );
    assert!(reduced.reduced.is_none() && reduced.original.precondition.is_none());
    assert_eq!((reduced.attempts, reduced.candidate_bytes), (0, 0));

    let f = p.precondition_failure(ORIGINAL, &r).unwrap().unwrap();
    let extra = f.key.len() + f.left.len() + f.right.len();
    assert_eq!(r.usage.output_bytes, plain.usage.output_bytes + extra);
    // 规范观察中含有预算数字本身，先按实际位数收敛。
    let mut exact = limits();
    for _ in 0..5 {
        let base = replay_target(MapFilterV0_1, input, exact).unwrap();
        exact.output_bytes = base.usage().output_bytes + extra;
    }
    let bounded = p.preview(&w, &g, exact).unwrap().0;
    assert_eq!(bounded.usage.output_bytes, exact.output_bytes);
    exact.output_bytes -= 1;
    assert_eq!(
        replay_target(MapFilterV0_1, input, exact)
            .unwrap()
            .outcome(),
        PreRejected
    );
    assert!(matches!(
        p.preview(&w, &g, exact),
        Err(ReplayError::ResourceLimit {
            stage: ReplayStage::Diagnosis,
            resource: R::OutputBytes
        })
    ));

    // 相同 IR，重复的首错不应复制任何值，也不能改用后面恰好唯一的条件。
    let src = ORIGINAL.replace(BOTH, &format!("{BOTH} and {LAST}"));
    let duplicate = compile(&src).unwrap();
    let (d, _) = duplicate.preview(&w, &g, exact).unwrap();
    assert!(d.precondition.is_none());
    assert_eq!(&d.usage, d.observation.usage());
    assert_eq!(
        d.observation.canonical_bytes(),
        replay_target(MapFilterV0_1, input, exact)
            .unwrap()
            .canonical_bytes()
    );
}

#[test]
fn source_identity_operand_order_and_observation_are_bound() {
    let a = ORIGINAL.replace(BOTH, "c.first == c.peak");
    let b = ORIGINAL.replace(BOTH, "(c.peak ==\n    c.first)");
    let p = compile(&a).unwrap();
    let q = compile(&b).unwrap();
    assert_eq!(
        p.document().canonical_bytes(),
        q.document().canonical_bytes()
    );
    let g = generator();
    let run = |p: &Compiled, rows| {
        let w = p.input_world(sheet(&[cue("A", rows)]).as_bytes()).unwrap();
        p.preview(&w, &g, limits()).unwrap().0
    };
    let mut r = run(&p, [1, 2, 3]);
    let reversed = run(&q, [1, 2, 3]);
    assert_eq!(
        r.observation.canonical_bytes(),
        reversed.observation.canonical_bytes()
    );
    let f = q.precondition_failure(&b, &reversed).unwrap().unwrap();
    assert_eq!(&b[f.condition.bytes], "(c.peak ==\n    c.first)");
    assert_eq!((f.left, f.right), ("2", "1"));
    assert!(p.precondition_failure(&b, &r).is_err());
    assert!(q.precondition_failure(&b, &r).is_err());
    let other = run(&p, [4, 3, 2]);
    assert_eq!(
        r.observation.result_bytes(),
        other.observation.result_bytes()
    );
    r.observation = other.observation;
    assert!(p.precondition_failure(&a, &r).is_err());
}

#[test]
fn no_values_from_indirect_comparisons_or_masked_literals() {
    let rows = sheet(&[cue("A", [4, 3, 2])]);
    for condition in [
        "not (c.first == c.first)",
        "if c.first == c.peak { true } else { c.first <= c.peak }",
        "c.first <= c.peak and c.peak != c.last",
        "c.first <= c.peak and true",
        "(c.first == c.peak) == true",
        "false == true",
        r#"c.cue_id == "masked""#,
    ] {
        let src = ORIGINAL.replace(BOTH, condition);
        let p = compile(&src).unwrap();
        let w = p.input_world(rows.as_bytes()).unwrap();
        let (r, _) = p.preview(&w, &generator(), limits()).unwrap();
        assert_eq!(r.observation.outcome(), PreRejected, "{condition}");
        assert!(r.precondition.is_none() && p.precondition_failure(&src, &r).unwrap().is_none());
        assert!(p.precondition_location(&src).is_ok());
        assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
    }
}

#[test]
fn public_scalar_values_are_escaped_and_in_source_order() {
    let rows = br#"{"cues":[{"cue_id":"A\n\"","first":"4","peak":"2","last":"5","alias":"B\u001b","live":true}]}"#;
    for (expr, left, right) in [
        ("c.cue_id == c.alias", r#""A\n\"""#, r#""B\u{1b}""#),
        ("false == c.live", "false", "true"),
    ] {
        let src = ORIGINAL.replace(BOTH, expr).replace(
            "last: public Tick",
            "last: public Tick, alias: public Text, live: public Bool",
        );
        let p = compile(&src).unwrap();
        let w = p.input_world(rows).unwrap();
        let (r, _) = p.preview(&w, &generator(), limits()).unwrap();
        let f = p.precondition_failure(&src, &r).unwrap().unwrap();
        assert_eq!(f.key, r#""A\n\"""#);
        assert_eq!(&src[f.condition.bytes], expr);
        assert_eq!((f.left, f.right), (left, right));
    }
}

#[test]
fn sensitive_declaration_blocks_local_values_even_with_a_matching_contract() {
    use crate::obligations::{ObligationProfile, generate_obligations};
    let p = compile(ORIGINAL).unwrap();
    let world = p
        .input_world(sheet(&[cue("A", [4, 3, 2])]).as_bytes())
        .unwrap();
    let doc = with_sensitive_declaration(p.document());
    let set = generate_obligations(
        &doc,
        ObligationProfile::VerificationV0_2,
        crate::verification::tests::limits().obligations,
    )
    .unwrap();
    let (orig, _) = p.preview(&world, &generator(), limits()).unwrap();
    let contract = &orig.precondition.unwrap().contract;
    let input = ReplayInput {
        document: &doc,
        obligations: &set,
        obligation_id: crate::replay::tests::guarantee(&set),
        world: ReplayWorldInput::Provided(&world),
        generator: &generator(),
    };
    let (r, out) = preview::evaluate(
        MapFilterV0_1,
        input,
        limits(),
        Some(preview::Source {
            digest: p.source_digest(),
            check_conflict: false,
            precondition: Some(preview::Precondition {
                kind: preview::PreconditionKind::Direct,
                contract,
                unique: &|_, _| true,
            }),
        }),
    )
    .unwrap();
    assert_eq!(
        r.observation.result_bytes(),
        orig.observation.result_bytes()
    );
    assert!(out.is_empty() && r.precondition.is_none());
    assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
}

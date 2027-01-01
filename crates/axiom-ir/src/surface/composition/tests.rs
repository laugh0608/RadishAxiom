//! 从库的唯一重放入口计数。拒绝时不靠下游回调未触发来推测执行次数。
use super::{
    metering::{POLICY, W02, select, tally},
    *,
};
use crate::{
    replay::{
        ReplayError, ReplayResource, ReplayStage,
        tests::{generator, preview_conflict::runs, with_sensitive_declaration},
    },
    surface::tests::review::LIMITS,
};

const SELECT: &str = include_str!("../../../examples/rax/review/select.rax");
const EMPTY: &[u8] = br#"{"events":[]}"#;
const ACTUAL: &str = "sha256:e2c3d04ffb3d1de24bf16139eb9ffb8b33c40544a9e9b03e88ead0db4a155e5c";

fn registered(source: &str) -> Program<'_> {
    Program {
        source,
        target: Target::Registered {
            source: "sha256:6b86662e975c1e2c652cc6744944e3a77f0d63fb237313a52ac5eac6c40b95bc",
            ir: "sha256:2c064b8498e330ddacef84cd57c79c594b19318e89d409a9f0acea5415342bfe",
            p2: "sha256:0f98913f7e547dcb80fcbe1af55518091e8507ccc37dddd799f8b2f5bb1281bd",
            guarantee: "sha256:94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c",
            profile: ReplayProfile::MapFilterV0_1,
            accepts: |input, output| {
                input.table.primary_key == ["bucket"]
                    && output.table.primary_key == ["bucket"]
                    && input.fields.len() == 5
                    && output.fields.len() == 3
                    && output.fields[2].name == "revisit"
            },
        },
        ..select(LIMITS)
    }
}

#[test]
fn only_the_current_guarantee_can_report_violation_and_diagnosis_never_delivers() {
    let changed = SELECT.replace("revisit: g.normal - g.first", "revisit: g.calls - g.first");
    let commented = format!("// demo\n{SELECT}");
    let gen_id = generator();
    for (key, count, violation) in [("A", 3, false), ("B", 2, true)] {
        let data = format!(
            r#"{{"summary":[{{"bucket":"{key}","calls":"3","first":"1","minimum":"2","normal":"{count}"}}]}}"#
        );
        let bytes = data.as_bytes();
        let run = |source| {
            single(registered(source), bytes, &gen_id, |out| {
                assert!(!out.meta.diagnostic_only);
                assert_eq!(out.meta.source_digest, raw_digest(source.as_bytes()));
                Some((
                    out.rows.to_vec(),
                    out.observation.canonical_bytes().to_vec(),
                ))
            })
            .unwrap()
        };
        assert_eq!(run(SELECT), run(&commented));
        let before = runs();
        let exact = Program {
            source: &changed,
            ..select(LIMITS)
        };
        let refused = single(exact, bytes, &gen_id, |_| Some(())).unwrap_err();
        assert_eq!(refused.error, Error::Binding);
        assert!(refused.trace.is_none());
        assert_eq!(runs(), before);
        let result = single(registered(&changed), bytes, &gen_id, |_| -> Option<()> {
            panic!("诊断不得取表")
        })
        .unwrap_err();
        assert_eq!(runs() - before, 1);
        let trace = result.trace.unwrap();
        assert_eq!(trace.target, ACTUAL);
        assert!(trace.diagnostic_only);
        assert_eq!(trace.source, raw_digest(changed.as_bytes()));
        let reference = compile(&changed).unwrap();
        let world = reference.input_world(bytes).unwrap();
        assert_eq!(trace.world, raw_digest(&world));
        let record = trace.record.unwrap();
        let (preview, _) = reference.preview(&world, &gen_id, LIMITS).unwrap();
        assert_eq!(record.observation, preview.observation.artifact_digest());
        assert_eq!(&record.usage, preview.observation.usage());
        if violation {
            assert_eq!(result.error, Error::Outcome(ReplayOutcome::TargetViolated));
            assert_eq!(record.reason, Some("false"));
        } else {
            assert_eq!(result.error, Error::Binding);
            assert_eq!(record.outcome, ReplayOutcome::TargetNotViolated);
            // 未违反也没有取表，输出费用只含观察。
            assert_eq!(record.total.output_bytes, record.usage.output_bytes);
        }
    }
}

#[test]
fn registration_rejects_drift_and_wrong_shape_before_replay() {
    let mut drift = registered(SELECT);
    let Target::Registered { ref mut p2, .. } = drift.target else {
        unreachable!()
    };
    *p2 = ACTUAL;
    let mut invalid = registered(SELECT);
    let Target::Registered { ref mut source, .. } = invalid.target else {
        unreachable!()
    };
    *source = "";
    let mut wrong_profile = registered(SELECT);
    let Target::Registered {
        ref mut profile, ..
    } = wrong_profile.target
    else {
        unreachable!()
    };
    *profile = ReplayProfile::MapFilterJoinGroupV0_3;
    let renamed = SELECT.replace("revisit", "revisits");
    let before = runs();
    for spec in [
        drift,
        invalid,
        wrong_profile,
        registered(&renamed),
        Program {
            input: "other",
            ..select(LIMITS)
        },
        Program {
            output: "other",
            ..select(LIMITS)
        },
    ] {
        let e = single(spec, br#"{"summary":[]}"#, &generator(), |_| Some(())).unwrap_err();
        assert_eq!((e.step, e.error), (Step::First, Error::Binding));
        assert!(e.trace.is_none());
    }
    assert_eq!(runs(), before);
}

#[test]
fn preparation_release_and_finish_are_distinct_stops() {
    let bad = Program {
        source: "invalid",
        ..select(LIMITS)
    };
    for (first_rows, next, stop, expected, count) in [
        (
            br#"{"events":[{"eid":"E01","bucket":"A","ordinary":"2"}]}"#.as_slice(),
            bad,
            Step::First,
            Error::Outcome(ReplayOutcome::InputRejected),
            1,
        ),
        (W02, bad, Step::Prepare, Error::Compile, 1),
        (W02, select(LIMITS), Step::Prepare, Error::Rejected, 1),
        (W02, select(LIMITS), Step::Approve, Error::Rejected, 1),
        (W02, select(LIMITS), Step::Finish, Error::Rejected, 2),
    ] {
        let before = runs();
        let err = pair(
            tally(LIMITS),
            first_rows,
            &generator(),
            |_| (expected != Error::Rejected || stop != Step::Prepare).then_some((next, POLICY)),
            |_| stop != Step::Approve,
            |_| None::<()>,
        )
        .unwrap_err();
        assert_eq!((err.step, err.error), (stop, expected));
        assert_eq!(runs() - before, count);
    }
}

#[test]
fn second_diagnostic_waits_for_approval_and_uses_the_sealed_world() {
    let bad = SELECT.replace("revisit: g.normal - g.first", "revisit: g.calls - g.first");
    for allowed in [false, true] {
        let before = runs();
        let mut seen = None;
        let err = pair(
            tally(LIMITS),
            W02,
            &generator(),
            |_| Some((registered(&bad), POLICY)),
            |bound| {
                assert_eq!(runs() - before, 1);
                assert_eq!(bound.meta.target, ACTUAL);
                assert!(bound.meta.diagnostic_only);
                seen = Some(raw_digest(bound.meta.world));
                allowed
            },
            |_| -> Option<()> { panic!("不应交付候选") },
        )
        .unwrap_err();
        if allowed {
            assert_eq!(runs() - before, 2);
            assert_eq!(err.step, Step::Second);
            let trace = err.trace.unwrap();
            assert_eq!(Some(trace.world), seen);
            assert_eq!(trace.record.unwrap().reason, Some("false"));
            assert_eq!(err.error, Error::Outcome(ReplayOutcome::TargetViolated));
        } else {
            assert_eq!(runs() - before, 1);
            assert_eq!(err.step, Step::Approve);
            assert!(seen.is_some());
        }
    }
}

#[test]
fn bound_mapping_and_text_survive_without_terminal_parsing() {
    let mut map = POLICY.to_vec();
    map.reverse();
    let data = r#"{"events":[{"bucket":"A\"\\\n萝卜","eid":"E01","ordinary":"1"},{"bucket":"A\"\\\n萝卜","eid":"E02","ordinary":"1"}]}"#;
    let before = runs();
    pair(
        tally(LIMITS),
        data.as_bytes(),
        &generator(),
        |_| Some((select(LIMITS), &map)),
        |bound| {
            assert_eq!(
                bound
                    .mapping
                    .iter()
                    .map(|(key, _)| *key)
                    .collect::<Vec<_>>(),
                ["bucket", "calls", "first", "minimum", "normal"]
            );
            for m in bound.mapping {
                assert!(POLICY.contains(m));
            }
            true
        },
        |out| {
            let expected =
                r#"{"review":[{"bucket":"A\"\\\n萝卜","protected_count":"0","revisit":"1"}]}"#;
            assert_eq!(out.rows, expected.as_bytes());
            Some(())
        },
    )
    .unwrap();
    assert_eq!(runs() - before, 2);
}

#[test]
fn nonpublic_unused_declaration_and_invalid_inputs_cannot_deliver() {
    let mut p = compile(SELECT).unwrap();
    p.document = with_sensitive_declaration(&p.document);
    assert!(matches!(
        Shape::get(&p, true, "summary", &mut Budget::new(LIMITS)),
        Err(Error::Binding)
    ));
    for (value, outcome) in [
        ("2", ReplayOutcome::PreRejected),
        ("101", ReplayOutcome::InputRejected),
    ] {
        let bad = format!(
            r#"{{"summary":[{{"bucket":"SYNTHETIC_MARK","calls":"1","normal":"{value}","first":"1","minimum":"2"}}]}}"#
        );
        let result = single(registered(SELECT), bad.as_bytes(), &generator(), |_| {
            Some(())
        })
        .unwrap_err();
        assert!(!format!("{result:?}").contains("SYNTHETIC_MARK"));
        assert_eq!(result.error, Error::Outcome(outcome));
        assert_eq!(result.trace.unwrap().record.unwrap().outcome, outcome);
    }
    let e = pair(
        tally(LIMITS),
        EMPTY,
        &generator(),
        |_| Some((select(LIMITS), &POLICY[..4])),
        |_| true,
        |_| Some(()),
    )
    .unwrap_err();
    assert_eq!((e.step, e.error), (Step::Bind, Error::Binding));
}

#[test]
fn unsupported_type_is_checked_even_when_no_rows_exist() {
    let source = include_str!("../../../examples/rax/tiers.rax");
    let program = compile(source).unwrap();
    assert!(matches!(
        Shape::get(&program, false, "order_tiers", &mut Budget::new(LIMITS)),
        Err(Error::Binding)
    ));
    let before = runs();
    let error = single(
        Program {
            source,
            input: "orders",
            output: "order_tiers",
            target: Target::Exact(program.guarantee().unwrap().id()),
            limits: LIMITS,
        },
        br#"{"orders":[],"customers":[]}"#,
        &generator(),
        |_| Some(()),
    )
    .unwrap_err();
    assert_eq!((error.step, error.error), (Step::First, Error::Binding));
    assert_eq!(runs(), before);
}

#[test]
fn hundred_events_keep_original_first_errors() {
    use ReplayStage::{Evaluation, Output};
    for (flag, expected) in [
        ((|i| i >= 34) as fn(usize) -> bool, None),
        (|i| i % 3 != 0, Some(Output)),
        (|i| i < 66, Some(Evaluation)),
        (|_| true, Some(Evaluation)),
        (|i| i >= 34, None),
    ] {
        let rows = (0..100)
            .map(|i| {
                format!(
                    r#"{{"bucket":"A","eid":"E{i:03}","ordinary":"{}"}}"#,
                    u8::from(flag(i))
                )
            })
            .collect::<Vec<_>>();
        let events = format!(r#"{{"events":[{}]}}"#, rows.join(","));
        let before = runs();
        let result = pair(
            tally(LIMITS),
            events.as_bytes(),
            &generator(),
            |_| Some((select(LIMITS), POLICY)),
            |_| true,
            |out| Some(out.rows.to_vec()),
        );
        if let Some(stage) = expected {
            let err = result.unwrap_err();
            assert_eq!(runs() - before, 1);
            assert_eq!(err.step, Step::First);
            assert_eq!(
                err.error,
                Error::Replay(ReplayError::ResourceLimit {
                    stage,
                    resource: ReplayResource::ValueCells
                })
            );
        } else {
            assert_eq!(
                result.unwrap(),
                br#"{"review":[{"bucket":"A","protected_count":"34","revisit":"65"}]}"#
            );
            assert_eq!(runs() - before, 2);
        }
    }
}

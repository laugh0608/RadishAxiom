use super::*;
use crate::replay::{ReductionError, RowViolation};

#[test]
fn precondition_rejection_stops_before_guarantee_diagnosis_or_deletion() {
    let g = generator();
    for (name, reason) in [("stock-bounded", "false"), ("stock-pre-fault", "fault")] {
        let (doc, _, world) = hand(name);
        let hidden = crate::replay::tests::with_sensitive_declaration(&doc);
        for (document, public) in [(&doc, true), (&hidden, false)] {
            let preview =
                preview_verification(document.canonical_bytes(), &world, &g, None, limits())
                    .unwrap();
            let target = guarantee(preview.obligations());
            let (_, PreviewStep::Solve(t)) = preview.step(target).unwrap() else {
                panic!()
            };
            let body =
                json::parse(t.replay.observation.result_bytes(), replay_limits().ir_json).unwrap();
            assert_eq!(text(&body, "kind"), "pre-rejected");
            assert_eq!(text(&body, "reason"), reason);
            let id = text(&body, "contract");
            let input = ReplayInput {
                document,
                obligations: preview.obligations(),
                obligation_id: target,
                generator: &g,
                world: ReplayWorldInput::Provided(&world),
            };
            let budget = ReductionLimits {
                replay: replay_limits(),
                max_attempts: 0,
                max_candidate_bytes: 0,
            };
            for reduce in [false, true] {
                let report = explain_direct_replay(
                    ReplayProfile::MapFilterV0_1,
                    input,
                    budget,
                    reduce,
                    64_000,
                )
                .unwrap();
                assert!(report.contains("输入未通过前置条件检查"));
                assert!(report.contains(&format!("（{reason}），未执行转换，未检查保证。")));
                assert_eq!(report.contains(&format!("首个拒绝前提 {id}")), public);
                assert_eq!(report.contains(id), public);
                assert_eq!(report.contains("原始观察  "), public);
                assert_eq!(report.contains("缩减不适用"), reduce);
                for forbidden in [
                    "删行尝试",
                    "缩减输入",
                    "逐行诊断",
                    "保证为假",
                    "program-fault",
                ] {
                    assert!(!report.contains(forbidden));
                }
            }
        }
    }
}

#[test]
fn direct_replay_limits_cover_the_last_scan_and_the_complete_report() {
    let (doc, set, world) = hand(AX_B01[1]);
    let g = generator();
    let input = ReplayInput {
        document: &doc,
        obligations: &set,
        obligation_id: guarantee(&set),
        generator: &g,
        world: ReplayWorldInput::Provided(&world),
    };
    // 首轮依次尝试删 a、b、c，保留 a。第二轮再尝试删 a，不能在轮次间重新取得预算。
    let total = [&[1, 2][..], &[0, 2], &[0], &[]]
        .iter()
        .map(|indices| selected(&world, indices).len())
        .sum();
    let limits = ReductionLimits {
        replay: replay_limits(),
        max_attempts: 4,
        max_candidate_bytes: total,
    };
    let show = |input, limits, output| {
        explain_direct_replay(ReplayProfile::MapFilterV0_1, input, limits, true, output)
    };
    let report = show(input, limits, 64_000).unwrap();
    assert!(report.contains("同一目标复核一致"));
    assert!(report.contains(&format!("删行尝试 4 次，候选共 {total} 字节")));
    assert_eq!(show(input, limits, report.len()).unwrap(), report);
    assert!(matches!(
        show(input, limits, report.len() - 1),
        Err(ExplanationError::OutputLimit)
    ));
    for (attempts, bytes, wanted) in [
        (3, total, ReductionError::AttemptLimit { completed: 0 }),
        (
            4,
            total - 1,
            ReductionError::CandidateBytesLimit { attempt: 1 },
        ),
    ] {
        let small = ReductionLimits {
            max_attempts: attempts,
            max_candidate_bytes: bytes,
            ..limits
        };
        assert!(matches!(
            show(input, small, 64_000),
            Err(ExplanationError::Reduction { obligation, source })
                if obligation == input.obligation_id && source == wanted
        ));
    }
    let (other, _, _) = hand(AX_B01[0]);
    assert!(matches!(
        show(
            ReplayInput {
                document: &other,
                ..input
            },
            limits,
            64_000
        ),
        Err(ExplanationError::Reduction {
            source: ReductionError::Original(ReplayError::BindingMismatch),
            ..
        })
    ));
}

#[test]
fn direct_replay_escapes_terminal_controls_in_enum_descriptions() {
    let row = RowViolation {
        obligation: "target".into(),
        contract: "contract".into(),
        path: ["expression", "body", "some", "some"],
        conjunct_index: None,
        input: "orders".into(),
        key_field: "order_id".into(),
        key: "O1".into(),
        output: "order_tiers".into(),
        reference: None,
        issue: RowIssue::LookupEnumMismatch {
            reference_input: "customers".into(),
            reference_key_field: "customer_id".into(),
            reference_key: "C1".into(),
            reference_field: "tier".into(),
            output_field: "tier".into(),
            enum_type: "Tier\u{2028}".into(),
            expected: "gold\u{202e}".into(),
            actual: "silver\u{7f}".into(),
        },
    };
    let text = row.to_string();
    assert!(!text.contains(['\u{2028}', '\u{202e}', '\u{7f}']));
    assert!(text.contains("gold") && text.contains("silver"));
}

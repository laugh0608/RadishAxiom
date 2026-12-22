//! 本组另给业务要求。原零库存案例仍只要求在售键出现。
use super::*;
use ReplayOutcome::{InputRejected, TargetNotViolated, TargetViolated};

const REQUIREMENT: FieldPreservationRequirement<'static> = FieldPreservationRequirement {
    input: "items",
    output: "catalog",
    key: "sku",
    condition_field: "status",
    condition_member: "listed",
    field: "stock",
};

#[test]
fn retained_key_and_overwritten_stock_distinguish_the_two_guarantees() {
    let (_, _, world) = hand("stock-value-presence");
    let presence = preview("value-presence", &world);
    let equality = preview("value-equality", &world);
    let fixed = preview("value-fixed", &world);
    for (p, expected) in [
        (&presence, TargetNotViolated),
        (&equality, TargetViolated),
        (&fixed, TargetNotViolated),
    ] {
        assert_eq!(p.steps().len(), 12);
        assert_eq!(p.pending_targets().count(), 7);
        for (o, t) in p.pending_targets() {
            assert!(t.request.is_none());
            let outcome = if o.kind() == ObligationKind::ContractGuarantee {
                expected
            } else {
                TargetNotViolated
            };
            assert_eq!(t.replay.observation.outcome(), outcome);
        }
    }
    let RowDiagnosis::Explained(row) = &observed(&equality).diagnosis else {
        panic!()
    };
    assert_eq!(row.path, ["expression", "body", "then", "some"]);
    assert_eq!(
        (&*row.input, &*row.key_field, &*row.key, &*row.output),
        ("items", "sku", "A", "catalog")
    );
    let RowIssue::FieldMismatch {
        input_field,
        output_field,
        expected,
        actual,
    } = &row.issue
    else {
        panic!()
    };
    assert_eq!(
        (
            input_field.as_str(),
            output_field.as_str(),
            expected.as_str(),
            actual.as_str()
        ),
        ("stock", "stock", "7", "0")
    );
    assert!(observed(&equality).excluded_by_filter.is_none());

    let unconfirmed = presence.explain_change(&equality, 64_000).unwrap();
    assert!(unconfirmed.contains("是否遗漏业务约束未确定"));
    assert!(!unconfirmed.contains("原保证遗漏"));
    let omission = presence
        .explain_change_with_requirement(&equality, &REQUIREMENT, 64_000)
        .unwrap();
    assert_eq!(
        presence
            .explain_change_with_requirement(&equality, &REQUIREMENT, omission.len())
            .unwrap(),
        omission
    );
    assert!(matches!(
        presence.explain_change_with_requirement(&equality, &REQUIREMENT, omission.len() - 1),
        Err(ExplanationError::OutputLimit)
    ));
    assert!(omission.contains("原保证遗漏字段相等约束") && omission.contains("来源未经认证"));
    assert!(omission.contains("保证有变化") && omission.contains("节点或输出绑定未变"));
    assert!(
        omission.contains("查到键后不再检查字段值")
            && omission.contains(r#"输出 "stock" 等于输入 "stock""#)
    );
    let repair = equality.explain_change(&fixed, 64_000).unwrap();
    assert!(repair.contains("保证未变") && repair.contains("节点或输出绑定有变化"));
    assert!(repair.contains("实现修正") && repair.contains(r#""stock" = "stock""#));
    for (name, report, other) in [
        ("unconfirmed", unconfirmed, &presence),
        ("omission", omission, &presence),
        ("fixed", repair, &fixed),
    ] {
        assert!(report.contains("5 项结构材料，7 项本机观察"));
        assert!(report.contains(r#""stock" = 常量 0"#) && report.contains("应为 7，实际为 0"));
        assert!(report.contains(r#""sku" = "A""#) && report.contains("expression/body/then/some"));
        assert!(!report.contains("超出当前可解释范围") && !report.contains("缺少该键"));
        assert_ne!(
            equality.obligations().artifact_digest(),
            other.obligations().artifact_digest()
        );
        for side in [&equality, other] {
            for pin in [
                side.world_digest(),
                side.document().document_id(),
                side.obligations().artifact_digest(),
                guarantee(side.obligations()),
                observed(side).observation.artifact_digest(),
            ] {
                assert!(report.contains(pin));
            }
        }
        eprintln!("value-{name}\n{report}");
    }
}

#[test]
fn external_requirement_must_match_the_entire_candidate_rule() {
    let (_, _, world) = hand("stock-value-presence");
    let presence = preview("value-presence", &world);
    let equality = preview("value-equality", &world);
    for req in [
        FieldPreservationRequirement {
            input: "reserve",
            ..REQUIREMENT
        },
        FieldPreservationRequirement {
            output: "published",
            ..REQUIREMENT
        },
        FieldPreservationRequirement {
            key: "status",
            ..REQUIREMENT
        },
        FieldPreservationRequirement {
            condition_field: "stock",
            ..REQUIREMENT
        },
        FieldPreservationRequirement {
            condition_member: "withdrawn",
            ..REQUIREMENT
        },
        FieldPreservationRequirement {
            field: "sku",
            ..REQUIREMENT
        },
    ] {
        assert!(matches!(
            presence.explain_change_with_requirement(&equality, &req, 64_000),
            Err(ExplanationError::Binding("field preservation requirement"))
        ));
    }
    let guarded = preview("value-guarded", &world);
    assert_eq!(observed(&guarded).observation.outcome(), TargetViolated);
    assert!(matches!(
        presence.explain_change_with_requirement(&guarded, &REQUIREMENT, 64_000),
        Err(ExplanationError::Binding("field preservation requirement"))
    ));
    assert!(
        presence
            .explain_change(&guarded, 64_000)
            .unwrap()
            .contains("归因未确定")
    );
    // 原筛选直接输出在售行。换成置零 map 并增加相等检查后虽有违反，也无法单项归因。
    let mixed = preview("fixed", &world)
        .explain_change_with_requirement(&equality, &REQUIREMENT, 64_000)
        .unwrap();
    assert!(mixed.contains("归因未确定") && !mixed.contains("原保证遗漏"));
}

#[test]
fn ambiguous_or_invalid_inputs_cannot_establish_an_omission() {
    let (_, _, world) = hand("stock-value-presence");
    for indices in [&[][..], &[1], &[2], &[1, 2], &[0, 0]] {
        let w = selected(&world, indices);
        let presence = preview("value-presence", &w);
        let equality = preview("value-equality", &w);
        let expected = if indices == [0, 0] {
            InputRejected
        } else {
            TargetNotViolated
        };
        for p in [&presence, &equality] {
            assert_eq!(observed(p).observation.outcome(), expected);
        }
        let report = presence
            .explain_change_with_requirement(&equality, &REQUIREMENT, 64_000)
            .unwrap();
        assert!(report.contains("归因未确定") && !report.contains("原保证遗漏"));
    }
}

#[test]
fn sensitive_values_require_their_own_type_and_suppress_both_sides() {
    let (public, _, _) = hand("stock-value-presence");
    let (_, _, sensitive_world) = hand("stock-value-sensitive");
    assert!(matches!(
        preview_verification(
            public.canonical_bytes(),
            &sensitive_world,
            &generator(),
            None,
            limits()
        ),
        Err(PreviewError::Replay {
            source: ReplayError::WorldFormat {
                reason: "type or tag mismatch",
                ..
            },
            ..
        })
    ));
    let sensitive = preview("value-sensitive", &sensitive_world);
    assert_eq!(observed(&sensitive).observation.outcome(), TargetViolated);
    assert_eq!(observed(&sensitive).diagnosis, RowDiagnosis::Unavailable);
    let presence = preview("value-sensitive-presence", &sensitive_world);
    assert_eq!(observed(&presence).observation.outcome(), TargetNotViolated);
    let hidden = presence
        .explain_change_with_requirement(&sensitive, &REQUIREMENT, 64_000)
        .unwrap();
    assert!(hidden.contains("含非公开字段"));
    for secret in [
        "items",
        "catalog",
        "stock",
        "sku",
        "listed",
        "实际为",
        "原保证遗漏",
    ] {
        assert!(!hidden.contains(secret));
    }
}

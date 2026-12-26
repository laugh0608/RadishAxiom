//! 独立手算期望。合成 IR 和输入只复用现有生成入口，不读取求值器的 expected。
use super::*;
use crate::replay::tests::selected;

mod preconditions;
mod review;
mod values;

fn preview<'a>(variant: &str, world: &'a [u8]) -> VerificationPreview<'a> {
    let (doc, _, _) = hand(&format!("stock-{variant}"));
    preview_verification(doc.canonical_bytes(), world, &generator(), None, limits()).unwrap()
}

fn observed<'a>(p: &'a VerificationPreview<'_>) -> &'a crate::replay::DiagnosedReplay {
    let (_, PreviewStep::Solve(t)) = p.step(guarantee(p.obligations())).unwrap() else {
        panic!()
    };
    &t.replay
}

#[test]
fn zero_stock_changes_are_attributed_to_the_right_layer() {
    let (_, _, world) = hand("stock-baseline");
    let baseline = preview("baseline", &world);
    let before = observed(&baseline);
    let RowDiagnosis::Explained(row) = &before.diagnosis else {
        panic!()
    };
    assert_eq!(
        (&*row.key_field, &*row.key, &*row.output),
        ("sku", "A", "catalog")
    );
    assert_eq!(row.issue, RowIssue::MissingRow);
    assert!(before.excluded_by_filter.is_some());
    assert_eq!(before.observation.outcome(), ReplayOutcome::TargetViolated);
    assert_eq!(baseline.steps().len(), 9);
    assert!(
        baseline
            .pending_targets()
            .filter(|(o, _)| o.kind() != ObligationKind::ContractGuarantee)
            .all(|(_, t)| t.replay.observation.outcome() == ReplayOutcome::TargetNotViolated)
    );
    for (variant, decision, expected) in [
        ("fixed", "实现修正", ReplayOutcome::TargetNotViolated),
        ("narrow", "前提收窄", ReplayOutcome::PreRejected),
        ("weak", "保证削弱", ReplayOutcome::TargetNotViolated),
    ] {
        let p = preview(variant, &world);
        assert_eq!(p.steps().len(), 9);
        assert_eq!(p.pending_targets().count(), 4);
        assert!(
            p.pending_targets()
                .all(|(_, t)| t.request.is_none() && t.replay.observation.outcome() == expected)
        );
        let report = baseline.explain_change(&p, 64_000).unwrap();
        assert_eq!(report, baseline.explain_change(&p, report.len()).unwrap());
        assert!(matches!(
            baseline.explain_change(&p, report.len() - 1),
            Err(ExplanationError::OutputLimit)
        ));
        assert!(
            report.contains(decision) && !report.contains("归因未确定"),
            "{report}"
        );
        assert!(report.contains(r#""sku" = "A""#) && report.contains("缺少该键对应的行"));
        assert!(report.contains("类型及字段标签未变") && report.contains("接口未变"));
        assert!(report.contains("5 项结构材料，4 项本机观察"));
        assert!(report.contains("原始契约 · 有合法非空输入见证"));
        assert_eq!(
            report.contains("候选契约 · 有合法非空输入见证"),
            variant != "narrow"
        );
        assert!(report.contains("原始转换定义") && report.contains("候选转换定义"));
        assert!(!report.contains("实际转换"));
        assert_eq!(
            report.matches("未执行转换，未检查保证").count(),
            usize::from(variant == "narrow")
        );
        assert!(!report.contains("超出当前可解释范围"));
        assert_ne!(
            baseline.obligations().artifact_digest(),
            p.obligations().artifact_digest()
        );
        assert_ne!(
            guarantee(baseline.obligations()),
            guarantee(p.obligations())
        );
        for side in [&baseline, &p] {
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
        assert_eq!(report.contains("前提有变化"), variant == "narrow");
        assert_eq!(report.contains("保证有变化"), variant == "weak");
        assert_eq!(report.contains("节点或输出绑定有变化"), variant == "fixed");
        assert_eq!(
            report.contains("输入未通过前置条件检查"),
            variant == "narrow"
        );
        eprintln!("stock-{variant}\n{report}");
    }
    assert_eq!(
        observed(&baseline).observation.outcome(),
        ReplayOutcome::TargetViolated
    );
}

#[test]
fn no_distinction_from_empty_positive_or_withdrawn_inputs() {
    let (_, _, world) = hand("stock-baseline");
    let single = std::str::from_utf8(&world).unwrap();
    let empty = selected(&world, &[]);
    let positive = single.replace(r#""value":"0""#, r#""value":"7""#);
    let withdrawn = single.replace(r#""member":"listed""#, r#""member":"withdrawn""#);
    for (w, is_empty) in [
        (empty.as_slice(), true),
        (positive.as_bytes(), false),
        (withdrawn.as_bytes(), false),
    ] {
        let original = preview("baseline", w);
        assert_eq!(
            observed(&original).observation.outcome(),
            ReplayOutcome::TargetNotViolated
        );
        for variant in ["fixed", "weak", "narrow"] {
            let candidate = preview(variant, w);
            let report = original.explain_change(&candidate, 64_000).unwrap();
            assert!(report.contains("归因未确定"));
            assert_eq!(report.contains("输入表均为空"), is_empty);
            assert_eq!(report.contains("原始契约 · 有合法非空输入见证"), !is_empty);
            let expected = if variant == "narrow" && w == withdrawn.as_bytes() {
                ReplayOutcome::PreRejected
            } else {
                ReplayOutcome::TargetNotViolated
            };
            assert_eq!(observed(&candidate).observation.outcome(), expected);
        }
    }
}

#[test]
fn comparing_worlds_preserves_the_separate_input_and_ir_budgets() {
    let (doc, _, world) = hand("stock-baseline");
    let mut budget = limits();
    let bytes = doc.canonical_bytes();
    budget.obligations.ir_json.max_input_bytes = bytes.len();
    let large = std::str::from_utf8(&world)
        .unwrap()
        .replace(r#""A""#, &format!(r#""{}""#, "A".repeat(bytes.len())));
    assert!(large.len() > budget.obligations.ir_json.max_input_bytes);
    let original =
        preview_verification(bytes, large.as_bytes(), &generator(), None, budget).unwrap();
    let fixed = preview("fixed", large.as_bytes());
    let report = original.explain_change(&fixed, 64_000).unwrap();
    assert!(report.contains("有合法非空输入见证") && report.contains("实现修正"));
}

#[test]
fn fault_in_a_new_assumption_is_not_a_false_precondition() {
    let (_, _, world) = hand("stock-baseline");
    let fault = preview("pre-fault", &world);
    assert_eq!(
        observed(&fault).observation.outcome(),
        ReplayOutcome::PreRejected
    );
    assert_eq!(observed(&fault).reason, Some("fault"));
    let report = preview("baseline", &world)
        .explain_change(&fault, 64_000)
        .unwrap();
    assert!(report.contains("前提求值失败") && report.contains("归因未确定"));
    assert!(!report.contains("前提收窄"));
}

#[test]
fn mixed_changes_rejections_and_binding_mismatches_do_not_certify_a_fix() {
    let (d, _, world) = hand("stock-baseline");
    let original = preview("baseline", &world);
    for variant in ["fixed-weak", "renamed", "baseline"] {
        let report = original
            .explain_change(&preview(variant, &world), 64_000)
            .unwrap();
        assert!(report.contains("归因未确定"));
        assert_eq!(report.contains("接口有变化"), variant == "renamed");
    }
    let other = GeneratorIdentity::new(&format!("sha256:{}", "d".repeat(64))).unwrap();
    let foreign =
        preview_verification(d.canonical_bytes(), &world, &other, None, limits()).unwrap();
    assert!(matches!(
        original.explain_change(&foreign, 64_000),
        Err(ExplanationError::Binding("comparison generator"))
    ));
    let key = std::str::from_utf8(&world)
        .unwrap()
        .replace(r#""value":"A""#, r#""value":"renamed""#);
    let renamed = preview("fixed", key.as_bytes());
    assert!(matches!(
        original.explain_change(&renamed, 64_000),
        Err(ExplanationError::Binding("comparison world"))
    ));
    let report = preview("baseline", key.as_bytes())
        .explain_change(&renamed, 64_000)
        .unwrap();
    assert!(report.contains(r#""sku" = "renamed""#) && !report.contains(r#""sku" = "A""#));
    let duplicate = selected(&world, &[0, 0]);
    let report = preview("baseline", &duplicate)
        .explain_change(&preview("narrow", &duplicate), 64_000)
        .unwrap();
    assert!(report.contains("输入被拒绝") && report.contains("归因未确定"));
    assert!(!report.contains("前提收窄") && !report.contains("首个拒绝前提"));
    assert_eq!(
        report
            .matches("主键重复（duplicate-key），未执行转换，未检查保证")
            .count(),
        2
    );
}

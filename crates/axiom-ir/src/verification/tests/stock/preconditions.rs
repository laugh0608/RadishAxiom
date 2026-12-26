//! 同一件在售商品 A，仅改变库存。预期来自手算，生成入口不提供判定。
use super::*;
use crate::{
    contracts::{ContractKind, FormulaRole},
    replay::ReplayOutcome::*,
};

fn with_stock(zero: &[u8], stock: u8) -> Vec<u8> {
    let s = std::str::from_utf8(zero).unwrap();
    assert_eq!(s.matches(r#""value":"0""#).count(), 1);
    s.replace(r#""value":"0""#, &format!(r#""value":"{stock}""#))
        .into_bytes()
}

#[test]
fn empty_only_and_nonempty_witnesses_are_distinct() {
    let (_, _, zero) = hand("stock-conflict");
    let (empty, seven, eight) = (
        selected(&zero, &[]),
        with_stock(&zero, 7),
        with_stock(&zero, 8),
    );
    let mut lower_id = None;
    for (variant, at_seven) in [("conflict", PreRejected), ("bounded", TargetNotViolated)] {
        let (d, _, original) = hand(&format!("stock-{variant}"));
        assert_eq!(zero, original);
        let samples = [&empty, &zero, &seven, &eight].map(|w| {
            preview_verification(d.canonical_bytes(), w, &generator(), None, limits()).unwrap()
        });
        let [all_empty, at_zero, at_limit, above] = &samples;
        let report = all_empty
            .explain_preconditions(&[at_zero, at_limit, above], 64_000)
            .unwrap();
        let assumptions: Vec<_> = d
            .components()
            .analysis()
            .contracts()
            .iter()
            .filter(|c| {
                c.kind()
                    == &ContractKind::Formula {
                        role: FormulaRole::Assume,
                    }
            })
            .map(|c| c.supplied_id())
            .collect();
        assert_eq!(assumptions.len(), 2);
        assert!(
            report.contains(d.document_id())
                && report.contains(all_empty.obligations().artifact_digest())
        );
        assert_eq!(report.matches("引用目标").count(), 4);
        for (p, expected) in
            samples
                .iter()
                .zip([TargetNotViolated, PreRejected, at_seven, PreRejected])
        {
            assert_eq!(p.steps().len(), 9);
            assert_eq!(p.pending_targets().count(), 4);
            assert!(report.contains(p.world_digest()));
            for (_, t) in p.pending_targets() {
                assert_eq!(t.replay.observation.outcome(), expected);
                assert!(t.request.is_none());
                assert_eq!(t.replay.reason == Some("false"), expected == PreRejected);
                assert_eq!(
                    t.replay.rejected_assumption,
                    observed(p).rejected_assumption
                );
            }
            let (o, t) = p.pending_targets().next().unwrap();
            assert!(
                report.contains(o.id()) && report.contains(t.replay.observation.artifact_digest())
            );
        }
        let rejected = |p: &VerificationPreview<'_>| {
            observed(p)
                .rejected_assumption
                .map(|i| d.components().analysis().contracts()[i].supplied_id())
        };
        let low = rejected(at_zero).unwrap();
        let high = rejected(above).unwrap();
        assert_ne!(low, high);
        assert_eq!(lower_id.get_or_insert_with(|| low.to_owned()), low);
        for id in [low, high] {
            assert!(assumptions.contains(&id));
            assert!(report.contains(&format!("首个拒绝前提 {id}")));
        }
        let conflict = variant == "conflict";
        assert_eq!(rejected(at_limit), conflict.then_some(high));
        assert!(report.contains("全部输入表为空且满足前提"));
        assert!(report.contains(r#""stock" > 0"#));
        assert_eq!(report.contains("逐行前提冲突"), conflict);
        assert_eq!(report.contains("仅空表可满足前提"), conflict);
        assert_eq!(report.contains("已观察到合法非空输入"), !conflict);
        assert!(!report.contains("超出当前可解释范围"));
        assert_eq!(
            all_empty
                .explain(64_000)
                .unwrap()
                .contains("仅空表可满足前提"),
            conflict
        );
        let reversed = above
            .explain_preconditions(&[at_limit, at_zero, all_empty], 64_000)
            .unwrap();
        assert_eq!(report.lines().rev().nth(1), reversed.lines().rev().nth(1));
        eprintln!("stock-{variant}\n{report}");
    }
}

#[test]
fn rejected_samples_or_empty_success_do_not_resolve_nonemptiness() {
    let (_, _, zero) = hand("stock-bounded");
    let (empty, eight) = (selected(&zero, &[]), with_stock(&zero, 8));
    let lo = preview("bounded", &zero);
    let hi = preview("bounded", &eight);
    let none = lo.explain_preconditions(&[&hi], 64_000).unwrap();
    assert!(none.contains("前提可满足性与非空性均未确定"));
    let empty_only = preview("bounded", &empty)
        .explain_preconditions(&[&lo, &hi], 64_000)
        .unwrap();
    assert!(empty_only.contains("已有空表见证，非空性未确定"));
    assert!(!empty_only.contains("仅空表可满足前提"));
    eprintln!("stock-rejections\n{none}stock-empty\n{empty_only}");
    let conflict = preview("conflict", &zero)
        .explain_preconditions(&[], 64_000)
        .unwrap();
    assert!(conflict.contains("非空输入不可能通过") && conflict.contains("整体可满足性未确定"));
    let fault = preview("pre-fault", &zero)
        .explain_preconditions(&[], 64_000)
        .unwrap();
    assert!(fault.contains("前提求值失败") && fault.contains("非空性均未确定"));
    let duplicate = selected(&zero, &[0, 0]);
    let invalid = preview("bounded", &duplicate)
        .explain_preconditions(&[], 64_000)
        .unwrap();
    assert!(invalid.contains("主键重复") && !invalid.contains("首个拒绝前提"));
    let failed = preview("baseline", &zero);
    assert_eq!(observed(&failed).observation.outcome(), TargetViolated);
    assert!(
        failed
            .explain_preconditions(&[], 64_000)
            .unwrap()
            .contains("已观察到合法非空输入")
    );
}

#[test]
fn an_empty_table_can_fail_an_independent_lookup_assumption() {
    let (d, _, w) = hand("foreign-key-1");
    let empty = selected(&w, &[]);
    let g = generator();
    let p = preview_verification(d.canonical_bytes(), &empty, &g, None, limits()).unwrap();
    let q = preview_verification(d.canonical_bytes(), &w, &g, None, limits()).unwrap();
    let rejected = p.explain_preconditions(&[], 64_000).unwrap();
    assert!(rejected.contains("空表 · 前提检查未通过") && !rejected.contains("已有空表见证"));
    let both = p.explain_preconditions(&[&q], 64_000).unwrap();
    assert!(both.contains("已观察到合法非空输入") && !both.contains("全部输入表为空且满足前提"));
    let report = p.explain_change(&p, 64_000).unwrap();
    assert!(report.contains("输入表均为空") && !report.contains("空且满足前提"));
    for side in ["原始", "候选"] {
        assert!(report.contains(&format!("{side}契约 · 前提检查未通过\n  首个拒绝前提 ")));
    }
    assert_eq!(report.matches("未执行转换，未检查保证").count(), 2);
}

#[test]
fn each_public_side_names_its_own_rejected_assumption_once() {
    use crate::{json, replay::text};
    let (_, _, world) = hand("stock-baseline");
    let a = preview("bounded", &world);
    let b = preview("pre-fault", &world);
    let rejection = |p: &VerificationPreview<'_>, reason: &str| {
        let body = json::parse(
            observed(p).observation.result_bytes(),
            replay_limits().ir_json,
        )
        .unwrap();
        assert_eq!(text(&body, "kind"), "pre-rejected");
        assert_eq!(text(&body, "reason"), reason);
        text(&body, "contract").to_owned()
    };
    let (left, right) = (rejection(&a, "false"), rejection(&b, "fault"));
    assert_ne!(left, right);
    let report = a.explain_change(&b, 64_000).unwrap();
    for (side, id, why) in [
        ("原始", left, "公式求值成功，结果为假（false）"),
        ("候选", right, "前提求值失败（fault）"),
    ] {
        assert!(report.contains(&format!(
            "{side}契约 · 前提检查未通过\n  首个拒绝前提 {id} · {why}，未执行转换，未检查保证。"
        )));
    }
    assert_eq!(report.matches("首个拒绝前提").count(), 2);
    assert!(!report.contains("实现修正") && !report.contains("前提收窄"));
    let d = crate::replay::tests::with_sensitive_declaration(a.document());
    let hidden =
        preview_verification(d.canonical_bytes(), &world, &generator(), None, limits()).unwrap();
    for (l, r) in [(&hidden, &b), (&b, &hidden)] {
        let report = l.explain_change(r, 64_000).unwrap();
        assert!(report.contains("仅列结构差异"));
        assert!(!report.contains("首个拒绝前提") && !report.contains("前提检查未通过"));
    }
}

#[test]
fn bounds_are_local_to_one_input_even_for_identical_table_types() {
    for variant in ["separate", "local-conflict"] {
        let (_, _, w) = hand(&format!("stock-{variant}"));
        let p = preview(variant, &w);
        let report = p.explain_preconditions(&[], 64_000).unwrap();
        assert_eq!(report.contains("逐行前提冲突"), variant == "local-conflict");
        assert!(report.contains("已观察到合法非空输入") && !report.contains("仅空表可满足前提"));
    }
}

#[test]
fn evidence_from_different_candidates_or_generators_is_not_combined() {
    let (d, _, zero) = hand("stock-conflict");
    let empty = selected(&zero, &[]);
    let seven = with_stock(&zero, 7);
    let a = preview("conflict", &empty);
    let b = preview("bounded", &seven);
    assert!(matches!(
        a.explain_preconditions(&[&b], 64_000),
        Err(ExplanationError::Binding("preconditions IR / P2"))
    ));
    let other = GeneratorIdentity::new(&format!("sha256:{}", "b".repeat(64))).unwrap();
    let foreign = preview_verification(d.canonical_bytes(), &zero, &other, None, limits()).unwrap();
    assert!(matches!(
        a.explain_preconditions(&[&foreign], 64_000),
        Err(ExplanationError::Binding("preconditions generator"))
    ));
    let c = preview("conflict", &zero);
    let report = a.explain_preconditions(&[&c], 64_000).unwrap();
    assert_eq!(
        report,
        a.explain_preconditions(&[&c], report.len()).unwrap()
    );
    assert!(matches!(
        a.explain_preconditions(&[&c], report.len() - 1),
        Err(ExplanationError::OutputLimit)
    ));
}

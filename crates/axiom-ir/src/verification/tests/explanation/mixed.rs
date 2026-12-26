//! 同一保证下同时缺行和算错。表中值来自另一次执行，解释只用两侧预览的材料。
use super::partial::{mixed, partial};
use super::*;

#[test]
fn distinguish_restoring_a_row_from_correcting_its_amount() {
    let (_, _, w) = hand(AX_B01[1]);
    let old = mixed(&w);
    let before = orders::summary(&old);
    assert_eq!(old.steps().len(), 13);
    assert!(before.contains("| `a` | 已结算 | 10 | 10 | 0 | **未列出** |"));
    assert!(before.contains("| `b` | 已结算 | 20 | 5 | 15 | **25** |"));
    assert!(before.contains("| `c` | 未结算 | 8 | 0 | 不列出 | 未列出 |"));
    let still_wrong = r#"仍算错 · "order_id" = "b" 的 "net_cents" 应为 15，原始为 25，候选为 25"#;
    for (label, candidate, a, b, a_issue, b_issue, repaired) in [
        (
            "只修好 a",
            partial(true, &w),
            "0",
            "**25**",
            r#"部分修正 · "order_id" = "a" 原先缺行，候选已列出该行，"net_cents" 为 0，符合原减法等式"#,
            still_wrong,
            1,
        ),
        (
            "只修好 b",
            orders::preview(AX_B01[2], &w),
            "**未列出**",
            "15",
            r#"仍缺行 · "order_id" = "a" 两侧均未列出"#,
            r#"部分修正 · "order_id" = "b" 的 "net_cents" 从 25 恢复为 15"#,
            1,
        ),
        (
            "恢复 a 的行但净额算错",
            orders::preview(AX_B01[1], &w),
            "**20**",
            "**25**",
            r#"仅恢复行 · "order_id" = "a" 原先缺行，候选已列出该行，但 "net_cents" 应为 0，候选为 20"#,
            still_wrong,
            0,
        ),
    ] {
        let after = orders::summary(&candidate);
        assert!(after.contains(&format!("| `a` | 已结算 | 10 | 10 | 0 | {a} |")));
        assert!(after.contains(&format!("| `b` | 已结算 | 20 | 5 | 15 | {b} |")));
        assert!(after.contains("| `c` | 未结算 | 8 | 0 | 不列出 | 未列出 |"));
        let report = old.explain_change(&candidate, 64_000).unwrap();
        let summary = report.split_once("仅限本次输入").unwrap().0;
        for phrase in [
            "前提未变",
            "保证未变",
            "接口未变",
            "类型及字段标签未变",
            "节点或输出绑定有变化",
            "候选仍违反该保证",
            a_issue,
            b_issue,
        ] {
            assert!(summary.contains(phrase), "{label} 缺少 {phrase}\n{summary}");
        }
        assert_eq!(summary.matches("部分修正").count(), repaired);
        assert!(!summary.contains("实现修正") && !summary.contains("原本未触发"));
        assert!(!summary.contains(r#""order_id" = "c""#));
        assert!(report.contains("候选仍有 1 项违反"));
        assert_eq!(report.matches("双向键匹配均成立").count(), 4);
        assert!(report.contains("未选中该行"));
        orders::check_targets(&report, &old, &candidate, true, true);
        assert_eq!(
            old.explain_change(&candidate, report.len()).unwrap(),
            report
        );
        assert!(matches!(
            old.explain_change(&candidate, report.len() - 1),
            Err(ExplanationError::OutputLimit)
        ));
        eprintln!("## {label}\n\n### 原程序\n{before}\n### 候选\n{after}\n```text\n{report}```");
    }
}

#[test]
fn correcting_both_errors_clears_the_one_violated_target_on_this_input() {
    let (_, _, w) = hand(AX_B01[0]);
    let old = mixed(&w);
    let correct = orders::preview(AX_B01[0], &w);
    orders::check_case(AX_B01[0], &orders::summary(&correct));
    let report = old.explain_change(&correct, 64_000).unwrap();
    orders::check_targets(&report, &old, &correct, true, false);
    assert!(report.contains(r#""order_id" = "a" 的行已恢复，且输出值符合原减法等式"#));
    assert!(!report.contains("候选仍有") && !report.contains("部分修正"));
    assert_eq!(report.matches("9 项缺少实际后端结果").count(), 2);
}

#[test]
fn restoring_a_nonzero_row_uses_the_candidates_actual_equality() {
    let (_, _, w) = hand(AX_B01[0]);
    // 两行均已结算。只选未结算的原程序漏掉两行，候选均只恢复第二行。
    let changed = String::from_utf8(selected(&w, &[0, 1]))
        .unwrap()
        .replace(r#""value":"b""#, r#""value":"x""#)
        .replace(r#""value":"5""#, r#""value":"6""#);
    let w = changed.as_bytes();
    let old = pending_only(w);
    assert!(orders::summary(&old).contains("| `x` | 已结算 | 20 | 6 | 14 | **未列出** |"));
    let fixed = orders::preview(AX_B01[0], w);
    let restored = old.explain_change(&fixed, 64_000).unwrap();
    assert!(
        restored.contains(
            r#""order_id" = "x" 的行已恢复，且输出值符合原减法等式，"net_cents" 为 14。"#
        )
    );
    assert!(
        restored
            .contains(r#""order_id" = "a" 的行已恢复，且输出值符合原减法等式，"net_cents" 为 0。"#)
    );
    for (candidate, shown, finding, repaired) in [
        (
            orders::preview(AX_B01[2], w),
            "14",
            r#"部分修正 · "order_id" = "x" 原先缺行，候选已列出该行，"net_cents" 为 14，符合原减法等式"#,
            true,
        ),
        (
            mixed(w),
            "**26**",
            r#"仅恢复行 · "order_id" = "x" 原先缺行，候选已列出该行，但 "net_cents" 应为 14，候选为 26"#,
            false,
        ),
    ] {
        assert!(
            orders::summary(&candidate)
                .contains(&format!("| `x` | 已结算 | 20 | 6 | 14 | {shown} |"))
        );
        let report = old.explain_change(&candidate, 64_000).unwrap();
        assert!(report.contains(r#"仍缺行 · "order_id" = "a" 两侧均未列出"#));
        assert!(report.contains(finding));
        assert_eq!(report.contains("部分修正"), repaired);
        assert!(!report.contains("原始为 0") && !report.contains("候选为 0"));
        assert!(!report.contains(r#""order_id" = "b""#));
        orders::check_targets(&report, &old, &candidate, true, true);
    }
}

#[test]
fn a_change_to_the_filter_alone_does_not_restore_an_absent_input_key() {
    let (_, _, w) = hand(AX_B01[1]);
    let b = selected(&w, &[1]);
    let old = mixed(&b);
    let still_wrong = orders::preview(AX_B01[1], &b);
    let report = old.explain_change(&still_wrong, 64_000).unwrap();
    assert!(
        report
            .contains(r#"仍算错 · "order_id" = "b" 的 "net_cents" 应为 15，原始为 25，候选为 25"#)
    );
    assert!(!report.contains(r#""order_id" = "a""#));
    assert!(!report.contains("部分修正") && !report.contains("仅恢复行"));
    orders::check_targets(&report, &old, &still_wrong, true, true);
    let fixed = orders::preview(AX_B01[2], &b);
    let report = old.explain_change(&fixed, 64_000).unwrap();
    assert!(report.contains(r#""order_id" = "b" 的 "net_cents" 从 25 恢复为 15"#));
    assert!(!report.contains("候选仍有") && !report.contains(r#""order_id" = "a""#));
    orders::check_targets(&report, &old, &fixed, true, false);

    let a = selected(&w, &[0]);
    let original = mixed(&a);
    let added = orders::preview(AX_B01[1], &a);
    let report = original.explain_change(&added, 64_000).unwrap();
    assert!(report.contains(r#"仅恢复行 · "order_id" = "a""#));
    assert!(!report.contains("部分修正") && !report.contains(r#""order_id" = "b""#));
    assert!(matches!(
        original.explain_change(&still_wrong, 64_000),
        Err(ExplanationError::Binding("comparison world"))
    ));
}

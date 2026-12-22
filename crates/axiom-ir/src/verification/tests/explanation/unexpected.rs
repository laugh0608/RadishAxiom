//! 只在本机合成放行所有订单的筛选条件。契约仍要求未结算订单缺席。
use super::*;
use crate::replay::tests::computed_net_orders;

pub(super) fn include_all<'a>(name: &str, w: &'a [u8]) -> VerificationPreview<'a> {
    with_filter(name, w, |predicate| {
        *predicate = json::parse(
            br#"{"op":"literal_bool","value":true}"#,
            limits().obligations.ir_json,
        )
        .unwrap();
    })
}

#[test]
fn a_forbidden_hit_has_its_own_branch_and_key() {
    let (_, _, w) = hand(AX_B01[0]);
    let old = include_all(AX_B01[0], &w);
    let id = guarantee(old.obligations());
    let (_, PreviewStep::Solve(target)) = old.step(id).unwrap() else {
        panic!()
    };
    let replay = &target.replay;
    let RowDiagnosis::Explained(row) = &replay.diagnosis else {
        panic!("expected a row diagnosis")
    };
    assert_eq!(row.issue, RowIssue::UnexpectedRow);
    assert_eq!(row.path, ["expression", "body", "else", "some"]);
    assert_eq!(row.key, "c");
    assert_eq!(row.obligation, id);
    assert!(replay.excluded_by_filter.is_none());
    let report = old.explain(64_000).unwrap();
    for phrase in [
        "路径 expression/body/else/some",
        r#"输出 "net_orders" 列出了该键对应的行，当前分支要求该行缺席"#,
        "条件恒为真，保留全部输入行",
        "该键多出的行违反上述业务保证",
        "其余行必须缺席",
        &row.contract,
        replay.observation.artifact_digest(),
    ] {
        assert!(report.contains(phrase), "{phrase}");
    }
    assert!(!report.contains("未选中该行") && !report.contains("实际为"));
    assert_eq!(report.matches("双向键匹配均成立").count(), 2);
    let input = ReplayInput {
        document: old.document(),
        obligations: old.obligations(),
        obligation_id: id,
        generator: &old.generator,
        world: ReplayWorldInput::Provided(&w),
    };
    check_target_replay(
        replay.observation.canonical_bytes(),
        ReplayProfile::MapFilterV0_1,
        input,
        limits().replay,
    )
    .unwrap();
    let reduced = reduce_witness(
        ReplayProfile::MapFilterV0_1,
        input,
        ReductionLimits {
            replay: limits().replay,
            max_attempts: 3,
            max_candidate_bytes: 32_000,
        },
    )
    .unwrap()
    .reduced
    .unwrap();
    assert_eq!(reduced.world, selected(&w, &[2]));
    assert_eq!(reduced.replay.diagnosis, replay.diagnosis);
    assert_ne!(
        reduced.replay.observation.artifact_digest(),
        replay.observation.artifact_digest()
    );
}

#[test]
fn unexpected_order_repairs_on_the_same_input() {
    let (_, _, w) = hand(AX_B01[0]);
    let c = selected(&w, &[2]);
    let ab = selected(&w, &[0, 1]);
    for (label, world, triggered) in [
        ("原始三行", &w, true),
        ("只留 c", &c, true),
        ("去掉 c", &ab, false),
    ] {
        let old = include_all(AX_B01[0], world);
        let fixed = orders::preview(AX_B01[0], world);
        assert_eq!(old.steps().len(), 13);
        let before = orders::summary(&old);
        let after = orders::summary(&fixed);
        assert_eq!(
            before.contains("| `c` | 未结算 | 8 | 0 | 不列出 | **8** |"),
            triggered
        );
        assert_eq!(
            after.contains("| `c` | 未结算 | 8 | 0 | 不列出 | 未列出 |"),
            triggered
        );
        if world == &c {
            assert!(
                computed_net_orders(fixed.document(), fixed.obligations(), world)
                    .1
                    .is_empty()
            );
        } else {
            for page in [&before, &after] {
                assert!(page.contains("| `a` | 已结算 | 10 | 10 | 0 | 0 |"));
                assert!(page.contains("| `b` | 已结算 | 20 | 5 | 15 | 15 |"));
            }
        }
        let report = old.explain_change(&fixed, 64_000).unwrap();
        orders::check_targets(&report, &old, &fixed, triggered, false);
        if world == &c {
            assert!(report.contains(r#"原始输出 "net_orders" 共 1 行，键来自输入 "orders""#));
            assert!(report.contains(r#"候选输出 "net_orders" 共 0 行，键来自输入 "orders""#));
        }
        for phrase in [
            "前提未变",
            "保证未变",
            "接口未变",
            "类型及字段标签未变",
            "节点或输出绑定有变化",
            &raw_digest(world),
        ] {
            assert!(report.contains(phrase), "{phrase}");
        }
        assert_eq!(report.contains("实现修正"), triggered);
        assert_eq!(
            report.contains(
                r#""order_id" = "c" 本应省略，原程序却列出该行，候选不再列出该键（else/some → else/none）"#
            ),
            triggered
        );
        assert_eq!(report.contains("原本未触发"), !triggered);
        assert_eq!(report.matches("9 项缺少实际后端结果").count(), 2);
        assert_eq!(report.matches("双向键匹配均成立").count(), 4);
        assert!(!report.contains("候选仍有") && !report.contains("部分修正"));
        assert_eq!(old.explain_change(&fixed, report.len()).unwrap(), report);
        assert!(matches!(
            old.explain_change(&fixed, report.len() - 1),
            Err(ExplanationError::OutputLimit)
        ));
        eprintln!("## {label}\n\n### 原程序\n{before}\n### 候选\n{after}\n```text\n{report}```");
    }
    let renamed = String::from_utf8(c)
        .unwrap()
        .replace(r#""value":"c""#, r#""value":"z""#);
    let old = include_all(AX_B01[0], renamed.as_bytes());
    let fixed = orders::preview(AX_B01[0], renamed.as_bytes());
    let reverse = fixed.explain_change(&old, 64_000).unwrap();
    assert!(reverse.contains(r#"新增多余行 · "order_id" = "z""#));
    assert!(!reverse.contains(r#""order_id" = "c""#) && !reverse.contains("实现修正"));
    assert!(matches!(
        old.explain_change(&orders::preview(AX_B01[0], &w), 64_000),
        Err(ExplanationError::Binding("comparison world"))
    ));
}

#[test]
fn removing_a_forbidden_key_does_not_repair_amounts_or_missing_rows() {
    let (_, _, w) = hand(AX_B01[0]);
    let extra = include_all(AX_B01[1], &w);
    let wrong = orders::preview(AX_B01[1], &w);
    let missing = orders::preview(AX_B01[2], &w);
    let pending = pending_only(&w);
    let only_extra = include_all(AX_B01[0], &w);
    let fixed = orders::preview(AX_B01[0], &w);
    let removed = r#"部分修正 · "order_id" = "c" 本应省略，原程序却列出该行，候选不再列出该键"#;
    let a_wrong = r#"仍算错 · "order_id" = "a""#;
    let b_wrong = r#"仍算错 · "order_id" = "b""#;
    assert!(orders::summary(&extra).contains("| `c` | 未结算 | 8 | 0 | 不列出 | **8** |"));
    assert!(orders::summary(&pending).contains("| `c` | 未结算 | 8 | 0 | 不列出 | **8** |"));
    for (old, new, findings) in [
        (&extra, &wrong, [a_wrong, b_wrong, removed]),
        (
            &wrong,
            &extra,
            [a_wrong, b_wrong, r#"新增多余行 · "order_id" = "c""#],
        ),
        (
            &extra,
            &only_extra,
            [
                r#""a" 的 "net_cents" 从 20 恢复为 0"#,
                r#""b" 的 "net_cents" 从 25 恢复为 15"#,
                r#"仍有多余行 · "order_id" = "c""#,
            ],
        ),
        (
            &pending,
            &missing,
            [
                r#"仍缺行 · "order_id" = "a""#,
                r#"部分修正 · "order_id" = "b" 原先缺行"#,
                removed,
            ],
        ),
    ] {
        let report = old.explain_change(new, 64_000).unwrap();
        let summary = report.split_once("仅限本次输入").unwrap().0;
        for finding in findings {
            assert!(summary.contains(finding), "{finding} missing in {summary}");
        }
        assert!(report.contains("候选仍有 1 项违反") && !report.contains("实现修正"));
        orders::check_targets(&report, old, new, true, true);
    }
    // 一侧已满足保证时仍须报告后续的多余行，首处错误在 a。
    for old in [&extra, &pending] {
        let report = old.explain_change(&fixed, 64_000).unwrap();
        let summary = report.split_once("仅限本次输入").unwrap().0;
        for key in ["a", "b", "c"] {
            assert!(summary.contains(&format!(r#""order_id" = "{key}""#)));
        }
        assert!(summary.contains("候选不再列出该键") && !report.contains("候选仍有"));
        orders::check_targets(&report, old, &fixed, true, false);
    }
}

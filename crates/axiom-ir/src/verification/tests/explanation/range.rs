//! 同一输入分别重建两个候选。区分错误的净额与没有产出净额的映射故障。
use super::*;
use crate::replay::{array, tests::computed_net_orders};

// 直接从各侧 IR 对外暴露的节点和 P2 原件核对报告。筛选节点也有三个同名义务。
fn check_bindings(p: &VerificationPreview<'_>, report: &str, side: &str, failed: bool) {
    use ObligationKind::{ContractGuarantee, KeyCardinality, NumericRange, RowCoverage, Totality};
    let budget = limits().obligations.ir_json;
    let ir = json::parse(p.document().canonical_bytes(), budget).unwrap();
    let map = text(&array(get(&ir, "outputs"))[0], "node");
    let mut checked = 0;
    for (o, t) in p.pending_targets() {
        let def = json::parse(o.canonical_definition(), budget).unwrap();
        let subject = get(&def, "subject");
        let output = text(subject, "id") == map;
        let (role, bad, ok, violated) = match o.kind() {
            NumericRange if output => ("映射范围", "越界", "未违反", true),
            NumericRange => ("保证内减法", "未执行", "到达 1 次", false),
            Totality if output => ("映射总性", "违反", "未违反", true),
            KeyCardinality if output => ("键与容量", "不适用", "唯一且未超容量", false),
            RowCoverage if output => ("行覆盖", "不适用", "双向匹配", false),
            ContractGuarantee => ("业务保证", "program-fault", "求值为真", true),
            _ => {
                assert_eq!(
                    t.replay.observation.outcome(),
                    ReplayOutcome::TargetNotViolated
                );
                continue;
            }
        };
        let line = report
            .lines()
            .find(|l| l.starts_with(&format!("  {role} · ")))
            .unwrap();
        let status = if failed { bad } else { ok };
        assert!(
            line.contains(&format!("{side} {} {status}", o.id())),
            "{line}"
        );
        let raw = json::parse(t.replay.observation.result_bytes(), budget).unwrap();
        if failed && violated {
            assert_eq!(
                t.replay.observation.outcome(),
                ReplayOutcome::TargetViolated
            );
            if o.kind() == NumericRange {
                let digest = t.replay.observation.artifact_digest();
                assert!(report.contains(&format!(
                    "范围见证来自观察 {digest} · numeric-range {}",
                    o.id()
                )));
                assert_eq!(
                    report
                        .matches(&format!("指向范围见证所在的观察 {digest}"))
                        .count(),
                    4
                );
            }
        } else {
            assert_eq!(
                t.replay.observation.outcome(),
                ReplayOutcome::TargetNotViolated
            );
            let obs = get(&raw, "observation");
            if matches!(o.kind(), KeyCardinality | RowCoverage) {
                assert!(matches!(get(obs, "ready"), Value::Bool(v) if *v != failed));
            } else if o.kind() == NumericRange {
                assert_eq!(text(obs, "instances"), if failed { "0" } else { "1" });
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 6);
}

#[test]
fn at_the_limit_and_one_cent_over_compare_the_same_orders() {
    let [limit, over] = inputs::boundary_orders();
    for (w, expected) in [(&limit, "99990"), (&over, "99991")] {
        let old = orders::preview(AX_B01[1], w.as_bytes());
        let new = orders::preview(AX_B01[0], w.as_bytes());
        let report = old.explain_change(&new, 64_000).unwrap();
        eprintln!("{report}");
        assert_eq!(report, old.explain_change(&new, report.len()).unwrap());
        assert!(matches!(
            old.explain_change(&new, report.len() - 1),
            Err(ExplanationError::OutputLimit)
        ));
        let reverse = new.explain_change(&old, 64_000).unwrap();
        assert!(!reverse.contains("实现修正") && reverse.contains("候选新增违反"));
        for pin in [
            "前提未变",
            "保证未变",
            "节点或输出绑定有变化",
            "接口未变",
            "类型及字段标签未变",
            "原始契约 · 有合法非空输入见证",
            "候选契约 · 有合法非空输入见证",
            old.world_digest(),
            old.obligations().artifact_digest(),
            new.obligations().artifact_digest(),
        ] {
            assert!(report.contains(pin), "{pin}");
        }
        let (_, output) = computed_net_orders(new.document(), new.obligations(), new.world_bytes());
        assert_eq!(output, [("b".to_owned(), expected.to_owned())].into());
        let (summary, details) = report.split_once("原始规范与实现").unwrap();
        let (left, right) = details.split_once("候选规范与实现").unwrap();
        orders::check_section(&old, left);
        orders::check_section(&new, right);
        for section in [left, right] {
            assert!(section.contains("依赖 backend-attestation 的声明 0/12"));
            assert!(section.contains("独立规则或证书验证 0/12"));
        }
        assert!(
            new.pending_targets()
                .all(|(_, t)| t.replay.observation.outcome() == ReplayOutcome::TargetNotViolated)
        );
        if w == &limit {
            orders::check_targets(&report, &old, &new, true, false);
            let (_, output) =
                computed_net_orders(old.document(), old.obligations(), old.world_bytes());
            assert_eq!(output["b"], "100000");
            assert!(report.contains(r#""b" 的 "net_cents" 从 100000 恢复为 99990"#));
            assert!(!report.contains("program-fault"));
            assert!(reverse.contains(
                r#"新增错误 · "order_id" = "b" 的 "net_cents" 应为 99990，候选为 100000"#
            ));
            assert!(reverse.contains("候选仍有 1 项违反") && !reverse.contains("范围见证"));
        } else {
            check_bindings(&old, summary, "原始", true);
            check_bindings(&new, summary, "候选", false);
            check_bindings(&old, &reverse, "候选", true);
            check_bindings(&new, &reverse, "原始", false);
            assert!(summary.contains("数学结果 100001 超出 [0, 100000]"));
            assert!(summary.contains("原始加法越界，未产生输出值。候选按减法计算，保证查到同一键"));
            assert!(summary.contains(r#"候选输出 "net_orders" 共 1 行，键来自输入 "orders""#));
            assert!(!summary.contains("原始输出"));
            assert!(summary.contains(r#""b" 的 "net_cents" 要求 99991，实际 99991"#));
            assert!(reverse.contains("候选加法越界，未产生输出值。原始按减法计算，保证查到同一键"));
            assert!(reverse.contains(r#"原始输出 "net_orders" 共 1 行，键来自输入 "orders""#));
            assert!(!reverse.contains("候选输出"));
            assert!(reverse.contains("候选新增映射越界") && reverse.contains("候选仍有 3 项违反"));
            for page in [&report, &reverse] {
                for wrong in [
                    "从 100001",
                    "实际 100001",
                    "候选为 100001",
                    "缺行",
                    "新增错误",
                    "原本未触发",
                ] {
                    assert!(!page.contains(wrong), "{wrong}");
                }
            }
        }
        assert!(
            summary.contains("实现修正")
                && !summary.contains("归因未确定")
                && !summary.contains("候选仍有")
        );
    }
}

#[test]
fn a_later_map_fault_is_matched_by_key_without_reusing_earlier_partial_values() {
    let (_, _, world) = hand(AX_B01[1]);
    let changed = String::from_utf8(world)
        .unwrap()
        .replace(r#""value":"20""#, r#""value":"99999""#)
        .replace(r#""value":"b""#, r#""value":"bb""#);
    let [failed, good] = [AX_B01[1], AX_B01[0]].map(|v| orders::preview(v, changed.as_bytes()));
    let report = failed.explain_change(&good, 64_000).unwrap();
    assert!(report.contains(r#"行键 "bb"，操作数 5 和 99999，数学结果 100004"#));
    assert!(report.contains(r#""bb" 的 "net_cents" 要求 99994，实际 99994"#));
    assert!(report.contains("到达 2 次。候选映射减法到达 2 次"));
    assert!(report.contains("实现修正"));
    assert!(!report.contains("从 20 恢复") && !report.contains("从 100004"));
    let (_, output) = computed_net_orders(good.document(), good.obligations(), good.world_bytes());
    assert_eq!(output["bb"], "99994");
    assert_eq!(output["a"], "0");
}

#[test]
fn removing_the_fault_can_leave_a_missing_row_or_an_incorrect_amount() {
    let (_, _, world) = hand(AX_B01[1]);
    let input = String::from_utf8(world)
        .unwrap()
        .replace(r#""value":"20""#, r#""value":"99996""#);
    let w = input.as_bytes();
    let fault = orders::preview(AX_B01[1], w);
    let missing = orders::preview(AX_B01[2], w);
    let wrong = partial::partial(false, w);
    for (other, problem) in [
        (
            &missing,
            r#"缺行 · "order_id" = "a"（expression/body/then/none）"#,
        ),
        (
            &wrong,
            r#"差值不符 · "order_id" = "a" 的 "net_cents" 要求 0，实际 20"#,
        ),
    ] {
        let forward = fault.explain_change(other, 64_000).unwrap();
        let reverse = other.explain_change(&fault, 64_000).unwrap();
        for (page, side, count) in [(&forward, "候选", 1), (&reverse, "原始", 3)] {
            let summary = page.split_once("原始规范与实现").unwrap().0;
            assert!(summary.contains(&format!("仅列{side}的实际查找")));
            assert!(summary.contains(problem));
            assert!(
                summary.contains(
                    r#"差值相符 · "order_id" = "b" 的 "net_cents" 要求 99991，实际 99991"#
                )
            );
            assert!(summary.contains(r#"按要求省略 · "order_id" = "c""#));
            assert!(summary.contains(&format!("候选仍有 {count} 项违反")));
            assert!(summary.contains("归因未确定") && summary.contains("候选仍违反该保证"));
            for unsupported in [
                "部分修正",
                "实现修正",
                "新增缺行",
                "仍算错",
                "从 100001",
                "原本未触发",
            ] {
                assert!(!summary.contains(unsupported));
            }
        }
    }

    // 同一键也可能先越界、再被筛掉。第二侧没执行等式，不能写出零净额。
    let [_, single] = inputs::boundary_orders();
    let zero = single.replace(r#""value":"5""#, r#""value":"99996""#);
    let [failed, absent] =
        [AX_B01[1], AX_B01[2]].map(|name| orders::preview(name, zero.as_bytes()));
    let report = failed.explain_change(&absent, 64_000).unwrap();
    let summary = report.split_once("原始规范与实现").unwrap().0;
    assert!(summary.contains("数学结果 199992") && summary.contains("仅列候选的实际查找"));
    assert!(summary.contains(r#"缺行 · "order_id" = "b"（expression/body/then/none）"#));
    assert!(!summary.contains("实际 0") && !summary.contains("实现修正"));
    assert!(summary.contains("候选仍有 1 项违反"));
}

#[test]
fn different_sources_branches_or_operands_do_not_identify_a_direct_arithmetic_repair() {
    let [_, over] = inputs::boundary_orders();
    let w = over.as_bytes();
    let [good, failed, filtered] = AX_B01.map(|name| orders::preview(name, w));
    let branched = partial::partial(false, w);
    let nested_fault = partial::partial(true, w);

    // 同位置、同键、仍在加法越界，但两个操作数都是小计。
    let budget = limits().obligations.ir_json;
    let mut ir = json::parse(failed.document().canonical_bytes(), budget).unwrap();
    let map = member_mut(order_node(&mut ir, "map"), "definition");
    let amount = member_mut(&mut array_mut(member_mut(map, "fields"))[0], "expression");
    let values = array_mut(member_mut(amount, "values"));
    *member_mut(&mut values[0], "field") = Value::String("subtotal_cents".into());
    rebind_map(&mut ir);
    let doc = normalize_document(&encoded(&ir), budget).unwrap();
    let twice =
        preview_verification(doc.canonical_bytes(), w, &generator(), None, limits()).unwrap();
    for (fault, candidate) in [
        (&failed, &filtered),
        (&failed, &branched),
        (&nested_fault, &good),
        (&twice, &good),
    ] {
        assert!(
            candidate
                .pending_targets()
                .all(|(_, t)| t.replay.observation.outcome() == ReplayOutcome::TargetNotViolated)
        );
        let report = fault.explain_change(candidate, 64_000).unwrap();
        assert!(report.contains("program-fault") && report.contains("范围见证"));
        assert!(report.contains("归因未确定") && !report.contains("实现修正"));
        assert!(!report.contains("消除了映射越界") && !report.contains("原本未触发"));
    }
    let report = failed.explain_change(&nested_fault, 64_000).unwrap();
    assert_eq!(report.matches("范围见证来自观察").count(), 2);
    assert!(report.contains("候选仍有 3 项违反") && report.contains("归因未确定"));
    assert!(!report.contains("实现修正") && !report.contains("部分修正"));
}

#[test]
fn changed_contract_rejected_input_and_nonpublic_data_do_not_supply_a_repair() {
    let [limit, over] = inputs::boundary_orders();
    let w = over.as_bytes();
    let [failed, good] = [AX_B01[1], AX_B01[0]].map(|name| orders::preview(name, w));
    assert!(matches!(
        failed.explain_change(&orders::preview(AX_B01[0], limit.as_bytes()), 64_000),
        Err(ExplanationError::Binding("comparison world"))
    ));
    let budget = limits().obligations.ir_json;
    let mut ir = json::parse(good.document().canonical_bytes(), budget).unwrap();
    array_mut(member_mut(&mut ir, "contracts"))
        .retain(|c| text(get(c, "definition"), "role") != "assume");
    let changed = normalize_document(&encoded(&ir), budget).unwrap();
    let relaxed =
        preview_verification(changed.canonical_bytes(), w, &generator(), None, limits()).unwrap();
    let report = failed.explain_change(&relaxed, 64_000).unwrap();
    assert!(report.contains("前提有变化") && report.contains("归因未确定"));
    assert!(!report.contains("实现修正") && !report.contains("候选按减法计算"));

    let rejected = over.replace(r#""value":"99996""#, r#""value":"4""#);
    let [a, b] = [AX_B01[1], AX_B01[0]].map(|v| orders::preview(v, rejected.as_bytes()));
    assert!(
        a.pending_targets()
            .chain(b.pending_targets())
            .all(|(_, t)| t.replay.observation.outcome() == ReplayOutcome::PreRejected)
    );
    let report = a.explain_change(&b, 64_000).unwrap();
    assert!(
        report.contains("归因未确定")
            && !report.contains("实现修正")
            && !report.contains("范围见证")
    );

    let doc = crate::replay::tests::with_sensitive_declaration(good.document());
    let hidden =
        preview_verification(doc.canonical_bytes(), w, &generator(), None, limits()).unwrap();
    for (a, b) in [(&failed, &hidden), (&hidden, &failed)] {
        let report = a.explain_change(b, 64_000).unwrap();
        assert!(report.contains("含非公开字段") && report.contains("归因未确定"));
        for secret in [
            "100001",
            "99991",
            "范围见证",
            "净额",
            "行键",
            "net_cents",
            "实际 ",
        ] {
            assert!(!report.contains(secret), "{secret}");
        }
        for (_, t) in a.pending_targets().chain(b.pending_targets()) {
            assert!(!report.contains(t.replay.observation.artifact_digest()));
        }
    }
}

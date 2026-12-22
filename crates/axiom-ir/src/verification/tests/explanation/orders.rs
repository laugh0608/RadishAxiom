//! 只用于 AX-B01 的公开手算样本。通用 explain 不展开调用方的输入或输出表。
use super::*;
use crate::replay::{array, tests::computed_net_orders};

pub(super) const INTRO: &str = "# RadishAxiom 怎样发现订单算错或丢失\n\n\
    我们正在开发一门供 AI 编写程序的语言，以及检查程序是否遵守规则的工具。这次用 Rust 检查工具在同一张虚构订单表上运行三个示例程序，看看它能否发现两种错误。一个程序把折扣加到了小计上，另一个漏掉了净额为零的订单。\n\n\
    **检查规则**　金额单位为分。折扣不能超过小计。已结算订单的净额应为小计减折扣，即使是 0 也要列出。未结算订单应当省略。\n\n\
    **怎样看表**　小计和折扣取自原始订单。“规则要求”列按上面的规则手算。“程序输出”列用同一程序和输入再运行一次，按订单号读取输出。加粗处是差异，逐行诊断只定位首处错误。\n\n\
    **结论范围**　这次检查只能说明程序在这三笔订单上的表现，不能证明它对所有输入都正确。每个程序有 4 项结构检查材料和 9 项本机观察，仍缺 9 项实际后端结果。没有运行 Go 独立检查器。\n\n";

pub(super) fn summary(p: &VerificationPreview<'_>) -> String {
    assert!(p.public_fields(), "nonpublic preview");
    let (_, PreviewStep::Solve(target)) = p.step(guarantee(p.obligations())).unwrap() else {
        panic!("expected the order guarantee")
    };
    let focus = &target.replay;
    let (outcome, amounts) = computed_net_orders(p.document(), p.obligations(), p.world_bytes());
    assert_eq!(outcome, focus.observation.outcome());
    let mut page = String::new();
    match (outcome, &focus.diagnosis) {
        (ReplayOutcome::TargetNotViolated, RowDiagnosis::NotApplicable) => {
            page.push_str("**本次未发现违反订单规则的情况。**\n\n");
        }
        (ReplayOutcome::TargetViolated, RowDiagnosis::Explained(row)) => {
            assert_eq!(row.obligation, guarantee(p.obligations()));
            let key = &row.key;
            match &row.issue {
                RowIssue::UnexpectedRow => {
                    assert_eq!(row.path, ["expression", "body", "else", "some"]);
                    assert!(amounts.contains_key(key));
                    assert!(focus.excluded_by_filter.is_none());
                    writeln!(
                        page,
                        "**多出订单。** 未结算的订单 `{key}` 应当省略，程序却列出了该行。\n"
                    )
                    .unwrap();
                }
                RowIssue::ValueMismatch {
                    expected, actual, ..
                } => {
                    assert_eq!(amounts[key], actual.as_str());
                    writeln!(
                        page,
                        "**净额算错。** 首处差异在订单 `{key}`，应为 {} 分，程序给出 {} 分。\n",
                        expected.as_str(),
                        actual.as_str()
                    )
                    .unwrap();
                }
                RowIssue::MissingRow => {
                    assert!(!amounts.contains_key(key));
                    assert!(focus.excluded_by_filter.is_some());
                    let coverage = p
                        .pending_targets()
                        .filter(|(o, _)| o.kind() == ObligationKind::RowCoverage);
                    let mut checks = 0;
                    for (_, t) in coverage {
                        checks += 1;
                        assert_eq!(
                            t.replay.observation.outcome(),
                            ReplayOutcome::TargetNotViolated
                        );
                        assert_eq!(t.replay.reason, Some("双向键匹配均成立"));
                    }
                    assert_eq!(checks, 2);
                    writeln!(page, "**漏掉订单。** 筛选时排除了应保留的订单 `{key}`。两项行覆盖检查只核对程序实际选中的行和键，所以都没报错。要求保留这笔订单的是业务规则。\n").unwrap();
                }
                _ => panic!("unexpected order difference"),
            }
        }
        _ => panic!("unexpected order outcome or unavailable diagnosis"),
    }
    write_table(&mut page, p.world_bytes(), amounts, outcome);
    page
}

fn write_table(
    page: &mut String,
    world: &[u8],
    mut amounts: std::collections::BTreeMap<String, String>,
    outcome: ReplayOutcome,
) {
    let mut differs = false;
    page.push_str("| 订单 | 状态 | 小计 | 折扣 | 规则要求 | 程序输出 |\n| --- | --- | ---: | ---: | ---: | ---: |\n");
    let orders = hand_table(world, "orders");
    for row in array(get(&orders, "rows")) {
        let [discount, id, state, subtotal] = array(get(row, "fields")) else {
            panic!("unexpected order fields")
        };
        assert_eq!(
            [discount, id, state, subtotal].map(|f| text(f, "name")),
            ["discount_cents", "order_id", "state", "subtotal_cents"]
        );
        let key = text(get(id, "value"), "value");
        assert!(key.bytes().all(|b| b.is_ascii_alphanumeric()));
        let subtotal = text(get(subtotal, "value"), "value");
        let discount = text(get(discount, "value"), "value");
        // AX-B01 金额范围为 0..=100000。手算规则只用于预期栏，不能补写输出。
        let (state, expected) = match text(get(state, "value"), "member") {
            "settled" => (
                "已结算",
                Some(
                    (subtotal.parse::<i64>().unwrap() - discount.parse::<i64>().unwrap())
                        .to_string(),
                ),
            ),
            "pending" => ("未结算", None),
            _ => panic!("unexpected order state"),
        };
        let actual = amounts.remove(key);
        let emphasis = if actual == expected {
            ""
        } else {
            differs = true;
            "**"
        };
        let expected = expected.as_deref().unwrap_or("不列出");
        let shown = actual.as_deref().unwrap_or("未列出");
        writeln!(
            page,
            "| `{key}` | {state} | {subtotal} | {discount} | {expected} | {emphasis}{shown}{emphasis} |"
        )
        .unwrap();
    }
    assert!(amounts.is_empty(), "output key without an input order");
    assert_eq!(differs, outcome == ReplayOutcome::TargetViolated);
}

pub(super) fn check_case(name: &str, page: &str) {
    let (finding, a, b) = match name {
        "ax-b01-correct" => ("本次未发现违反订单规则", "0", "15"),
        "ax-b01-wrong-add" => ("净额算错", "**20**", "**25**"),
        "ax-b01-wrong-drop-zero" => ("漏掉订单", "**未列出**", "15"),
        _ => panic!("unknown order sample"),
    };
    assert!(page.starts_with(&format!("**{finding}")));
    assert!(page.contains(&format!("| `a` | 已结算 | 10 | 10 | 0 | {a} |")));
    assert!(page.contains(&format!("| `b` | 已结算 | 20 | 5 | 15 | {b} |")));
    assert!(page.contains("| `c` | 未结算 | 8 | 0 | 不列出 | 未列出 |"));
}

#[test]
fn table_uses_changed_input_and_recomputed_output() {
    let (d, _, world) = hand(AX_B01[1]);
    let changed = String::from_utf8(selected(&world, &[1]))
        .unwrap()
        .replace(r#""value":"b""#, r#""value":"x""#)
        .replace(r#""value":"5""#, r#""value":"6""#);
    let p = preview_verification(
        d.canonical_bytes(),
        changed.as_bytes(),
        &generator(),
        None,
        limits(),
    )
    .unwrap();
    let page = summary(&p);
    assert!(page.contains("订单 `x`，应为 14 分，程序给出 26 分"));
    assert!(page.contains("| `x` | 已结算 | 20 | 6 | 14 | **26** |"));
    assert_eq!(page.matches("| `").count(), 1);
    let fixed = preview(AX_B01[0], changed.as_bytes());
    let change = p.explain_change(&fixed, 64_000).unwrap();
    assert!(change.contains(r#""order_id" = "x" 的 "net_cents" 从 26 恢复为 14"#));
}

#[test]
#[should_panic(expected = "nonpublic preview")]
fn nonpublic_input_is_refused_before_reading_either_table() {
    let (d, _, w) = hand("stock-value-sensitive");
    let p = preview_verification(d.canonical_bytes(), &w, &generator(), None, limits()).unwrap();
    summary(&p);
}

pub(super) fn preview<'a>(name: &str, world: &'a [u8]) -> VerificationPreview<'a> {
    let (doc, set, _) = hand(name);
    let p =
        preview_verification(doc.canonical_bytes(), world, &generator(), None, limits()).unwrap();
    assert_eq!(p.obligations().canonical_bytes(), set.canonical_bytes());
    assert_eq!(p.steps().len(), 13);
    assert_eq!(p.pending_targets().count(), 9);
    assert!(p.pending_targets().all(|(_, t)| t.request.is_none()));
    p
}

#[test]
fn order_repairs_on_the_same_input() {
    let [correct, add, drop_zero] = AX_B01;
    let (_, _, world) = hand(correct);
    let b = selected(&world, &[1]);
    eprintln!(
        "# AX-B01 合成订单修正对照\n\n金额单位为分。已结算订单须保留，净额为小计减折扣，未结算订单应省略。两侧输出各用本侧程序再运行一次，逐行诊断只定位首处差异。结论仅限本次输入。\n"
    );
    for (input, label) in [(&world, "原始三行"), (&b, "只保留 b")] {
        let fixed = preview(correct, input);
        let after = summary(&fixed);
        assert!(after.contains("| `b` | 已结算 | 20 | 5 | 15 | 15 |"));
        if input == &world {
            check_case(correct, &after);
        } else {
            assert_eq!(after.matches("| `").count(), 1);
        }
        for name in [add, drop_zero] {
            let original = preview(name, input);
            let before = summary(&original);
            if input == &world {
                check_case(name, &before);
            } else {
                assert_eq!(before.matches("| `").count(), 1);
                assert!(before.contains(if name == add {
                    "| `b` | 已结算 | 20 | 5 | 15 | **25** |"
                } else {
                    "| `b` | 已结算 | 20 | 5 | 15 | 15 |"
                }));
            }
            let report = original.explain_change(&fixed, 64_000).unwrap();
            eprintln!(
                "## {label} · {name} → {correct}\n\n### 原程序\n{before}\n### 修正候选\n{after}\n```text\n{report}```\n"
            );
            let triggered = name == add || input == &world;
            assert_eq!(report.contains("实现修正"), triggered, "{label} · {name}");
            assert_eq!(report.contains("原本未触发"), !triggered);
            assert_eq!(report.contains("归因未确定"), !triggered);
            for phrase in [
                "前提未变",
                "保证未变",
                "节点或输出绑定有变化",
                "接口未变",
                "类型及字段标签未变",
                "仅限本次输入",
                "未取得实际后端结果",
                "未提供本次实际 Evidence 和同摘要回执",
            ] {
                assert!(report.contains(phrase), "{phrase}");
            }
            if name == add {
                let difference = if input == &world {
                    r#""order_id" = "a" 的 "net_cents" 从 20 恢复为 0"#
                } else {
                    r#""order_id" = "b" 的 "net_cents" 从 25 恢复为 15"#
                };
                assert!(report.contains(difference));
            } else if triggered {
                assert!(report.contains(r#""order_id" = "a" 的行已恢复"#));
                assert!(report.contains(r#"符合原减法等式，"net_cents" 为 0。"#));
                assert!(report.contains("未选中该行") && !report.contains("实际为"));
            } else {
                assert!(!report.contains("缺少该键") && !report.contains("已恢复"));
            }
            assert_eq!(report.matches("双向键匹配均成立").count(), 4);
            assert_eq!(report.matches("9 项缺少实际后端结果").count(), 2);
            assert_eq!(report.matches("具体输入独立复核 0/9").count(), 2);
            assert_eq!(
                report
                    .matches("依赖 backend-attestation 的声明 0/12")
                    .count(),
                2
            );
            assert_eq!(report.matches("独立规则或证书验证 0/12").count(), 2);
            assert!(report.contains(&raw_digest(input)));
            assert!(!report.contains("候选仍有"));
            assert_eq!(
                report,
                original.explain_change(&fixed, report.len()).unwrap()
            );
            assert!(matches!(
                original.explain_change(&fixed, report.len() - 1),
                Err(ExplanationError::OutputLimit)
            ));
            check_targets(&report, &original, &fixed, triggered, false);
        }
    }
}

pub(super) fn check_targets(
    report: &str,
    original: &VerificationPreview<'_>,
    candidate: &VerificationPreview<'_>,
    triggered: bool,
    still_violated: bool,
) {
    assert_ne!(
        guarantee(original.obligations()),
        guarantee(candidate.obligations())
    );
    let details = report.split_once("原始义务与观察").unwrap().1;
    let (old, new) = details.split_once("候选规范与实现").unwrap();
    for (p, section, failed) in [(original, old, triggered), (candidate, new, still_violated)] {
        assert!(report.contains(p.obligations().artifact_digest()));
        check_section(p, section);
        for (o, t) in p.pending_targets() {
            let expected = if failed && o.kind() == ObligationKind::ContractGuarantee {
                ReplayOutcome::TargetViolated
            } else {
                ReplayOutcome::TargetNotViolated
            };
            assert_eq!(t.replay.observation.outcome(), expected);
        }
    }
}

pub(super) fn check_section(p: &VerificationPreview<'_>, section: &str) {
    let observed = p.pending_targets().count();
    assert!(section.contains(&format!(
        "4 项结构材料，{observed} 项具体观察，{observed} 项缺少实际后端结果"
    )));
    assert!(section.contains(&format!("具体输入独立复核 0/{observed}")));
    for (o, _) in p.steps() {
        assert!(section.contains(o.id()));
    }
    for (_, t) in p.pending_targets() {
        assert!(section.contains(t.replay.observation.artifact_digest()));
    }
}

#[test]
fn other_failures_are_identified_even_when_the_original_row_diagnosis_disappears() {
    let [_, add, drop_zero] = AX_B01;
    let (_, _, world) = hand(drop_zero);
    // b 的加法结果超出声明范围，全图失败。a 的缺行诊断消失不表示候选已经修好。
    let overflow = std::str::from_utf8(&world)
        .unwrap()
        .replace(r#""value":"20""#, r#""value":"100000""#);
    let original = preview(drop_zero, overflow.as_bytes());
    let faulty = preview(add, overflow.as_bytes());
    let report = original.explain_change(&faulty, 64_000).unwrap();
    assert!(report.contains("归因未确定") && !report.contains("实现修正"));
    assert!(!report.contains("部分修正"));
    let (_, candidate) = report.split_once("候选义务与观察").unwrap();
    assert!(candidate.contains("program-fault"));
    let mut failures = Vec::new();
    for (o, t) in faulty.pending_targets() {
        if t.replay.observation.outcome() == ReplayOutcome::TargetViolated {
            failures.push(o.kind());
            assert!(candidate.contains(&format!(
                "{} {}  本次输入违反目标",
                o.id(),
                o.kind().as_str()
            )));
            assert!(candidate.contains(t.replay.observation.artifact_digest()));
        }
    }
    assert!(failures.contains(&ObligationKind::NumericRange));
    assert!(failures.contains(&ObligationKind::Totality));
    assert!(failures.contains(&ObligationKind::ContractGuarantee));
    assert!(report.contains(&format!("候选仍有 {} 项违反", failures.len())));
    assert!(candidate.contains("关系检查不适用"));
}

#[test]
fn mismatched_inputs_are_rejected_and_swapping_failures_does_not_repair_that_key() {
    let [correct, add, drop_zero] = AX_B01;
    let (_, _, w) = hand(correct);
    let b = selected(&w, &[1]);
    let fixed_b = preview(correct, &b);
    let original = preview(add, &w);
    let missing = preview(drop_zero, &w);
    for (before, after, a, b, repaired) in [
        (
            &original,
            &missing,
            r#"新增缺行 · "order_id" = "a" 原始有行，"net_cents" 应为 0，原始为 20，候选未列出该行"#,
            r#"部分修正 · "order_id" = "b" 的 "net_cents" 从 25 恢复为 15"#,
            1,
        ),
        (
            &missing,
            &original,
            r#"仅恢复行 · "order_id" = "a" 原先缺行，候选已列出该行，但 "net_cents" 应为 0，候选为 20"#,
            r#"新增错误 · "order_id" = "b" 的 "net_cents" 应为 15，原始为 15，候选为 25"#,
            0,
        ),
    ] {
        assert!(matches!(
            before.explain_change(&fixed_b, 64_000),
            Err(ExplanationError::Binding("comparison world"))
        ));
        let report = before.explain_change(after, 64_000).unwrap();
        assert!(report.contains("候选仍有 1 项违反"));
        assert!(report.contains("缺少该键对应的行") && report.contains("应为 0，实际为 20"));
        assert!(report.contains("候选仍违反该保证") && !report.contains("实现修正"));
        assert!(report.contains(a) && report.contains(b));
        assert!(!report.contains(r#"部分修正 · "order_id" = "a""#));
        assert_eq!(report.matches("部分修正").count(), repaired);
        check_targets(&report, before, after, true, true);
    }
}

#[test]
fn changing_the_scope_or_leaving_another_guarantee_false_blocks_attribution() {
    let [correct, add, _] = AX_B01;
    let (doc, _, w) = hand(correct);
    let original = preview(add, &w);
    let budget = limits().obligations.ir_json;
    for (change, expected) in [
        ("assume", "前提有变化"),
        ("guarantee", "保证有变化"),
        ("extra-output", "接口有变化"),
        ("extra-guarantee", "候选仍有 1 项违反"),
    ] {
        let mut ir = json::parse(doc.canonical_bytes(), budget).unwrap();
        match change {
            "extra-output" => {
                let ports = array_mut(member_mut(&mut ir, "outputs"));
                let mut extra = json::parse(&encoded(&ports[0]), budget).unwrap();
                *member_mut(&mut extra, "name") = Value::String("extra".into());
                ports.push(extra);
            }
            "extra-guarantee" => {
                let (two, _, _) = hand("two-guarantees");
                let mut pair = json::parse(two.canonical_bytes(), budget).unwrap();
                let extra = array_mut(member_mut(&mut pair, "contracts"))
                    .drain(..)
                    .find(|c| {
                        matches!(
                            get(get(get(c, "definition"), "expression"), "value"),
                            Value::Bool(false)
                        )
                    })
                    .unwrap();
                array_mut(member_mut(&mut ir, "contracts")).push(extra);
            }
            role => {
                array_mut(member_mut(&mut ir, "contracts"))
                    .retain(|c| text(get(c, "definition"), "role") != role);
            }
        };
        let changed = normalize_document(&encoded(&ir), budget).unwrap();
        let p = preview_verification(changed.canonical_bytes(), &w, &generator(), None, limits())
            .unwrap();
        let report = original.explain_change(&p, 64_000).unwrap();
        assert!(report.contains(expected), "{change}");
        assert!(report.contains("归因未确定") && !report.contains("实现修正"));
        assert!(!report.contains("部分修正"));
        if change == "extra-guarantee" {
            let (_, details) = report.split_once("候选义务与观察").unwrap();
            assert!(details.contains("contract-guarantee  本次输入违反目标"));
            assert!(details.contains("contract-guarantee  本次输入未违反目标"));
        }
    }
}

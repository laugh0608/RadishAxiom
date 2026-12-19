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
}

#[test]
#[should_panic(expected = "nonpublic preview")]
fn nonpublic_input_is_refused_before_reading_either_table() {
    let (d, _, w) = hand("stock-value-sensitive");
    let p = preview_verification(d.canonical_bytes(), &w, &generator(), None, limits()).unwrap();
    summary(&p);
}

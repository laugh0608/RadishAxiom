use super::*;

const CORRECT: &str = "tests/fixtures/v0.2/migrated/ax-b01-correct.jcs";
const DROP: &str = "tests/fixtures/v0.2/migrated/ax-b01-wrong-drop-zero.jcs";

fn review(args: &[&str]) -> Result<String, String> {
    run(&args.iter().map(OsString::from).collect::<Vec<_>>())
}

#[test]
fn from_files_to_inventory_and_same_input_comparison() {
    let inventory = review(&["inspect", CORRECT]).unwrap();
    assert!(inventory.contains("义务数量  13\n"));
    assert!(inventory.contains("/definition/expression/body/then/some/right "));
    let report = review(&[
        "compare",
        DROP,
        CORRECT,
        "examples/offline_review/orders-b.world.jcs",
    ])
    .unwrap();
    assert!(report.contains("原本未触发") && !report.contains("实现修正"));
    assert_eq!(report.matches("9 项缺少实际后端结果").count(), 2);
}

#[test]
fn inspect_only_follows_an_exact_id_from_this_inventory() {
    let listing = review(&["inspect", DROP]).unwrap();
    let line = listing
        .lines()
        .find(|line| line.contains(" contract-guarantee "))
        .unwrap();
    let target = line.split_whitespace().nth(2).unwrap();
    let report = review(&["inspect", DROP, "--target", target]).unwrap();
    assert!(report.contains(line));
    assert!(report.contains("then/none  literal_bool false"));
    assert!(report.contains("/nodes/2/definition/predicate/values/1  not"));
    assert!(!report.contains("本次输入违反目标"));
    for (file, id) in [(DROP, &target[..15]), (CORRECT, target)] {
        assert!(
            review(&["inspect", file, "--target", id])
                .unwrap_err()
                .contains("完整义务 ID")
        );
    }
}

#[test]
fn reject_before_opening_world_for_invalid_rules_or_missing_labels() {
    let check = |rules: &[&str]| {
        let mut args = vec!["compare"];
        args.extend_from_slice(rules);
        args.extend([DROP, CORRECT, "absent.world"]);
        review(&args).unwrap_err()
    };
    let rule = ["--require-sensitive", "orders", "order_id"];
    assert!(check(&rule).contains("敏感字段漏标"));
    assert!(check(&rule.repeat(2)).contains("duplicate field"));
    assert!(check(&rule.repeat(MAX_RULES + 1)).contains("超限"));
    assert!(check(&["--unknown", "orders", "order_id"]).contains("用法"));
}

#[test]
fn order_batch_keeps_untriggered_failure_separate_from_backend_results() {
    let report = review(&["batch", "examples/offline_review/orders-b.world.jcs", DROP]).unwrap();
    assert!(report.contains("wrong-drop-zero · 13 项义务，4 项结构材料，9 份请求"));
    assert!(report.contains("未违反 9，违反 0，输入拒绝 0，前提拒绝 0"));
    assert!(report.contains("backend_result=missing"));
    assert!(report.contains("仍缺 9 项实际后端结果"));
    assert!(!report.contains("target-violated"));
}

#[test]
fn batch_checks_all_inputs_before_opening_world() {
    let other = "tests/fixtures/v0.2/migrated/ax-b04-correct.jcs";
    for (last, reason) in [(other, "候选 2 不支持"), (CORRECT, "候选 2 重复")] {
        let error = review(&["batch", "absent.world", CORRECT, last]).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }
    let error = review(&["batch", "absent.world", DROP, "--check", "summary"]).unwrap_err();
    assert!(error.contains("用法"));
}

#[test]
fn report_budget_is_bytes_and_never_splits_a_codepoint() {
    let mut report = Report("a".repeat(limits::REPORT - 3));
    assert!(report.write_str("订单").is_err());
    report.write_str("行").unwrap();
    assert_eq!(report.0.len(), limits::REPORT);
    assert!(report.write_str("\n").is_err());
}

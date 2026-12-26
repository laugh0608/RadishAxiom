use super::*;

#[test]
fn rejects_either_stale_source_even_after_a_cosmetic_edit() {
    let shifted = format!("// 原件移位\n{GREET}");
    let a = text(GREET);
    let b = text(&shifted);
    assert!(a.same_candidate(&b));
    for (left, right) in [(&shifted[..], &shifted[..]), (GREET, GREET)] {
        assert_eq!(
            report(&a, left, &b, right).unwrap_err(),
            "来源已变化，请重新检查纯文本程序"
        );
    }
    let output = report(&a, GREET, &b, &shifted).unwrap();
    assert_eq!(output.lines().count(), 3);
    assert!(output.contains(a.source_digest()));
    assert!(output.contains(b.source_digest()));
}

fn program(expr: &str) -> String {
    format!(
        r#"fn copy(item: Text) -> Text effects [] {{ return item }}
fn main() -> Text effects []
ensures result == "VALUE_ONLY"
{{
    let left = "VALUE_ONLY"
    let right = "VALUE_ONLY"
    return {expr}
}}
"#
    )
}

fn compare_calls(before: &str, after: &str) -> String {
    report(&text(before), before, &text(after), after).unwrap()
}

#[test]
fn same_values_moved_lines_and_renumbered_function_use_each_sources_sites() {
    let old = program("copy(left)");
    let prefix = "fn extra(x: Text) -> Text effects [] { return x }\n// 仅移动定义\n";
    let new = format!("{prefix}{}", program("copy(right)")).replace('\n', "\r\n");
    let out = compare_calls(&old, &new);
    assert!(out.contains("main → return → copy  调用 7:12 → 9:12  定义 1:1 → 3:1"));
    assert!(out.contains("#1 item  局部 left → 局部 right（变化）"));
    assert!(!out.contains("VALUE_ONLY"));
    let back = compare_calls(&new, &old);
    assert!(back.contains("调用 9:12 → 7:12  定义 3:1 → 1:1"));
    assert!(back.contains("局部 right → 局部 left（变化）"));
}

#[test]
fn literal_changes_are_detected_after_decoding_but_values_stay_hidden() {
    let old = program(r#"copy("VALUE_ONLY")"#);
    let equivalent = program(r#"copy("\u0056ALUE_ONLY")"#);
    assert_eq!(compare_calls(&old, &equivalent).lines().count(), 3);
    let new = program(r#"copy("OTHER_VALUE") // PRIVATE_COMMENT"#);
    let out = compare_calls(&old, &new);
    assert!(out.contains("#1 item  字面量 → 字面量（变化）"));
    for hidden in ["VALUE_ONLY", "OTHER_VALUE", "PRIVATE_COMMENT"] {
        assert!(!out.contains(hidden));
    }
}

#[test]
fn renamed_targets_parameters_and_reordered_locals_are_not_assumed_aligned() {
    let old = program("copy(left)");
    for other in [
        old.replace("copy", "echo"),
        old.replace("item", "param"),
        old.replace("left", "renamed"),
        old.replace("let left", "let temp")
            .replace("let right", "let left")
            .replace("let temp", "let right"),
    ] {
        let out = compare_calls(&old, &other);
        assert!(out.ends_with("无法对应  原调用 7:12\n无法对应  新调用 7:12\n"));
        assert!(!out.contains("#1"));
    }
}

#[test]
fn multiple_nested_compound_and_absent_calls_keep_only_their_own_sites() {
    let old = program("copy(left)");
    for (expr, locations) in [
        (
            "copy(left) + copy(right)",
            "无法对应  新调用 7:12\n无法对应  新调用 7:25\n",
        ),
        (
            "copy(copy(right))",
            "无法对应  新调用 7:12\n无法对应  新调用 7:17\n",
        ),
        ("copy(left + right)", "无法对应  新调用 7:12\n"),
        ("right", ""),
    ] {
        let out = compare_calls(&old, &program(expr));
        assert!(
            out.ends_with(&format!("无法对应  原调用 7:12\n{locations}")),
            "{out}"
        );
        assert!(!out.contains("#1"));
    }
    let inserted = compare_calls(&program("right"), &old);
    assert!(inserted.ends_with("无法对应  新调用 7:12\n"));
    assert!(!inserted.contains("原调用"));
}

#[test]
fn unchanged_read_cannot_certify_its_initializer() {
    let old = program("copy(left)");
    let new = old.replace("let left = \"VALUE_ONLY\"", "let left = \"OTHER\"");
    let diff = text(&old).compare(&old, &text(&new), &new).unwrap();
    assert!(diff.implementation_changed && diff.old_meets_old && !diff.new_meets_old);
    let output = compare_calls(&old, &new);
    assert_eq!(output.lines().count(), 3);
    assert!(output.contains("不追踪局部初值"));
}

#[test]
fn repeated_long_signature_refuses_an_oversized_report_without_a_prefix() {
    // 合法输入中的长形参只声明一次，逐调用展开可能放大输出。
    let calls = (0..60)
        .map(|i| format!("    let v{i} = copy(left)\n"))
        .collect::<String>();
    let old = program("left")
        .replace("item", &"x".repeat(1200))
        .replace("    return left", &format!("{calls}    return left"));
    let new = old.replace("copy(left)", "copy(right)");
    assert_eq!(
        report(&text(&old), &old, &text(&new), &new).unwrap_err(),
        "实参对照超过 64 KiB"
    );
}

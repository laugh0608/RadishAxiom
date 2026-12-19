//! 对照同一 IR 的多份直接输入。按目标逐项核对观察，不将缩减前后的差异计作修正。
use super::*;

pub(super) fn target_section<'a>(report: &'a str, target: &str) -> &'a str {
    report
        .split_once(&format!("目标 {target}"))
        .unwrap()
        .1
        .split("\n\n")
        .next()
        .unwrap()
}

pub(super) fn check_series(report: &str, previews: &[&VerificationPreview<'_>]) {
    let p = previews[0];
    let count = p.pending_targets().count();
    let proofs = p
        .steps()
        .filter(|(t, _)| t.kind().expectation() == "prove")
        .count();
    for pin in [
        p.document().document_id(),
        p.obligations().ir_artifact(),
        p.obligations().artifact_digest(),
        p.generator.source_digest(),
        &format!("共 {} 项义务，仍缺 {count} 项实际后端结果", p.steps().len()),
        &format!("具体输入独立复核 0/{count}"),
        &format!("依赖 backend-attestation 的声明 0/{proofs}"),
        &format!("独立规则或证书验证 0/{proofs}"),
    ] {
        assert!(report.contains(pin), "{pin}");
    }
    for (i, preview) in previews.iter().enumerate() {
        assert!(report.contains(&format!(
            "输入 {} · {}",
            i + 1,
            raw_digest(preview.world_bytes())
        )));
        for (o, step) in preview.steps() {
            assert!(report.contains(o.id()));
            match step {
                PreviewStep::Solve(t) => {
                    let section = target_section(report, o.id());
                    let line = section
                        .lines()
                        .find(|l| l.starts_with(&format!("  输入 {} · ", i + 1)))
                        .unwrap();
                    assert!(
                        line.contains(t.replay.observation.artifact_digest()),
                        "{line}"
                    );
                    if o.kind() == ObligationKind::NumericRange {
                        let result = json::parse(
                            t.replay.observation.result_bytes(),
                            limits().obligations.ir_json,
                        )
                        .unwrap();
                        if text(&result, "kind") == "target-not-violated" {
                            let n = text(get(&result, "observation"), "instances");
                            assert!(line.contains(&format!("到达该表达式 {n} 次")), "{line}");
                            assert_eq!(line.contains("本次未执行"), n == "0");
                        } else {
                            assert!(!line.contains("到达该表达式"));
                        }
                    }
                }
                PreviewStep::IrStructure => {
                    assert!(report.contains(preview.obligations().ir_artifact()))
                }
                PreviewStep::EmptyEffects(record) => {
                    assert!(report.contains(record.artifact_digest()))
                }
                PreviewStep::FieldOrigin(record) => {
                    assert!(report.contains(record.artifact_digest()))
                }
            }
        }
    }
    assert_eq!(
        report.matches(" · 观察 sha256:").count(),
        count * previews.len()
    );
    assert!(!report.contains("实现修正") && !report.contains("保证削弱"));
}

#[test]
fn drop_zero_and_wrong_add_keep_their_own_keys_values_and_observations() {
    let (_, _, world) = hand(AX_B01[0]);
    let a = selected(&world, &[0]);
    let b = selected(&world, &[1]);
    for name in AX_B01 {
        let [all, first, other] = [&world, &a, &b].map(|w| orders::preview(name, w));
        let report = all
            .explain_input_changes(&[&first, &other], 64_000)
            .unwrap();
        check_series(&report, &[&all, &first, &other]);
        let section = target_section(&report, guarantee(all.obligations()));
        let (both, tail) = section.split_once("  输入 2 ·").unwrap();
        let (only_a, only_b) = tail.split_once("  输入 3 ·").unwrap();
        assert!(both.contains(r#"按要求省略 · "order_id" = "c""#));
        assert!(only_a.contains(r#""b" 已不在本次输入表 "orders" 中"#));
        assert!(only_b.contains(r#""a" 已不在本次输入表 "orders" 中"#));
        assert_eq!(only_a.contains("首处诊断与上次相同"), name != AX_B01[0]);
        assert_eq!(only_b.contains("首处诊断与上次不同"), name == AX_B01[1]);
        if name == AX_B01[2] {
            assert!(both.contains(r#"缺行 · "order_id" = "a""#));
            assert!(only_a.contains(r#"仍缺行 · "order_id" = "a""#));
            assert!(only_a.contains(r#"predicate 未选中 "order_id" = "a""#));
            assert!(!only_b.contains("未选中"));
            assert!(!only_a.contains("实际 0"));
            assert!(only_b.contains("本次未检查该键，上次缺行"));
            assert!(only_b.contains("本次输入未违反目标"));
        } else {
            let actual = if name == AX_B01[1] { 20 } else { 0 };
            let amount = format!(r#""a" 的 "net_cents" 要求 0，实际 {actual}（"#);
            assert!(both.contains(&amount) && only_a.contains(&amount));
        }
        let actual = if name == AX_B01[1] { 25 } else { 15 };
        let amount = format!(r#""b" 的 "net_cents" 要求 15，实际 {actual}（"#);
        assert!(both.contains(&amount) && only_b.contains(&amount));
        assert!(matches!(
            all.explain_change(&other, 64_000),
            Err(ExplanationError::Binding("comparison world"))
        ));
        assert_eq!(
            all.explain_input_changes(&[&first, &other], report.len())
                .unwrap(),
            report
        );
        assert!(matches!(
            all.explain_input_changes(&[&first, &other], report.len() - 1),
            Err(ExplanationError::OutputLimit)
        ));
    }
}

#[test]
fn changed_program_or_generator_cannot_be_counted_as_another_input() {
    let (doc, _, world) = hand(AX_B01[0]);
    let a = selected(&world, &[0]);
    let p = orders::preview(AX_B01[0], &world);
    let first = orders::preview(AX_B01[0], &a);
    for changed in [orders::preview(AX_B01[1], &world), pending_only(&a)] {
        assert!(matches!(
            p.explain_input_changes(&[&first, &changed], 64_000),
            Err(ExplanationError::Binding("input comparison IR / P2"))
        ));
    }
    let g = GeneratorIdentity::new(&format!("sha256:{}", "f".repeat(64))).unwrap();
    let foreign = preview_verification(doc.canonical_bytes(), &a, &g, None, limits()).unwrap();
    assert!(matches!(
        p.explain_input_changes(&[&first, &foreign], 64_000),
        Err(ExplanationError::Binding("input comparison generator"))
    ));
}

#[test]
fn repeated_inputs_and_attached_requests_do_not_increase_coverage() {
    let (doc, _, w) = hand(AX_B01[2]);
    let plan = prepare(doc.canonical_bytes());
    let p = orders::preview(AX_B01[2], &w);
    let single = p.explain_input_changes(&[], 64_000).unwrap();
    check_series(&single, &[&p]);
    assert!(single.contains("只提供了一份直接输入") && !single.contains("未变"));
    let attached = preview_verification(
        doc.canonical_bytes(),
        &w,
        &generator(),
        Some(&plan),
        limits(),
    )
    .unwrap();
    let report = p.explain_input_changes(&[&attached], 64_000).unwrap();
    check_series(&report, &[&p, &attached]);
    assert!(report.contains("与上次输入相同"));
    assert_eq!(report.matches("所附待执行请求").count(), 9);
    for (o, t) in attached.pending_targets() {
        let section = target_section(&report, o.id());
        let (before, after) = section.split_once("  输入 2 ·").unwrap();
        assert!(!before.contains("请求"));
        assert!(after.contains(t.request.unwrap().artifact_digest()));
        assert_eq!(
            section
                .matches(t.replay.observation.artifact_digest())
                .count(),
            2
        );
    }
    assert!(!report.contains("新增违反") && !report.contains("0/18"));
}

#[test]
fn input_rejection_and_program_faults_interrupt_the_row_comparison() {
    let (_, set, w) = hand(AX_B01[1]);
    let replace = |v: &str| {
        String::from_utf8(w.clone())
            .unwrap()
            .replace(r#""value":"20""#, &format!(r#""value":"{v}""#))
            .into_bytes()
    };
    let duplicate = selected(&w, &[0, 0]);
    let rejected = replace("4");
    let overflow = replace("100000");
    let [all, invalid, pre, fault] =
        [&w, &duplicate, &rejected, &overflow].map(|world| orders::preview(AX_B01[1], world));
    for (middle, expected) in [
        (&invalid, "duplicate-key"),
        (&pre, "前置条件检查"),
        (&fault, "program-fault"),
    ] {
        let report = all.explain_input_changes(&[middle, &all], 64_000).unwrap();
        check_series(&report, &[&all, middle, &all]);
        assert_eq!(report.contains("首个拒绝前提"), expected == "前置条件检查");
        assert_eq!(report.contains("未执行转换"), expected != "program-fault");
        let section = target_section(&report, guarantee(&set));
        let (_, after) = section.split_once("  输入 2 ·").unwrap();
        let (failed, again) = after.split_once("  输入 3 ·").unwrap();
        assert!(failed.contains(expected), "{failed}");
        assert!(
            !failed.contains("查输出")
                && !failed.contains("expression/body")
                && !failed.contains("本次未检查该键")
        );
        assert!(again.contains("差值不符") && !again.contains("首处诊断与上次相同"));
        if expected == "program-fault" {
            assert_eq!(section.matches("违反原因与上次不同").count(), 2);
            assert!(report.contains("关系检查不适用"));
            for (o, t) in middle.pending_targets() {
                if t.replay.observation.outcome() == ReplayOutcome::TargetViolated {
                    assert!(
                        target_section(&report, o.id()).contains("  输入 2 · 本次输入违反目标")
                    );
                }
            }
        } else {
            assert!(!section.contains("新增违反") && !section.contains("上次违反"));
        }
    }
}

#[test]
fn nonpublic_inputs_are_not_compared_or_quoted() {
    let (d, _, w) = hand("stock-value-sensitive");
    let a = selected(&w, &[0]);
    let [all, first] = [&w, &a].map(|world| {
        preview_verification(d.canonical_bytes(), world, &generator(), None, limits()).unwrap()
    });
    let report = all.explain_input_changes(&[&first], 64_000).unwrap();
    assert!(report.contains("含非公开字段") && report.contains("不作变化判断"));
    for secret in [
        all.world_digest(),
        first.world_digest(),
        "sku",
        "stock",
        "expression/body",
        r#""A""#,
    ] {
        assert!(!report.contains(secret), "{secret}");
    }
    for (_, t) in all.pending_targets().chain(first.pending_targets()) {
        assert!(!report.contains(t.replay.observation.artifact_digest()));
    }
}

#[test]
fn changed_amounts_are_read_again_even_when_the_first_failure_is_the_same() {
    let (_, set, w) = hand(AX_B01[1]);
    let other = String::from_utf8(w.clone())
        .unwrap()
        .replace(r#""value":"5""#, r#""value":"6""#);
    let initial = orders::preview(AX_B01[1], &w);
    let changed = orders::preview(AX_B01[1], other.as_bytes());
    let report = initial.explain_input_changes(&[&changed], 64_000).unwrap();
    check_series(&report, &[&initial, &changed]);
    let section = target_section(&report, guarantee(&set));
    let (old, new) = section.split_once("  输入 2 ·").unwrap();
    assert!(new.contains("首处诊断与上次相同"));
    assert!(new.contains(r#""b" 本次输入算出的期望值已变化"#));
    assert!(old.contains(r#""b" 的 "net_cents" 要求 15，实际 25"#));
    assert!(new.contains(r#""b" 的 "net_cents" 要求 14，实际 26"#));
    assert!(!new.contains("实际 25"));
}

#[test]
fn keeping_a_key_but_changing_the_discount_can_hide_either_error() {
    let (_, _, w) = hand(AX_B01[0]);
    let a = selected(&w, &[0]);
    // 只改折扣。0 分折扣使加法碰巧正确，同时绕开漏掉零净额的错误筛选。
    let no_discount =
        String::from_utf8(a.clone())
            .unwrap()
            .replacen(r#""value":"10""#, r#""value":"0""#, 1);
    for name in &AX_B01[1..] {
        let [original, other] =
            [a.as_slice(), no_discount.as_bytes()].map(|w| orders::preview(name, w));
        let report = original
            .explain_input_changes(&[&other, &original], 64_000)
            .unwrap();
        check_series(&report, &[&original, &other, &original]);
        let section = target_section(&report, guarantee(original.obligations()));
        let (_, tail) = section.split_once("  输入 2 ·").unwrap();
        let (now, again) = tail.split_once("  输入 3 ·").unwrap();
        assert!(now.contains(r#""a" 的 "net_cents" 要求 10，实际 10"#));
        assert!(now.contains("本次输入未违反目标") && !now.contains("本次未检查该键"));
        assert_eq!(now.contains("上次缺行，本次查到"), *name == AX_B01[2]);
        assert_eq!(now.contains("期望值已变化"), *name == AX_B01[1]);
        assert!(again.contains("新增违反"));
        assert!(!section.contains("已恢复"));
    }
}

#[test]
fn the_same_key_can_switch_between_required_and_forbidden() {
    let (_, _, w) = hand(AX_B01[0]);
    let a = selected(&w, &[0]);
    let pending = String::from_utf8(a.clone())
        .unwrap()
        .replace(r#""member":"settled""#, r#""member":"pending""#);
    let worlds = [a.as_slice(), pending.as_bytes()];
    for (previews, required, forbidden) in [
        (
            worlds.map(|w| orders::preview(AX_B01[2], w)),
            "缺行",
            "按要求省略",
        ),
        (
            worlds.map(|w| unexpected::include_all(AX_B01[0], w)),
            "差值相符",
            "多余行",
        ),
    ] {
        let [settled, pending] = previews;
        let report = settled
            .explain_input_changes(&[&pending, &settled], 64_000)
            .unwrap();
        check_series(&report, &[&settled, &pending, &settled]);
        let section = target_section(&report, guarantee(settled.obligations()));
        let (first, tail) = section.split_once("  输入 2 ·").unwrap();
        let (second, third) = tail.split_once("  输入 3 ·").unwrap();
        for part in [first, third] {
            assert!(
                part.contains(&format!(r#"{required} · "order_id" = "a""#)),
                "{part}"
            );
            assert!(part.contains("expression/body/then/"));
        }
        assert!(second.contains(&format!(r#"{forbidden} · "order_id" = "a""#)));
        assert!(second.contains("expression/body/else/"));
        assert!(second.contains("本次要求缺席") && third.contains("本次要求有行"));
        assert!(!second.contains("实际 0") && !section.contains("本次未检查该键"));
    }
}

#[test]
fn range_counts_follow_the_observed_path_even_on_empty_or_excluded_inputs() {
    let (_, _, w) = hand(AX_B01[0]);
    let a = selected(&w, &[0]);
    let b = selected(&w, &[1]);
    let empty = selected(&w, &[]);
    for name in AX_B01 {
        let [all, first, other, none] = [&w, &a, &b, &empty].map(|w| orders::preview(name, w));
        let report = all
            .explain_input_changes(&[&first, &other, &none], 64_000)
            .unwrap();
        let counts = if name == AX_B01[2] {
            [1, 0, 1, 0]
        } else {
            [2, 1, 1, 0]
        };
        let inputs = [&all, &first, &other, &none];
        check_series(&report, &inputs);
        check_range_instances(&inputs, &counts, &counts);
    }
}

pub(super) fn check_range_instances(
    inputs: &[&VerificationPreview<'_>],
    node: &[usize],
    contract: &[usize],
) {
    let mut kinds = Vec::new();
    for (o, _) in inputs[0]
        .pending_targets()
        .filter(|(o, _)| o.kind() == ObligationKind::NumericRange)
    {
        let def = json::parse(o.canonical_definition(), limits().obligations.ir_json).unwrap();
        let kind = text(get(&def, "subject"), "kind");
        kinds.push(kind.to_owned());
        let counts = match kind {
            "node-path" => node,
            "contract-path" => contract,
            _ => panic!("unexpected target {kind}"),
        };
        assert_eq!(counts.len(), inputs.len());
        for (p, n) in inputs.iter().zip(counts) {
            let (_, PreviewStep::Solve(t)) = p.step(o.id()).unwrap() else {
                panic!()
            };
            assert_eq!(t.replay.range_instances, Some(*n));
        }
    }
    kinds.sort();
    assert_eq!(kinds, ["contract-path", "node-path"]);
}

pub(super) fn boundary_orders() -> [String; 2] {
    let (_, _, w) = hand(AX_B01[1]);
    let b = String::from_utf8(selected(&w, &[1])).unwrap();
    ["99995", "99996"]
        .map(|subtotal| b.replace(r#""value":"20""#, &format!(r#""value":"{subtotal}""#)))
}

#[test]
fn one_cent_changes_the_failure_from_a_false_equality_to_a_map_fault() {
    use crate::replay::array;
    let [limit, over] = boundary_orders();
    let [before, after] = [&limit, &over].map(|s| orders::preview(AX_B01[1], s.as_bytes()));
    let report = before.explain_input_changes(&[&after], 64_000).unwrap();
    check_series(&report, &[&before, &after]);
    let section = target_section(&report, guarantee(before.obligations()));
    let (first, second) = section.split_once("  输入 2 ·").unwrap();
    assert!(first.contains(r#""b" 的 "net_cents" 要求 99990，实际 100000"#));
    assert!(second.contains("program-fault") && !second.contains("差值不符"));
    assert_eq!(second.matches("违反原因与上次不同").count(), 1);

    // 以原观察核对范围、总性、两项不适用的关系检查和保证确实指向同一算术位置。
    let mut locations = Vec::new();
    for (o, t) in after.pending_targets() {
        let raw = json::parse(
            t.replay.observation.result_bytes(),
            limits().obligations.ir_json,
        )
        .unwrap();
        let violated = t.replay.observation.outcome() == ReplayOutcome::TargetViolated;
        let detail = get(&raw, if violated { "witness" } else { "observation" });
        let location = match o.kind() {
            ObligationKind::NumericRange if violated => {
                assert_eq!(text(get(detail, "mathematical_value"), "value"), "100001");
                assert_eq!(text(get(detail, "result_type"), "upper"), "100000");
                assert_eq!(
                    array(get(detail, "operands"))
                        .iter()
                        .map(|x| text(x, "value"))
                        .collect::<Vec<_>>(),
                    ["5", "99996"]
                );
                get(detail, "location")
            }
            ObligationKind::NumericRange => {
                assert_eq!(text(detail, "instances"), "0");
                continue;
            }
            ObligationKind::Totality | ObligationKind::ContractGuarantee if violated => {
                get(get(detail, "cause"), "location")
            }
            ObligationKind::KeyCardinality | ObligationKind::RowCoverage
                if !violated && matches!(get(detail, "ready"), Value::Bool(false)) =>
            {
                assert!(t.replay.reason.unwrap().contains("不适用"));
                get(get(detail, "cause"), "location")
            }
            _ => continue,
        };
        assert_eq!(
            encoded(get(location, "path")),
            br#"["fields","0","expression"]"#
        );
        assert_eq!(
            text(
                &array(get(&array(get(location, "context"))[0], "key"))[0],
                "value"
            ),
            "b"
        );
        locations.push(encoded(location));
    }
    assert_eq!(locations.len(), 5);
    assert!(locations.iter().all(|v| v == &locations[0]));
    assert_eq!(report.matches("关系检查不适用").count(), 2);
    let (a, b) = report.split_once("输入 2 · ").unwrap();
    assert!(!a.contains("范围见证"));
    assert!(b.contains(r#"行键 "b"，操作数 5 和 99996，数学结果 100001 超出 [0, 100000]"#));
    assert_eq!(b.matches("指向范围见证").count(), 4);
    assert_eq!(b.matches("不适用，指向范围见证").count(), 2);
    assert!(b.contains("program-fault，指向范围见证") && !b.contains("formula-fault"));
    assert!(b.contains("总性违反，指向范围见证"));
    assert!(matches!(
        before.explain_input_changes(&[&after], report.len() - 1),
        Err(ExplanationError::OutputLimit)
    ));

    let hidden = crate::replay::tests::with_sensitive_declaration(after.document());
    let p = preview_verification(
        hidden.canonical_bytes(),
        over.as_bytes(),
        &generator(),
        None,
        limits(),
    )
    .unwrap();
    let private = p.explain_input_changes(&[&p], 64_000).unwrap();
    assert!(private.contains("非公开字段"));
    assert!(
        !private.contains("100001") && !private.contains("范围见证") && !private.contains("行键")
    );
}

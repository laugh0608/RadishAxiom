//! 保持原契约，单独检查按输入键查找的保证未遍历哪些输出键。
use super::*;
use crate::{
    contracts::ContractError,
    nodes::{NodeError, NodeErrorKind},
    replay::{array, tests::computed_net_orders},
};

mod reduction;
mod requirement;

#[test]
fn an_output_key_can_start_matching_or_disappear_on_another_input() {
    let (doc, _, w) = hand(AX_B01[0]);
    let c = selected(&w, &[2]);
    let x = other_with_settled_x(&c);
    let missing = two_tables(&c, x.as_bytes());
    let found = two_tables(x.as_bytes(), x.as_bytes());
    let absent = two_tables(&c, &selected(&w, &[]));
    let base = two_inputs(&doc, &missing, true);
    let strict = requirement::supplement(&base, |_| {});
    let [hit, empty] = [&found, &absent].map(|world| {
        preview_verification(
            strict.document().canonical_bytes(),
            world,
            &generator(),
            None,
            limits(),
        )
        .unwrap()
    });
    let report = strict
        .explain_input_changes(&[&hit, &strict, &empty], 64_000)
        .unwrap();
    inputs::check_series(&report, &[&strict, &hit, &strict, &empty]);
    assert_eq!(
        report
            .matches(r#"输出键 "x" 本次在输入 "orders" 中查到（expression/body/some）"#)
            .count(),
        1
    );
    assert_eq!(
        report
            .matches(r#"输出键 "x" 本次未列出，没有执行该键的查找"#)
            .count(),
        1
    );
    assert!(report.contains(r#"新增查找失败 · 输出 "order_id" = "x""#));
    assert!(!report.contains("候选不再列出") && !report.contains("仍查不到"));
}

#[test]
fn changing_the_key_value_is_rejected_before_observation() {
    let (_, _, world) = hand(AX_B01[0]);
    let all = unexpected::include_all(AX_B01[0], &world);
    let budget = limits().obligations.ir_json;
    let mut ir = json::parse(all.document().canonical_bytes(), budget).unwrap();
    let guarantee = array(get(&ir, "contracts"))
        .iter()
        .map(|c| get(c, "definition"))
        .find(|d| text(d, "role") == "guarantee")
        .unwrap();
    let test = get(get(get(guarantee, "expression"), "body"), "condition");
    let test = String::from_utf8(encoded(test)).unwrap();
    let fields = member_mut(
        member_mut(order_node(&mut ir, "map"), "definition"),
        "fields",
    );
    let key = &mut array_mut(fields)[1];
    assert_eq!(text(key, "name"), "order_id");
    let expr = member_mut(key, "expression");
    let original = String::from_utf8(encoded(expr)).unwrap();
    *expr = json::parse(
        format!(r#"{{"op":"if","condition":{test},"then":{original},"else":{{"op":"literal_text","value":"x"}},"result_type":{{"kind":"text"}}}}"#).as_bytes(),
        budget,
    ).unwrap();
    rebind_map(&mut ir);
    let rejected = DocumentError::Ir(ContractError::Node(NodeError::Structure {
        kind: NodeErrorKind::InvalidKeyProjection,
        path: "/nodes/0/definition/fields/1/expression".to_owned(),
    }));
    let bytes = encoded(&ir);
    assert_eq!(normalize_document(&bytes, budget), Err(rejected.clone()));
    for w in [&world, &selected(&world, &[2]), &selected(&world, &[0, 1])] {
        assert_eq!(
            preview_verification(&bytes, w, &generator(), None, limits()).err(),
            Some(PreviewError::Preparation(PlanError::Ir(rejected.clone())))
        );
    }
}

// 两侧都有 orders 和 other，只有筛选的来源不同。保证与前提只引用 orders。
fn two_inputs<'a>(
    doc: &CanonicalDocument,
    world: &'a [u8],
    use_other: bool,
) -> VerificationPreview<'a> {
    let budget = limits().obligations.ir_json;
    let mut ir = json::parse(doc.canonical_bytes(), budget).unwrap();
    let mut other = json::parse(&encoded(order_node(&mut ir, "input")), budget).unwrap();
    *member_mut(member_mut(&mut other, "definition"), "port") = Value::String("other".into());
    let id = rebind_node(&mut other);
    array_mut(member_mut(&mut ir, "nodes")).push(other);
    if use_other {
        let filter = member_mut(order_node(&mut ir, "filter"), "definition");
        *member_mut(filter, "source") = Value::String(id);
        rebind_filter(&mut ir);
    }
    let doc = normalize_document(&encoded(&ir), budget).unwrap();
    preview_verification(doc.canonical_bytes(), world, &generator(), None, limits()).unwrap()
}

fn two_tables(orders: &[u8], other: &[u8]) -> Vec<u8> {
    let mut extra = hand_table(other, "orders");
    *member_mut(&mut extra, "interface") = Value::String("other".into());
    encoded(&Value::Array(vec![hand_table(orders, "orders"), extra]))
}

fn other_with_settled_x(orders: &[u8]) -> String {
    std::str::from_utf8(orders)
        .unwrap()
        .replace(r#""value":"c""#, r#""value":"x""#)
        .replace(r#""member":"pending""#, r#""member":"settled""#)
}

fn with_settled_x(orders: &[u8]) -> Vec<u8> {
    two_tables(orders, other_with_settled_x(orders).as_bytes())
}

#[test]
fn a_key_from_another_input_can_escape_the_guarantee_and_pass_coverage() {
    let (doc, _, w) = hand(AX_B01[0]);
    let c = selected(&w, &[2]);
    let ab = selected(&w, &[0, 1]);
    for orders in [&w, &c, &ab] {
        let world = &with_settled_x(orders);
        let changed = two_inputs(&doc, world, true);
        let correct = two_inputs(&doc, world, false);
        let mut expected = std::collections::BTreeMap::new();
        if orders != &c {
            expected.insert("a".to_owned(), "0".to_owned());
            expected.insert("b".to_owned(), "15".to_owned());
        }
        let read = |p: &VerificationPreview<'_>| {
            assert_eq!(p.steps().len(), 13);
            let (outcome, amounts) = computed_net_orders(p.document(), p.obligations(), world);
            assert_eq!(outcome, ReplayOutcome::TargetNotViolated);
            amounts
        };
        let original = read(&correct);
        assert_eq!(original, expected);
        if orders != &ab {
            expected.insert("x".to_owned(), "8".to_owned());
        }
        let actual = read(&changed);
        assert_eq!(actual, expected);
        let report = changed.explain_change(&correct, 64_000).unwrap();
        orders::check_targets(&report, &changed, &correct, false, false);
        assert_eq!(report.matches("双向键匹配均成立").count(), 4);
        for phrase in [
            "前提未变",
            "保证未变",
            "接口未变",
            "类型及字段标签未变",
            "节点或输出绑定有变化",
            "归因未确定",
            "不遍历输出表",
            &raw_digest(world),
            &format!(
                r#"原始输出 "net_orders" 共 {} 行，键来自输入 "other""#,
                actual.len()
            ),
            &format!(
                r#"候选输出 "net_orders" 共 {} 行，键来自输入 "orders""#,
                original.len()
            ),
        ] {
            assert!(report.contains(phrase), "{phrase}");
        }
        let outside = r#"输出键 "x" 不在 "orders" 中，该保证未查此键"#;
        let reverse = correct.explain_change(&changed, 64_000).unwrap();
        for text in [&report, &reverse] {
            assert_eq!(text.matches(outside).count(), usize::from(orders != &ab));
            assert_eq!(text.contains("原本未触发"), orders == &ab);
            assert!(!text.contains("实现修正") && !text.contains("新增违反"));
        }
        assert_eq!(
            changed.explain(64_000).unwrap().contains(outside),
            orders != &ab
        );
        assert!(!correct.explain(64_000).unwrap().contains(outside));
        assert_eq!(
            changed.explain_change(&correct, report.len()).unwrap(),
            report
        );
        assert!(matches!(
            changed.explain_change(&correct, report.len() - 1),
            Err(ExplanationError::OutputLimit)
        ));
        eprintln!("取 other 时 {actual:?}，取 orders 时 {original:?}（分）\n{report}");
    }
}

#[test]
fn removing_the_forbidden_key_can_leave_an_unchecked_key() {
    let (doc, _, w) = hand(AX_B01[0]);
    let c = selected(&w, &[2]);
    let all = unexpected::include_all(AX_B01[0], &c);
    let x = String::from_utf8(selected(&w, &[1]))
        .unwrap()
        .replace(r#""value":"b""#, r#""value":"x""#);
    let world = &two_tables(&c, x.as_bytes());
    let before = two_inputs(all.document(), world, false);
    let after = two_inputs(&doc, world, true);
    let report = before.explain_change(&after, 64_000).unwrap();
    orders::check_targets(&report, &before, &after, true, false);
    for phrase in [
        r#""order_id" = "c" 本应省略，原程序却列出该行，候选不再列出该键"#,
        r#"候选输出 "net_orders" 共 1 行"#,
        r#"输出键 "x" 不在 "orders" 中"#,
        "整体修正未确定",
    ] {
        assert!(report.contains(phrase), "{phrase}");
    }
    assert!(!report.contains("实现修正") && !report.contains("候选仍有"));
}

#[test]
fn check_only_selected_output_keys_against_the_quantified_input() {
    let (doc, _, w) = hand(AX_B01[0]);
    let empty = selected(&w, &[]);
    let b = selected(&w, &[1]);
    for (orders, count) in [(&empty, 0), (&b, 1)] {
        let world = &two_tables(orders, &selected(&w, &[0, 2]));
        let original = two_inputs(&doc, world, false);
        let other = two_inputs(&doc, world, true);
        let report = original.explain_change(&other, 64_000).unwrap();
        orders::check_targets(&report, &original, &other, false, count == 1);
        assert!(report.contains(&format!(r#"保证按 "orders" 的 {count} 行查找"#)));
        assert!(report.contains(r#"输出键 "a" 不在 "orders" 中"#));
        assert!(!report.contains(r#"输出键 "c""#) && !report.contains("原本未触发"));
        assert_eq!(
            report.contains(r#"新增缺行 · "order_id" = "b""#),
            count == 1
        );
    }
    // 另一张表有行，但筛选后为空。被量化的 orders 仍然为空。
    let world = &two_tables(&empty, &selected(&w, &[2]));
    let report = two_inputs(&doc, world, false)
        .explain_change(&two_inputs(&doc, world, true), 64_000)
        .unwrap();
    assert_eq!(report.matches(r#"输出 "net_orders" 共 0 行"#).count(), 2);
    assert!(!report.contains("原本未触发") && !report.contains("该保证未查此键"));
}

#[test]
fn key_review_requires_admission_and_the_remaining_diagnosis_budget() {
    let (doc, _, w) = hand(AX_B01[0]);
    let other = selected(&w, &[1]);
    let rejected = String::from_utf8(selected(&w, &[0])).unwrap().replacen(
        r#""value":"10""#,
        r#""value":"11""#,
        1,
    );
    for (orders, outcome) in [
        (
            selected(&w, &[0, 0]).as_slice(),
            ReplayOutcome::InputRejected,
        ),
        (rejected.as_bytes(), ReplayOutcome::PreRejected),
    ] {
        let world = &two_tables(orders, &other);
        let original = two_inputs(&doc, world, false);
        let changed = two_inputs(&doc, world, true);
        assert!(
            changed
                .pending_targets()
                .all(|(_, t)| t.replay.observation.outcome() == outcome)
        );
        let report = original.explain_change(&changed, 64_000).unwrap();
        assert!(report.contains("归因未确定"));
        for text in [report, changed.explain(64_000).unwrap()] {
            assert!(!text.contains("键来自输入") && !text.contains("该保证未查此键"));
        }
    }
    // 前提只约束 orders。other 的折扣大于小计，选择它会导致全图失败。
    let failed = two_tables(&other, rejected.as_bytes());
    let report = two_inputs(&doc, &failed, false)
        .explain_change(&two_inputs(&doc, &failed, true), 64_000)
        .unwrap();
    assert!(report.contains("program-fault") && report.contains("归因未确定"));
    assert!(!report.contains(r#"候选输出 "net_orders" 共"#) && !report.contains("实现修正"));

    let world = &two_tables(&selected(&w, &[2]), &other);
    let p = two_inputs(&doc, world, true);
    let mut budget = limits();
    budget.replay.evaluation_steps = p
        .pending_targets()
        .map(|(_, t)| t.replay.usage.evaluation_steps)
        .max()
        .unwrap();
    let limited = preview_verification(
        p.document().canonical_bytes(),
        world,
        &generator(),
        None,
        budget,
    )
    .unwrap();
    let original = two_inputs(&doc, world, false);
    for result in [
        limited.explain(64_000),
        original.explain_change(&limited, 64_000),
        p.explain_input_changes(&[&limited], 64_000),
    ] {
        assert!(matches!(result, Err(ExplanationError::Replay {
            obligation, source: ReplayError::ResourceLimit {
                stage: ReplayStage::Diagnosis, resource: ReplayResource::EvaluationSteps
            }
        }) if obligation == guarantee(p.obligations())));
    }
}

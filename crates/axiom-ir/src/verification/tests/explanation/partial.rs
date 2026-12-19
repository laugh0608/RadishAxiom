//! 同一订单保证下的部分修正。合成 IR 不加入基准。
use super::*;
use crate::replay::array;

fn order_ir(name: &str) -> Value {
    json::parse(hand(name).0.canonical_bytes(), limits().obligations.ir_json).unwrap()
}

fn map(ir: &mut Value) -> &mut Value {
    array_mut(member_mut(ir, "nodes"))
        .iter_mut()
        .find(|n| text(get(n, "definition"), "kind") == "map")
        .unwrap()
}

fn amount(ir: &mut Value) -> &mut Value {
    let node = map(ir);
    let fields = array_mut(member_mut(member_mut(node, "definition"), "fields"));
    assert_eq!(text(&fields[0], "name"), "net_cents");
    member_mut(&mut fields[0], "expression")
}

fn changed_map(mut ir: Value) -> Vec<u8> {
    let node = map(&mut ir);
    let id = content_id(
        &IrVersion::V0_2.domain(ContentKind::Node),
        &encoded(get(node, "definition")),
    );
    *member_mut(node, "id") = Value::String(id.clone());
    *member_mut(&mut array_mut(member_mut(&mut ir, "outputs"))[0], "node") = Value::String(id);
    normalize_document(&encoded(&ir), limits().obligations.ir_json)
        .unwrap()
        .canonical_bytes()
        .to_vec()
}

fn partial_ir(fix_zero: bool) -> Vec<u8> {
    let budget = limits().obligations.ir_json;
    let [mut correct, mut add, drop_zero] = AX_B01.map(order_ir);
    let predicate = array(get(&drop_zero, "nodes"))
        .iter()
        .map(|n| get(n, "definition"))
        .find(|d| text(d, "kind") == "filter")
        .unwrap();
    let unequal = array(get(get(predicate, "predicate"), "values"))
        .iter()
        .find(|e| text(e, "op") == "not")
        .unwrap();
    let sum = amount(&mut add);
    let difference = amount(&mut correct);
    let (yes, no) = if fix_zero {
        (&*difference, &*sum)
    } else {
        (&*sum, &*difference)
    };
    let [test, yes, no, ty] = [get(unequal, "value"), yes, no, get(sum, "result_type")]
        .map(|v| String::from_utf8(encoded(v)).unwrap());
    *sum = json::parse(
        format!(r#"{{"condition":{test},"else":{no},"op":"if","result_type":{ty},"then":{yes}}}"#)
            .as_bytes(),
        budget,
    )
    .unwrap();
    changed_map(add)
}

// 漏行候选的筛选不动，只把净额映射换成错误加法。
pub(super) fn mixed(world: &[u8]) -> VerificationPreview<'_> {
    let mut drop_zero = order_ir(AX_B01[2]);
    let mut add = order_ir(AX_B01[1]);
    std::mem::swap(amount(&mut drop_zero), amount(&mut add));
    preview_verification(&changed_map(drop_zero), world, &generator(), None, limits()).unwrap()
}

pub(super) fn partial(fix_zero: bool, world: &[u8]) -> VerificationPreview<'_> {
    preview_verification(&partial_ir(fix_zero), world, &generator(), None, limits()).unwrap()
}

#[test]
fn only_one_amount_is_repaired_under_the_same_guarantee() {
    let (_, _, world) = hand(AX_B01[1]);
    let original = orders::preview(AX_B01[1], &world);
    let before = orders::summary(&original);
    orders::check_case(AX_B01[1], &before);
    for (fix_zero, fixed, remaining, first) in [
        (
            true,
            r#""a" 的 "net_cents" 从 20 恢复为 0"#,
            r#""b" 的 "net_cents" 应为 15，原始为 25，候选为 25"#,
            "b",
        ),
        (
            false,
            r#""b" 的 "net_cents" 从 25 恢复为 15"#,
            r#""a" 的 "net_cents" 应为 0，原始为 20，候选为 20"#,
            "a",
        ),
    ] {
        let candidate = partial(fix_zero, &world);
        assert_eq!(candidate.steps().len(), 14);
        assert_eq!(candidate.pending_targets().count(), 10);
        let after = orders::summary(&candidate);
        assert!(after.contains(&format!("首处差异在订单 `{first}`")));
        assert!(after.contains(if fix_zero {
            "| `a` | 已结算 | 10 | 10 | 0 | 0 |"
        } else {
            "| `b` | 已结算 | 20 | 5 | 15 | 15 |"
        }));
        assert!(after.contains("| `c` | 未结算 | 8 | 0 | 不列出 | 未列出 |"));
        let report = original.explain_change(&candidate, 64_000).unwrap();
        orders::check_targets(&report, &original, &candidate, true, true);
        assert!(report.contains("依赖 backend-attestation 的声明 0/13"));
        assert!(report.contains("独立规则或证书验证 0/13"));
        let mapping = report.split_once("候选实际转换").unwrap().1;
        assert!(mapping.contains(if fix_zero {
            r#"若 "discount_cents" = "subtotal_cents"，则取 "subtotal_cents" - "discount_cents"（then），否则取 "discount_cents" + "subtotal_cents"（else）"#
        } else {
            r#"若 "discount_cents" = "subtotal_cents"，则取 "discount_cents" + "subtotal_cents"（then），否则取 "subtotal_cents" - "discount_cents"（else）"#
        }));
        eprintln!("### 原程序\n{before}\n### 部分修正候选\n{after}\n```text\n{report}```");
        let summary = report.split_once("仅限本次输入").unwrap().0;
        for phrase in [
            "前提未变",
            "保证未变",
            "节点或输出绑定有变化",
            "接口未变",
            "类型及字段标签未变",
            "部分修正",
            fixed,
            "仍算错",
            remaining,
            "候选仍违反该保证",
        ] {
            assert!(summary.contains(phrase), "{phrase} missing from {summary}");
        }
        assert!(!report.contains("实现修正"));
        assert!(report.contains("候选仍有 1 项违反"));
        assert_eq!(
            report,
            original.explain_change(&candidate, report.len()).unwrap()
        );
        assert!(matches!(
            original.explain_change(&candidate, report.len() - 1),
            Err(ExplanationError::OutputLimit)
        ));
    }
}

#[test]
fn shifting_the_first_failure_can_mean_a_regression() {
    let (_, _, world) = hand(AX_B01[1]);
    let old = partial(true, &world);
    let add = orders::preview(AX_B01[1], &world);
    let report = old.explain_change(&add, 64_000).unwrap();
    assert!(
        report
            .contains(r#"新增错误 · "order_id" = "a" 的 "net_cents" 应为 0，原始为 0，候选为 20"#)
    );
    assert!(
        report
            .contains(r#"仍算错 · "order_id" = "b" 的 "net_cents" 应为 15，原始为 25，候选为 25"#)
    );
    assert!(!report.contains("部分修正") && !report.contains("实现修正"));

    let other = partial(false, &world);
    let report = old.explain_change(&other, 64_000).unwrap();
    assert!(report.contains(r#"新增错误 · "order_id" = "a""#));
    assert!(report.contains(r#"部分修正 · "order_id" = "b" 的 "net_cents" 从 25 恢复为 15"#));
    assert!(report.contains("候选仍有 1 项违反") && !report.contains("仍算错"));
}

#[test]
fn only_report_keys_and_values_from_the_current_input() {
    let (_, _, w) = hand(AX_B01[1]);
    let b = selected(&w, &[1]);
    let before = orders::preview(AX_B01[1], &b);
    let after = partial(true, &b);
    let report = before.explain_change(&after, 64_000).unwrap();
    assert!(report.contains(r#"仍算错 · "order_id" = "b""#));
    for unexpected in [r#""order_id" = "a""#, "部分修正", "实现修正", "原本未触发"] {
        assert!(!report.contains(unexpected));
    }
    let a = selected(&w, &[0]);
    assert!(matches!(
        before.explain_change(&partial(true, &a), 64_000),
        Err(ExplanationError::Binding("comparison world"))
    ));
    let fixed = orders::preview(AX_B01[1], &a)
        .explain_change(&partial(true, &a), 64_000)
        .unwrap();
    assert!(fixed.contains("实现修正") && !fixed.contains("候选仍有"));

    let changed = String::from_utf8(w)
        .unwrap()
        .replace(r#""value":"a""#, r#""value":"p""#)
        .replace(r#""value":"b""#, r#""value":"q""#)
        .replace(r#""value":"c""#, r#""value":"r""#)
        .replace(r#""value":"5""#, r#""value":"6""#);
    let w = changed.as_bytes();
    let report = orders::preview(AX_B01[1], w)
        .explain_change(&partial(true, w), 64_000)
        .unwrap();
    assert!(report.contains(r#"部分修正 · "order_id" = "p" 的 "net_cents" 从 20 恢复为 0"#));
    assert!(
        report
            .contains(r#"仍算错 · "order_id" = "q" 的 "net_cents" 应为 14，原始为 26，候选为 26"#)
    );
    assert!(!report.contains(r#""order_id" = "r""#));
}

#[test]
fn two_violations_of_different_guarantees_do_not_identify_a_remaining_error() {
    let (_, _, w) = hand(AX_B01[1]);
    let before = orders::preview(AX_B01[1], &w);
    let budget = limits().obligations.ir_json;
    let mut ir = json::parse(&partial_ir(true), budget).unwrap();
    let contract = array_mut(member_mut(&mut ir, "contracts"))
        .iter_mut()
        .find(|c| text(get(c, "definition"), "role") == "guarantee")
        .unwrap();
    let def = member_mut(contract, "definition");
    let body = member_mut(member_mut(def, "expression"), "body");
    let literal = member_mut(member_mut(body, "condition"), "left");
    *member_mut(literal, "member") = Value::String("pending".into());
    let id = content_id(
        &IrVersion::V0_2.domain(ContentKind::Contract),
        &encoded(def),
    );
    *member_mut(contract, "id") = Value::String(id);
    let changed = normalize_document(&encoded(&ir), budget).unwrap();
    let after =
        preview_verification(changed.canonical_bytes(), &w, &generator(), None, limits()).unwrap();
    let report = before.explain_change(&after, 64_000).unwrap();
    assert_eq!(
        report
            .matches("contract-guarantee  本次输入违反目标")
            .count(),
        2
    );
    assert!(report.contains("保证有变化") && report.contains("归因未确定"));
    assert!(!report.contains("候选仍违反该保证") && !report.contains("部分修正"));
}

#[test]
fn changed_assumption_or_later_fault_prevents_row_attribution() {
    let (_, _, w) = hand(AX_B01[1]);
    let before = orders::preview(AX_B01[1], &w);
    let budget = limits().obligations.ir_json;
    let mut ir = json::parse(&partial_ir(true), budget).unwrap();
    array_mut(member_mut(&mut ir, "contracts"))
        .retain(|c| text(get(c, "definition"), "role") != "assume");
    let changed = normalize_document(&encoded(&ir), budget).unwrap();
    let after =
        preview_verification(changed.canonical_bytes(), &w, &generator(), None, limits()).unwrap();
    let report = before.explain_change(&after, 64_000).unwrap();
    assert!(report.contains("前提有变化") && report.contains("归因未确定"));
    assert!(!report.contains("部分修正") && !report.contains("逐键核对"));

    // 候选在 a 上走减法分支，但 b 的加法越界，全图失败后不能拿中间结果归因。
    let overflow = String::from_utf8(w)
        .unwrap()
        .replace(r#""value":"20""#, r#""value":"100000""#);
    let w = overflow.as_bytes();
    let report = partial(false, w)
        .explain_change(&partial(true, w), 64_000)
        .unwrap();
    assert!(report.contains("program-fault") && report.contains("归因未确定"));
    assert!(!report.contains("部分修正") && !report.contains("逐键核对"));
}

#[test]
fn row_comparison_keeps_the_preview_budget_and_target() {
    let (_, _, w) = hand(AX_B01[1]);
    let before = orders::preview(AX_B01[1], &w);
    let after = partial(true, &w);
    let both = mixed(&w);
    let extra = unexpected::include_all(AX_B01[0], &w);
    let fixed = orders::preview(AX_B01[0], &w);
    for (p, other, is_before) in [
        (&before, &after, true),
        (&after, &before, false),
        (&both, &after, true),
        (&both, &before, false),
        (&extra, &fixed, true),
        (&extra, &fixed, false),
    ] {
        let mut budget = limits();
        budget.replay.evaluation_steps = p
            .pending_targets()
            .map(|(_, t)| t.replay.usage.evaluation_steps)
            .max()
            .unwrap();
        let limited = preview_verification(
            p.document().canonical_bytes(),
            &w,
            &generator(),
            None,
            budget,
        )
        .unwrap();
        let result = if is_before {
            limited.explain_change(other, 64_000)
        } else {
            other.explain_change(&limited, 64_000)
        };
        let ExplanationError::Replay { obligation, source } = result.unwrap_err() else {
            panic!("expected a target-specific replay error")
        };
        assert_eq!(obligation, guarantee(p.obligations()));
        assert_eq!(
            source,
            ReplayError::ResourceLimit {
                stage: ReplayStage::Diagnosis,
                resource: ReplayResource::EvaluationSteps,
            }
        );
    }
}

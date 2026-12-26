use super::*;
use crate::{
    document::normalize_document,
    json::{self, Value},
    normalization::content_id,
    replay::{
        get,
        tests::{array_mut, encoded, member_mut, selected},
        text,
    },
    version::{ContentKind, IrVersion},
};
use std::fmt::Write;

mod direct;
mod guarantees;
mod inputs;
mod location;
mod mixed;
mod orders;
mod output_keys;
mod partial;
mod range;
mod unexpected;

#[test]
fn claims_come_from_the_ir_and_findings_from_this_world_only() {
    let mut contract = None;
    let mut input = None;
    let mut page = orders::INTRO.to_owned();
    let mut details = String::new();
    for (i, name) in AX_B01.into_iter().enumerate() {
        let number = i + 1;
        let (d, s, w) = hand(name);
        let p =
            preview_verification(d.canonical_bytes(), &w, &generator(), None, limits()).unwrap();
        assert_eq!(
            input.get_or_insert_with(|| p.world_digest().to_owned()),
            p.world_digest()
        );
        let report = p.explain(64_000).unwrap();
        assert_eq!(report, p.explain(report.len()).unwrap());
        assert!(matches!(
            p.explain(report.len() - 1),
            Err(ExplanationError::OutputLimit)
        ));
        let wording = report
            .split_once("契约 ")
            .unwrap()
            .1
            .split_once("候选转换定义")
            .unwrap()
            .0;
        assert_eq!(contract.get_or_insert_with(|| wording.to_owned()), wording);
        for expected in [
            r#""discount_cents" <= "subtotal_cents"，允许相等"#,
            r#""state" = "settled" 时，必须有行"#,
            r#""net_cents" = "subtotal_cents" - "discount_cents"，即使结果为零也要保留"#,
            "其余行必须缺席",
            "4 项结构材料，9 项具体观察，9 项缺少实际后端结果",
            "具体输入独立复核 0/9",
            "依赖 backend-attestation 的声明 0/12",
            "独立规则或证书验证 0/12",
            s.ir_document_digest(),
            s.ir_artifact(),
            s.artifact_digest(),
            p.world_digest(),
            "/expression/body/then/some/right",
        ] {
            assert!(report.contains(expected), "{name} missing {expected}");
        }
        for (o, step) in p.steps() {
            assert!(report.contains(o.id()));
            if let PreviewStep::Solve(t) = step {
                assert!(report.contains(t.replay.observation.artifact_digest()));
            }
        }
        assert_eq!(
            report.matches("额外排除").count(),
            usize::from(name == AX_B01[2])
        );
        assert_eq!(
            report.contains(r#""discount_cents" + "subtotal_cents""#),
            name == AX_B01[1]
        );
        assert_eq!(report.contains("应为 0，实际为 20"), name == AX_B01[1]);
        assert_eq!(
            report.contains("该键缺行违反上述业务保证"),
            name == AX_B01[2]
        );
        if name == AX_B01[2] {
            assert!(report.contains(r#"额外排除 "discount_cents" = "subtotal_cents""#));
            assert!(report.contains("predicate 未选中该行"));
            assert_eq!(report.matches("双向键匹配均成立").count(), 2);
            assert!(!report.contains("实际为"));
        }
        let summary = orders::summary(&p);
        orders::check_case(name, &summary);
        writeln!(page, "## 程序 {number} · `{name}`\n\n{summary}").unwrap();
        writeln!(
            details,
            "### 程序 {number} · `{name}`\n\n```text\n{report}```\n"
        )
        .unwrap();
    }
    for term in [
        "RadishAxiom",
        "AI",
        "Rust",
        "虚构",
        "检查规则",
        "小计减折扣",
        "仍缺 9 项实际后端结果",
        "没有运行 Go 独立检查器",
        "不能证明",
    ] {
        assert!(orders::INTRO.contains(term), "{term}");
    }
    eprintln!("{page}## 开发者核对材料\n\n{details}");
}

#[test]
fn only_b_and_renamed_zero_do_not_reuse_a() {
    let (d, s, w) = hand(AX_B01[2]);
    let b = selected(&w, &[1]);
    let renamed = String::from_utf8(selected(&w, &[0]))
        .unwrap()
        .replace(r#""value":"a""#, r#""value":"new""#);
    for (world, missing) in [(b.as_slice(), false), (renamed.as_bytes(), true)] {
        let p =
            preview_verification(d.canonical_bytes(), world, &generator(), None, limits()).unwrap();
        let report = p.explain(64_000).unwrap();
        assert!(report.contains(guarantee(&s)) && report.contains(&raw_digest(world)));
        let summary = orders::summary(&p);
        assert!(!summary.contains("`a`"));
        assert_eq!(
            summary.contains("| `new` | 已结算 | 10 | 10 | 0 | **未列出** |"),
            missing
        );
        assert_eq!(
            summary.contains("| `b` | 已结算 | 20 | 5 | 15 | 15 |"),
            !missing
        );
        assert!(!report.contains(r#""order_id" = "a""#));
        assert_eq!(report.contains(r#""order_id" = "new""#), missing);
        assert_eq!(report.contains("缺少该键对应的行"), missing);
        assert_eq!(
            report.matches("本次输入未违反目标").count(),
            if missing { 8 } else { 9 }
        );
    }
}

fn pending_only(w: &[u8]) -> VerificationPreview<'_> {
    with_filter(AX_B01[0], w, |predicate| {
        *member_mut(member_mut(predicate, "left"), "member") = Value::String("pending".into());
    })
}

fn order_node<'a>(ir: &'a mut Value, kind: &str) -> &'a mut Value {
    array_mut(member_mut(ir, "nodes"))
        .iter_mut()
        .find(|n| text(get(n, "definition"), "kind") == kind)
        .unwrap()
}

fn rebind_node(node: &mut Value) -> String {
    let id = content_id(
        &IrVersion::V0_2.domain(ContentKind::Node),
        &encoded(get(node, "definition")),
    );
    *member_mut(node, "id") = Value::String(id.clone());
    id
}

fn rebind_map(ir: &mut Value) {
    let id = rebind_node(order_node(ir, "map"));
    *member_mut(&mut array_mut(member_mut(ir, "outputs"))[0], "node") = Value::String(id);
}

fn rebind_filter(ir: &mut Value) {
    let source = rebind_node(order_node(ir, "filter"));
    let map = member_mut(order_node(ir, "map"), "definition");
    *member_mut(map, "source") = Value::String(source);
    rebind_map(ir);
}

fn with_filter<'a>(
    name: &str,
    w: &'a [u8],
    change: impl Fn(&mut Value),
) -> VerificationPreview<'a> {
    let (d, _, _) = hand(name);
    let mut ir = json::parse(d.canonical_bytes(), limits().obligations.ir_json).unwrap();
    let filter = member_mut(order_node(&mut ir, "filter"), "definition");
    change(member_mut(filter, "predicate"));
    rebind_filter(&mut ir);
    let changed = normalize_document(&encoded(&ir), limits().obligations.ir_json).unwrap();
    preview_verification(changed.canonical_bytes(), w, &generator(), None, limits()).unwrap()
}

#[test]
fn changing_only_the_filter_changes_the_explanation_and_target() {
    let (_, s, w) = hand(AX_B01[0]);
    let p = pending_only(&w);
    let report = p.explain(64_000).unwrap();
    assert!(report.contains(r#"只保留 "state" = "pending""#));
    assert!(report.contains(r#""state" = "settled" 时，必须有行"#));
    assert!(report.contains("缺少该键对应的行"));
    assert!(!report.contains("额外排除") && !report.contains(guarantee(&s)));
}

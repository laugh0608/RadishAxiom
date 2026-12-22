//! 独立于候选声明的合成要求。仅这个审查案例把库存值列为敏感。
use super::*;
use crate::{
    declarations::Label::{Public, Sensitive},
    document::normalize_document,
    json,
    replay::tests::{array_mut, encoded, member_mut},
};

const REQUIRED: [InputLabelRequirement<'static>; 3] = [
    InputLabelRequirement {
        input: "items",
        field: "sku",
        expected: Public,
    },
    InputLabelRequirement {
        input: "items",
        field: "status",
        expected: Public,
    },
    InputLabelRequirement {
        input: "items",
        field: "stock",
        expected: Sensitive,
    },
];

#[test]
fn independent_expectations_distinguish_consistent_missing_and_unknown() {
    let (marked, marked_p2, marked_world) = hand("stock-sensitive");
    let (baseline, baseline_p2, world) = hand("stock-baseline");
    assert_ne!(marked.document_id(), baseline.document_id());
    assert_ne!(marked_p2.artifact_digest(), baseline_p2.artifact_digest());
    assert_eq!(
        marked.components().contracts(),
        baseline.components().contracts()
    );
    for (name, doc, w, rules, expected, counts) in [
        (
            "consistent",
            &marked,
            &marked_world,
            &REQUIRED[..],
            "声明 sensitive · 要求 3 sensitive · 声明一致",
            "一致 3，漏标 0，声明更严格 0，未确定 0",
        ),
        (
            "missing",
            &baseline,
            &world,
            &REQUIRED[..],
            "声明 public · 要求 3 sensitive · 敏感字段漏标",
            "一致 2，漏标 1，声明更严格 0，未确定 0",
        ),
        (
            "unspecified",
            &baseline,
            &world,
            &REQUIRED[..2],
            "声明 public · 缺少外部要求，未确定",
            "一致 2，漏标 0，声明更严格 0，未确定 1",
        ),
    ] {
        let before = doc.canonical_bytes().to_vec();
        let report = review_input_labels(doc, rules, 8192).unwrap();
        let review = inspect_input_labels(doc, rules, 8192).unwrap();
        assert_eq!(review.report, report);
        assert_eq!(review.missed, usize::from(name == "missing"));
        assert_eq!(review.unknown, usize::from(name == "unspecified"));
        assert_eq!(doc.canonical_bytes(), before);
        assert!(report.contains(doc.document_id()) && report.contains(&raw_digest(&before)));
        assert!(report.contains(&format!(
            "/record_types/0/definition/fields/2/label · {expected}"
        )));
        assert!(report.contains(counts));
        assert_eq!(report.contains("敏感字段漏标"), name == "missing");
        for hidden in [
            "items",
            "sku",
            "stock",
            "status",
            "listed",
            "catalog",
            "predicate",
            "缺少该键对应的行",
            r#""A""#,
            &raw_digest(w),
        ] {
            assert!(!report.contains(hidden));
        }
        eprintln!("label-{name}\n{report}");
    }
    // 现有保守推导只能使用候选本身的声明。两个候选均无字段赋值缺口，
    // 但筛选对行存在性的控制标签随输入声明改变。
    for (doc, expected) in [(&marked, Sensitive), (&baseline, Public)] {
        let graph = doc.components().analysis().graph();
        let flow = &graph.node_flows()[graph.outputs()[0].node];
        assert_eq!(flow.row_control(), expected);
        assert_eq!(flow.field_labels()["stock"], expected);
        assert!(flow.label_gaps().is_empty());
    }
}

#[test]
fn absent_rules_and_a_stricter_declaration_never_authorize_downgrading() {
    let (doc, _, _) = hand("stock-sensitive");
    let absent = review_input_labels(&doc, &[], 8192).unwrap();
    assert!(absent.contains("一致 0，漏标 0，声明更严格 0，未确定 3"));
    assert!(!absent.contains("声明一致"));
    let mut rules = REQUIRED;
    rules[2].expected = Public;
    let report = review_input_labels(&doc, &rules, 8192).unwrap();
    assert!(report.contains("声明 sensitive · 要求 3 public · 声明更严格"));
    assert!(!report.contains("敏感字段漏标"));
    assert_eq!(review_input_labels(&doc, &[], 8192).unwrap(), absent);
}

#[test]
fn shared_record_types_do_not_merge_independent_input_requirements() {
    let (doc, _, _) = hand("stock-separate");
    let reserve = InputLabelRequirement {
        input: "reserve",
        expected: Public,
        ..REQUIRED[2]
    };
    let rules = [reserve, REQUIRED[2]];
    let report = review_input_labels(&doc, &rules, 8192).unwrap();
    assert!(report.contains("一致 1，漏标 1，声明更严格 0，未确定 4"));
    let graph = doc.components().analysis().graph();
    for (port, expected) in [
        ("items", "要求 2 sensitive · 敏感字段漏标"),
        ("reserve", "要求 1 public · 声明一致"),
    ] {
        let node = graph
            .nodes()
            .iter()
            .find(|n| n.input_port() == Some(port))
            .unwrap();
        let section = report
            .split("输入节点 ")
            .find(|s| s.starts_with(node.supplied_id()))
            .unwrap();
        assert!(section.contains(expected));
        assert_eq!(section.matches("· 要求 ").count(), 1);
    }
    let limits = limits().obligations.ir_json;
    let mut ir = json::parse(doc.canonical_bytes(), limits).unwrap();
    array_mut(member_mut(&mut ir, "nodes")).reverse();
    let record = &mut array_mut(member_mut(&mut ir, "record_types"))[0];
    array_mut(member_mut(member_mut(record, "definition"), "fields")).reverse();
    let reordered = normalize_document(&encoded(&ir), limits).unwrap();
    assert_eq!(
        report,
        review_input_labels(&reordered, &rules, 8192).unwrap()
    );
}

#[test]
fn missing_label_member_is_a_structural_error_not_a_public_default() {
    use crate::{
        contracts::ContractError,
        declarations::{DeclarationError, DeclarationErrorKind},
        nodes::NodeError,
    };
    let (doc, _, _) = hand("stock-sensitive");
    let invalid = std::str::from_utf8(doc.canonical_bytes())
        .unwrap()
        .replacen(r#""label":"sensitive","#, "", 1);
    assert!(matches!(
        check_canonical_document(invalid.as_bytes(), limits().obligations.ir_json),
        Err(DocumentError::Ir(ContractError::Node(NodeError::Input(
            DeclarationError::Structure { kind: DeclarationErrorKind::MissingMember, path }
        )))) if path == "/record_types/0/definition/fields/2/label"
    ));
}

#[test]
fn names_use_exact_unicode_and_nested_fields_do_not_count_as_top_level() {
    let ir = include_bytes!("../../../tests/fixtures/v0.2/migrated/type.jcs");
    let doc = check_canonical_document(ir, limits().obligations.ir_json).unwrap();
    let composed = InputLabelRequirement {
        input: "\u{10000}",
        field: "é",
        expected: Sensitive,
    };
    let decomposed = InputLabelRequirement {
        field: "e\u{301}",
        expected: Public,
        ..composed
    };
    let report = review_input_labels(&doc, &[composed, decomposed], 8192).unwrap();
    assert!(report.contains("要求 1 sensitive · 敏感字段漏标"));
    assert!(report.contains("要求 2 public · 声明一致"));
    let nested = InputLabelRequirement {
        input: "引号\"\\/\u{2028}",
        field: "nested.é",
        expected: Public,
    };
    assert!(matches!(
        review_input_labels(&doc, &[nested], 8192),
        Err(ExplanationError::InputLabelRequirement {
            number: 1,
            reason: "unknown top-level field"
        })
    ));
}

#[test]
fn invalid_requirements_and_exhausted_output_return_no_partial_report() {
    let (doc, _, _) = hand("stock-baseline");
    let stock = REQUIRED[2];
    for (other, expected) in [
        (stock, "duplicate field"),
        (
            InputLabelRequirement {
                expected: Public,
                ..stock
            },
            "duplicate field",
        ),
        (
            InputLabelRequirement {
                input: "catalog",
                ..stock
            },
            "unknown input",
        ),
        (
            InputLabelRequirement {
                input: "Items",
                ..stock
            },
            "unknown input",
        ),
        (
            InputLabelRequirement {
                field: "private-test-token\n",
                ..stock
            },
            "unknown top-level field",
        ),
    ] {
        let error = review_input_labels(&doc, &[stock, other], 8192).unwrap_err();
        assert!(!error.to_string().contains("private-test-token"));
        assert!(
            matches!(error, ExplanationError::InputLabelRequirement { number: 2, reason } if reason == expected)
        );
    }
    let report = review_input_labels(&doc, &REQUIRED, 8192).unwrap();
    assert_eq!(
        report,
        review_input_labels(&doc, &REQUIRED, report.len()).unwrap()
    );
    assert!(matches!(
        review_input_labels(&doc, &REQUIRED, report.len() - 1),
        Err(ExplanationError::OutputLimit)
    ));
}

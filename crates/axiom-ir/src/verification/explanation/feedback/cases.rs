use super::*;
use Finding::*;
use ReplayProfile::{MapFilterJoinGroupV0_3, MapFilterJoinV0_2, MapFilterV0_1};

const ORDERS: &str = include_str!("../../../../examples/rax/orders-wrong-add.rax");
const JOIN: &str = include_str!("../../../../examples/rax/tiers-wrong-region-join.rax");
const TIERS: &str = include_str!("../../../../examples/rax/tiers.json");

fn order(subtotal: usize, discount: usize) -> Run<'static> {
    let rows = format!(
        r#"{{"orders":[{{"order_id":"b","state":"settled","subtotal_cents":"{subtotal}","discount_cents":"{discount}"}}]}}"#
    );
    Run::new(ORDERS, &rows, MapFilterV0_1)
}

fn only(facts: &[Fact], kind: ObligationKind) -> &Fact {
    let mut selected = facts.iter().filter(|f| f.kind == kind);
    let first = selected.next().unwrap();
    assert!(selected.next().is_none());
    first
}

#[test]
fn same_range_only_and_zero_instances() {
    let run = order(90000, 20000);
    let mut selected = run.collect(&[ContractGuarantee, NumericRange]);
    assert_eq!(selected.len(), 3);
    selected.reverse();
    let (facts, report) = run.review(&selected, 8192).unwrap();
    let target = only(&facts, ContractGuarantee);
    let range = facts
        .iter()
        .find(|f| matches!(f.finding, Overflow { .. }))
        .unwrap();
    let Overflow {
        site,
        operands,
        mathematical,
        bounds,
    } = &range.finding
    else {
        unreachable!()
    };
    assert_eq!(target.outcome, TargetViolated);
    assert!(
        matches!(&target.finding, ProgramRange { site: s, range_target: Some(id) } if s == site && id == &range.target)
    );
    assert_eq!((range.line, range.column), (48, 20));
    assert_eq!(site.key, "b");
    assert_eq!(site.path, ["fields", "0", "expression"]);
    assert_eq!(operands, &["20000", "90000"]);
    assert_eq!(mathematical, "110000");
    assert_eq!(bounds, &["0", "100000"]);
    assert!(
        facts
            .iter()
            .any(|f| f.finding == Instances(0) && f.outcome == TargetNotViolated)
    );
    for fragment in [
        "numeric-range 48:20",
        "行键 \"b\"",
        "20000 和 90000",
        "数学值 110000 超出闭区间 [0, 100000]",
        "零实例",
        &range.target,
        &range.observation,
    ] {
        assert!(report.contains(fragment), "{report}");
    }
    selected.retain(|(id, _)| id != &range.target);
    let (missing, text) = run.review(&selected, 8192).unwrap();
    assert!(matches!(
        only(&missing, ContractGuarantee).finding,
        ProgramRange {
            range_target: None,
            ..
        }
    ));
    assert!(text.contains("未取得同位置见证") && !text.contains("110000"));
}

#[test]
fn admission_formula_and_range_boundary() {
    for (discount, outcome, finding, label) in [
        (
            100001,
            InputRejected,
            Input {
                reason: "range".into(),
                interface: "orders".into(),
                rows: vec![0],
                path: vec!["discount_cents".into()],
            },
            "输入拒绝",
        ),
        (21, PreRejected, Pre("false".into()), "前提拒绝"),
        (5, TargetViolated, GuaranteeFalse, "保证求值成功，结果为假"),
        (0, TargetNotViolated, GuaranteeHeld, "本次未违反保证"),
    ] {
        let run = order(20, discount);
        let (facts, text) = run
            .review(&run.collect(&[ContractGuarantee]), 4096)
            .unwrap();
        let f = only(&facts, ContractGuarantee);
        assert_eq!(f.outcome, outcome);
        assert_eq!(f.finding, finding);
        assert!(text.contains(label) && !text.contains("程序求值失败"));
        if outcome == InputRejected {
            assert!(text.contains("discount_cents") && !text.contains("100001"));
        }
    }
    for (subtotal, discount) in [(90000, 10000), (0, 0)] {
        let run = order(subtotal, discount);
        let (facts, text) = run.review(&run.collect(&[NumericRange]), 4096).unwrap();
        assert_eq!(facts.len(), 2);
        assert!(facts.iter().all(|f| f.finding == Instances(1)));
        assert_eq!(text.matches("已检查 1 个实例").count(), 2);
    }
    let source = ORDERS
        .replace(
            "n.net_cents == o.subtotal_cents -",
            "n.net_cents == o.subtotal_cents +",
        )
        .replace(
            "net_cents: o.subtotal_cents +",
            "net_cents: o.subtotal_cents -",
        );
    let mut formula = order(90000, 20000);
    formula.compiled = compile(&source).unwrap();
    formula.source = &source;
    let (facts, text) = formula
        .review(&formula.collect(&[ContractGuarantee]), 4096)
        .unwrap();
    assert_eq!(only(&facts, ContractGuarantee).finding, FormulaFault);
    assert!(text.contains("保证公式求值失败") && !text.contains("程序求值失败"));
}

#[test]
fn only_direct_join_failure_names_matching_rows() {
    let rows = TIERS.replace(
        r#""order_id": "O1", "region": "north""#,
        r#""order_id": "O1", "region": "south""#,
    );
    let kinds = [ContractGuarantee, RowCoverage, KeyCardinality];
    for (rows, expected) in [(TIERS, vec!["C1", "C2"]), (&rows, vec![])] {
        let run = Run::new(JOIN, rows, MapFilterJoinV0_2);
        let (facts, report) = run.review(&run.collect(&kinds), 8192).unwrap();
        let guarantee = only(&facts, ContractGuarantee);
        assert_eq!(guarantee.outcome, TargetViolated);
        assert_eq!(guarantee.related, Some(("连接条件", 45, 19)));
        assert!(report.contains("相关连接条件 45:19"));
        let JoinFault {
            left,
            right,
            matches,
            ..
        } = &guarantee.finding
        else {
            panic!("{report}")
        };
        assert_eq!(left, "O1");
        assert_eq!(right, &expected);
        assert_eq!(*matches, expected.len());
        assert!(report.contains(&format!(
            "左键 \"O1\" 匹配 {} 行，右键 {expected:?}",
            expected.len()
        )));
        for kind in [RowCoverage, KeyCardinality] {
            let f = only(&facts, kind);
            assert_eq!(f.outcome, TargetNotViolated);
            assert_eq!(f.finding, NotReady("join-match".into()));
        }
        assert_eq!(
            report.matches("未就绪（join-match），本次不适用").count(),
            2
        );
        assert!(!report.contains("已就绪"));
    }
    let unique = TIERS.replacen("north", "south", 1);
    for (rows, expected) in [
        (&unique, GuaranteeFalse),
        (&unique.replace("silver", "gold"), GuaranteeHeld),
    ] {
        let run = Run::new(JOIN, rows, MapFilterJoinV0_2);
        let (facts, report) = run.review(&run.collect(&kinds), 8192).unwrap();
        assert_eq!(only(&facts, RowCoverage).finding, Ready);
        assert_eq!(only(&facts, KeyCardinality).finding, Ready);
        assert_eq!(only(&facts, ContractGuarantee).finding, expected);
        assert!(!report.contains("右键") && !report.contains("C2"));
    }
}

#[test]
fn conservation_is_relative_to_the_direct_source() {
    let run = Run::new(
        include_str!("../../../../examples/rax/usage-wrong-unit-sum.rax"),
        include_str!("../../../../examples/rax/usage.json"),
        MapFilterJoinGroupV0_3,
    );
    let (facts, report) = run
        .review(&run.collect(&[ContractGuarantee, GroupConservation]), 4096)
        .unwrap();
    assert_eq!(only(&facts, GroupConservation).finding, Ready);
    assert_eq!(only(&facts, ContractGuarantee).finding, GuaranteeFalse);
    assert!(report.contains("相对直接来源，组内与全局守恒均已检查"));
    assert!(report.contains("保证求值成功，结果为假"));
}

#[test]
fn atomic_review_rejects_stale_or_swapped_material_and_over_budget() {
    let mut run = order(90000, 20000);
    let selection = run.collect(&[ContractGuarantee, NumericRange]);
    let (_, report) = run.review(&selection, 8192).unwrap();
    assert_eq!(run.review(&selection, report.len()).unwrap().1, report);
    assert!(matches!(
        run.review(&selection, report.len() - 1),
        Err(ExplanationError::OutputLimit)
    ));
    assert!(run.review(&[], 8192).is_err());
    let mut duplicate = selection.clone();
    duplicate.push(selection[0].clone());
    assert!(matches!(
        run.review(&duplicate, 8192),
        Err(Binding("duplicate target"))
    ));
    let mut tampered = selection.clone();
    tampered.last_mut().unwrap().1[0] ^= 1;
    let mut swapped = selection.clone();
    swapped[0].1.clone_from(&selection[1].1);
    for invalid in [tampered, swapped] {
        assert!(matches!(
            run.review(&invalid, 8192),
            Err(ExplanationError::Replay { .. })
        ));
    }
    let other = order(90001, 20000);
    assert!(matches!(
        other.review(&selection, 8192),
        Err(ExplanationError::Replay { .. })
    ));
    let input = run.input(&selection[0].0);
    let sensitive = crate::replay::tests::with_sensitive_declaration(input.document);
    assert!(matches!(
        read(
            ReplayInput {
                document: &sensitive,
                ..input
            },
            run.profile,
            &selection[0].1
        ),
        Err(Binding("non-public declaration"))
    ));
    let good = include_str!("../../../../examples/rax/orders.rax");
    let mut other = Run::new(good, r#"{"orders":[]}"#, MapFilterV0_1);
    other.world.clone_from(&run.world);
    assert!(other.review(&selection, 8192).is_err());
    run.profile = MapFilterJoinV0_2;
    assert!(matches!(
        run.review(&selection, 8192),
        Err(ExplanationError::Replay { .. })
    ));
    run.profile = MapFilterV0_1;
    let moved = format!("\n{ORDERS}");
    assert_eq!(
        compile(&moved).unwrap().document().document_id(),
        run.compiled.document().document_id()
    );
    run.source = &moved;
    assert!(matches!(run.review(&selection, 8192), Err(Binding(_))));
}

#[test]
fn a_partial_location_never_links_even_when_the_row_or_expression_agrees() {
    let run = order(90000, 20000);
    let selection = run.collect(&[ContractGuarantee, NumericRange]);
    // 单独测关联函数。重放层会更早拒绝任何改过的观察。
    for part in ["anchor", "path", "node", "key"] {
        let (mut facts, _) = run.review(&selection, 8192).unwrap();
        let site = facts
            .iter_mut()
            .find_map(|f| match &mut f.finding {
                Overflow { site, .. } => Some(site),
                _ => None,
            })
            .unwrap();
        match part {
            "anchor" => site.anchor.push('x'),
            "path" => site.path.push("x".into()),
            "node" => site.node.push('x'),
            "key" => site.key.push('x'),
            _ => unreachable!(),
        }
        link(&mut facts).unwrap();
        assert!(matches!(
            only(&facts, ContractGuarantee).finding,
            ProgramRange {
                range_target: None,
                ..
            }
        ));
    }
}

#[test]
fn failed_group_sum_does_not_invent_operands_or_claim_conservation() {
    let source =
        include_str!("../../../../examples/rax/usage.rax").replace("Int<0..=100000>", "Int<0..=9>");
    let run = Run::new(
        &source,
        include_str!("../../../../examples/rax/usage.json"),
        MapFilterJoinGroupV0_3,
    );
    let (facts, report) = run
        .review(&run.collect(&[GroupConservation]), 4096)
        .unwrap();
    let group = only(&facts, GroupConservation);
    assert_eq!(group.outcome, TargetNotViolated);
    assert_eq!(group.finding, NotReady("range".into()));
    assert!(report.contains("本次不适用") && !report.contains("均已检查"));
    assert!(matches!(
        run.review(&run.collect(&[NumericRange]), 8192),
        Err(Binding("not binary"))
    ));
}

#[test]
fn escaped_keys_cannot_add_report_lines() {
    let input = TIERS.replace("O1", r#"O1\n\"伪行"#);
    let run = Run::new(JOIN, &input, MapFilterJoinV0_2);
    let (facts, text) = run
        .review(&run.collect(&[ContractGuarantee]), 4096)
        .unwrap();
    assert!(
        matches!(&only(&facts, ContractGuarantee).finding, JoinFault { left, .. } if left == "O1\n\"伪行")
    );
    assert!(text.contains(r#"O1\n\"伪行"#) && !text.contains("\n\"伪行"));
}

use super::*;

#[test]
fn context_binds_the_whole_candidate_and_preserves_budgets() {
    let (doc, set, _) = hand(AX_B01[2]);
    let (fixed, fixed_set, _) = hand(AX_B01[0]);
    let limits = limits().obligations.ir_json;
    let id = guarantee(&set);
    let show = |doc, set, id, limit| explain_obligation_context(doc, set, id, limits, limit);
    let report = show(&doc, &set, id, 64_000).unwrap();
    assert_eq!(show(&doc, &set, id, report.len()).unwrap(), report);
    assert!(matches!(
        show(&doc, &set, id, report.len() - 1),
        Err(ExplanationError::OutputLimit)
    ));
    let mut small = limits;
    small.max_input_bytes = doc.canonical_bytes().len() - 1;
    assert!(matches!(
        explain_obligation_context(&doc, &set, id, small, 64_000),
        Err(ExplanationError::Json(_))
    ));
    for (other, other_set, target) in [
        (&fixed, &set, id),
        (&doc, &fixed_set, guarantee(&fixed_set)),
        (&fixed, &fixed_set, id),
        (&doc, &set, &id[..15]),
        (&doc, &set, doc.components().contracts()[1].id()),
    ] {
        assert!(matches!(
            show(other, other_set, target, 64_000),
            Err(ExplanationError::Binding(_))
        ));
    }

    // 原始数组与规范顺序不同。接口、前驱和 bound 仍须指回规范 IR 的同一位置。
    let mut ir = json::parse(doc.canonical_bytes(), limits).unwrap();
    for group in ["nodes", "contracts"] {
        array_mut(member_mut(&mut ir, group)).reverse();
    }
    let normalized = normalize_document(&encoded(&ir), limits).unwrap();
    assert_eq!(normalized.canonical_bytes(), doc.canonical_bytes());
    assert_eq!(show(&normalized, &set, id, report.len()).unwrap(), report);
}

#[test]
fn order_bindings_distinguish_source_row_lookup_and_arithmetic() {
    let (doc, set, _) = hand(AX_B01[2]);
    let report = explain_obligation_context(
        &doc,
        &set,
        guarantee(&set),
        limits().obligations.ir_json,
        64_000,
    )
    .unwrap();
    for line in [
        "/contracts/0/definition/expression/body  le",
        "/contracts/1/definition/expression  forall_rows input \"orders\"",
        "/then/subject/keys/0/record  bound 0 ← /contracts/1/definition/expression/table",
        "/then/none  literal_bool false",
        "/then/some/left/record  bound 0 ← /contracts/1/definition/expression/body/then/subject",
        "/then/some/right  int_sub [0..=100000]",
        "/then/some/right/left/record  bound 1 ← /contracts/1/definition/expression/table",
        "/else/subject/keys/0/record  bound 0 ← /contracts/1/definition/expression/table",
        "/else/none  literal_bool true",
        "/else/some  literal_bool false",
        "/nodes/2/definition/predicate/values/1  not",
        "/nodes/0/definition/fields/0/expression/left/record  bound 0 ← /nodes/2",
        "被排除的键不属于该筛选的 row-coverage 期望键",
    ] {
        assert!(report.contains(line), "{line}");
    }
    let map = set
        .obligations()
        .iter()
        .find(|o| {
            o.kind() == ObligationKind::NumericRange
                && matches!(
                    o.subject(limits().obligations.ir_json).unwrap(),
                    crate::obligations::ObligationSubject::Node { .. }
                )
        })
        .unwrap();
    let context =
        explain_obligation_context(&doc, &set, map.id(), limits().obligations.ir_json, 64_000)
            .unwrap();
    assert!(context.contains("/contracts/0/definition  assume"));
    assert!(context.contains("/nodes/0/definition/fields/0/expression  int_sub [0..=100000]"));
    assert!(!context.contains("/contracts/1/definition"));
}

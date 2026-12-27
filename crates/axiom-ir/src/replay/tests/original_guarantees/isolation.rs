use super::{cases::*, *};

// 原程序同时要求检票与提醒正确、记录存在。候选只保留存在性，
// 保证目标从两个变成一个，旧目标须逐一复核且不能各领一份预算。
pub(super) fn two_guarantees() -> CanonicalDocument {
    let parse =
        |name| json::parse(program(name).document().canonical_bytes(), limits().ir_json).unwrap();
    let mut first = parse("original");
    let mut second = parse("weak");
    let extra = array_mut(member_mut(&mut second, "contracts"))
        .drain(..)
        .find(|c| text(get(c, "definition"), "role") == "guarantee")
        .unwrap();
    array_mut(member_mut(&mut first, "contracts")).push(extra);
    crate::document::normalize_document(&encoded(&first), limits().ir_json).unwrap()
}

#[test]
fn one_budget_for_all_original_guarantees_and_no_partial_findings() {
    let w = world("ABC");
    let old = two_guarantees();
    let left = preview(&old, &w);
    let candidate = program("weak");
    let run = |cap| -> Review<_> {
        let (right, result) = trial(&left, candidate.document(), &w, cap);
        let full = result?;
        let (section, usage) = full.section(&left, &right, usize::MAX)?;
        Ok((full, section, usage))
    };
    let (full, section, usage) = run(caps()).unwrap();
    assert_eq!(full.entries.len(), 2);
    assert_eq!(section.matches("原保证目标 ").count(), 2);
    assert_eq!(section.len(), usage.output_bytes);
    for Checked {
        source: goal,
        finding: result,
    } in &full.entries
    {
        if goal.goal.contract == full.candidate.goal.contract {
            assert_eq!(result, &Finding::Holds);
        } else {
            assert!(matches!(result, Finding::False(RowDiagnosis::Explained(_))));
        }
    }
    eprintln!(
        "two guarantees, ABC: material={} usage={usage:?}",
        full.material
    );
    let mut exact = caps();
    exact.material = full.material;
    macro_rules! check {
        ($($field:ident => $resource:ident),+) => {{
            $(exact.work.$field=usage.$field;)+
            let (at_limit, display, work)=run(exact).unwrap();
            assert_eq!(at_limit.entries,full.entries);
            assert_eq!(at_limit.work,full.work);
            assert_eq!(work,usage);
            assert_eq!(display,section);
            $(
                assert!(usage.$field > 0, "missing budget coverage for {}",stringify!($field));
                let mut short=exact;
                short.work.$field-=1;
                assert_eq!(run(short).unwrap_err(),Stop::Work(R::$resource));
            )+
        }}
    }
    check!(
        rows => Rows, type_items => TypeItems, evaluation_steps => EvaluationSteps,
        comparisons => Comparisons, value_cells => ValueCells, digit_work => DigitWork,
        integer_digits => IntegerDigits, text_bytes => TextBytes, path_bytes => PathBytes,
        output_bytes => OutputBytes
    );
    exact.material -= 1;
    assert_eq!(run(exact).unwrap_err(), Stop::MaterialLimit);
    // 原侧准备超限也不影响正常预览。
    exact.material = 0;
    assert_eq!(run(exact).unwrap_err(), Stop::MaterialLimit);
}

#[test]
fn existing_preview_limits_are_neither_borrowed_nor_downgraded() {
    let w = world("ABC");
    let left = preview(program("original").document(), &w);
    let candidate = program("weak");
    let right = preview(candidate.document(), &w);
    let size = right.total_artifact_bytes();
    let execute = |n| {
        let mut budget = preview_limits();
        budget.max_total_artifact_bytes = n;
        probe(
            &left,
            candidate.document().canonical_bytes(),
            &w,
            &generator(),
            budget,
            caps(),
        )
    };
    let (exact, report) = execute(size).unwrap();
    assert_eq!(exact.total_artifact_bytes(), size);
    let unchanged = left.explain_change(&right, 1 << 20).unwrap();
    assert!(unchanged.contains("归因未确定"));
    assert_eq!(
        left.explain_change(&exact, unchanged.len()).unwrap(),
        unchanged
    );
    assert!(matches!(
        left.explain_change(&exact, unchanged.len() - 1),
        Err(crate::verification::ExplanationError::OutputLimit)
    ));
    assert!(matches!(report.unwrap().single(), Finding::False(_)));
    let Some(error) = execute(size - 1).err() else {
        panic!("preview overrun hidden")
    };
    let mut budget = preview_limits();
    budget.max_total_artifact_bytes = size - 1;
    assert_eq!(
        Some(error),
        preview_verification(
            candidate.document().canonical_bytes(),
            &w,
            &generator(),
            None,
            budget
        )
        .err()
    );
    // 整批失败不能给下一次调用留下旧任务或结果。
    let (_, again) = execute(size).unwrap();
    assert!(matches!(again.unwrap().single(), Finding::False(_)));
}

#[test]
fn one_candidate_table_suffices_even_when_both_versions_have_multiple_guarantees() {
    let w = world("ABC");
    let doc = two_guarantees();
    let left = preview(&doc, &w);
    let (right, checked) = trial(&left, &doc, &w, caps());
    let mut report = checked.unwrap();
    assert_eq!(binding::targets(&right).count(), 2);
    assert_eq!(report.work.rows, 6);
    assert_eq!(report.entries.len(), 2);
    report.entries.swap(0, 1);
    assert_eq!(report.validate(&left, &right), Err(Stop::Binding));
    report.entries.swap(0, 1);
    report.validate(&left, &right).unwrap();
    let mut short = caps();
    short.material = report.material - 1;
    assert_eq!(
        trial(&left, &doc, &w, short).1.unwrap_err(),
        Stop::MaterialLimit
    );
    for ((_, p), Checked { finding, .. }) in binding::targets(&right).zip(report.entries) {
        match finding {
            Finding::Holds => assert_eq!(
                p.replay.observation.outcome(),
                ReplayOutcome::TargetNotViolated
            ),
            Finding::False(row) => assert_eq!(row, p.replay.diagnosis),
            Finding::FormulaFault => panic!("班次两项原保证均不应发生公式故障"),
        }
    }
}

#[test]
fn recheck_parser_has_its_own_byte_value_and_depth_limits() {
    let w = world("ABC");
    let left = preview(program("original").document(), &w);
    let candidate = program("weak");
    let run = |cap| trial(&left, candidate.document(), &w, cap).1;
    // 本例复核额外解析的最大正文是原 IR，其他为保证定义及观察。
    let mut cap = caps();
    cap.work.ir_json.max_input_bytes = left.document().canonical_bytes().len();
    assert!(run(cap).is_ok());
    cap.work.ir_json.max_input_bytes -= 1;
    assert_eq!(
        run(cap).unwrap_err(),
        Stop::JsonLimit(json::ResourceLimit::InputBytes)
    );
    let mut cap = caps();
    cap.work.ir_json.max_values = 1;
    assert_eq!(
        run(cap).unwrap_err(),
        Stop::JsonLimit(json::ResourceLimit::Values)
    );
    let mut cap = caps();
    cap.work.ir_json.max_nesting = 1;
    assert_eq!(
        run(cap).unwrap_err(),
        Stop::JsonLimit(json::ResourceLimit::Nesting)
    );
}

use super::*;

#[test]
fn preview_binding_and_observation_limits_survive_recheck_failures() {
    let w = world("ABC");
    let g = cli_generator();
    let old = program("original");
    let next = program("weak");
    let left =
        preview_verification(old.document().canonical_bytes(), &w, &g, None, PREVIEW).unwrap();
    let ir = next.document().canonical_bytes();
    let (right, result) = probe(&left, ir, &w, &g, PREVIEW, caps()).unwrap();
    assert!(result.is_ok());
    // 同 IR、P2、输入、生成器和结论，不同的重放额度也会改变观察原件。
    let mut other = PREVIEW;
    other.replay.rows -= 1;
    let wrong = preview_verification(ir, &w, &g, None, other).unwrap();
    let stale = compare(&left, &wrong, &result, LIMIT).unwrap();
    assert_eq!(stale.extra, Err(Stop::Binding));
    assert_eq!(stale.text, base(&left, &wrong, LIMIT).unwrap());
    assert_ne!(stale.text, base(&left, &right, LIMIT).unwrap());

    let ab = world("AB");
    let mut none = caps();
    none.material = 0;
    let (wrong, missing) = probe(&left, ir, &ab, &g, PREVIEW, none).unwrap();
    assert_eq!(missing.as_ref().unwrap_err(), &Stop::MaterialLimit);
    assert!(matches!(
        compare(&left, &wrong, &missing, LIMIT),
        Err(ExplanationError::Binding("comparison world"))
    ));
    let (wrong, missing) = probe(&left, ir, &w, &generator(), PREVIEW, none).unwrap();
    assert!(matches!(
        compare(&left, &wrong, &missing, LIMIT),
        Err(ExplanationError::Binding("comparison generator"))
    ));
    let mut short = PREVIEW;
    short.max_total_artifact_bytes = right.total_artifact_bytes() - 1;
    let error = preview_verification(ir, &w, &g, None, short).err().unwrap();
    for cap in [none, caps()] {
        let actual = probe(&left, ir, &w, &g, short, cap).err().unwrap();
        assert_eq!(actual, error);
    }
}

#[test]
fn formula_faults_on_either_side_survive_both_full_and_reduced_reports() {
    let (strict, weak, abc) = failures::fault_pair();
    let strict = compile(&strict).unwrap();
    let weak = compile(&weak).unwrap();
    let w = strict.input_world(abc.as_bytes()).unwrap();
    let g = cli_generator();
    for (old, new, candidate_fault) in [(&strict, &weak, false), (&weak, &strict, true)] {
        let left =
            preview_verification(old.document().canonical_bytes(), &w, &g, None, PREVIEW).unwrap();
        let ir = new.document().canonical_bytes();
        let (right, result) = probe(&left, ir, &w, &g, PREVIEW, caps()).unwrap();
        let main = base(&left, &right, LIMIT).unwrap();
        assert!(main.contains("formula-fault"));
        let full = compare(&left, &right, &result, LIMIT).unwrap();
        let tail = full.text.strip_prefix(&main).unwrap();
        assert_eq!(full.extra.unwrap().output_bytes, tail.len());
        assert!(!tail.contains("违反这项原保证"));
        assert!(!tail.contains("规范合取子句"));
        assert!(!tail.contains("实现修正"));
        if candidate_fault {
            let goal = new.guarantee().unwrap().id();
            assert!(tail.contains(&format!("候选保证 {goal} 自身公式求值失败")));
            assert!(tail.contains("满足这项原保证"));
        } else {
            assert!(tail.contains("原保证公式求值失败，无法判定真假"));
            assert!(!tail.contains("满足这项原保证"));
        }
        let short = compare(&left, &right, &result, full.text.len() - 1).unwrap();
        assert_eq!(short.extra, Err(Stop::ReportLimit));
        assert_eq!(short.text, main);
    }
}

#[test]
fn an_unexplained_false_does_not_acquire_a_row_during_rendering() {
    let w = world("missing");
    let left = preview(program("original").document(), &w);
    let (right, result) = trial(&left, program("repair").document(), &w, caps());
    let main = base(&left, &right, LIMIT).unwrap();
    let full = compare(&left, &right, &result, LIMIT).unwrap();
    let tail = full.text.strip_prefix(&main).unwrap();
    assert!(tail.contains("违反这项原保证，缺少可靠的逐行解释"));
    assert!(!tail.contains("命中行"));
    assert!(!tail.contains("实际为"));
    assert!(!tail.contains("公式求值失败"));
}

#[test]
fn ordinary_and_nested_previews_cannot_consume_the_callers_task() {
    let w = world("ABC");
    let ab = world("AB");
    let old = program("misbound");
    let new = program("deleted-warn");
    let left = preview(old.document(), &w);
    let ir = new.document().canonical_bytes();
    let mut outer = Probe::new(&left, caps());
    let mut nested = false;
    let right = crate::verification::preview_with(
        ir,
        &w,
        &generator(),
        None,
        preview_limits(),
        |profile, input, limits| {
            if !nested {
                // 在外层任务已就绪但尚未消费时，插入同一线程的普通预览与另一份复核。
                nested = true;
                let inner_left = preview(old.document(), &ab);
                let (inner_right, inner) =
                    probe(&inner_left, ir, &ab, &generator(), preview_limits(), caps()).unwrap();
                assert_eq!(inner.as_ref().unwrap().single(), &Finding::Holds);
                assert!(outer.task.is_some());
                let short = compare(&inner_left, &inner_right, &inner, LIMIT).unwrap();
                assert!(short.text.contains("满足这项原保证"));
            }
            run(profile, input, limits, Trace::Recheck(&mut outer))
        },
    )
    .unwrap();
    assert!(nested && outer.task.is_none());
    let result = outer.complete(&left, &right);
    let complete = compare(&left, &right, &result, LIMIT).unwrap();
    let main = base(&left, &right, LIMIT).unwrap();
    let section = complete.text.strip_prefix(&main).unwrap();
    assert!(section.contains("违反这项原保证"));
    assert!(section.contains("应为 78，实际为 82"));
}

#[test]
fn changing_only_the_second_candidate_observation_invalidates_the_section() {
    let w = world("ABC");
    let g = cli_generator();
    let old = program("original");
    let left =
        preview_verification(old.document().canonical_bytes(), &w, &g, None, PREVIEW).unwrap();
    let doc = isolation::two_guarantees();
    let ir = doc.canonical_bytes();
    let (right, result) = probe(&left, ir, &w, &g, PREVIEW, caps()).unwrap();
    let second = binding::targets(&right).nth(1).unwrap().0.id();
    let different = crate::verification::preview_with(
        ir,
        &w,
        &g,
        None,
        PREVIEW,
        |profile, input, mut limits| {
            if input.obligation_id == second {
                limits.rows -= 1;
            }
            diagnose_target(profile, input, limits)
        },
    )
    .unwrap();
    let old = binding::goals(&right, PREVIEW.replay.ir_json).unwrap();
    let new = binding::goals(&different, PREVIEW.replay.ir_json).unwrap();
    assert_eq!(old.len(), 2);
    assert_eq!(old[0], new[0]);
    assert_eq!(old[1].goal, new[1].goal);
    assert_ne!(old[1].observation, new[1].observation);
    assert!(
        compare(&left, &right, &result, LIMIT)
            .unwrap()
            .extra
            .is_ok()
    );
    let stale = compare(&left, &different, &result, LIMIT).unwrap();
    assert_eq!(stale.extra, Err(Stop::Binding));
    assert_eq!(stale.text, base(&left, &different, LIMIT).unwrap());
}

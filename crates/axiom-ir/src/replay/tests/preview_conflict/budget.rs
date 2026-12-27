use super::*;

pub(super) const ROWS: &str = include_str!("../../../../tests/fixtures/trips/conflict.json");

#[test]
fn original_error_and_conflicting_requirement_can_name_different_fields() {
    let p = compile(REPAIR).unwrap();
    let world = p.input_world(ROWS.as_bytes()).unwrap();
    let (r, report) = inspect(&p, &world, limits());
    let RowDiagnosis::Explained(failure) = &r.diagnosis else {
        panic!("expected first failure")
    };
    assert_eq!(failure.key, "A");
    assert_eq!(failure.conjunct_index, Some(0));
    let binding = report.binding.unwrap();
    assert_eq!(binding.contract, failure.contract);
    assert_eq!(binding.query, "service");
    let Outcome::Pair([a, b]) = report.outcome else {
        panic!("expected pair")
    };
    for (side, row, expected) in [(a, "A", "67"), (b, "B", "65")] {
        assert_eq!(side.row, row);
        assert_eq!(side.clause, 1);
        assert_eq!(side.key, "C");
        assert_eq!(side.path, "expression/body/some/values/1");
        assert_eq!(side.field, "warn");
        assert_eq!(side.required, expected);
        assert_eq!(side.operands[1].0, "lead");
    }
    let location = p.failure_locations(REPAIR, &r).unwrap();
    assert_eq!(
        &REPAIR[location.equality.unwrap().bytes],
        "s.gate == t.depart - t.gap"
    );
    assert_eq!(location.values, Some(("65", "67")));
}

// 单独收紧每一个累计项。限额的十进制位数也影响观察成本，须按本次实际用量校准。
fn boundaries(p: &Compiled, world: &[u8], hit: bool, scan_only: bool) {
    let inspect = |p: &Compiled, w: &[u8], cap| compare(p, w, cap, scan_only);
    let (base, full) = inspect(p, world, limits());
    assert!(matches!(full.outcome, Outcome::Pair(_)));
    eprintln!(
        "hit={hit}, scan_only={scan_only}, base {:?}, total {:?}",
        base.usage, full.total
    );
    macro_rules! check {
        ($field:ident, $resource:ident) => {{
            let mut cap = limits();
            cap.$field = full.total.$field;
            for _ in 0..4 {
                let (_, r) = inspect(p, world, cap);
                assert_eq!(r.outcome, full.outcome);
                cap.$field = r.total.$field;
            }
            let (fit, exact) = inspect(p, world, cap);
            assert_eq!(exact.total.$field, cap.$field);
            assert_eq!(exact.outcome, full.outcome);
            assert!(fit.usage.$field < cap.$field);
            cap.$field -= 1;
            let (original, short) = inspect(p, world, cap);
            assert_eq!(original.diagnosis, base.diagnosis);
            assert_eq!(short.outcome, Outcome::Exhausted(ReplayResource::$resource));
            assert!(short.total.$field <= cap.$field);
            // 恰好只够原预览。没有任何附加额度，也不得丢掉原来的源码回指。
            cap.$field = original.usage.$field;
            for _ in 0..4 {
                cap.$field = p.preview(world, &generator(), cap).unwrap().0.usage.$field;
            }
            let (original, empty) = inspect(p, world, cap);
            assert_eq!(original.usage.$field, cap.$field);
            assert_eq!(empty.outcome, Outcome::Exhausted(ReplayResource::$resource));
            assert_eq!(empty.total.$field, cap.$field);
            let loc = p.failure_locations(REPAIR, &original).unwrap();
            if hit {
                assert_eq!(loc.row, Some(match &base.diagnosis {
                    RowDiagnosis::Explained(row) => row.as_ref(),
                    _ => panic!("missing original failure"),
                }));
                assert_eq!(loc.values, Some(("65", "67")));
            } else {
                assert_eq!(original.diagnosis, RowDiagnosis::Unavailable);
                assert!(loc.row.is_none() && loc.values.is_none() && loc.equality.is_none());
            }
        }};
    }
    check!(evaluation_steps, EvaluationSteps);
    check!(value_cells, ValueCells);
    check!(comparisons, Comparisons);
    check!(digit_work, DigitWork);
    check!(text_bytes, TextBytes);
    check!(path_bytes, PathBytes);
    if !scan_only {
        check!(output_bytes, OutputBytes);
    }
}

#[test]
fn every_cumulative_charge_must_fit_after_the_preview_including_on_miss() {
    let p = compile(REPAIR).unwrap();
    let world = p.input_world(ROWS.as_bytes()).unwrap();
    let missing = crate::replay::tests::selected(&world, &[0, 1]);
    for scan_only in [true, false] {
        boundaries(&p, &world, true, scan_only);
        boundaries(&p, &missing, false, scan_only);
    }
}

#[test]
fn errors_before_the_scan_do_not_turn_into_partial_success() {
    let p = compile(REPAIR).unwrap();
    let world = p.input_world(ROWS.as_bytes()).unwrap();
    let ordinary = p.preview(&world, &generator(), limits()).unwrap().0;
    for (cap, stage, resource) in [
        (
            ReplayLimits {
                output_bytes: 0,
                ..limits()
            },
            ReplayStage::Output,
            ReplayResource::OutputBytes,
        ),
        (
            ReplayLimits {
                text_bytes: ordinary.usage.text_bytes - 1,
                ..limits()
            },
            ReplayStage::Diagnosis,
            ReplayResource::TextBytes,
        ),
    ] {
        let error = p
            .preview_base(&world, &generator(), cap, false)
            .err()
            .unwrap();
        assert_eq!(error, ReplayError::ResourceLimit { stage, resource });
        let result = observed(&p, &world, cap);
        assert_eq!(result.err(), Some(error));
    }
}

#[test]
fn text_comparisons_and_retained_copies_charge_the_full_utf8_keys() {
    let p = compile(REPAIR).unwrap();
    let mut costs = Vec::new();
    for prefix in [String::new(), "班🚏".repeat(128)] {
        let rows = ROWS.replace("\"C\"", &format!("\"{prefix}C\""));
        let world = p.input_world(rows.as_bytes()).unwrap();
        let (r, report) = compare(&p, &world, limits(), true);
        let Outcome::Pair([a, b]) = report.outcome else {
            panic!("expected conflict")
        };
        assert_eq!(a.key, format!("{prefix}C"));
        assert_eq!(b.key, a.key);
        costs.push(report.total.text_bytes - r.usage.text_bytes);
    }
    // B 的两个子句各与 A 的对应键比较一次，最后复制两条查询键。
    assert_eq!(costs[1] - costs[0], 6 * 128 * "班🚏".len());
}

#[test]
fn a_different_key_is_not_a_conflict_and_success_keeps_its_rendered_output() {
    let p = compile(REPAIR).unwrap();
    let agreed = ROWS
        .replace(r#""service":"C""#, r#""service":"D""#)
        .replacen(r#""service":"D""#, r#""service":"E""#, 1)
        .replace(r#""gap":"3""#, r#""gap":"5""#);
    let world = p.input_world(agreed.as_bytes()).unwrap();
    let (r, report) = inspect(&p, &world, limits());
    assert_eq!(r.diagnosis, RowDiagnosis::Unavailable);
    assert_eq!(report.outcome, Outcome::NoConflict);

    let own_keys = ROWS
        .replacen(r#""service":"C""#, r#""service":"A""#, 1)
        .replacen(r#""service":"C""#, r#""service":"B""#, 1);
    let world = p.input_world(own_keys.as_bytes()).unwrap();
    let r = checked_preview(&p, &world, limits(), false);
    assert_eq!(r.observation.outcome(), ReplayOutcome::TargetNotViolated);
    assert!(r.conflict.is_none());
}

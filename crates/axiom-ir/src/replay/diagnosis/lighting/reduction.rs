use super::*;
use crate::replay::{ReductionLimits, reduce_witness, tests::selected};

fn both() -> String {
    ORIGINAL.replace("rise: c.peak - c.first", "rise: c.peak")
}

fn budget() -> ReductionLimits {
    ReductionLimits {
        replay: limits(),
        max_attempts: 8,
        max_candidate_bytes: 32_000,
    }
}

#[test]
fn nested_lookup_must_not_replace_or_hide_the_first_failure() {
    let rows = [cue("A", [1, 2, 5]), cue("B", [2, 4, 4])];
    for (declarations, projections, extra, first_without_b) in [
        (
            "marker: public Bool",
            "marker: true",
            "f.marker == (match fades.lookup(c.cue_id) { none => false, some(g) => true })",
            "fall",
        ),
        (
            "active: public Bool, backup: public Bool",
            "active: true, backup: true",
            r#"f.active == (match fades.lookup("B") { none => false, some(g) => true })
                and f.backup == (match fades.lookup(c.cue_id) { none => false, some(g) => true })"#,
            "active",
        ),
    ] {
        let src = both()
            .replace(
                "fall: public Tick",
                &format!("fall: public Tick, {declarations}"),
            )
            .replace(
                "fall: c.last - c.first",
                &format!("fall: c.last - c.first, {projections}"),
            )
            .replace(
                "and f.fall == c.last - c.peak",
                &format!("and f.fall == c.last - c.peak and {extra}"),
            );
        let p = compile(&src).unwrap();
        let g = generator();
        for len in [2, 1] {
            let w = p.input_world(sheet(&rows[..len]).as_bytes()).unwrap();
            let input = provided(&p, &w, &g);
            // 有 B 时先错 fall。只有 A 时，active 在 backup 查找之前就已经失败。
            let first = if len == 1 { first_without_b } else { "fall" };
            for compare in [false, true] {
                assert_eq!(trace_fields(&p, &w, compare).0, first);
            }
            let t = inspect(input, limits()).unwrap();
            assert_eq!(t.diagnosis, RowDiagnosis::Unavailable);
            let r = reduce_witness(MapFilterV0_1, input, budget()).unwrap();
            assert_eq!(r.original.reason, Some("false"));
            assert_eq!(r.original.diagnosis, RowDiagnosis::Unavailable);
            assert_eq!((r.attempts, r.candidate_bytes), (0, 0));
            assert!(r.reduced.is_none());
        }
    }
}

#[test]
fn prefix_and_same_value_sibling_must_leave_the_original_failure() {
    let p = compile(&both().replace("capacity(2)", "capacity(4)")).unwrap();
    let rows = [
        cue("A", [0, 0, 3]),
        cue("B", [1, 2, 5]),
        cue("C", [1, 2, 5]),
        cue("D", [0, 0, 2]),
    ];
    let w = p.input_world(sheet(&rows).as_bytes()).unwrap();
    let g = generator();
    let input = provided(&p, &w, &g);
    let r = reduce_witness(MapFilterV0_1, input, budget()).unwrap();
    assert_eq!(r.attempts, 4);
    let red = r.reduced.unwrap();
    assert_eq!(red.world, selected(&w, &[1]));
    assert_eq!(red.removed_rows, 3);
    assert_eq!(r.original.diagnosis, red.replay.diagnosis);
}

#[test]
fn same_field_and_identical_values_still_keep_the_ordered_operand_names() {
    // last-first 和 last-peak 都算出 3-1=2，实际都读到 1。
    let src = ORIGINAL
        .replace("fall: c.last - c.first", "fall: c.peak")
        .replace("f.rise == c.peak - c.first", "f.fall == c.last - c.first");
    let p = compile(&src).unwrap();
    let w = p
        .input_world(sheet(&[cue("A", [1, 1, 3]), cue("B", [1, 1, 3])]).as_bytes())
        .unwrap();
    let g = generator();
    let run = reduce_witness(MapFilterV0_1, provided(&p, &w, &g), budget()).unwrap();
    let red = run.reduced.unwrap();
    assert_eq!(red.world, selected(&w, &[0]));
    assert_eq!(red.replay.diagnosis, run.original.diagnosis);
    assert_spot(&red.replay, "A", "fall", "2", "1");
    let RowDiagnosis::Explained(row) = red.replay.diagnosis else {
        panic!()
    };
    let RowIssue::ValueMismatch {
        operands: [(l, x), (r, y)],
        ..
    } = row.issue
    else {
        panic!()
    };
    assert_eq!(
        (l.as_str(), x.as_str(), r.as_str(), y.as_str()),
        ("last", "3", "first", "1")
    );
}

#[test]
fn all_legal_pairs_keep_the_first_failing_key_equation_and_values() {
    // 按输入计算期望。原件和 E 的 fall 分别误用 first 和 peak，双错版另把 rise 写成 peak。
    let ticks = (0..=5)
        .flat_map(|a| (a..=5).flat_map(move |b| (b..=5).map(move |c| [a, b, c])))
        .collect::<Vec<_>>();
    assert_eq!(ticks.len(), 56);
    let other = ORIGINAL.replace("fall: c.last - c.first", "fall: c.peak");
    let g = generator();
    for (src, peak, bad_rise, counts) in [
        (ORIGINAL, false, false, [2695, 1225, 0]),
        (&other, true, false, [3100, 2500, 0]),
        (&both(), false, true, [3100, 2500, 400]),
    ] {
        let p = compile(src).unwrap();
        let mut seen = [0; 3];
        let check = |[a, b, c]: [u8; 3]| {
            let fall = if peak { b } else { c - a };
            (fall != c - b, bad_rise && a != 0, fall)
        };
        for &a in &ticks {
            for &b in &ticks {
                let w = p
                    .input_world(sheet(&[cue("A", a), cue("B", b)]).as_bytes())
                    .unwrap();
                let input = provided(&p, &w, &g);
                let run = reduce_witness(MapFilterV0_1, input, budget()).unwrap();
                let (f1, r1, _) = check(a);
                let (f2, r2, _) = check(b);
                if !(f1 || r1 || f2 || r2) {
                    assert_eq!(run.original.observation.outcome(), TargetNotViolated);
                    assert_eq!(run.original.diagnosis, RowDiagnosis::NotApplicable);
                    assert_eq!(run.attempts, 0);
                    assert!(run.reduced.is_none());
                    continue;
                }
                seen[0] += 1;
                seen[1] += usize::from((f1 || r1) && (f2 || r2));
                seen[2] += usize::from(f1 && r1 && f2 && r2);
                let (i, key, row) = if f1 || r1 { (0, "A", a) } else { (1, "B", b) };
                let [first, mid, last] = row;
                let (wrong, _, actual) = check(row);
                if wrong {
                    assert_spot(
                        &run.original,
                        key,
                        "fall",
                        &(last - mid).to_string(),
                        &actual.to_string(),
                    );
                } else {
                    assert_spot(
                        &run.original,
                        key,
                        "rise",
                        &(mid - first).to_string(),
                        &mid.to_string(),
                    );
                }
                assert_eq!(run.attempts, 2);
                let red = run.reduced.unwrap();
                assert_eq!(red.world, selected(&w, &[i]));
                assert_eq!(red.replay.diagnosis, run.original.diagnosis);
                let single = provided(&p, &red.world, &g);
                check_target_replay(
                    red.replay.observation.canonical_bytes(),
                    MapFilterV0_1,
                    single,
                    limits(),
                )
                .unwrap();
            }
        }
        assert_eq!(seen, counts);
    }
}

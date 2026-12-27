use super::{budget::ROWS, *};

#[test]
fn escaped_keys_charge_real_bytes_and_the_second_side_is_atomic() {
    let p = compile(REPAIR).unwrap();
    let label = "站🚏".repeat(128);
    let rows = ROWS
        .replace("\"A\"", r#""A\n\"\\\t""#)
        .replace("\"C\"", &format!("\"{label}\\r\""));
    let world = p.input_world(rows.as_bytes()).unwrap();
    for world in [&world, &crate::replay::tests::selected(&world, &[0, 1])] {
        let (r, scan) = compare(&p, world, limits(), true);
        let (_, full) = inspect(&p, world, limits());
        let lines: Vec<_> = full.display.split_inclusive('\n').collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains(r#"行键 "A\n\"\\\t""#));
        assert!(lines[1].contains(r#"行键 "B""#));
        for line in &lines {
            assert!(line.contains(&format!("service=\"{label}\\r\"")));
            assert!(!line.contains(['\r', '\t']));
        }
        let key_reads = "A\n\"\\\t".len() + 1 + 2 * (label.len() + 1);
        assert_eq!(full.total.text_bytes, scan.total.text_bytes + key_reads);

        // 上限本身也参与编码。每次都以该次原预览的用量校准。
        for available in [lines[0].len(), full.display.len() - 1, full.display.len()] {
            let mut cap = limits();
            cap.output_bytes = r.usage.output_bytes + available;
            for _ in 0..4 {
                let (base, _) = p.preview_base(world, &generator(), cap, false).unwrap();
                cap.output_bytes = base.usage.output_bytes + available;
            }
            let (base, review) = inspect(&p, world, cap);
            assert_eq!(base.usage.output_bytes + available, cap.output_bytes);
            assert_eq!(base.diagnosis, r.diagnosis);
            assert!(review.total.output_bytes <= cap.output_bytes);
            if available == full.display.len() {
                assert_eq!(review.display, full.display);
                assert_eq!(review.outcome, full.outcome);
                assert_eq!(review.total.output_bytes, cap.output_bytes);
            } else {
                assert_eq!(
                    review.outcome,
                    Outcome::Exhausted(ReplayResource::OutputBytes)
                );
                assert!(review.total.output_bytes >= base.usage.output_bytes + lines[0].len());
                assert!(review.display.is_empty() && review.binding.is_none());
            }
        }
    }
}

#[test]
fn second_location_failure_keeps_the_execution_error_but_neither_requirement() {
    let p = compile(REPAIR).unwrap();
    let world = p.input_world(ROWS.as_bytes()).unwrap();
    let (base, scan) = compare(&p, &world, limits(), true);
    let (_, full) = inspect(&p, &world, limits());
    let first_line = full.display.split_inclusive('\n').next().unwrap();
    // 同一子句也要按两条来源保留身份并分别核对位置。
    let paths =
        "expression/body/some/values/1/left".len() + "expression/body/some/values/1/right".len();
    assert_eq!(full.total.path_bytes, scan.total.path_bytes + 2 * paths);
    let cap = ReplayLimits {
        path_bytes: scan.total.path_bytes + paths,
        ..limits()
    };
    let (r, report) = inspect(&p, &world, cap);
    assert_eq!(r.diagnosis, base.diagnosis);
    assert_eq!(
        report.total.output_bytes,
        r.usage.output_bytes + first_line.len()
    );
    assert_eq!(report.total.path_bytes, cap.path_bytes);
    assert_eq!(
        report.outcome,
        Outcome::Exhausted(ReplayResource::PathBytes)
    );
    assert!(report.binding.is_none() && report.display.is_empty());
    assert_eq!(
        p.failure_locations(REPAIR, &r).unwrap().values,
        Some(("65", "67"))
    );
}

#[test]
fn line_numbers_come_from_this_source_even_if_the_ir_is_identical() {
    let src = format!("// 班次🚏\r\n{}", REPAIR.replace('\n', "\r\n"));
    let p = compile(REPAIR).unwrap();
    let shifted = compile(&src).unwrap();
    let world = p.input_world(ROWS.as_bytes()).unwrap();
    let (r, plain) = inspect(&p, &world, limits());
    let (other, extra) = inspect(&shifted, &world, limits());
    assert_eq!(
        r.observation.canonical_bytes(),
        other.observation.canonical_bytes()
    );
    assert_eq!(plain.outcome, extra.outcome);
    assert!(!plain.binding.unwrap().matches(&shifted, &other));
    assert!(plain.display.contains("等式 20:"));
    assert!(extra.display.contains("等式 21:"));
    assert_eq!(
        plain
            .display
            .replace("查找 17:", "查找 18:")
            .replace(" 20:", " 21:"),
        extra.display
    );
}

#[test]
fn a_missing_first_lookup_does_not_invent_an_executed_comparison() {
    let p = compile(REPAIR).unwrap();
    // A 查缺席的 D。B、C 的实际查找命中，冲突发生在另一个键 C。
    let rows = ROWS.replacen(r#""service":"C""#, r#""service":"D""#, 1);
    let world = p.input_world(rows.as_bytes()).unwrap();
    let (r, report) = inspect(&p, &world, limits());
    assert_eq!(r.diagnosis, RowDiagnosis::Unavailable);
    let loc = p.failure_locations(REPAIR, &r).unwrap();
    assert!(loc.row.is_none() && loc.values.is_none() && loc.equality.is_none());
    let Outcome::Pair([a, b]) = report.outcome else {
        panic!("B、C 对 C.gate 的要求不同")
    };
    assert_eq!((a.row.as_str(), a.required.as_str()), ("B", "67"));
    assert_eq!((b.row.as_str(), b.required.as_str()), ("C", "65"));
    assert_eq!(a.field, "gate");
    assert_eq!(b.field, "gate");
    assert!(report.display.lines().all(|s| s.starts_with("规范要求")));
}

use super::*;

// 保留 0..=120 的字段类型。只撤去 gap 的前提，再将实现改为直接投影，
// 让同一笔 1 - 2 分别出现在前提拒绝、程序故障、公式故障和未执行分支中。
fn relaxed() -> String {
    REPAIR.replace("t.gap <= t.depart and ", "")
}

fn projected() -> String {
    relaxed().replace("gate: t.depart - t.gap", "gate: t.depart")
}

fn trips(p: &Compiled, key: char, gaps: &[u8]) -> Vec<u8> {
    let rows: Vec<_> = "ABC".chars().zip(gaps).map(|(id, gap)| {
        format!(
            r#"{{"id":"{id}","service":"{key}","depart":"1","gap":"{gap}","lead":"0","buffer":"0"}}"#
        )
    }).collect();
    assert_eq!(rows.len(), gaps.len());
    p.input_world(format!(r#"{{"trips":[{}]}}"#, rows.join(",")).as_bytes())
        .unwrap()
}

#[test]
fn a_missing_output_does_not_execute_the_subtraction() {
    let p = compile(&projected()).unwrap();
    // 两行均查 C，B 要求 0。只改 A 的提前量，提醒时刻始终为 1。
    for gap in [2, 1, 0] {
        let (original, report) = inspect(&p, &trips(&p, 'C', &[gap, 1]), limits());
        assert_eq!(
            original.observation.outcome(),
            ReplayOutcome::TargetViolated
        );
        assert_eq!(original.reason, Some("false"));
        assert_eq!(original.diagnosis, RowDiagnosis::Unavailable);
        match gap {
            2 => assert!(matches!(report.outcome, Outcome::OutOfRange)),
            1 => assert!(matches!(report.outcome, Outcome::NoConflict)),
            0 => {
                let Outcome::Pair([a, b]) = report.outcome else {
                    panic!("C.gate 同时被要求为 1 和 0");
                };
                for (d, row, required) in [(a, "A", "1"), (b, "B", "0")] {
                    assert_eq!(d.row, row);
                    assert_eq!(d.clause, 0);
                    assert_eq!(d.key, "C");
                    assert_eq!(d.field, "gate");
                    assert_eq!(d.required, required);
                }
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn a_missing_output_uses_the_declared_lower_bound_even_for_zero() {
    // 原程序的提醒时刻为 1，检票时刻直接投影为 2，均在范围内。
    let rows = br#"{"trips":[
        {"id":"A","service":"C","depart":"2","gap":"2","lead":"1","buffer":"1"},
        {"id":"B","service":"C","depart":"2","gap":"1","lead":"1","buffer":"1"}]}"#;
    for lower in [0, 1] {
        let p = compile(&projected().replace("0..=120", &format!("{lower}..=120"))).unwrap();
        let (r, report) = inspect(&p, &p.input_world(rows).unwrap(), limits());
        assert_eq!(r.reason, Some("false"));
        assert_eq!(r.diagnosis, RowDiagnosis::Unavailable);
        if lower == 0 {
            let Outcome::Pair([a, b]) = report.outcome else {
                panic!("要求 0 和 1 均在声明范围内")
            };
            assert_eq!((a.required.as_str(), b.required.as_str()), ("0", "1"));
        } else {
            assert_eq!(report.outcome, Outcome::OutOfRange);
        }
    }
}

#[test]
fn rejection_and_executed_faults_precede_any_pair() {
    use ReplayOutcome::{PreRejected, TargetViolated};
    for (src, key, gaps, expected, reason) in [
        (REPAIR.to_owned(), 'C', &[2, 1][..], PreRejected, "false"),
        (relaxed(), 'C', &[2, 1], TargetViolated, "program-fault"),
        (projected(), 'B', &[2, 1], TargetViolated, "formula-fault"),
        // A、B 对 B.gate 的要求已冲突，后续 C 命中时真实越界，仍优先报告故障。
        (
            projected(),
            'B',
            &[0, 1, 2],
            TargetViolated,
            "formula-fault",
        ),
    ] {
        let p = compile(&src).unwrap();
        let original = checked_preview(&p, &trips(&p, key, gaps), limits(), false);
        assert_eq!(original.observation.outcome(), expected);
        assert_eq!(original.reason, Some(reason));
        assert_eq!(original.diagnosis, RowDiagnosis::NotApplicable);
        assert!(original.conflict.is_none());
    }
}

#[test]
fn a_late_out_of_range_requirement_blocks_an_earlier_pair() {
    let p = compile(&projected()).unwrap();
    // 三行都查缺席的 D。A、B 的要求为 1 和 0，C 的要求超出声明范围。
    let (original, report) = inspect(&p, &trips(&p, 'D', &[0, 1, 2]), limits());
    assert_eq!(
        original.observation.outcome(),
        ReplayOutcome::TargetViolated
    );
    assert_eq!(original.reason, Some("false"));
    assert_eq!(original.diagnosis, RowDiagnosis::Unavailable);
    assert!(matches!(report.outcome, Outcome::OutOfRange));
}

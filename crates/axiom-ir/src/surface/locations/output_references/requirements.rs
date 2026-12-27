//! 同一字段可以收到多条要求。手算各条来源，另核对实际执行时唯一的规范首错。
use super::*;
use crate::replay::ReplayOutcome;

const REPAIR: &str = include_str!("../../../../tests/fixtures/trips/repair.rax");
const GAP: &str = "s.gate == t.depart - t.gap";
const LEAD: &str = "t.depart - t.lead == s.gate";
const GAP_FLIP: &str = "t.depart - t.gap == s.gate";
const LEAD_FLIP: &str = "s.gate == t.depart - t.lead";
const AND: &str = "\n                and ";

#[derive(Clone, Copy)]
struct Trip {
    id: &'static str,
    service: &'static str,
    depart: u8,
    gap: u8,
    lead: u8,
    buffer: u8,
}

const A: Trip = Trip {
    id: "A",
    service: "B",
    depart: 72,
    gap: 5,
    lead: 7,
    buffer: 1,
};
const B: Trip = Trip {
    id: "B",
    service: "B",
    depart: 70,
    gap: 5,
    lead: 5,
    buffer: 2,
};
const C: Trip = Trip {
    id: "C",
    service: "C",
    depart: 90,
    gap: 8,
    lead: 12,
    buffer: 3,
};

fn preview(p: &Compiled, rows: &[Trip]) -> DiagnosedReplay {
    let data = rows.iter().map(|Trip { id, service, depart, gap, lead, buffer }| {
        format!(
            r#"{{"id":"{id}","service":"{service}","depart":"{depart}","gap":"{gap}","lead":"{lead}","buffer":"{buffer}"}}"#
        )
    }).collect::<Vec<_>>();
    let w = p
        .input_world(format!(r#"{{"trips":[{}]}}"#, data.join(",")).as_bytes())
        .unwrap();
    let (r, output) = p.preview(&w, &generator(), limits()).unwrap();
    if r.observation.outcome() == ReplayOutcome::TargetViolated {
        assert!(output.is_empty());
        assert_eq!(r.reason, Some("false"));
    } else {
        assert_eq!(r.observation.outcome(), ReplayOutcome::TargetNotViolated);
        assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
    }
    r
}

fn first(r: &DiagnosedReplay, t: Trip, clause: usize, got: u8) {
    let failure = row(r);
    assert_eq!(failure.path, ["expression", "body", "some", "and"]);
    assert_eq!(failure.conjunct_index, Some(clause));
    let lookup = failure.reference.as_ref().unwrap();
    assert_eq!(
        [failure.key.as_str(), &lookup.field, &lookup.key],
        [t.id, "service", t.service]
    );
    assert_eq!(
        lookup.state,
        ReferenceState::Hit {
            key: t.service.into()
        }
    );
    let RowIssue::ValueMismatch {
        field,
        operands: [(x, a), (y, b)],
        expected,
        actual,
    } = &failure.issue
    else {
        panic!("应定位到检票等式")
    };
    let (offset, minutes) = [("gap", t.gap), ("lead", t.lead)][clause];
    assert_eq!([field.as_str(), x, y], ["gate", "depart", offset]);
    assert_eq!(a.as_str(), t.depart.to_string());
    assert_eq!(b.as_str(), minutes.to_string());
    assert_eq!(expected.as_str(), (t.depart - minutes).to_string());
    assert_eq!(actual.as_str(), got.to_string());
}

#[test]
fn the_same_first_gate_error_does_not_identify_the_other_requirement() {
    let old = compile(REPAIR).unwrap();
    let src = REPAIR.replace("s.warn", "s.gate");
    let p = compile(&src).unwrap();
    assert_ne!(
        old.document().canonical_bytes(),
        p.document().canonical_bytes()
    );
    assert_ne!(
        old.obligations().canonical_bytes(),
        p.obligations().canonical_bytes()
    );
    assert_ne!(old.guarantee().unwrap().id(), p.guarantee().unwrap().id());
    // 变体中四项都要求 B.gate。与 A[0] 冲突的三项各要 65，
    // 依次是同行异式、异行同式、异行异式。原契约的 [1] 要求的是 B.warn。
    let requirement = |t: Trip, index: usize| {
        let n = [t.gap, t.lead][index];
        (t.id, index, t.service, t.depart - n)
    };
    assert_eq!(requirement(A, 0), ("A", 0, "B", 67));
    assert_eq!(requirement(A, 1), ("A", 1, "B", 65));
    assert_eq!(requirement(B, 0), ("B", 0, "B", 65));
    assert_eq!(requirement(B, 1), ("B", 1, "B", 65));
    let original = preview(&old, &[A, B]);
    let mut changed = preview(&p, &[A, B]);
    first(&original, A, 0, 65);
    first(&changed, A, 0, 65);
    assert_eq!(row(&original).issue, row(&changed).issue);
    assert_ne!(row(&original).contract, row(&changed).contract);
    assert!(p.failure_locations(&src, &original).is_err());
    assert!(old.failure_locations(REPAIR, &changed).is_err());

    // 同一行交换两项提前量，查找键、期望和实际时刻不变，首错变为另一条要求。
    let swapped = Trip {
        gap: 7,
        lead: 5,
        ..A
    };
    let other = preview(&p, &[swapped, B]);
    first(&other, swapped, 1, 65);
    assert_eq!(
        changed.observation.result_bytes(),
        other.observation.result_bytes()
    );
    assert_ne!(changed.diagnosis, other.diagnosis);
    // 只换外层行键，仍是同一条规范等式、同一查询和同一组数值。
    let renamed = Trip { id: "A2", ..A };
    let moved = preview(&p, &[renamed, B]);
    first(&moved, renamed, 0, 65);
    assert_eq!(row(&changed).issue, row(&moved).issue);
    assert_eq!(row(&changed).reference, row(&moved).reference);
    assert_ne!(changed.diagnosis, moved.diagnosis);
    changed.diagnosis = moved.diagnosis;
    assert!(p.failure_locations(&src, &changed).is_err());

    assert_eq!(
        preview(&p, &[B]).observation.outcome(),
        ReplayOutcome::TargetNotViolated
    );
    assert_eq!(
        preview(&old, &[C]).observation.outcome(),
        ReplayOutcome::TargetNotViolated
    );
    first(&preview(&p, &[C]), C, 1, 82);
}

#[test]
fn only_the_failing_requirement_can_supply_the_source_and_operand_order() {
    let src = REPAIR.replace("s.warn", "s.gate");
    let base = compile(&src).unwrap();
    let pair = format!("{GAP}{AND}{LEAD}");
    // A 两式都失败时，即使第二式位置唯一也不能跳过重复的首错。
    let both = Trip { lead: 6, ..A };
    let cases = [
        (&[A, B][..], 0, "67", "65"),
        (&[both, B], 0, "67", "65"),
        (&[C], 1, "78", "82"),
    ];
    let baseline = cases.map(|(rows, ..)| preview(&base, rows));
    for (terms, unique) in [
        (vec![GAP, LEAD], [Some(GAP), Some(LEAD)]),
        (vec![LEAD, GAP], [Some(GAP), Some(LEAD)]),
        (vec![LEAD_FLIP, GAP_FLIP], [Some(GAP_FLIP), Some(LEAD_FLIP)]),
        (vec![GAP_FLIP, LEAD, GAP], [None, Some(LEAD)]),
        (vec![LEAD, GAP, LEAD_FLIP], [Some(GAP), None]),
    ] {
        let variant = src.replace(&pair, &terms.join(AND));
        let p = compile(&variant).unwrap();
        assert_eq!(
            base.document().canonical_bytes(),
            p.document().canonical_bytes()
        );
        assert_eq!(
            base.obligations().canonical_bytes(),
            p.obligations().canonical_bytes()
        );
        for ((rows, index, expected, actual), reference) in cases.into_iter().zip(&baseline) {
            let r = preview(&p, rows);
            assert_eq!(row(&r).conjunct_index, Some(index));
            assert_eq!(r.diagnosis, reference.diagnosis);
            assert_eq!(
                r.observation.canonical_bytes(),
                reference.observation.canonical_bytes()
            );
            if variant != src {
                assert!(base.failure_locations(&variant, &r).is_err());
                assert!(p.failure_locations(&variant, reference).is_err());
            }
            let loc = p.failure_locations(&variant, &r).unwrap();
            let eq = unique[index];
            assert_eq!(loc.row, eq.map(|_| row(&r)));
            assert_eq!(
                loc.lookup.map(|l| &variant[l.bytes]),
                eq.map(|_| "times.lookup(t.service)")
            );
            assert_eq!(loc.equality.map(|l| &variant[l.bytes]), eq);
            assert_eq!(
                loc.values,
                eq.map(|s| if s.starts_with("s.gate") {
                    (actual, expected)
                } else {
                    (expected, actual)
                })
            );
            let implementation = "t.depart - t.gap";
            let start = variant.rfind(implementation).unwrap();
            assert_eq!(
                loc.implementation.map(|l| l.bytes),
                eq.map(|_| start..start + implementation.len())
            );
            assert!(loc.prepared.is_none());
        }
    }
}

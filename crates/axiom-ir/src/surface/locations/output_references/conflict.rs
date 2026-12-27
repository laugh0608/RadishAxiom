//! 首错在检票，冲突在提醒。按输入要求核对冲突，不从重放结果推断。
use super::*;
use crate::replay::{ReplayOutcome, conflict::Outcome};

const REPAIR: &str = include_str!("../../../../tests/fixtures/trips/repair.rax");

// A、B 互查。只改 C 的提醒提前量，保持查询键、检票要求和候选输出键不变。
type Demand = (&'static str, u8, u8);
fn trips(p: &Compiled, c_lead: u8) -> (Vec<u8>, [Demand; 3]) {
    let rows = [
        ("A", "B", 72, 5, 5, 1),
        ("B", "A", 70, 5, 5, 2),
        ("C", "B", 90, 23, c_lead, 3),
    ];
    let demands = rows.map(|(_, key, depart, gap, lead, _)| (key, depart - gap, depart - lead));
    let data = rows.map(|(id, key, depart, gap, lead, buffer)| {
        format!(
            r#"{{"id":"{id}","service":"{key}","depart":"{depart}","gap":"{gap}","lead":"{lead}","buffer":"{buffer}"}}"#
        )
    });
    let w = p
        .input_world(format!(r#"{{"trips":[{}]}}"#, data.join(",")).as_bytes())
        .unwrap();
    (w, demands)
}

fn assert_gate(r: &DiagnosedReplay) {
    let first = row(r);
    assert_eq!(first.path, ["expression", "body", "some", "and"]);
    assert_eq!(first.conjunct_index, Some(0));
    let lookup = first.reference.as_ref().unwrap();
    assert_eq!(
        [first.key.as_str(), &lookup.field, &lookup.key],
        ["A", "service", "B"]
    );
    assert_eq!(lookup.state, ReferenceState::Hit { key: "B".into() });
    let RowIssue::ValueMismatch {
        field,
        operands: [(x, a), (y, b)],
        expected,
        actual,
    } = &first.issue
    else {
        panic!("应定位到检票要求")
    };
    assert_eq!([field.as_str(), x, y], ["gate", "depart", "gap"]);
    assert_eq!(
        [a.as_str(), b.as_str(), expected.as_str(), actual.as_str()],
        ["72", "5", "67", "65"]
    );
}

#[test]
fn only_abc_keeps_both_the_gate_failure_and_the_warn_conflict() {
    let p = compile(REPAIR).unwrap();
    let g = generator();
    let (abc, demands) = trips(&p, 25);
    let (initial, _) = p.preview(&abc, &g, limits()).unwrap();
    assert_gate(&initial);

    // 按原契约手算三行对 (service, gate, warn) 的要求。即使 B 缺席，
    // A、C 对同一个 B 的提醒要求仍冲突，保键候选却会先在 A 查找时缺行。
    assert_eq!(demands, [("B", 67, 67), ("A", 65, 65), ("B", 67, 65)]);
    let mut conflicts = Vec::new();
    let mut same_failure = Vec::new();
    for ids in [
        &[][..],
        &[0],
        &[1],
        &[2],
        &[0, 1],
        &[0, 2],
        &[1, 2],
        &[0, 1, 2],
    ] {
        for (i, &a) in ids.iter().enumerate() {
            for &b in &ids[i + 1..] {
                let (key, gate, warn) = demands[a];
                let (other, gate2, warn2) = demands[b];
                if key == other && (gate, warn) != (gate2, warn2) {
                    assert_eq!(
                        (a, b, key, gate, gate2, warn, warn2),
                        (0, 2, "B", 67, 67, 67, 65)
                    );
                    conflicts.push(ids);
                }
            }
        }
        let w = selected(&abc, ids);
        let (r, _) = p.preview(&w, &g, limits()).unwrap();
        if ids.is_empty() {
            assert_eq!(r.observation.outcome(), ReplayOutcome::TargetNotViolated);
            assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
            continue;
        }
        assert_eq!(r.observation.outcome(), ReplayOutcome::TargetViolated);
        assert_eq!(r.reason, Some("false"));
        let review = r.conflict.as_ref().unwrap();
        assert_eq!(
            matches!(review.outcome, Outcome::Pair(_)),
            conflicts.contains(&ids)
        );
        if !conflicts.contains(&ids) {
            assert_eq!(review.outcome, Outcome::NoConflict);
        }
        if r.diagnosis == initial.diagnosis {
            same_failure.push(ids);
        } else {
            assert_eq!(r.diagnosis, RowDiagnosis::Unavailable, "{ids:?}");
            let loc = p.failure_locations(REPAIR, &r).unwrap();
            assert!(loc.row.is_none() && loc.lookup.is_none() && loc.equality.is_none());
        }
    }
    assert_eq!(conflicts, [&[0, 2][..], &[0, 1, 2]]);
    assert_eq!(same_failure, [&[0, 1][..], &[0, 1, 2]]);
}

#[test]
fn changing_only_c_can_remove_the_conflict_without_changing_the_reduced_witness() {
    use crate::replay::tests::preview_conflict::inspect;

    let p = compile(REPAIR).unwrap();
    let g = generator();
    // C 从要求 B=(67,65) 改为 B=(67,67)，与 A 一致。B 仍要求 A=(65,65)。
    let [conflicting, consistent] = [(25, 65), (23, 67)].map(|(lead, warn)| {
        let (abc, demands) = trips(&p, lead);
        assert_eq!(demands, [("B", 67, 67), ("A", 65, 65), ("B", 67, warn)]);
        let (initial, _) = p.preview(&abc, &g, limits()).unwrap();
        assert_gate(&initial);
        let (checked, extra) = inspect(&p, &abc, limits());
        assert_eq!(checked.diagnosis, initial.diagnosis);
        if lead == 25 {
            let Outcome::Pair([a, c]) = extra.outcome else {
                panic!("A 和 C 的提醒要求冲突")
            };
            assert_eq!((a.row.as_str(), c.row.as_str()), ("A", "C"));
            assert_eq!((a.field.as_str(), c.field.as_str()), ("warn", "warn"));
        } else {
            assert_eq!(extra.outcome, Outcome::NoConflict);
        }
        let first = reduce_witness(PROFILE, request(&p, &abc, &g), cap()).unwrap();
        assert_eq!(first.original.diagnosis, initial.diagnosis);
        assert!(first.original.conflict.is_none());
        let [bc, ac, ab] = [[1, 2], [0, 2], [0, 1]].map(|ids| selected(&abc, &ids));
        assert_eq!(first.attempts, 3);
        assert_eq!(first.candidate_bytes, bc.len() + ac.len() + ab.len());
        let kept = first.reduced.unwrap();
        assert_eq!(kept.removed_rows, 1);
        assert!(kept.replay.conflict.is_none());
        assert_eq!(kept.world, ab);
        let input = request(&p, &ab, &g);
        let end = reduce_witness(PROFILE, input, cap()).unwrap();
        assert_eq!(end.attempts, 2);
        assert_eq!(
            end.candidate_bytes,
            selected(&abc, &[1]).len() + selected(&abc, &[0]).len()
        );
        assert!(end.reduced.is_none());
        let last = p
            .preview_reduced_reference(REPAIR, &initial, &kept, limits())
            .unwrap();
        // 删 C 后原首错仍在，不能把原输入的冲突附到末轮。
        let (after, reduced_extra) = inspect(&p, &kept.world, limits());
        assert_eq!(after.diagnosis, checked.diagnosis);
        assert_eq!(
            after.observation.canonical_bytes(),
            last.observation.canonical_bytes()
        );
        assert_eq!(reduced_extra.outcome, Outcome::NoConflict);
        assert_eq!(last.conflict.as_ref().unwrap().outcome, Outcome::NoConflict);
        if let Some(original) = extra.binding {
            assert!(!original.matches(&p, &after));
        }
        assert_eq!(end.original.diagnosis, initial.diagnosis);
        assert_eq!(
            last.observation.canonical_bytes(),
            end.original.observation.canonical_bytes()
        );
        (initial, kept)
    });
    let (before, left) = conflicting;
    let (after, right) = consistent;
    assert_ne!(
        before.observation.artifact_digest(),
        after.observation.artifact_digest()
    );
    assert_eq!(before.diagnosis, after.diagnosis);
    assert_eq!(left.world, right.world);
    assert_eq!(
        left.replay.observation.canonical_bytes(),
        right.replay.observation.canonical_bytes()
    );
}

#[test]
fn exhausting_the_original_display_does_not_change_reduction() {
    let p = compile(REPAIR).unwrap();
    let g = generator();
    let (abc, _) = trips(&p, 25);
    let mut tight = cap();
    // 输出只能装下规范观察和部分提示。删行和末轮都沿用同一上限。
    let (raw, _) = p.preview_base(&abc, &g, tight.replay, false).unwrap();
    tight.replay.output_bytes = raw.usage.output_bytes + 64;
    let (r, _) = p.preview(&abc, &g, tight.replay).unwrap();
    assert_gate(&r);
    let review = r.conflict.as_ref().unwrap();
    assert_eq!(
        review.outcome,
        Outcome::Exhausted(ReplayResource::OutputBytes)
    );
    assert!(review.binding.is_none() && review.display.is_empty());
    let reduced = reduce_witness(PROFILE, request(&p, &abc, &g), tight).unwrap();
    assert_eq!(reduced.original.diagnosis, r.diagnosis);
    assert_eq!(reduced.attempts, 3);
    let kept = reduced.reduced.unwrap();
    assert_eq!(kept.world, selected(&abc, &[0, 1]));
    let last = p
        .preview_reduced_reference(REPAIR, &r, &kept, tight.replay)
        .unwrap();
    assert_eq!(last.diagnosis, r.diagnosis);
    assert_eq!(last.conflict.as_ref().unwrap().outcome, Outcome::NoConflict);
}

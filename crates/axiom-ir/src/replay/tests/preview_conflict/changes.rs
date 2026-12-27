//! 班次修改前后共用输入。原要求的独立核算另见进程对照，这里核对内部原因和绑定。
use super::*;
use crate::{obligations::ObligationSubject, replay::tests::selected};
use std::collections::BTreeSet;

const ABC: &str = r#"{"trips":[
    {"id":"A","service":"B","depart":"70","gap":"5","lead":"5","buffer":"1"},
    {"id":"B","service":"B","depart":"70","gap":"5","lead":"5","buffer":"2"},
    {"id":"C","service":"C","depart":"90","gap":"8","lead":"12","buffer":"3"}]}"#;
const WARN: &str = "\n                and t.depart - t.lead == s.warn";

fn worlds(p: &Compiled) -> [Vec<u8>; 5] {
    let encode = |rows: &str| p.input_world(rows.as_bytes()).unwrap();
    let abc = encode(ABC);
    let ab = selected(&abc, &[0, 1]);
    let conflict = selected(&encode(&ABC.replacen("\"70\"", "\"72\"", 1)), &[0, 1]);
    let shared = encode(budget::ROWS);
    let missing = selected(&shared, &[0, 1]);
    [abc, ab, conflict, shared, missing]
}

fn contract(p: &Compiled) -> String {
    match p.guarantee().unwrap().subject(limits().ir_json).unwrap() {
        ObligationSubject::Contract { id, path } if path.is_empty() => id,
        _ => panic!("需要完整的保证契约"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expected {
    Holds,
    Excluded,
    NoPair,
    Gate,
    Warn,
    Unsupported,
    Fault,
    Exhausted,
}

use Expected::*;

fn check(p: &Compiled, world: &[u8], cap: ReplayLimits, expected: Expected) {
    let (base, output) = p.preview_base(world, &generator(), cap, false).unwrap();
    let view = p
        .preview_for_terminal(world, &generator(), cap, true)
        .unwrap();
    let r = view.replay();
    assert_original(r, &base);
    assert_eq!(view.output(), output);
    assert_eq!(r.rejected_assumption.is_some(), expected == Excluded);
    let (outcome, reason) = match expected {
        Holds => (ReplayOutcome::TargetNotViolated, None),
        Excluded => (ReplayOutcome::PreRejected, Some("false")),
        Fault => (ReplayOutcome::TargetViolated, Some("program-fault")),
        _ => (ReplayOutcome::TargetViolated, Some("false")),
    };
    assert_eq!(
        (r.observation.outcome(), r.reason),
        (outcome, reason),
        "{expected:?}"
    );
    let shown = matches!(expected, Gate | Warn);
    assert_eq!(view.conflict_hint().is_some(), shown);
    if matches!(expected, Holds | Excluded | Fault) {
        assert!(r.conflict.is_none());
        return;
    }
    let report = r.conflict.as_ref().unwrap();
    assert_eq!(report.binding.is_some(), shown);
    assert_eq!(report.display.is_empty(), !shown);
    if !shown {
        let cause = match expected {
            NoPair => Outcome::NoConflict,
            Unsupported => Outcome::Unsupported,
            Exhausted => Outcome::Exhausted(ReplayResource::OutputBytes),
            _ => unreachable!(),
        };
        assert_eq!(report.outcome, cause);
        return;
    }
    let (key, field, clause, arg) = if expected == Gate {
        ("B", "gate", 0, "gap")
    } else {
        ("C", "warn", 1, "lead")
    };
    let binding = report.binding.as_ref().unwrap();
    assert!(binding.matches(p, r));
    assert_eq!(binding.contract, contract(p));
    assert_eq!(binding.query, "service");
    let Outcome::Pair(pair) = &report.outcome else {
        panic!("缺少行对")
    };
    for (d, (row, depart, required)) in pair.iter().zip([("A", "72", "67"), ("B", "70", "65")]) {
        assert_eq!((d.key.as_str(), d.field.as_str()), (key, field));
        assert_eq!(
            (d.row.as_str(), d.clause, d.required.as_str()),
            (row, clause, required)
        );
        assert_eq!(d.path, format!("expression/body/some/values/{clause}"));
        assert_eq!(
            d.operands,
            [("depart".into(), depart.into()), (arg.into(), "5".into())]
        );
    }
}

#[test]
fn seven_candidates_keep_execution_and_hint_eligibility_separate() {
    let repair = compile(REPAIR).unwrap();
    let input = worlds(&repair);
    let partial = REPAIR.replace("warn: t.depart - t.lead", "warn: t.depart - t.buffer");
    let original = partial.replace("gate: t.depart - t.gap", "gate: t.depart - t.buffer");
    let misbound = partial.replace("warn: t.depart - t.buffer", "warn: t.depart - t.gap");
    let narrow = original.replace(
        "t.buffer <= t.depart",
        "t.buffer <= t.depart and t.id == t.service",
    );
    let weak = original.replace(&format!("s.gate == t.depart - t.gap{WARN}"), "true");
    let gate_only = REPAIR.replace(WARN, "");
    let mut targets = BTreeSet::new();
    // 依次是原 ABC、原 AB、两行查 B 的冲突、三行查 C 的冲突、仅 AB 查不到 C。
    for (source, same_guarantee, expected) in [
        (original.as_str(), true, [NoPair, NoPair, Gate, Warn, Warn]),
        (&partial, true, [NoPair, NoPair, Gate, Warn, Warn]),
        (REPAIR, true, [Holds, Holds, Gate, Warn, Warn]),
        (&misbound, true, [NoPair, Holds, Gate, Warn, Warn]),
        (&narrow, true, [Excluded; 5]),
        (&weak, false, [Holds, Holds, Holds, Holds, Unsupported]),
        (
            &gate_only,
            false,
            [Holds, Holds, Unsupported, Unsupported, Unsupported],
        ),
    ] {
        let p = compile(source).unwrap();
        assert!(targets.insert(p.guarantee().unwrap().id().to_owned()));
        assert_eq!(contract(&p) == contract(&repair), same_guarantee);
        for (w, result) in input.iter().zip(expected) {
            check(&p, w, limits(), result);
        }
    }
}

#[test]
fn changing_only_the_implementation_or_budget_can_silence_the_same_conflict() {
    let repair = compile(REPAIR).unwrap();
    let w = repair.input_world(budget::ROWS.as_bytes()).unwrap();
    let (r, original) = inspect(&repair, &w, limits());
    let binding = original.binding.unwrap();
    // 仅改提醒实现。首错、冲突双方和契约均未换，观察、源码和目标仍须重新绑定。
    let wrong =
        compile(&REPAIR.replace("warn: t.depart - t.lead", "warn: t.depart - t.gap")).unwrap();
    let (other, changed) = inspect(&wrong, &w, limits());
    assert_eq!(original.outcome, changed.outcome);
    let mut next = changed.binding.unwrap();
    assert_eq!(binding.contract, next.contract);
    let (RowDiagnosis::Explained(old), RowDiagnosis::Explained(new)) =
        (&r.diagnosis, &other.diagnosis)
    else {
        panic!("两份实现均应先报 A 查 C 的检票时刻不符");
    };
    assert_eq!(old.obligation, binding.target);
    assert_eq!(new.obligation, next.target);
    assert_eq!(old.issue, new.issue);
    assert_eq!(old.reference, new.reference);
    assert_eq!(
        (&old.key, old.conjunct_index),
        (&new.key, new.conjunct_index)
    );
    assert!(!binding.matches(&wrong, &other));
    assert!(!next.matches(&wrong, &r)); // 只换观察。
    next.source.clone_from(&binding.source);
    assert!(!next.matches(&wrong, &other)); // 只换源码。
    next.observation.clone_from(&binding.observation);
    assert!(!next.matches(&repair, &r)); // 与原绑定相比只剩目标不同。

    for (src, expected) in [
        (
            REPAIR.replace(
                "return trips.map",
                "let kept = trips.filter(t => t.buffer <= t.depart)\n    return kept.map",
            ),
            Unsupported,
        ),
        (
            REPAIR.replace("gate: t.depart - t.gap", "gate: t.gap - t.depart"),
            Fault,
        ),
    ] {
        let p = compile(&src).unwrap();
        assert_eq!(contract(&p), binding.contract);
        check(&p, &w, limits(), expected);
    }
    let cap = ReplayLimits {
        output_bytes: r.usage.output_bytes,
        ..limits()
    };
    check(&repair, &w, cap, Exhausted);
}

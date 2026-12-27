use super::*;
use crate::replay::tests::preview_conflict::{Outcome, inspect};

const A: Trip = Trip {
    id: 'A',
    service: 'C',
    depart: 72,
    gap: 5,
    lead: 5,
    buffer: 1,
};
const B: Trip = Trip {
    id: 'B',
    depart: 70,
    gap: 3,
    buffer: 2,
    ..A
};
const C: Trip = Trip {
    id: 'C',
    gap: 5,
    buffer: 3,
    ..B
};
const ABC: [Trip; 3] = [A, B, C];

// 手算夹具的两方。第 0 式和第 1 式的具名操作数即使数值相同也不能互换。
const A0: Demand = Demand {
    row: 'A',
    clause: 0,
    service: 'C',
    field: "gate",
    operands: [("depart", 72), ("gap", 5)],
    required: 67,
};
const A1: Demand = Demand {
    clause: 1,
    field: "warn",
    operands: [("depart", 72), ("lead", 5)],
    ..A0
};
const B1: Demand = Demand {
    row: 'B',
    operands: [("depart", 70), ("lead", 5)],
    required: 65,
    ..A1
};
const ORIGINAL: [Demand; 2] = [A1, B1];
const SHARED: [Demand; 2] = [
    A0,
    Demand {
        field: "gate",
        ..B1
    },
];

const GAP: &str = "s.gate == t.depart - t.gap";
const FLIP: &str = "t.depart - t.gap == s.gate";
const LEAD: &str = "t.depart - t.lead == s.warn";
const AND: &str = "\n                and ";
const CALL: &str = "times.lookup(t.service)";

fn selected_pair(p: &Compiled, rows: &[Trip], pair: [Demand; 2]) -> (Selection, DiagnosedReplay) {
    let world = input(p, rows);
    let (r, _) = p.preview(&world, &generator(), limits()).unwrap();
    (
        Selection {
            source: p.source_digest().to_owned(),
            world,
            observation: r.observation.artifact_digest().to_owned(),
            pair,
        },
        r,
    )
}

// 期望区间直接从样例原文取得，不走规范路径。实现中同名减法不能充当保证位置。
fn check_span(src: &str, loc: &Location, start: usize, literal: &str) {
    assert_eq!(loc.bytes, start..start + literal.len());
    assert_eq!(&src[loc.bytes.clone()], literal);
    let prefix = &src[..start];
    assert_eq!(loc.line, prefix.split('\n').count());
    assert_eq!(
        loc.column,
        prefix.rsplit('\n').next().unwrap().chars().count() + 1
    );
}

fn check_site(src: &str, d: Demand, site: &Option<Site>, expected: Option<&str>) {
    let Some(eq) = expected else {
        assert!(site.is_none(), "{site:?}");
        return;
    };
    let s = site.as_ref().unwrap();
    let start = src.find(eq).unwrap();
    check_span(src, &s.lookup, src.find(CALL).unwrap(), CALL);
    check_span(src, &s.equality, start, eq);
    let difference = format!("t.{} - t.{}", d.operands[0].0, d.operands[1].0);
    let field = format!("s.{}", d.field);
    check_span(
        src,
        &s.difference,
        start + eq.find(&difference).unwrap(),
        &difference,
    );
    check_span(src, &s.field, start + eq.find(&field).unwrap(), &field);
    assert_eq!(s.difference_first, eq.starts_with(&difference));
    assert_eq!(d.required, d.operands[0].1 - d.operands[1].1);
}

fn check_execution(
    p: &Compiled,
    src: &str,
    r: &DiagnosedReplay,
    failed: Option<(Demand, u8)>,
    unique: [Option<&str>; 2],
) {
    assert_eq!(r.reason, Some("false"));
    assert_eq!(r.observation.outcome(), ReplayOutcome::TargetViolated);
    let loc = p.failure_locations(src, r).unwrap();
    let detail = failed.and_then(|(d, actual)| {
        let original = row(r);
        assert_eq!(original.key, d.row.to_string());
        assert_eq!(original.conjunct_index, Some(d.clause));
        let reference = original.reference.as_ref().unwrap();
        assert_eq!(reference.field, "service");
        assert_eq!(reference.key, d.service.to_string());
        assert_eq!(
            reference.state,
            ReferenceState::Hit {
                key: d.service.to_string()
            }
        );
        let RowIssue::ValueMismatch {
            field,
            operands,
            expected,
            actual: got,
        } = &original.issue
        else {
            panic!("应为执行时值不符");
        };
        assert_eq!(field, d.field);
        assert_eq!(expected.as_str(), d.required.to_string());
        assert_eq!(got.as_str(), actual.to_string());
        for ((name, val), (wanted, n)) in operands.iter().zip(d.operands) {
            assert_eq!(name, wanted);
            assert_eq!(val.as_str(), n.to_string());
        }
        unique[d.clause].map(|eq| (eq, expected.as_str(), got.as_str()))
    });
    if failed.is_none() {
        assert_eq!(r.diagnosis, RowDiagnosis::Unavailable);
        assert!(r.preview_binding.is_none());
    }
    if let Some((eq, expected, actual)) = detail {
        assert_eq!(loc.row, Some(row(r)));
        check_span(src, &loc.equality.unwrap(), src.find(eq).unwrap(), eq);
        check_span(src, &loc.lookup.unwrap(), src.find(CALL).unwrap(), CALL);
        let values = if eq.starts_with("t.") {
            (expected, actual)
        } else {
            (actual, expected)
        };
        assert_eq!(loc.values, Some(values));
        let implementation = if eq.contains("s.warn") {
            "t.depart - t.lead"
        } else {
            "t.depart - t.gap"
        };
        check_span(
            src,
            &loc.implementation.unwrap(),
            src.rfind(implementation).unwrap(),
            implementation,
        );
    } else {
        assert!(loc.row.is_none() && loc.equality.is_none() && loc.lookup.is_none());
        assert!(loc.values.is_none() && loc.implementation.is_none());
    }
}

fn exercise(shared: bool, rows: &[Trip], pair: [Demand; 2], failed: Option<(Demand, u8)>) {
    let (lead, flip) = if shared {
        ("t.depart - t.lead == s.gate", "s.gate == t.depart - t.lead")
    } else {
        (LEAD, "s.warn == t.depart - t.lead")
    };
    let base = compile(&REPAIR.replace(LEAD, lead)).unwrap();
    let (_, original) = selected_pair(&base, rows, pair);
    for (terms, repeat, unique) in [
        (vec![GAP, lead], false, [Some(GAP), Some(lead)]),
        (vec![lead, GAP], false, [Some(GAP), Some(lead)]),
        (vec![flip, FLIP], false, [Some(FLIP), Some(flip)]),
        (vec![GAP, flip], false, [Some(GAP), Some(flip)]),
        (vec![FLIP, lead, GAP], false, [None, Some(lead)]),
        (vec![lead, GAP, flip], false, [Some(GAP), None]),
        (vec![GAP, lead], true, [None, None]),
    ] {
        let mut src = REPAIR.replace(&format!("{GAP}{AND}{LEAD}"), &terms.join(AND));
        if repeat {
            let start = src.find("match times").unwrap();
            let end = start + src[start..].find('}').unwrap() + 1;
            let again = format!(" and {}", &src[start..end]);
            src.insert_str(end, &again);
        }
        let p = compile(&src).unwrap();
        assert_eq!(
            p.document().canonical_bytes(),
            base.document().canonical_bytes()
        );
        assert_eq!(
            p.obligations().canonical_bytes(),
            base.obligations().canonical_bytes()
        );
        let (picked, r) = selected_pair(&p, rows, pair);
        let [left, right] = locate(&p, &src, rows, &picked).unwrap();
        // 上面的固定契约独立重放只作对照。以下检查实际预览中借用原行的结果。
        let (same_run, report) = inspect(&p, &picked.world, limits());
        let binding = report.binding.unwrap();
        assert_eq!(binding.source, picked.source);
        assert_eq!(binding.observation, picked.observation);
        assert_eq!(binding.query, "service");
        let Outcome::Pair(sides) = report.outcome else {
            panic!("首对冲突不可丢失")
        };
        for ((hand, actual), line) in pair.into_iter().zip(sides).zip(report.display.lines()) {
            assert_eq!(actual.row, hand.row.to_string());
            assert_eq!(actual.clause, hand.clause);
            assert_eq!(actual.key, hand.service.to_string());
            assert_eq!(actual.field, hand.field);
            assert_eq!(actual.required, hand.required.to_string());
            assert_eq!(
                actual.operands,
                hand.operands.map(|(k, n)| (k.to_owned(), n.to_string()))
            );
            assert_eq!(
                actual.path,
                format!("expression/body/some/values/{}", hand.clause)
            );
            let position = site(&p, &src, &binding.contract, actual.clause);
            check_site(&src, hand, &position, unique[hand.clause]);
            let mut budget = crate::replay::Budget::new(limits());
            let production = p
                .locations
                .conflict_site(&binding.contract, &actual, &mut budget)
                .unwrap()
                .map(|s| Site {
                    lookup: s.lookup,
                    equality: s.equality,
                    field: s.field,
                    difference: s.difference,
                    difference_first: s.difference_first,
                });
            check_site(&src, hand, &production, unique[hand.clause]);
            let [(x, a), (y, b)] = hand.operands;
            let expected = format!(
                "规范要求 · 行键 \"{}\" · 子句 {} · service=\"{}\" · {} = {} · {}({}) − {}({})",
                hand.row, hand.clause, hand.service, hand.field, hand.required, x, a, y, b,
            );
            if let Some(s) = position {
                let order = if s.difference_first { "左" } else { "右" };
                assert_eq!(
                    line,
                    format!(
                        "{expected} · 查找 {}:{} · 等式 {}:{} · 减法在{order} {}:{} · 字段 {}:{}",
                        s.lookup.line,
                        s.lookup.column,
                        s.equality.line,
                        s.equality.column,
                        s.difference.line,
                        s.difference.column,
                        s.field.line,
                        s.field.column,
                    )
                );
            } else {
                assert_eq!(line, format!("{expected} · 无唯一位置"));
            }
        }
        check_execution(&p, &src, &same_run, failed, unique);
        for (d, found) in pair.into_iter().zip([&left, &right]) {
            assert_eq!(found.demand, d);
            check_site(&src, d, &found.site, unique[d.clause]);
        }
        if let (Some(a), Some(b)) = (&left.site, &right.site) {
            assert_eq!(
                a.equality.bytes == b.equality.bytes,
                pair[0].clause == pair[1].clause
            );
        }
        assert_eq!(
            r.observation.canonical_bytes(),
            original.observation.canonical_bytes()
        );
        assert_eq!(r.observation.usage(), original.observation.usage());
        assert_eq!(r.usage, original.usage);
        assert_eq!(r.diagnosis, original.diagnosis);
        check_execution(&p, &src, &r, failed, unique);
    }
}

#[test]
fn one_clause_has_two_requesters_even_when_neither_is_the_execution_failure() {
    exercise(false, &ABC, ORIGINAL, Some((A0, 65)));
    exercise(
        false,
        &[A, B, Trip { gap: 3, ..C }],
        ORIGINAL,
        Some((A1, 65)),
    );
    exercise(
        false,
        &[
            A,
            B,
            Trip {
                gap: 3,
                lead: 3,
                ..C
            },
        ],
        ORIGINAL,
        Some((B1, 67)),
    );
    exercise(false, &[A, B], ORIGINAL, None);
}

#[test]
fn two_clauses_keep_independent_sites_on_one_or_two_rows() {
    exercise(true, &ABC, SHARED, Some((A0, 65)));
    exercise(true, &[A, B], SHARED, None);
    let same = [
        A0,
        Demand {
            row: 'A',
            operands: [("depart", 72), ("lead", 7)],
            ..SHARED[1]
        },
    ];
    let a = Trip { lead: 7, ..A };
    exercise(true, &[a, B, C], same, Some((A0, 65)));
    exercise(true, &[a], same, None);
}

#[test]
fn a_matching_error_equation_and_values_do_not_identify_the_requesters() {
    let p = compile(REPAIR).unwrap();
    let b0 = Demand {
        clause: 0,
        field: "gate",
        operands: [("depart", 70), ("gap", 5)],
        ..B1
    };
    let c0 = Demand { row: 'C', ..b0 };
    let left = [A, Trip { gap: 5, ..B }, C];
    let right = [A, Trip { lead: 3, ..B }, C];
    let (ab, first_ab) = selected_pair(&p, &left, [A0, b0]);
    let (ac, first_ac) = selected_pair(&p, &right, [A0, c0]);
    assert_eq!(first_ab.diagnosis, first_ac.diagnosis);
    assert_ne!(ab.observation, ac.observation);
    for (rows, good, wrong) in [(&left, &ab, &ac), (&right, &ac, &ab)] {
        let found = locate(&p, REPAIR, rows, good).unwrap();
        for side in found {
            check_site(REPAIR, side.demand, &side.site, Some(GAP));
        }
        for pick in [
            Selection {
                world: wrong.world.clone(),
                ..good.clone()
            },
            Selection {
                observation: wrong.observation.clone(),
                ..good.clone()
            },
            Selection {
                pair: wrong.pair,
                ..good.clone()
            },
        ] {
            assert_eq!(
                locate(&p, REPAIR, rows, &pick).unwrap_err(),
                Refusal::Binding
            );
        }
    }
    // A[0] 和 C[0] 在 left 中也是有效冲突，但出现较晚。另验同值异源及单项篡改。
    for pair in [
        [b0, A0],
        [Demand { clause: 1, ..A0 }, b0],
        [
            Demand {
                operands: [("depart", 73), ("gap", 6)],
                ..A0
            },
            b0,
        ],
        [A0, Demand { required: 64, ..b0 }],
        [A0, Demand { service: 'B', ..b0 }],
        [
            A0,
            Demand {
                field: "warn",
                ..b0
            },
        ],
    ] {
        let bad = Selection { pair, ..ab.clone() };
        assert_eq!(
            locate(&p, REPAIR, &left, &bad).unwrap_err(),
            Refusal::Binding
        );
    }
}

#[test]
fn a_miss_cannot_authorize_new_source_text_or_another_observation() {
    let p = compile(REPAIR).unwrap();
    let rows = [A, B];
    let (picked, r) = selected_pair(&p, &rows, ORIGINAL);
    assert!(r.preview_binding.is_none());
    let flipped = REPAIR.replace(GAP, FLIP);
    let other = compile(&flipped).unwrap();
    let (new, _) = selected_pair(&other, &rows, ORIGINAL);
    assert_eq!(picked.observation, new.observation);
    assert_ne!(picked.source, new.source);
    // 两次缺行都没有执行首错的绑定。规范冲突必须自行拒绝换源码或换输入。
    let (checked, extra) = inspect(&p, &picked.world, limits());
    let binding = extra.binding.unwrap();
    assert!(binding.matches(&p, &checked));
    assert!(!binding.matches(&other, &checked));
    let changed = input(&p, &[A, Trip { buffer: 1, ..B }]);
    let (same_miss, changed_extra) = inspect(&p, &changed, limits());
    assert_eq!(checked.diagnosis, same_miss.diagnosis);
    assert_eq!(extra.outcome, changed_extra.outcome);
    assert!(!binding.matches(&p, &same_miss));
    for (compiled, src) in [(&p, flipped.as_str()), (&other, flipped.as_str())] {
        assert_eq!(
            locate(compiled, src, &rows, &picked).unwrap_err(),
            Refusal::Binding
        );
    }
    let g = GeneratorIdentity::new(&format!("sha256:{}", "b".repeat(64))).unwrap();
    let foreign = p.preview(&picked.world, &g, limits()).unwrap().0;
    assert!(!binding.matches(&p, &foreign));
    assert_eq!(foreign.diagnosis, r.diagnosis);
    let wrong = Selection {
        observation: foreign.observation.artifact_digest().to_owned(),
        ..picked
    };
    assert_eq!(
        locate(&p, REPAIR, &rows, &wrong).unwrap_err(),
        Refusal::Binding
    );

    // 缺行同样导致保证为假，改 B 的提前量后却已没有异值要求。
    let agree = [A, Trip { lead: 3, ..B }];
    let (none, miss) = selected_pair(&p, &agree, ORIGINAL);
    assert_eq!(miss.diagnosis, r.diagnosis);
    assert_eq!(
        locate(&p, REPAIR, &agree, &none).unwrap_err(),
        Refusal::NoConflict
    );
}

#[test]
fn the_first_two_rows_cannot_override_a_rejection_or_change_the_scope() {
    let p = compile(REPAIR).unwrap();
    for (rows, outcome) in [
        ([A, B, Trip { buffer: 71, ..C }], ReplayOutcome::PreRejected),
        ([A, B, Trip { id: 'B', ..C }], ReplayOutcome::InputRejected),
        ([A, A, A], ReplayOutcome::InputRejected),
    ] {
        let (pick, r) = selected_pair(&p, &rows, ORIGINAL);
        assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
        assert!(r.conflict.is_none());
        assert_eq!(
            locate(&p, REPAIR, &rows, &pick).unwrap_err(),
            Refusal::Ineligible(outcome)
        );
    }
    // 两条重复式折为单式。改变契约、改变完整 P2 或失去公开范围均不得沿用原位置。
    let folded = REPAIR.replace(LEAD, FLIP);
    let single = compile(&folded).unwrap();
    let (pick, _) = selected_pair(&single, &ABC, ORIGINAL);
    assert_eq!(
        locate(&single, &folded, &ABC, &pick).unwrap_err(),
        Refusal::Binding
    );
    let (pick, _) = selected_pair(&p, &ABC, ORIGINAL);
    let mut changed = compile(REPAIR).unwrap();
    changed.obligations = single.obligations;
    assert_eq!(
        locate(&changed, REPAIR, &ABC, &pick).unwrap_err(),
        Refusal::Binding
    );
    let mut hidden = p;
    hidden.document = with_sensitive_declaration(hidden.document());
    hidden.obligations = generate_obligations(
        hidden.document(),
        ObligationProfile::VerificationV0_2,
        crate::verification::tests::limits().obligations,
    )
    .unwrap();
    let (hidden_pick, r) = selected_pair(&hidden, &ABC, ORIGINAL);
    assert_eq!(r.diagnosis, RowDiagnosis::Unavailable);
    for rows in [&ABC[..], &[A, B]] {
        let w = input(&hidden, rows);
        let (r, extra) = inspect(&hidden, &w, limits());
        assert_eq!(r.diagnosis, RowDiagnosis::Unavailable);
        assert_eq!(extra.outcome, Outcome::NonPublic);
        assert!(extra.binding.is_none());
        assert_eq!(extra.total.text_bytes, r.usage.text_bytes);
        assert_eq!(extra.total.value_cells, r.usage.value_cells);
        let terminal = hidden
            .preview_for_terminal(&w, &generator(), limits(), true)
            .unwrap();
        assert!(terminal.conflict_hint().is_none());
        let report = terminal.replay().conflict.as_ref().unwrap();
        assert_eq!(report.outcome, Outcome::NonPublic);
        assert_eq!(report.total, extra.total);
    }
    assert_eq!(
        locate(&hidden, REPAIR, &ABC, &hidden_pick).unwrap_err(),
        Refusal::Binding
    );
}

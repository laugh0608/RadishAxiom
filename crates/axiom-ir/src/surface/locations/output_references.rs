//! 被引用键、外层行键和实际映射结果必须来自同一次重放。
mod conflict;
mod conflict_locations;
mod conjunction;
mod first_conflict;
mod requirements;
use crate::{
    obligations::{ObligationProfile, generate_obligations},
    query::GeneratorIdentity,
    replay::{
        DiagnosedReplay, ReductionLimits, ReferenceState, ReplayError, ReplayInput,
        ReplayProfile::MapFilterV0_1 as PROFILE,
        ReplayResource, ReplayStage,
        ReplayWorldInput::Provided,
        RowDiagnosis, RowIssue, RowViolation, check_target_replay, diagnose_target, reduce_witness,
        replay_target,
        tests::{generator, limits, selected, with_sensitive_declaration},
    },
    surface::{Compiled, compile},
    verification::{ExplanationError, explain_direct_replay},
};

const BASE: &str = r#"type Money = Int<0..=100>
table Orders key(id) capacity(4) {
    id: public Text, ref: public Text, keep: public Bool,
    price: public Money, discount: public Money
}
table Bills key(id) capacity(4) { id: public Text, amount: public Money }
transform settle(orders: Orders) -> bills: Bills effects []
requires { forall o in orders { o.discount <= o.price } }
ensures { forall o in orders { QUERY } }
{
    let kept = orders.filter(o => o.keep)
    return kept.map(o => { o.id, amount: o.price - o.discount })
}
"#;
const FIND: &str = "bills.must_find(o.ref).amount == o.price - o.discount";
const MATCH: &str =
    "match bills.lookup(o.ref) { none => false, some(r) => o.price - o.discount == r.amount }";
const MISS: &str = "bills.must_miss(o.ref)";

fn world(p: &Compiled, rows: &[(&str, &str, bool, u8, u8)]) -> Vec<u8> {
    let data = rows
        .iter()
        .map(|(id, q, keep, a, b)| {
            format!(r#"{{"id":"{id}","ref":"{q}","keep":{keep},"price":"{a}","discount":"{b}"}}"#)
        })
        .collect::<Vec<_>>();
    p.input_world(format!(r#"{{"orders":[{}]}}"#, data.join(",")).as_bytes())
        .unwrap()
}
fn request<'a>(p: &'a Compiled, w: &'a [u8], g: &'a GeneratorIdentity) -> ReplayInput<'a> {
    ReplayInput {
        document: p.document(),
        obligations: p.obligations(),
        obligation_id: p.guarantee().unwrap().id(),
        world: Provided(w),
        generator: g,
    }
}
fn cap() -> ReductionLimits {
    ReductionLimits {
        replay: limits(),
        max_attempts: 6,
        max_candidate_bytes: 100_000,
    }
}
fn row(r: &DiagnosedReplay) -> &RowViolation {
    let RowDiagnosis::Explained(row) = &r.diagnosis else {
        panic!("应有逐行诊断")
    };
    assert!(r.excluded_by_filter.is_none());
    row
}

#[test]
fn retaining_a_lookup_means_retaining_its_actual_target_and_failure_kind() {
    let g = generator();
    let duplicate = format!("{MATCH} and {MATCH}");
    for body in [FIND, MATCH, MISS, &duplicate] {
        let src = BASE.replace("QUERY", body);
        let p = compile(&src).unwrap();
        for keep in [true, false] {
            if !keep && body == MISS {
                continue;
            }
            // A 自己被筛掉，仍可能查到 B。C 也失败，不能覆盖 A 的请求。
            let w = world(
                &p,
                &[
                    ("A", "B", false, 7, 2),
                    ("B", "B", keep, 11, 2),
                    ("C", "C", true, 8, 2),
                ],
            );
            let input = request(&p, &w, &g);
            let (r, _) = p.preview(&w, &g, limits()).unwrap();
            let first = row(&r);
            let reference = first.reference.as_ref().unwrap();
            assert_eq!(
                [first.key.as_str(), &reference.field, &reference.key],
                ["A", "ref", "B"]
            );
            assert_eq!(first.conjunct_index, None);
            let loc = p.failure_locations(&src, &r).unwrap();
            let visible = body != duplicate;
            assert_eq!(loc.row.is_some(), visible);
            assert_eq!(loc.lookup.is_some(), visible);
            assert_eq!(loc.implementation.is_some(), visible && body != MISS);
            assert_eq!(loc.equality.is_some(), visible && keep && body != MISS);
            assert!(loc.prepared.is_none());
            if keep {
                assert_eq!(reference.state, ReferenceState::Hit { key: "B".into() });
                if body == MISS {
                    assert_eq!(first.issue, RowIssue::UnexpectedRow);
                } else {
                    let RowIssue::ValueMismatch {
                        field,
                        operands: [(x, a), (y, b)],
                        expected,
                        actual,
                    } = &first.issue
                    else {
                        panic!()
                    };
                    assert_eq!([field.as_str(), x, y], ["amount", "price", "discount"]);
                    assert_eq!(
                        [a.as_str(), b.as_str(), expected.as_str(), actual.as_str()],
                        ["7", "2", "5", "9"]
                    );
                }
            } else {
                assert!(
                    matches!(&reference.state,ReferenceState::Filtered{node} if node.starts_with("sha256:"))
                );
                assert_eq!(first.issue, RowIssue::MissingRow);
            }
            assert_eq!(
                loc.values,
                match (body, keep) {
                    (FIND, true) => Some(("9", "5")),
                    (MATCH, true) => Some(("5", "9")),
                    _ => None,
                }
            );
            let without_b = selected(&w, &[0, 2]);
            let other = diagnose_target(PROFILE, request(&p, &without_b, &g), limits()).unwrap();
            assert_eq!(
                r.observation.result_bytes(),
                other.observation.result_bytes()
            );
            assert_ne!(r.diagnosis, other.diagnosis);
            if body == MISS {
                assert_eq!(row(&other).key, "C");
            } else {
                let changed = row(&other);
                assert_eq!(changed.key, "A");
                assert_eq!(changed.issue, RowIssue::MissingRow);
                assert_eq!(
                    changed.reference.as_ref().unwrap().state,
                    ReferenceState::Missing
                );
                assert!(p.implementation_location(&src, &other).unwrap().is_none());
            }
            let run = reduce_witness(PROFILE, input, cap()).unwrap();
            assert_eq!(
                run.original.observation.canonical_bytes(),
                r.observation.canonical_bytes()
            );
            let red = run.reduced.unwrap();
            assert_eq!(red.world, selected(&w, &[0, 1]));
            assert_eq!(red.replay.diagnosis, r.diagnosis);
            let last = request(&p, &red.world, &g);
            let end = reduce_witness(PROFILE, last, cap()).unwrap();
            assert_eq!(end.original.diagnosis, r.diagnosis);
            assert_eq!(end.attempts, 2);
            assert!(end.reduced.is_none());
            assert_eq!(
                p.failure_locations(&src, &end.original)
                    .unwrap()
                    .row
                    .is_some(),
                visible
            );
            check_target_replay(
                red.replay.observation.canonical_bytes(),
                PROFILE,
                last,
                limits(),
            )
            .unwrap();
            assert!(
                check_target_replay(r.observation.canonical_bytes(), PROFILE, last, limits())
                    .is_err()
            );
        }
    }
}

#[test]
fn repeated_filter_hides_the_location_but_preserves_the_referenced_row() {
    let g = generator();
    let src = BASE
        .replace("QUERY", FIND)
        .replace("o.keep)", "o.keep and o.keep)");
    let p = compile(&src).unwrap();
    let w = world(
        &p,
        &[
            ("A", "B", true, 7, 2),
            ("B", "B", false, 11, 2),
            ("C", "C", true, 7, 2),
        ],
    );
    let run = reduce_witness(PROFILE, request(&p, &w, &g), cap()).unwrap();
    let red = run.reduced.unwrap();
    assert_eq!(red.world, selected(&w, &[0, 1]));
    assert_eq!(red.replay.diagnosis, run.original.diagnosis);
    for replay in [&run.original, &red.replay] {
        let reference = row(replay).reference.as_ref().unwrap();
        assert!(matches!(reference.state, ReferenceState::Filtered { .. }));
        let loc = p.failure_locations(&src, replay).unwrap();
        assert!(loc.row.is_none() && loc.lookup.is_none() && loc.equality.is_none());
        assert!(loc.values.is_none() && loc.implementation.is_none() && loc.prepared.is_none());
    }
}

#[test]
fn earlier_lookups_can_require_three_rows_or_another_round() {
    let p = compile(&BASE.replace("QUERY", FIND)).unwrap();
    let g = generator();
    // A 查 C 先通过。删 C 会使 A 先缺行，删 A 则使 B 的错值变缺行。
    let chain = world(
        &p,
        &[
            ("A", "C", true, 7, 2),
            ("B", "A", true, 11, 2),
            ("C", "C", true, 7, 2),
        ],
    );
    let run = reduce_witness(PROFILE, request(&p, &chain, &g), cap()).unwrap();
    assert_eq!(row(&run.original).key, "B");
    assert_eq!(run.attempts, 3);
    assert!(run.reduced.is_none());
    // A 查自身、B 查 A 均通过。保留 C 查 X 缺行，先删 B，次轮才可删 A。
    let w = world(
        &p,
        &[
            ("A", "A", true, 7, 2),
            ("B", "A", true, 7, 2),
            ("C", "X", true, 7, 2),
        ],
    );
    let input = request(&p, &w, &g);
    let first = reduce_witness(PROFILE, input, cap()).unwrap();
    let ac = first.reduced.unwrap();
    assert_eq!(ac.world, selected(&w, &[0, 2]));
    let second = reduce_witness(PROFILE, request(&p, &ac.world, &g), cap()).unwrap();
    let c = second.reduced.unwrap();
    assert_eq!(c.world, selected(&w, &[2]));
    assert_eq!(c.replay.diagnosis, first.original.diagnosis);
    let report = explain_direct_replay(PROFILE, input, cap(), true, 64_000).unwrap();
    assert!(report.contains("缩减第 2 轮") && report.contains("删行尝试 6 次"));
    assert!(report.contains(c.replay.observation.artifact_digest()));
    assert!(report.contains("被引用行不存在"));
    assert!(matches!(
        explain_direct_replay(
            PROFILE,
            input,
            ReductionLimits {
                max_attempts: 5,
                ..cap()
            },
            true,
            64_000
        ),
        Err(ExplanationError::Reduction { .. })
    ));
}

#[test]
fn same_result_and_same_values_cannot_substitute_another_request_or_subtraction() {
    let p = compile(&BASE.replace("QUERY", FIND)).unwrap();
    let g = generator();
    let read = |q, a, b| {
        let w = world(
            &p,
            &[
                ("A", q, true, a, b),
                ("B", "B", true, 11, 2),
                ("C", "C", true, 11, 2),
            ],
        );
        diagnose_target(PROFILE, request(&p, &w, &g), limits()).unwrap()
    };
    let original = read("B", 7, 2);
    let other = read("C", 7, 2);
    let changed = read("B", 8, 3);
    for r in [&other, &changed] {
        assert_eq!(
            r.observation.result_bytes(),
            original.observation.result_bytes()
        );
        assert_ne!(r.diagnosis, original.diagnosis);
    }
    assert_eq!(row(&original).issue, row(&other).issue);
    assert_ne!(row(&original).reference, row(&other).reference);
    assert_eq!(row(&original).reference, row(&changed).reference);
    assert_ne!(row(&original).issue, row(&changed).issue);
}

#[test]
fn nonpublic_or_unsupported_references_never_enable_deletion() {
    let g = generator();
    let no_delete = |p: &Compiled, keep| {
        let w = world(p, &[("A", "B", true, 7, 2), ("B", "B", keep, 11, 2)]);
        let run = reduce_witness(
            PROFILE,
            request(p, &w, &g),
            ReductionLimits {
                max_attempts: 0,
                max_candidate_bytes: 0,
                ..cap()
            },
        )
        .unwrap();
        assert_eq!(run.original.diagnosis, RowDiagnosis::Unavailable);
        assert_eq!((run.attempts, run.candidate_bytes), (0, 0));
        assert!(run.original.excluded_by_filter.is_none() && run.reduced.is_none());
    };
    let both = MATCH.replace("r.amount }", "r.amount and r.amount == o.price - o.price }");
    for body in [FIND, MISS, &both] {
        let mut p = compile(&BASE.replace("QUERY", body)).unwrap();
        p.document = with_sensitive_declaration(p.document());
        p.obligations = generate_obligations(
            p.document(),
            ObligationProfile::VerificationV0_2,
            crate::verification::tests::limits().obligations,
        )
        .unwrap();
        no_delete(&p, true);
        if body != MISS {
            no_delete(&p, false);
        }
    }
    // 命中后两式均可诊断，未命中仍不可。混合比较不能跳过不支持的兄弟子句。
    no_delete(&compile(&BASE.replace("QUERY", &both)).unwrap(), false);
    let optional = both.replace("none => false", "none => true");
    no_delete(&compile(&BASE.replace("QUERY", &optional)).unwrap(), true);
    for body in [
        both.replace("o.price - o.price", "o.price"),
        both.replace(
            "r.amount == o.price - o.price",
            "o.keep == (match bills.lookup(o.id) { none => false, some(z) => true })",
        ),
        MATCH.replace("o.price - o.discount", "o.price"),
    ] {
        let p = compile(&BASE.replace("QUERY", &body)).unwrap();
        for keep in [true, false] {
            no_delete(&p, keep);
        }
    }
}

#[test]
fn referenced_row_checks_charge_only_remaining_diagnosis_budget() {
    let g = generator();
    for keep in [true, false] {
        let p = compile(&BASE.replace("QUERY", FIND)).unwrap();
        let w = world(&p, &[("A", "B", false, 7, 2), ("B", "B", keep, 11, 2)]);
        let input = request(&p, &w, &g);
        let plain = replay_target(PROFILE, input, limits()).unwrap();
        let r = diagnose_target(PROFILE, input, limits()).unwrap();
        assert_eq!(r.observation.canonical_bytes(), plain.canonical_bytes());
        assert_eq!(r.observation.usage(), plain.usage());
        assert!(r.usage.comparisons > plain.usage().comparisons);
        let mut exact = limits();
        exact.comparisons = r.usage.comparisons;
        assert_eq!(
            diagnose_target(PROFILE, input, exact).unwrap().diagnosis,
            r.diagnosis
        );
        exact.comparisons -= 1;
        assert!(matches!(
            diagnose_target(PROFILE, input, exact),
            Err(ReplayError::ResourceLimit {
                stage: ReplayStage::Diagnosis,
                resource: ReplayResource::Comparisons
            })
        ));
    }
}

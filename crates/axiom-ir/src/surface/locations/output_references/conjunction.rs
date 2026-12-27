//! 先手算 A 查 B 的两个差额，再核对规范首错和原文。删行与改值分开验证。
use super::*;

const DISCOUNT: &str = "r.amount == o.price - o.discount";
const REBATE: &str = "r.amount == o.price - o.rebate";
const FLIP: &str = "o.price - o.discount == r.amount";
const ABC: &str = r#"{"orders":[
    {"id":"A","ref":"B","keep":true,"price":"7","discount":"2","rebate":"2"},
    {"id":"B","ref":"B","keep":true,"price":"12","discount":"1","rebate":"1"},
    {"id":"C","ref":"B","keep":true,"price":"7","discount":"2","rebate":"2"}]}"#;

fn source(terms: &str, filter: bool, repeated: bool) -> String {
    let query = format!("match bills.lookup(o.ref) {{ none => false, some(r) => {terms} }}");
    let query = if repeated {
        format!("{query} and {query}")
    } else {
        query
    };
    let src = BASE
        .replace(
            "discount: public Money",
            "discount: public Money, rebate: public Money",
        )
        .replace(
            "o.discount <= o.price",
            "o.discount <= o.price and o.rebate <= o.price",
        )
        .replace("amount: o.price -", "amount: o.price +")
        .replace("QUERY", &query);
    if filter {
        src
    } else {
        src.replace("    let kept = orders.filter(o => o.keep)\n", "")
            .replace("kept.map", "orders.map")
    }
}

fn assert_failure(r: &DiagnosedReplay, index: usize, deduction: &str, got: &str) {
    let first = row(r);
    assert_eq!(first.path, ["expression", "body", "some", "and"]);
    assert_eq!(first.conjunct_index, Some(index));
    let reference = first.reference.as_ref().unwrap();
    assert_eq!(
        [first.key.as_str(), &reference.field, &reference.key],
        ["A", "ref", "B"]
    );
    assert_eq!(reference.state, ReferenceState::Hit { key: "B".into() });
    let RowIssue::ValueMismatch {
        field,
        operands: [(x, a), (y, b)],
        expected,
        actual,
    } = &first.issue
    else {
        panic!()
    };
    assert_eq!([field.as_str(), x, y], ["amount", "price", deduction]);
    assert_eq!(
        [a.as_str(), b.as_str(), expected.as_str(), actual.as_str()],
        ["7", "2", "5", got]
    );
}

#[test]
fn only_removing_c_preserves_the_original_failure() {
    let g = generator();
    for filter in [false, true] {
        let src = source(&format!("{REBATE} and {DISCOUNT}"), filter, false);
        let p = compile(&src).unwrap();
        let w = p.input_world(ABC.as_bytes()).unwrap();
        let input = request(&p, &w, &g);
        let plain = replay_target(PROFILE, input, limits()).unwrap();
        let (r, output) = p.preview(&w, &g, limits()).unwrap();
        assert!(output.is_empty());
        assert_eq!(r.observation.canonical_bytes(), plain.canonical_bytes());
        assert_eq!(r.observation.usage(), plain.usage());
        assert_failure(&r, 0, "discount", "13");
        for indices in [&[1, 2], &[0, 2], &[0, 1]] {
            let other = selected(&w, indices);
            let candidate = diagnose_target(PROFILE, request(&p, &other, &g), limits()).unwrap();
            assert_eq!(
                candidate.observation.result_bytes(),
                r.observation.result_bytes()
            );
            match indices {
                [1, 2] => assert_eq!(row(&candidate).key, "B"),
                [0, 2] => assert_eq!(candidate.diagnosis, RowDiagnosis::Unavailable),
                _ => assert_eq!(candidate.diagnosis, r.diagnosis),
            }
        }
        let run = reduce_witness(PROFILE, input, cap()).unwrap();
        assert_eq!(run.original.diagnosis, r.diagnosis);
        assert_eq!(run.attempts, 3);
        let reduced = run.reduced.unwrap();
        assert_eq!(reduced.world, selected(&w, &[0, 1]));
        let last = request(&p, &reduced.world, &g);
        let end = reduce_witness(PROFILE, last, cap()).unwrap();
        assert_eq!(end.attempts, 2);
        assert!(end.reduced.is_none());
        assert_eq!(end.original.diagnosis, r.diagnosis);
        check_target_replay(
            reduced.replay.observation.canonical_bytes(),
            PROFILE,
            last,
            limits(),
        )
        .unwrap();
        let report = explain_direct_replay(PROFILE, input, cap(), true, 64_000).unwrap();
        assert!(
            report.contains("删行尝试 5 次")
                && report.contains(reduced.replay.observation.artifact_digest())
        );
        let short = ReductionLimits {
            max_attempts: 4,
            ..cap()
        };
        assert!(matches!(
            explain_direct_replay(PROFILE, input, short, true, 64_000),
            Err(ExplanationError::Reduction { .. })
        ));
    }
}

#[test]
fn an_earlier_hit_can_prevent_deletion_until_the_second_pass() {
    // A、B 都查 A 并通过。先删 A 会令 B 缺行，须先删 B，再删 A。
    let rows = br#"{"orders":[
        {"id":"A","ref":"A","keep":true,"price":"7","discount":"0","rebate":"0"},
        {"id":"B","ref":"A","keep":true,"price":"7","discount":"0","rebate":"0"},
        {"id":"C","ref":"C","keep":true,"price":"7","discount":"0","rebate":"2"}]}"#;
    let src = source(&format!("{REBATE} and {DISCOUNT}"), true, false);
    let p = compile(&src).unwrap();
    let w = p.input_world(rows).unwrap();
    let g = generator();
    let (initial, _) = p.preview(&w, &g, limits()).unwrap();
    assert_eq!(row(&initial).key, "C");
    assert_eq!(row(&initial).conjunct_index, Some(1));
    let input = request(&p, &w, &g);
    let first = reduce_witness(PROFILE, input, cap()).unwrap();
    let ac = first.reduced.unwrap();
    assert_eq!(ac.world, selected(&w, &[0, 2]));
    let second = reduce_witness(PROFILE, request(&p, &ac.world, &g), cap()).unwrap();
    let c = second.reduced.unwrap();
    assert_eq!(c.world, selected(&w, &[2]));
    let end = reduce_witness(PROFILE, request(&p, &c.world, &g), cap()).unwrap();
    assert!(end.reduced.is_none());
    for replay in [
        &first.original,
        &ac.replay,
        &second.original,
        &c.replay,
        &end.original,
    ] {
        assert_eq!(replay.diagnosis, initial.diagnosis);
    }
    let last = p
        .preview_reduced_reference(&src, &initial, &c, limits())
        .unwrap();
    let loc = p.failure_locations(&src, &last).unwrap();
    assert_eq!(&src[loc.equality.unwrap().bytes], REBATE);
    assert_eq!(loc.values, Some(("7", "5")));
    let mut budget = cap();
    budget.max_candidate_bytes =
        first.candidate_bytes + second.candidate_bytes + end.candidate_bytes;
    let report = explain_direct_replay(PROFILE, input, budget, true, 64_000).unwrap();
    assert!(report.contains("缩减第 2 轮") && report.contains("删行尝试 6 次"));
    budget.max_candidate_bytes -= 1;
    assert!(matches!(
        explain_direct_replay(PROFILE, input, budget, true, 64_000),
        Err(ExplanationError::Reduction {
            source: crate::replay::ReductionError::CandidateBytesLimit { .. },
            ..
        })
    ));
}

#[test]
fn the_same_pair_and_amounts_can_fail_different_clauses() {
    let src = source(&format!("{REBATE} and {FLIP}"), true, false);
    let p = compile(&src).unwrap();
    let abc = ABC.replace(
        r#""12","discount":"1","rebate":"1""#,
        r#""6","discount":"0","rebate":"0""#,
    );
    let different = abc.replacen(r#""discount":"2""#, r#""discount":"1""#, 1);
    let preview = |s: &str| {
        p.preview(
            &p.input_world(s.as_bytes()).unwrap(),
            &generator(),
            limits(),
        )
        .unwrap()
        .0
    };
    let a = preview(&abc);
    let b = preview(&different);
    assert_failure(&a, 0, "discount", "6");
    assert_failure(&b, 1, "rebate", "6");
    assert_eq!(a.observation.result_bytes(), b.observation.result_bytes());
    assert_ne!(a.diagnosis, b.diagnosis);
    for (r, expr, values) in [(&a, FLIP, ("5", "6")), (&b, REBATE, ("6", "5"))] {
        let loc = p.failure_locations(&src, r).unwrap();
        assert_eq!(&src[loc.equality.unwrap().bytes], expr);
        assert_eq!(loc.values, Some(values));
    }
}

#[test]
fn the_third_clause_can_be_the_first_failure() {
    let src = source(
        &format!("{REBATE} and r.amount == o.price - o.price and {FLIP}"),
        false,
        false,
    );
    let p = compile(&src).unwrap();
    let rows = ABC
        .replacen(r#""discount":"2""#, r#""discount":"7""#, 1)
        .replace(
            r#""12","discount":"1","rebate":"1""#,
            r#""0","discount":"0","rebate":"0""#,
        );
    let w = p.input_world(rows.as_bytes()).unwrap();
    let g = generator();
    let (r, _) = p.preview(&w, &g, limits()).unwrap();
    assert_failure(&r, 2, "rebate", "0");
    let reduced = reduce_witness(PROFILE, request(&p, &w, &g), cap())
        .unwrap()
        .reduced
        .unwrap();
    let last = p
        .preview_reduced_reference(&src, &r, &reduced, limits())
        .unwrap();
    let loc = p.failure_locations(&src, &last).unwrap();
    assert_eq!(&src[loc.equality.unwrap().bytes], REBATE);
    assert_eq!(loc.values, Some(("0", "5")));
}

#[test]
fn only_the_failed_clause_and_its_enclosing_call_must_be_unique() {
    let g = generator();
    for filter in [false, true] {
        let first_src = source(&format!("{DISCOUNT} and {REBATE}"), filter, false);
        let first = compile(&first_src).unwrap();
        let w = first.input_world(ABC.as_bytes()).unwrap();
        let (original, _) = first.preview(&w, &g, limits()).unwrap();
        let run = reduce_witness(PROFILE, request(&first, &w, &g), cap()).unwrap();
        let reduced = run.reduced.unwrap();
        for (terms, repeated, expected) in [
            (format!("{DISCOUNT} and {REBATE}"), false, Some(DISCOUNT)),
            (format!("{REBATE} and {FLIP}"), false, Some(FLIP)),
            (
                format!("{REBATE} and {FLIP} and {REBATE}"),
                false,
                Some(FLIP),
            ),
            (format!("{FLIP} and {REBATE} and {DISCOUNT}"), false, None),
            (format!("{DISCOUNT} and {REBATE}"), true, None),
        ] {
            let src = source(&terms, filter, repeated);
            let p = compile(&src).unwrap();
            assert_eq!(
                first.document().canonical_bytes(),
                p.document().canonical_bytes()
            );
            assert_eq!(
                first.obligations().canonical_bytes(),
                p.obligations().canonical_bytes()
            );
            let (r, _) = p.preview(&w, &g, limits()).unwrap();
            assert_eq!(r.diagnosis, original.diagnosis);
            assert_eq!(
                r.observation.canonical_bytes(),
                original.observation.canonical_bytes()
            );
            // 没有源码的缩减观察不能说明最初的写法。给另一份源码重新编译也不能移用旧预览。
            assert!(p.failure_locations(&src, &reduced.replay).is_err());
            if src != first_src {
                assert!(p.failure_locations(&src, &original).is_err());
                assert!(matches!(
                    p.preview_reduced_reference(&src, &original, &reduced, limits()),
                    Err(ReplayError::BindingMismatch)
                ));
                assert!(matches!(
                    first.preview_reduced_reference(&src, &original, &reduced, limits()),
                    Err(ReplayError::BindingMismatch)
                ));
            }
            let last = p
                .preview_reduced_reference(&src, &r, &reduced, limits())
                .unwrap();
            for check in [&r, &last] {
                let loc = p.failure_locations(&src, check).unwrap();
                assert_eq!(loc.row, expected.map(|_| row(check)));
                assert_eq!(
                    loc.lookup.map(|l| &src[l.bytes]),
                    expected.map(|_| "bills.lookup(o.ref)")
                );
                assert_eq!(loc.equality.map(|l| &src[l.bytes]), expected);
                assert_eq!(
                    loc.values,
                    expected.map(|e| if e == FLIP { ("5", "13") } else { ("13", "5") })
                );
                assert_eq!(
                    loc.implementation.map(|l| &src[l.bytes]),
                    expected.map(|_| "o.price + o.discount")
                );
                assert!(loc.prepared.is_none());
            }
        }
    }
}

#[test]
fn rechecking_requires_the_original_clause_and_the_actual_reduced_observation() {
    let g = generator();
    let src = source(&format!("{DISCOUNT} and {REBATE}"), true, false);
    let p = compile(&src).unwrap();
    let w = p.input_world(ABC.as_bytes()).unwrap();
    let input = request(&p, &w, &g);
    let mut reduced = reduce_witness(PROFILE, input, cap())
        .unwrap()
        .reduced
        .unwrap();
    let (mut r, _) = p.preview(&w, &g, limits()).unwrap();
    let recheck = |first: &DiagnosedReplay, last: &crate::replay::ReducedWitness| {
        p.preview_reduced_reference(&src, first, last, limits())
    };
    let bare = diagnose_target(PROFILE, input, limits()).unwrap();
    assert!(matches!(
        recheck(&bare, &reduced),
        Err(ReplayError::BindingMismatch)
    ));
    let other = GeneratorIdentity::new(&format!("sha256:{}", "b".repeat(64))).unwrap();
    let (foreign, _) = p.preview(&w, &other, limits()).unwrap();
    assert_eq!(r.diagnosis, foreign.diagnosis);
    assert!(matches!(
        recheck(&foreign, &reduced),
        Err(ReplayError::BindingMismatch)
    ));
    // ABC 和 AB 的首错相同，但原始观察不能充当缩减后的观察。
    reduced.replay.observation = bare.observation;
    assert!(matches!(
        recheck(&r, &reduced),
        Err(ReplayError::BindingMismatch)
    ));
    let RowDiagnosis::Explained(changed) = &mut r.diagnosis else {
        panic!()
    };
    changed.conjunct_index = Some(1);
    assert!(p.failure_locations(&src, &r).is_err());
    // 同一条子句、相同数值，但命中 C 的现场不能套到命中 B 的预览上。
    let (mut initial, _) = p.preview(&w, &g, limits()).unwrap();
    let other_rows = ABC.replacen(r#""ref":"B""#, r#""ref":"C""#, 1).replace(
        r#""C","ref":"B","keep":true,"price":"7","discount":"2""#,
        r#""C","ref":"B","keep":true,"price":"12","discount":"1""#,
    );
    let other_world = p.input_world(other_rows.as_bytes()).unwrap();
    let (other, _) = p.preview(&other_world, &g, limits()).unwrap();
    assert_eq!(row(&initial).issue, row(&other).issue);
    assert_ne!(row(&initial).reference, row(&other).reference);
    initial.diagnosis = other.diagnosis;
    assert!(p.failure_locations(&src, &initial).is_err());
}

#[test]
fn excluded_requester_and_exact_diagnosis_limits() {
    let src = source(&format!("{DISCOUNT} and {REBATE}"), true, false);
    let g = generator();
    let p = compile(&src).unwrap();
    let w = p
        .input_world(ABC.replacen("true", "false", 1).as_bytes())
        .unwrap();
    let input = request(&p, &w, &g);
    let (r, _) = p.preview(&w, &g, limits()).unwrap();
    assert_failure(&r, 0, "discount", "13");
    let plain = replay_target(PROFILE, input, limits()).unwrap();
    assert_eq!(r.observation.canonical_bytes(), plain.canonical_bytes());
    assert_eq!(r.observation.usage(), plain.usage());
    let mut exact = limits();
    exact.comparisons = r.usage.comparisons;
    exact.text_bytes = r.usage.text_bytes;
    // 观察含预算本身，限额的十进制位数也占用单元。
    for _ in 0..5 {
        exact.value_cells = p.preview(&w, &g, exact).unwrap().0.usage.value_cells;
    }
    let fit = p.preview(&w, &g, exact).unwrap().0;
    assert_eq!(fit.diagnosis, r.diagnosis);
    assert_eq!(fit.usage.value_cells, exact.value_cells);
    assert_eq!(fit.usage.comparisons, exact.comparisons);
    assert_eq!(fit.usage.text_bytes, exact.text_bytes);
    for resource in [
        ReplayResource::ValueCells,
        ReplayResource::Comparisons,
        ReplayResource::TextBytes,
    ] {
        let mut short = exact;
        match resource {
            ReplayResource::ValueCells => short.value_cells -= 1,
            ReplayResource::Comparisons => short.comparisons -= 1,
            ReplayResource::TextBytes => short.text_bytes -= 1,
            _ => unreachable!(),
        }
        assert_eq!(
            p.preview(&w, &g, short).err(),
            Some(ReplayError::ResourceLimit {
                stage: ReplayStage::Diagnosis,
                resource
            })
        );
        let observation = replay_target(PROFILE, input, short).unwrap();
        assert_eq!(observation.result_bytes(), plain.result_bytes());
        check_target_replay(observation.canonical_bytes(), PROFILE, input, short).unwrap();
    }
}

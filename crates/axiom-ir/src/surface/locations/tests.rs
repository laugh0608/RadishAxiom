//! 按生成源码时的子句和手算首错核对完整区间，不从规范路径反推期望。
use crate::{
    replay::{
        DiagnosedReplay, RowDiagnosis,
        tests::{generator, limits},
    },
    surface::{Compiled, compile},
};

const ORIGINAL: &str = include_str!("../../../tests/fixtures/lighting/original.rax");
const MIXED: &[u8] = include_bytes!("../../../tests/fixtures/lighting/mixed.json");
const RISE: &str = "f.rise == c.peak - c.first";
const FALL: &str = "f.fall == c.last - c.peak";
const SEP: &str = "\n                and ";
const ORDERS: [&str; 8] = ["01", "10", "001", "010", "100", "110", "101", "011"];

fn failure(p: &Compiled, rows: &[u8]) -> DiagnosedReplay {
    let world = p.input_world(rows).unwrap();
    let (r, output) = p.preview(&world, &generator(), limits()).unwrap();
    assert!(output.is_empty());
    assert_eq!(r.reason, Some("false"));
    r
}

fn same_program(a: &Compiled, b: &Compiled) {
    assert_eq!(
        a.document().canonical_bytes(),
        b.document().canonical_bytes()
    );
    assert_eq!(
        a.obligations().canonical_bytes(),
        b.obligations().canonical_bytes()
    );
}

fn check(p: &Compiled, src: &str, r: &DiagnosedReplay, expected: Option<&str>) {
    let loc = p.failure_locations(src, r).unwrap();
    assert_eq!(
        loc.equality.as_ref().map(|l| &src[l.bytes.clone()]),
        expected,
        "{src}"
    );
    if let Some(expr) = expected {
        let start = src.find(expr).unwrap();
        let l = loc.equality.unwrap();
        assert_eq!(l.bytes, start..start + expr.len());
        let prefix = &src[..start];
        assert_eq!(l.line, prefix.matches('\n').count() + 1);
        assert_eq!(
            l.column,
            prefix.rsplit('\n').next().unwrap().chars().count() + 1
        );
        assert!(loc.implementation.is_some());
    } else {
        assert!(loc.implementation.is_none() && loc.prepared.is_none());
        assert!(p.implementation_location(src, r).unwrap().is_none());
        assert!(p.prepared_location(src, r).unwrap().is_none());
    }
}

// 0、1 标识两条不同等式。每个出现位置可独立换边。
fn terms(pair: [&str; 2], order: &str, mask: usize) -> Vec<String> {
    order
        .bytes()
        .enumerate()
        .map(|(i, k)| {
            let eq = pair[usize::from(k - b'0')];
            let (l, r) = eq.split_once(" == ").unwrap();
            if mask & (1 << i) == 0 {
                eq.to_owned()
            } else {
                format!("{r} == {l}")
            }
        })
        .collect()
}

fn unique<'a>(order: &str, terms: &'a [String], key: char) -> Option<&'a str> {
    let mut matches = order.match_indices(key);
    let (i, _) = matches.next().unwrap();
    matches.next().is_none().then_some(terms[i].as_str())
}

#[test]
fn lighting_positions_before_and_after_deduplication() {
    let pair = format!("{RISE}{SEP}{FALL}");
    let bad_rise = "rise: c.peak";
    let rise_only = ORIGINAL
        .replace("rise: c.peak - c.first", bad_rise)
        .replace("fall: c.last - c.first", "fall: c.last - c.peak");
    let both = ORIGINAL.replace("rise: c.peak - c.first", bad_rise);
    let rise_rows = br#"{"cues":[{"cue_id":"L1","first":"0","peak":"2","last":"4"},
        {"cue_id":"L2","first":"1","peak":"2","last":"5"}]}"#;
    let twins = br#"{"cues":[{"cue_id":"A","first":"1","peak":"2","last":"5"},
        {"cue_id":"B","first":"1","peak":"2","last":"5"}]}"#;
    // 规范顺序 fall 在 rise 前。两行各错两式时先报 A 的 fall。
    let mut counts = [0; 2];
    for (base, rows, first) in [
        (ORIGINAL, MIXED, '0'),
        (&rise_only, rise_rows, '1'),
        (&both, twins, '0'),
    ] {
        let original = compile(base).unwrap();
        let reference = failure(&original, rows);
        let mut trial = |src: String, expected: Option<&str>| {
            let p = compile(&src).unwrap();
            same_program(&p, &original);
            let r = failure(&p, rows);
            assert_eq!(reference.diagnosis, r.diagnosis);
            assert_eq!(
                reference.observation.canonical_bytes(),
                r.observation.canonical_bytes()
            );
            check(&p, &src, &r, expected);
            counts[usize::from(expected.is_none())] += 1;
        };
        for order in ORDERS {
            for mask in 0..1 << order.len() {
                let v = terms([FALL, RISE], order, mask);
                trial(base.replace(&pair, &v.join(SEP)), unique(order, &v, first));
            }
        }
        for order in ["01", "10"] {
            let v = terms([FALL, RISE], order, 2);
            let s = base.replace(&pair, &v.join(SEP));
            for parts in [
                [&v[0], &v[1]].map(|x| format!("({x})")),
                [&v[0], &v[1]].map(|x| x.replace(" == ", " ==\n                    ")),
            ] {
                trial(
                    base.replace(&pair, &parts.join(SEP)),
                    unique(order, &parts, first),
                );
            }
            trial(
                format!("// 灯光\n{s}")
                    .replace(SEP, " // 注释\n\t\tand ")
                    .replace('\n', "\r\n"),
                unique(order, &v, first),
            );
            let i = s.find("match fades.").unwrap();
            let lookup = &s[i..=i + s[i..].find('}').unwrap()];
            let other = terms([FALL, RISE], order, 1);
            let renamed = lookup
                .replace(&v.join(SEP), &format!("{}{SEP}{}", other[1], other[0]))
                .replace("some(f)", "some(z)")
                .replace("f.", "z.");
            trial(
                s.replace(lookup, &format!("{lookup}\n        and {renamed}")),
                None,
            );
        }
        for order in ["001", "100", "110", "011"] {
            let v = terms([FALL, RISE], order, 2);
            trial(
                base.replace(&pair, &format!("{}{SEP}({}{SEP}{})", v[0], v[1], v[2])),
                unique(order, &v, first),
            );
        }
    }
    assert_eq!(counts, [120, 84]);
}

#[test]
fn same_field_and_values_or_a_collapsed_single_comparison() {
    // 两条等式都将 fall 的 1 与 3 - 1 比较。规范首错使用 first。
    let x = "f.fall == c.last - c.first";
    let base = ORIGINAL.replace("fall: c.last - c.first", "fall: c.peak");
    let rows = br#"{"cues":[{"cue_id":"A","first":"1","peak":"1","last":"3"},
        {"cue_id":"B","first":"1","peak":"1","last":"3"}]}"#;
    let pair = format!("{RISE}{SEP}{FALL}");
    for order in ["01", "10", "001", "110"] {
        for mask in 0..1 << order.len() {
            let v = terms([x, FALL], order, mask);
            let src = base.replace(&pair, &v.join(SEP));
            let p = compile(&src).unwrap();
            check(&p, &src, &failure(&p, rows), unique(order, &v, '0'));
        }
    }
    // 单式和去重后只剩单式的规范失败相同，只有唯一来源可标出局部位置。
    for order in ["0", "00"] {
        for mask in 0..1 << order.len() {
            let v = terms([FALL, RISE], order, mask);
            let src = ORIGINAL.replace(&pair, &v.join(SEP));
            let p = compile(&src).unwrap();
            let r = failure(&p, MIXED);
            let RowDiagnosis::Explained(row) = &r.diagnosis else {
                panic!("应定位单条减法")
            };
            assert_eq!(row.key, "L2");
            assert_eq!(row.path, ["expression", "body", "some", "eq"]);
            assert_eq!(row.conjunct_index, None);
            let expected = unique(order, &v, '0');
            check(&p, &src, &r, expected);
            let loc = p.failure_locations(&src, &r).unwrap();
            assert_eq!(loc.lookup.is_some(), expected.is_some());
            assert_eq!(loc.row.is_some(), expected.is_some());
            assert_eq!(
                loc.values,
                expected.map(|e| if e == FALL { ("4", "3") } else { ("3", "4") })
            );
        }
    }
}

#[test]
fn group_position_depends_on_the_predicate_that_actually_failed() {
    let (head, body) = include_str!("../../../examples/rax/usage.rax")
        .split_once("some(g) =>")
        .unwrap();
    let (_, tail) = body.split_once('}').unwrap();
    let rows = |ids: &[usize]| {
        let entries = ids
            .iter()
            .map(|&i| {
                let acct = [1, 2, 2, 3, 3, 4][i - 1];
                format!(r#"{{"event_id":"E{i}","account_id":"A{acct}","units":"1"}}"#)
            })
            .collect::<Vec<_>>()
            .join(",");
        format!(r#"{{"usage_events":[{entries}]}}"#)
    };
    let six = rows(&[1, 2, 3, 4, 5, 6]);
    let four = rows(&[1, 3, 4, 5]);
    let mut counts = [0; 2];
    for (field, op, arg) in [
        ("event_count", "count_where", ""),
        ("total_units", "sum_where", ", u => u.units"),
    ] {
        let eq = |acct| {
            format!(r#"g.{field} == usage_events.{op}(u => u.account_id == "A{acct}"{arg})"#)
        };
        let (a, b) = (eq(2), eq(3));
        let render = |body: &str| format!("{head}some(g) => {body}}}{tail}");
        let single = compile(&render(&a)).unwrap();
        let pair = compile(&render(&format!("{a} and {b}"))).unwrap();
        for order in ORDERS.into_iter().chain(["0", "00"]) {
            for mask in 0..1 << order.len() {
                let v = terms([&a, &b], order, mask);
                let src = render(&v.join(SEP));
                let p = compile(&src).unwrap();
                let two = order.contains('1');
                same_program(&p, if two { &pair } else { &single });
                // 全表 A2 先失败。少一笔 A2 后，A2 通过，A3 仍为 2，实际仍为 1。
                for (world, first) in [(&six, '0'), (&four, '1')] {
                    if !two && first == '1' {
                        continue;
                    }
                    let expected = unique(order, &v, first);
                    check(&p, &src, &failure(&p, world.as_bytes()), expected);
                    counts[usize::from(expected.is_none())] += 1;
                }
            }
        }
    }
    assert_eq!(counts, [132, 104]);
}

#[test]
fn conditional_nested_and_shorthand_equalities_cover_the_whole_source() {
    let short = include_str!("../../../examples/rax/orders-short.rax").replace(
        "net_cents: o.subtotal_cents -",
        "net_cents: o.subtotal_cents +",
    );
    let long = include_str!("../../../examples/rax/orders-wrong-add.rax");
    same_program(&compile(long).unwrap(), &compile(&short).unwrap());
    let orders = include_bytes!("../../../examples/rax/orders.json").as_slice();
    let tiers = include_str!("../../../examples/rax/tiers-wrong-constant-tier.rax");
    for (src, rows, expression) in [
        (
            long,
            orders,
            "n.net_cents == o.subtotal_cents - o.discount_cents",
        ),
        (
            short.as_str(),
            orders,
            "net_orders.must_find(o.order_id).net_cents == o.subtotal_cents - o.discount_cents",
        ),
        (
            tiers,
            include_bytes!("../../../examples/rax/tiers.json"),
            "r.tier == c.tier",
        ),
    ] {
        let p = compile(src).unwrap();
        check(&p, src, &failure(&p, rows), Some(expression));
    }
}

#[test]
fn only_resolve_the_bound_guarantee_and_never_guess_a_missing_path() {
    let p = compile(ORIGINAL).unwrap();
    let mut r = failure(&p, MIXED);
    assert!(
        p.failure_locations(&format!("// 移行\n{ORIGINAL}"), &r)
            .is_err()
    );
    let RowDiagnosis::Explained(row) = &mut r.diagnosis else {
        panic!()
    };
    row.conjunct_index = Some(99);
    check(&p, ORIGINAL, &r, None);
    let RowDiagnosis::Explained(row) = &mut r.diagnosis else {
        panic!()
    };
    row.conjunct_index = Some(0);
    row.contract.truncate(12);
    assert!(p.failure_locations(ORIGINAL, &r).is_err());
    let mut r = failure(&p, MIXED);
    let RowDiagnosis::Explained(row) = &mut r.diagnosis else {
        panic!()
    };
    row.obligation = p
        .obligations()
        .obligations()
        .iter()
        .find(|o| o.id() != row.obligation)
        .unwrap()
        .id()
        .to_owned();
    assert!(p.failure_locations(ORIGINAL, &r).is_err());
}

const FIND: &str = "fades.must_find(c.cue_id).fall == c.last - c.peak";
const REVERSED: &str =
    "match fades.lookup(c.cue_id) { none => false, some(f) => c.last - c.peak == f.fall }";

fn outer(body: &str, filter: Option<&str>) -> String {
    let start = ORIGINAL.find("match fades.").unwrap();
    let end = ORIGINAL.find("\n    }\n}").unwrap();
    let s = ORIGINAL
        .replace(&ORIGINAL[start..end], body)
        .replace("capacity(2)", "capacity(4)");
    match filter {
        Some(condition) => s.replace(
            "return cues.map",
            &format!("let kept = cues.filter(c => {condition})\n    return kept.map"),
        ),
        None => s,
    }
}

#[test]
fn output_lookup_keeps_the_first_failure_through_the_last_round() {
    use crate::replay::{
        ReductionLimits, ReplayInput, ReplayProfile::MapFilterV0_1 as PROFILE,
        ReplayWorldInput::Provided, RowIssue, check_target_replay, reduce_witness, tests::selected,
    };
    // B、C 除键以外完全相同。即使 result 字节相同，也不能删掉 B 换成 C。
    let rows = br#"{"cues":[{"cue_id":"A","first":"0","peak":"0","last":"3"},
        {"cue_id":"B","first":"1","peak":"2","last":"5"},
        {"cue_id":"C","first":"1","peak":"2","last":"5"},
        {"cue_id":"D","first":"0","peak":"0","last":"0"}]}"#;
    let g = generator();
    let cap = ReductionLimits {
        replay: limits(),
        max_attempts: 4,
        max_candidate_bytes: 100_000,
    };
    for (forms, filter, arm, leaf) in [
        ([FIND, REVERSED], Some("c.first == c.peak"), "none", "value"),
        (
            [
                "fades.must_miss(c.cue_id)",
                "match fades.lookup(c.cue_id) { none => true, some(f) => false }",
            ],
            Some("not (c.first == c.peak)"),
            "some",
            "value",
        ),
        ([FIND, REVERSED], None, "some", "eq"),
        (
            [FIND, REVERSED],
            Some("not (c.last == c.peak)"),
            "some",
            "eq",
        ),
    ] {
        let reference = compile(&outer(forms[0], filter)).unwrap();
        for body in [
            forms[0].to_owned(),
            forms[1].to_owned(),
            format!("{0} and {0}", forms[1]),
        ] {
            let src = outer(&body, filter);
            let p = compile(&src).unwrap();
            same_program(&p, &reference);
            let w = p.input_world(rows).unwrap();
            let input = ReplayInput {
                document: p.document(),
                obligations: p.obligations(),
                obligation_id: p.guarantee().unwrap().id(),
                world: Provided(&w),
                generator: &g,
            };
            let r = failure(&p, rows);
            let RowDiagnosis::Explained(row) = &r.diagnosis else {
                panic!("{src}")
            };
            assert_eq!(row.key, "B");
            assert_eq!(row.path, ["expression", "body", arm, leaf]);
            assert_eq!(row.conjunct_index, None);
            match &row.issue {
                RowIssue::MissingRow => assert_eq!(arm, "none"),
                RowIssue::UnexpectedRow => assert_eq!((arm, leaf), ("some", "value")),
                RowIssue::ValueMismatch {
                    field,
                    operands: [(x, a), (y, b)],
                    expected,
                    actual,
                } => {
                    assert_eq!(leaf, "eq");
                    assert_eq!([field.as_str(), x, y], ["fall", "last", "peak"]);
                    assert_eq!(
                        [a.as_str(), b.as_str(), expected.as_str(), actual.as_str()],
                        ["5", "2", "3", "4"]
                    );
                }
                _ => panic!("{:?}", row.issue),
            }
            let (other, _) = p.preview(&selected(&w, &[2]), &g, limits()).unwrap();
            assert_eq!(
                other.observation.result_bytes(),
                r.observation.result_bytes()
            );
            assert_ne!(other.diagnosis, r.diagnosis);
            let run = reduce_witness(PROFILE, input, cap).unwrap();
            assert_eq!(
                run.original.observation.canonical_bytes(),
                r.observation.canonical_bytes()
            );
            let red = run.reduced.unwrap();
            assert_eq!((run.attempts, red.removed_rows), (4, 3));
            assert_eq!(red.world, selected(&w, &[1]));
            let last = ReplayInput {
                world: Provided(&red.world),
                ..input
            };
            let end = reduce_witness(PROFILE, last, cap).unwrap();
            assert_eq!(end.attempts, 1);
            assert!(end.reduced.is_none());
            let bytes = red.replay.observation.canonical_bytes();
            assert_eq!(end.original.observation.canonical_bytes(), bytes);
            check_target_replay(bytes, PROFILE, last, limits()).unwrap();
            for candidate in [&r, &run.original, &red.replay, &end.original] {
                assert_eq!(candidate.diagnosis, r.diagnosis);
                assert_eq!(candidate.excluded_by_filter, r.excluded_by_filter);
                let l = p.failure_locations(&src, candidate).unwrap();
                let unique = forms.contains(&body.as_str());
                assert_eq!(l.row.is_some(), unique);
                assert_eq!(l.lookup.is_some(), unique);
                assert_eq!(l.equality.is_some(), unique && leaf == "eq");
                assert_eq!(l.values.is_some(), unique && leaf == "eq");
                assert_eq!(
                    l.implementation.is_some(),
                    unique && (arm == "none" || leaf == "eq")
                );
                assert!(l.prepared.is_none());
            }
        }
    }
}

#[test]
fn output_lookup_preview_rejects_a_different_source_or_observation() {
    let src = outer(FIND, None);
    let p = compile(&src).unwrap();
    let other = outer(REVERSED, None);
    let q = compile(&other).unwrap();
    same_program(&p, &q);
    let mut r = failure(&p, MIXED);
    assert!(q.failure_locations(&other, &r).is_err());
    let different = failure(
        &p,
        br#"{"cues":[{"cue_id":"A","first":"1","peak":"2","last":"3"}]}"#,
    );
    assert_eq!(
        r.observation.result_bytes(),
        different.observation.result_bytes()
    );
    r.observation = different.observation;
    assert!(p.failure_locations(&src, &r).is_err());
}

#[test]
fn output_lookup_requires_public_declarations() {
    use crate::{
        obligations::{ObligationProfile, generate_obligations},
        replay::tests::with_sensitive_declaration,
    };
    for (body, filter) in [
        (FIND, Some("c.first == c.peak")),
        ("fades.must_miss(c.cue_id)", None),
        (REVERSED, None),
    ] {
        let src = outer(body, filter);
        let mut p = compile(&src).unwrap();
        let known = failure(&p, MIXED);
        assert!(matches!(known.diagnosis, RowDiagnosis::Explained(_)));
        p.document = with_sensitive_declaration(p.document());
        p.obligations = generate_obligations(
            p.document(),
            ObligationProfile::VerificationV0_2,
            crate::verification::tests::limits().obligations,
        )
        .unwrap();
        let hidden = failure(&p, MIXED);
        assert_eq!(
            known.observation.result_bytes(),
            hidden.observation.result_bytes()
        );
        assert_eq!(hidden.diagnosis, RowDiagnosis::Unavailable);
        assert!(hidden.excluded_by_filter.is_none());
        let l = p.failure_locations(&src, &hidden).unwrap();
        assert!(l.row.is_none() && l.lookup.is_none() && l.values.is_none());
        check(&p, &src, &hidden, None);
    }
}

#[test]
fn output_lookup_preview_must_fit_the_remaining_diagnosis_budget() {
    use crate::replay::{ReplayError, ReplayResource, ReplayStage};
    let p = compile(&outer(FIND, None)).unwrap();
    let w = p.input_world(MIXED).unwrap();
    let g = generator();
    let (r, _) = p.preview(&w, &g, limits()).unwrap();
    let mut exact = limits();
    // 预算本身会编码进观察。按缩短后的十进制位数重新计算开销。
    for _ in 0..5 {
        exact.value_cells = p.preview(&w, &g, exact).unwrap().0.usage.value_cells;
    }
    let (fit, _) = p.preview(&w, &g, exact).unwrap();
    assert_eq!(fit.diagnosis, r.diagnosis);
    assert_eq!(fit.usage.value_cells, exact.value_cells);
    exact.value_cells -= 1;
    assert!(matches!(
        p.preview(&w, &g, exact),
        Err(ReplayError::ResourceLimit {
            stage: ReplayStage::Diagnosis,
            resource: ReplayResource::ValueCells,
        })
    ));
}

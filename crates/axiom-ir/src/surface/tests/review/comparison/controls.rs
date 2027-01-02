//! 改写仅发生在测试内的合成输入，逐版重建完整身份。旁记不参与期望的计算。
use super::*;
use crate::{
    normalization::content_id,
    obligations::ObligationSubject,
    offline_review_limits::P2,
    replay::{
        ReplayOutcome::{TargetNotViolated, TargetViolated},
        array, diagnose_target, get, string,
        tests::{array_mut, encoded, member_mut},
        text as field_text,
    },
    version::{ContentKind, IrVersion},
};

fn compare(input: ReplayInput<'_>, expected: ReplayOutcome) -> (Value, Vec<Stats>) {
    let run = || diagnose_target(ReplayProfile::MapFilterJoinGroupV0_3, input, LIMITS).unwrap();
    let plain = run();
    let (tracked, mut reports) = observe(run);
    assert_eq!(reports.len(), 1);
    assert_eq!(
        plain.observation.canonical_bytes(),
        tracked.observation.canonical_bytes()
    );
    assert_eq!(plain.observation.usage(), tracked.observation.usage());
    assert_eq!(plain.observation.outcome(), expected);
    assert_eq!(plain.usage, tracked.usage);
    assert_eq!(plain.diagnosis, tracked.diagnosis);
    assert_eq!(plain.reason, tracked.reason);
    assert_eq!(plain.range_instances, tracked.range_instances);
    (
        json::parse(plain.observation.result_bytes(), JSON).unwrap(),
        reports.pop().unwrap(),
    )
}

fn guarantee(source: &str, rows: &[u8], expected: ReplayOutcome) -> Vec<Stats> {
    let p = compile(source).unwrap();
    let world = p.input_world(rows).unwrap();
    let (_, stats) = compare(
        ReplayInput {
            document: p.document(),
            obligations: p.obligations(),
            obligation_id: p.guarantee().unwrap().id(),
            world: ReplayWorldInput::Provided(&world),
            generator: &generator(),
        },
        expected,
    );
    stats
}

#[test]
fn accounts_and_original_input() {
    let input = include_bytes!("../../../../../examples/rax/usage.json");
    let stats = guarantee(USAGE, input, TargetNotViolated);
    println!("usage {stats:?}");
    assert_eq!(stats.len(), 2);
    for s in &stats {
        assert_eq!((s.calls, s.distinct, s.complete, s.repeated), (3, 2, 3, 1));
        assert_eq!((s.rows, s.matches, s.repeated_rows), (9, 5, 3));
    }
    assert_eq!(stats[1].repeated_adds, 2);
    // A1 应为 4 + 6，A2 为 3。逐笔改成 1，直接来源仍守恒，原事件保证不成立。
    let wrong = compile(UNIT).unwrap();
    let world = wrong.input_world(input).unwrap();
    for (kind, outcome) in [
        (ObligationKind::ContractGuarantee, TargetViolated),
        (ObligationKind::GroupConservation, TargetNotViolated),
    ] {
        let id = wrong
            .obligations()
            .obligations()
            .iter()
            .find(|o| o.kind() == kind)
            .unwrap()
            .id();
        let (_, report) = compare(
            ReplayInput {
                document: wrong.document(),
                obligations: wrong.obligations(),
                obligation_id: id,
                world: ReplayWorldInput::Provided(&world),
                generator: &generator(),
            },
            outcome,
        );
        if kind == ObligationKind::ContractGuarantee {
            assert_eq!(report, stats);
        } else {
            assert!(report.is_empty());
        }
    }
    let merged = include_str!("../../../../../examples/rax/usage-wrong-single-group.rax");
    // 查不到 A1 和 A2 时不可提前计算 some 里的任何聚合。
    assert!(guarantee(merged, input, TargetViolated).is_empty());
}

#[test]
fn same_key_different_captures() {
    let rows = project(&events("A A!"));
    for (old, new, reason) in [
        ("t => t.ordinary", "t => e.ordinary", "非直接取值"),
        (
            "t.bucket == e.bucket,",
            "t.bucket == e.bucket and t.ordinary == e.ordinary,",
            "复合谓词",
        ),
        ("t.bucket == e.bucket,", "t.eid == e.eid,", "捕获字段"),
    ] {
        let changed = TALLY.replace(old, new);
        assert_ne!(changed, TALLY);
        let report = guarantee(&changed, &rows, TargetViolated);
        let [count, sum] = report.as_slice() else {
            panic!()
        };
        assert_eq!(count.repeated, 1);
        assert_eq!(sum.excluded, Some(reason));
        assert_eq!(
            (
                sum.calls,
                sum.complete,
                sum.distinct,
                sum.seen_success,
                sum.repeated
            ),
            (2, 2, 0, 0, 0)
        );
    }
    let wrong = TALLY.replace("normal: sum(ordinary)", "normal: count()");
    for (ledger, expected) in [("A A", TargetNotViolated), ("A A!", TargetViolated)] {
        assert_eq!(
            guarantee(&wrong, &project(&events(ledger)), expected)[1].repeated,
            1
        );
    }
}

fn location(v: &Value, contract: &str, path: &[String], keys: &[&str]) {
    assert_eq!(field_text(v, "anchor"), contract);
    assert!(
        array(get(v, "path"))
            .iter()
            .map(string)
            .eq(path.iter().map(String::as_str))
    );
    assert!(
        array(get(v, "context"))
            .iter()
            .map(|c| {
                let [key] = array(get(c, "key")) else {
                    panic!()
                };
                field_text(key, "value")
            })
            .eq(keys.iter().copied())
    );
}

// int_sub 的结果范围只在 IR 中显式指定，保持表面语言原边界。
fn subtract_one(p: &Compiled) -> (CanonicalDocument, ObligationSet) {
    let mut ir = json::parse(p.document().canonical_bytes(), JSON).unwrap();
    let contract = &mut array_mut(member_mut(&mut ir, "contracts"))[0];
    let def = member_mut(contract, "definition");
    let mut e = &mut *def;
    for key in ["expression", "body", "some", "values"] {
        e = member_mut(e, key);
    }
    let sum = member_mut(&mut array_mut(e)[1], "right");
    assert_eq!(field_text(sum, "op"), "sum_where");
    let value = member_mut(sum, "value");
    let flag = || {
        object([
            ("kind", text("int")),
            ("lower", text("0")),
            ("upper", text("1")),
        ])
    };
    let left = std::mem::replace(value, Value::Bool(false));
    *value = object([
        ("op", text("int_sub")),
        ("left", left),
        (
            "right",
            object([
                ("op", text("literal_int")),
                ("type", flag()),
                ("value", text("1")),
            ]),
        ),
        ("result_type", flag()),
    ]);
    let id = content_id(
        &IrVersion::V0_2.domain(ContentKind::Contract),
        &encoded(def),
    );
    *member_mut(contract, "id") = text(&id);
    let doc = check_canonical_document(&encoded(&ir), JSON).unwrap();
    let set = generate_obligations(&doc, ObligationProfile::VerificationV0_2, P2).unwrap();
    (doc, set)
}

#[test]
fn faults_only_on_match_and_first_location_survives() {
    let p = compile(TALLY).unwrap();
    let (doc, set) = subtract_one(&p);
    // B 行在扫描 A 时未命中。两次 B 扫描各有两处 0-1，首因必须是 E02/E02。
    let world = p.input_world(&project(&events("A B! B!"))).unwrap();
    let mut checked = 0;
    for ob in set.obligations() {
        let ObligationSubject::Contract { id, path } = ob.subject(JSON).unwrap() else {
            continue;
        };
        let binary = path.last().is_some_and(|x| x == "value");
        let guarantee = ob.kind() == ObligationKind::ContractGuarantee;
        let outcome = if binary || guarantee {
            TargetViolated
        } else {
            TargetNotViolated
        };
        let (result, stats) = compare(
            ReplayInput {
                document: &doc,
                obligations: &set,
                obligation_id: ob.id(),
                world: ReplayWorldInput::Provided(&world),
                generator: &generator(),
            },
            outcome,
        );
        let [count, sum] = stats.as_slice() else {
            panic!()
        };
        assert_eq!(count.repeated, 1);
        assert_eq!(sum.excluded, Some("非直接取值"));
        assert_eq!(
            (sum.calls, sum.complete, sum.rows, sum.matches, sum.adds),
            (3, 1, 9, 5, 1)
        );
        if guarantee {
            let w = get(&result, "witness");
            assert_eq!(field_text(w, "reason"), "formula-fault");
            let value_path = [
                "expression",
                "body",
                "some",
                "values",
                "1",
                "right",
                "value",
            ]
            .map(String::from);
            location(get(w, "cause"), &id, &value_path, &["E02", "E02"]);
        } else if binary {
            let w = get(&result, "witness");
            location(get(w, "location"), &id, &path, &["E02", "E02"]);
            assert_eq!(field_text(get(w, "mathematical_value"), "value"), "-1");
        } else {
            assert_eq!(field_text(get(&result, "observation"), "instances"), "3");
        }
        checked += 1;
    }
    assert_eq!(checked, 4);
}

#[test]
fn equal_counts_at_separate_sites_have_different_ranges() {
    let source = TALLY
        .replace("normal: public Count", "normal: public Flag")
        .replace(
            "sum_where(t => t.bucket == e.bucket, t => t.ordinary)",
            "count_where(t => t.bucket == e.bucket)",
        );
    let p = compile(&source).unwrap();
    let world = p.input_world(&project(&events("A! A!"))).unwrap();
    let mut checked = 0;
    for ob in p.obligations().obligations() {
        if ob.kind() != ObligationKind::NumericRange {
            continue;
        }
        let ObligationSubject::Contract { id, path } = ob.subject(JSON).unwrap() else {
            continue;
        };
        let tight = path[4] == "1";
        let (result, stats) = compare(
            ReplayInput {
                document: p.document(),
                obligations: p.obligations(),
                obligation_id: ob.id(),
                world: ReplayWorldInput::Provided(&world),
                generator: &generator(),
            },
            if tight {
                TargetViolated
            } else {
                TargetNotViolated
            },
        );
        let [wide, narrow] = stats.as_slice() else {
            panic!()
        };
        assert_eq!((wide.op, narrow.op), ("count", "count"));
        assert_eq!((wide.complete, wide.repeated), (2, 1));
        assert_eq!(
            (
                narrow.calls,
                narrow.distinct,
                narrow.complete,
                narrow.seen_success
            ),
            (2, 1, 0, 0)
        );
        if tight {
            let w = get(&result, "witness");
            location(get(w, "location"), &id, &path, &["E01"]);
            assert_eq!(field_text(w, "matched_rows"), "2");
            assert_eq!(field_text(get(w, "mathematical_value"), "value"), "2");
            assert_eq!(field_text(get(w, "result_type"), "upper"), "1");
        } else {
            assert_eq!(field_text(get(&result, "observation"), "instances"), "2");
        }
        checked += 1;
    }
    assert_eq!(checked, 2);
}

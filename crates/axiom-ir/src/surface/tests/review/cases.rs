use super::*;
use crate::replay::{ReplayResource as R, ReplayStage, tests::with_sensitive_declaration};

fn blocked(
    events: &[Event],
    input: &[u8],
    policy: Mapping<'_>,
    limits: ReplayLimits,
    count: usize,
) -> (&'static str, Error) {
    let before = runs();
    let error = review(events, input, policy, limits)
        .err()
        .expect("错误地交付了结果");
    assert_eq!(runs() - before, count);
    assert!(!format!("{error:?}").contains("SYNTHETIC_SECRET"));
    error
}

#[test]
fn scope_identity_includes_this_call_even_when_values_match() {
    let tally = compile(TALLY).unwrap();
    let select = compile(SELECT).unwrap();
    let g = generator();
    let w = tally.input_world(SECOND).unwrap();
    let request = Request {
        program: &tally,
        source: TALLY,
        target: TALLY_ID,
        world: &w,
        generator: &g,
        port: "summary",
        limits: LIMITS,
    };
    let mut delivered = request.run().unwrap();
    let another = replay::tests::generator();
    let other = tally.input_world(FIRST).unwrap();
    let comment = format!("// another source\n{TALLY}");
    let before = runs();
    for context in [
        Request { ..request },
        Request {
            world: &other,
            ..request
        },
        Request {
            generator: &another,
            ..request
        },
        Request {
            port: "review",
            ..request
        },
        Request {
            source: &comment,
            ..request
        },
        Request {
            program: &select,
            ..request
        },
        Request {
            target: SELECT_ID,
            ..request
        },
    ] {
        assert!(matches!(delivered.rows(&context), Err(Error::Binding)));
        assert_eq!(
            delivered.bind(&context, &select, "summary", POLICY).err(),
            Some(Error::Binding)
        );
    }
    for bad in [
        Request {
            source: &comment,
            ..request
        },
        Request {
            program: &select,
            ..request
        },
        Request {
            target: SELECT_ID,
            ..request
        },
        Request {
            target: tally
                .obligations()
                .obligations()
                .iter()
                .find(|o| o.kind() != ObligationKind::ContractGuarantee)
                .unwrap()
                .id(),
            ..request
        },
        Request {
            port: "review",
            ..request
        },
    ] {
        assert!(matches!(bad.run(), Err(Error::Binding)));
    }
    assert_eq!(runs(), before);
    let mut reversed = POLICY.to_vec();
    reversed.reverse();
    let bound = delivered
        .bind(&request, &select, "summary", &reversed)
        .unwrap();
    assert_eq!(bound.bytes(), JK);
    let wrong =
        compile(&SELECT.replace("revisit: g.normal - g.first", "revisit: g.calls - g.first"))
            .unwrap();
    assert_eq!(bound.world(&wrong), Err(Error::Binding));
    assert_eq!(
        bound.world(&select).unwrap(),
        select.input_world(JK).unwrap()
    );
}

#[test]
fn protects_policy_and_projection_before_second_call() {
    let roster = events("A A A B B B!");
    let input = project(&roster);
    let swapped = events("A A A B B! B");
    assert_eq!(
        blocked(&roster, &project(&swapped), POLICY, LIMITS, 0),
        ("events", Error::Binding)
    );
    for (i, source) in [(2, Constant("2")), (3, Constant("3")), (1, Same("normal"))] {
        let mut mapping = POLICY.to_vec();
        mapping[i].1 = source;
        assert_eq!(
            blocked(&roster, &input, &mapping, LIMITS, 1),
            ("bind", Error::Binding)
        );
    }
    assert_eq!(
        recorded(&roster, &input).candidates,
        Counts::from([("A".into(), (2, 0)), ("B".into(), (1, 1))])
    );
}

#[test]
fn check_shapes_and_mapping_before_visiting_rows() {
    let tally = compile(TALLY).unwrap();
    let select = compile(SELECT).unwrap();
    let g = generator();
    let mut secret = compile(SELECT).unwrap();
    secret.document = with_sensitive_declaration(&secret.document);
    for e in [events(""), events("A A A"), events("B B B!")] {
        let world = tally.input_world(&project(&e)).unwrap();
        let request = Request {
            program: &tally,
            source: TALLY,
            target: TALLY_ID,
            world: &world,
            generator: &g,
            port: "summary",
            limits: LIMITS,
        };
        let mut delivered = request.run().unwrap();
        let before = runs();
        let mut wrong = POLICY.to_vec();
        wrong[1].1 = Same("normal");
        wrong[4].1 = Same("calls");
        for mapping in [
            &wrong[..],
            &POLICY[..4],
            &[POLICY, &[("extra", Constant("1"))]].concat(),
        ] {
            assert_eq!(
                delivered.bind(&request, &select, "summary", mapping).err(),
                Some(Error::Binding)
            );
        }
        for constant in ["101", "-1", "01", "SYNTHETIC_SECRET"] {
            let mut map = POLICY.to_vec();
            map[3].1 = Constant(constant);
            assert_eq!(
                delivered.bind(&request, &select, "summary", &map).err(),
                Some(Error::Binding)
            );
        }
        assert_eq!(
            delivered.bind(&request, &select, "other", POLICY).err(),
            Some(Error::Binding)
        );
        assert_eq!(
            delivered.bind(&request, &secret, "summary", POLICY).err(),
            Some(Error::Binding)
        );
        for source in [
            SELECT.replace("capacity(100)", "capacity(99)"),
            SELECT.replace("0..=100", "0..=101"),
            SELECT.replacen(
                "minimum: public Count",
                "minimum: public Count, extra: public Text",
                1,
            ),
            SELECT.replace("bucket", "group_id"),
        ] {
            let receiver = compile(&source).unwrap();
            assert_eq!(
                delivered.bind(&request, &receiver, "summary", POLICY).err(),
                Some(Error::Binding)
            );
        }
        assert_eq!(runs(), before);
    }
}

#[test]
fn rejects_missing_extra_reordered_and_same_total_groups() {
    let expected = Counts::from([("A".into(), (3, 3)), ("B".into(), (3, 2))]);
    let row = |key: &str, n: &str| {
        Row::from([
            ("bucket".into(), Cell::Text(key.into())),
            (
                "calls".into(),
                Cell::Int(crate::integer::Integer::parse("3").unwrap()),
            ),
            (
                "normal".into(),
                Cell::Int(crate::integer::Integer::parse(n).unwrap()),
            ),
        ])
    };
    for rows in [
        vec![row("A", "3")],
        vec![row("A", "3"), row("B", "2"), row("C", "1")],
        vec![row("A", "3"), row("A", "2")],
        vec![row("B", "2"), row("A", "3")],
        vec![row("A", "2"), row("B", "3")],
    ] {
        assert_eq!(
            checked(&rows, ["calls", "normal"], &expected),
            Err(Error::Binding)
        );
    }
}

#[test]
fn empty_output_requires_a_successful_guarantee() {
    for e in [events(""), events("A! B!"), events("A")] {
        let out = recorded(&e, &project(&e));
        assert_eq!(out.summary.is_empty(), e.is_empty());
        assert!(out.candidates.is_empty());
    }
    let bad = SELECT.replace("revisit: g.normal - g.first", "revisit: g.calls - g.first");
    for (src,rows,reason) in [
        (SELECT,br#"{"summary":[{"bucket":"SYNTHETIC_SECRET","calls":"1","first":"1","minimum":"2","normal":"2"}]}"#.as_slice(),ReplayOutcome::PreRejected),
        (&bad,JK,ReplayOutcome::TargetViolated),
        (SELECT,br#"{"summary":[{"bucket":"SYNTHETIC_SECRET","calls":"101","first":"1","minimum":"2","normal":"2"}]}"#,ReplayOutcome::InputRejected)
    ] {
        let p=compile(src).unwrap();
        let world=p.input_world(rows).unwrap();
        let request=Request{program:&p,source:src,target:p.guarantee().unwrap().id(),world:&world,generator:&generator(),port:"review",limits:LIMITS};
        let error=request.run().err().unwrap();
        assert_eq!(error,Error::Outcome(reason));
        assert!(!format!("{error:?}").contains("SYNTHETIC_SECRET"));
    }
    let tally = compile(TALLY).unwrap();
    for (last, reason) in [
        ("E01", Error::Outcome(ReplayOutcome::InputRejected)),
        (
            "E00",
            Error::Replay(ReplayError::NonCanonicalWorld { offset: 0 }),
        ),
    ] {
        let rows = String::from_utf8(project(&events("A B")))
            .unwrap()
            .replace("E02", last);
        let world = tally.input_world(rows.as_bytes()).unwrap();
        let request = Request {
            program: &tally,
            source: TALLY,
            target: TALLY_ID,
            world: &world,
            generator: &generator(),
            port: "summary",
            limits: LIMITS,
        };
        assert_eq!(request.run().err(), Some(reason));
    }
}

#[test]
fn copy_and_binding_use_only_remaining_budget() {
    let e = events("J J! J J K! K K K!");
    let input = project(&e);
    // 规范观察自身包含限额十进制位数。先按相同位数测量，再缩到恰好足够。
    let probe = ReplayLimits {
        output_bytes: 9999,
        rows: 99,
        value_cells: 99999,
        ..LIMITS
    };
    let [all, _] = review(&e, &input, POLICY, probe).unwrap().usage;
    let mut exact = LIMITS;
    exact.output_bytes = all.output_bytes;
    exact.rows = all.rows;
    exact.value_cells = all.value_cells;
    assert_eq!(review(&e, &input, POLICY, exact).unwrap().sent, JK);
    for (resource, limits, stage) in [
        (
            R::TypeItems,
            ReplayLimits {
                type_items: all.type_items - 1,
                ..LIMITS
            },
            "bind",
        ),
        (R::Rows, ReplayLimits { rows: 11, ..LIMITS }, "tally"),
        (
            R::ValueCells,
            ReplayLimits {
                value_cells: 13735,
                ..LIMITS
            },
            "tally",
        ),
        (
            R::OutputBytes,
            ReplayLimits {
                output_bytes: 1771,
                ..LIMITS
            },
            "tally",
        ),
        (
            R::OutputBytes,
            ReplayLimits {
                output_bytes: all.output_bytes - 1,
                ..exact
            },
            "bind",
        ),
        (
            R::Rows,
            ReplayLimits {
                rows: all.rows - 1,
                ..LIMITS
            },
            "bind",
        ),
    ] {
        assert_eq!(
            blocked(&e, &input, POLICY, limits, 1),
            (
                stage,
                Error::Replay(ReplayError::ResourceLimit {
                    stage: ReplayStage::Diagnosis,
                    resource
                })
            )
        );
    }
    assert_eq!(recorded(&e, &input).sent, JK);
}

#[test]
fn original_hundred_row_limits() {
    for stage in [ReplayStage::Output, ReplayStage::Evaluation] {
        let e: Vec<_> = (0..100)
            .map(|i| Event {
                id: format!("E{i:03}"),
                bucket: "A".into(),
                ordinary: stage == ReplayStage::Evaluation || i % 3 != 0,
            })
            .collect();
        assert_eq!(
            blocked(&e, &project(&e), POLICY, LIMITS, 1),
            (
                "tally",
                Error::Replay(ReplayError::ResourceLimit {
                    stage,
                    resource: R::ValueCells
                })
            )
        );
    }
}

#[test]
fn terminal_omits_keys_but_typed_delivery_keeps_them() {
    let source = include_str!("../../../../examples/rax/hello.rax");
    let program = compile(source).unwrap();
    let g = generator();
    for key in ["A", "B"] {
        let world = program
            .input_world(format!(r#"{{"seeds":[{{"id":"{key}"}}]}}"#).as_bytes())
            .unwrap();
        assert_eq!(
            program.preview(&world, &g, LIMITS).unwrap().1,
            "Hello World\n"
        );
        let request = Request {
            program: &program,
            source,
            target: program.guarantee().unwrap().id(),
            world: &world,
            generator: &g,
            port: "greetings",
            limits: LIMITS,
        };
        let delivery = request.run().unwrap();
        assert!(matches!(&delivery.rows(&request).unwrap()[0]["id"],Cell::Text(s) if s==key));
    }
}

#[test]
fn text_round_trip_uses_field_names_and_the_actual_values() {
    // 独立的表输入边界测试。复盘应用的合成短号限制不变。
    let mut roster = events("A A A!");
    let key = "A\"\\\n萝卜";
    for event in &mut roster {
        event.bucket = key.into();
    }
    let input = project(&roster);
    let mut mapping = POLICY.to_vec();
    mapping.reverse();
    let result = review(&roster, &input, &mapping, LIMITS).unwrap();
    assert_eq!(result.candidates, Counts::from([(key.into(), (1, 1))]));
    assert_eq!(result.sent, recorded(&roster, &input).sent);
}

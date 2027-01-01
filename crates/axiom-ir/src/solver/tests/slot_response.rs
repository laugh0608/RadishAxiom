//! 请求 0.3 的离线观察。identity 有两个槽，基准赋值仅激活第一槽。
use super::{slot_request::Case, *};
use crate::{obligations::raw_digest, offline_review_limits::PLAN};
use SolverResource as R;
use SolverStage as S;

fn request() -> SlotSolverRequest {
    Case::new("identity")
        .plan(PLAN.solver.with_compact(PLAN.compact))
        .unwrap()
}

fn one_row(req: &SlotSolverRequest) -> String {
    let row = replace_value(
        req,
        &synthetic(req, false),
        &input_symbol(req, 0, None),
        "true",
    );
    replace_value(req, &row, &input_symbol(req, 0, Some(9)), "@Text_999")
}

fn parse(req: &SlotSolverRequest, stdout: &str) -> Result<SlotSolverResponse> {
    parse_slot_solver_response(req, response(req, stdout.as_bytes()))
}

#[test]
fn only_sat_can_supply_a_model_and_unknown_still_checks_its_frame() {
    let req = request();
    let unknown = one_row(&req).replacen("sat", "unknown", 1);
    for (stdout, status, present) in [
        ("unsat", SolverStatus::Unsat, false),
        ("unknown", SolverStatus::Unknown, false),
        ("unknown ()", SolverStatus::Unknown, true),
        (&unknown, SolverStatus::Unknown, true),
    ] {
        let r = parse(&req, stdout).unwrap();
        let checked = check_slot_solver_response(
            r.canonical_bytes(),
            &req,
            response(&req, stdout.as_bytes()),
        )
        .unwrap();
        assert_eq!(checked.status(), status);
        assert_eq!(checked.model_present(), present);
        assert!(checked.sat_model().is_none());
    }
    for (stdout, status, reason) in [
        ("unsat ()", SolverStatus::Unsat, "trailing-output"),
        ("unknown (", SolverStatus::Unknown, "unexpected-end"),
        ("sat", SolverStatus::Sat, "unexpected-end"),
    ] {
        assert!(matches!(
            parse(&req, stdout),
            Err(SolverError::Protocol {reported_status: Some(s), reason: r, ..})
                if s == status && r == reason
        ));
    }
}

#[test]
fn binding_then_transport_then_framing_even_for_complete_sat_prefixes() {
    let req = request();
    let source = one_row(&req);
    let input = || response(&req, source.as_bytes());
    let mut wrong = input();
    wrong.request_digest = "wrong";
    wrong.outer_termination = OuterTermination::Deadline;
    assert_eq!(
        parse_slot_solver_response(&req, wrong).err(),
        Some(SolverError::BindingMismatch)
    );

    let check = |input, expected| {
        let Some(SolverError::Transport(summary)) = parse_slot_solver_response(&req, input).err()
        else {
            panic!("missing transport refusal")
        };
        assert_eq!(summary.primary_reason(), Some(expected));
    };
    for stream in [true, false] {
        let mut truncated = input();
        truncated.stdout_complete = stream;
        truncated.stderr_complete = !stream;
        check(truncated, TransportReason::IncompleteStreams);
    }
    let mut failed = input();
    failed.exit = ProcessExit::Exited(1);
    check(failed, TransportReason::Exit(ProcessExit::Exited(1)));
    let mut deadline = input();
    deadline.outer_termination = OuterTermination::Deadline;
    check(deadline, TransportReason::Outer(OuterTermination::Deadline));
    let mut timed_out = response(&req, b"sat (\xff");
    timed_out.exit = ProcessExit::Exited(1);
    timed_out.outer_termination = OuterTermination::Deadline;
    timed_out.stdout_complete = false;
    check(
        timed_out,
        TransportReason::Outer(OuterTermination::Deadline),
    );

    let mut stdout = source.as_bytes().to_vec();
    stdout.resize(PROCESS_LIMITS.stdout_bytes + 1, b' ');
    let stderr = vec![b' '; PROCESS_LIMITS.stderr_bytes + 1];
    let mut full = response(&req, &stdout[..PROCESS_LIMITS.stdout_bytes]);
    full.stderr = &stderr[..PROCESS_LIMITS.stderr_bytes];
    let ok = parse_slot_solver_response(&req, full).unwrap();
    assert!(ok.sat_model().is_some());
    assert_eq!(ok.usage().get(R::StdoutBytes), 4_194_304);
    assert_eq!(ok.usage().get(R::StderrBytes), 65_536);
    let mut both = response(&req, &stdout);
    both.stderr = &stderr;
    check(both, TransportReason::StdoutLimit);
    let mut bad_stderr = response(&req, b"sat (");
    bad_stderr.stderr = &stderr;
    check(bad_stderr, TransportReason::StderrLimit);
}

#[test]
fn sat_requires_even_inactive_and_none_leaves_and_only_known_definitions() {
    let req = request();
    let source = one_row(&req);
    // 叶 8 为 Option<Int<1..=2>> 内值，叶 10 为 x。
    for name in [
        input_symbol(&req, 0, Some(8)),
        input_symbol(&req, 1, Some(10)),
    ] {
        let line = format!("(define-fun {name} () Int 0)\n");
        let missing = source.replace(&line, "");
        assert_eq!(
            parse(&req, &missing).err(),
            Some(SolverError::Model {
                symbol: name.clone(),
                offset: missing.len(),
                reported_status: SolverStatus::Sat,
                reason: "missing-free-symbol",
            })
        );
        let wrong = source.replace(&line, &format!("(define-fun {name} () Bool false)\n"));
        assert!(matches!(
            parse(&req, &wrong),
            Err(SolverError::Protocol {
                reason: "definition-sort-mismatch",
                reported_status: Some(SolverStatus::Sat),
                ..
            })
        ));
    }
    let extra = source.replacen("\n)", "\n(define-fun d999999999 () Bool true)\n)", 1);
    assert!(matches!(
        parse(&req, &extra),
        Err(SolverError::Protocol {
            reason: "unknown-definition",
            ..
        })
    ));
}

#[test]
fn hidden_values_do_not_escape_and_invalid_active_values_stop_at_decode() {
    let req = request();
    let decode = |stdout: &str| {
        let r = parse(&req, stdout).unwrap();
        decode_slot_model_world(&req, r.sat_model().unwrap())
    };
    let source = one_row(&req);
    let original = decode(&source).unwrap();
    let hidden = replace_value(&req, &source, &input_symbol(&req, 1, Some(3)), "999");
    assert_eq!(
        decode(&hidden).unwrap().world_bytes(),
        original.world_bytes()
    );
    for (stdout, slot, path, reason) in [
        (
            replace_value(&req, &hidden, &input_symbol(&req, 1, None), "true"),
            1,
            vec!["mode".into()],
            "enum-index",
        ),
        (
            replace_value(&req, &source, &input_symbol(&req, 0, Some(7)), "true"),
            0,
            vec!["option".into()],
            "numeric-range",
        ),
        (synthetic(&req, true), 1, vec![], "duplicate-key"),
    ] {
        assert_eq!(
            decode(&stdout).err(),
            Some(SolverError::InvalidInput {
                interface: "in".into(),
                slot,
                path,
                reason
            })
        );
    }
}

#[test]
fn same_request_and_world_still_bind_each_response_byte() {
    let req = request();
    let source = one_row(&req);
    let r = parse(&req, &source).unwrap();
    let model = r.sat_model().unwrap();
    assert_eq!(model.profile(), req.profile());
    assert_eq!(model.response_bytes(), r.canonical_bytes());
    assert_eq!(model.response_digest(), raw_digest(r.canonical_bytes()));
    let candidate = decode_slot_model_world(&req, model).unwrap();
    assert_eq!(candidate.profile(), req.profile());
    let changed = format!("{source}; trivia\n");
    let other = parse(&req, &changed).unwrap();
    let other_model = other.sat_model().unwrap();
    let rebuilt = decode_slot_model_world(&req, other_model).unwrap();
    assert_eq!(candidate.world_bytes(), rebuilt.world_bytes());
    assert_eq!(candidate.text_class_bytes(), rebuilt.text_class_bytes());
    assert_ne!(candidate.artifact_digest(), rebuilt.artifact_digest());
    let mut stderr = response(&req, source.as_bytes());
    stderr.stderr = b"unsat";
    for input in [response(&req, changed.as_bytes()), stderr] {
        assert!(matches!(
            check_slot_solver_response(r.canonical_bytes(), &req, input),
            Err(SolverError::NonCanonical {
                artifact: "response",
                ..
            })
        ));
    }
    assert!(matches!(
        check_slot_model_world(candidate.canonical_bytes(), &req, other_model),
        Err(SolverError::NonCanonical {
            artifact: "world-candidate",
            ..
        })
    ));
}

#[test]
fn immutable_limits_apply_at_equality_one_less_zero_and_before_external_rebuilds() {
    let case = Case::new("identity");
    let plan = |limits: SolverLimits| case.plan(limits.with_compact(PLAN.compact));
    let req = plan(PLAN.solver).unwrap();
    let source = replace_value(
        &req,
        &one_row(&req),
        &input_symbol(&req, 0, Some(1)),
        &input_symbol(&req, 1, Some(1)),
    );
    let r = parse(&req, &source).unwrap();
    let model = r.sat_model().unwrap();
    let candidate = decode_slot_model_world(&req, model).unwrap();
    let run = |limits| {
        let req = plan(limits)?;
        let r = parse(&req, &source)?;
        decode_slot_model_world(&req, r.sat_model().unwrap())
    };
    for resource in [
        R::ResponseBytes,
        R::Tokens,
        R::TokenBytes,
        R::SyntaxNodes,
        R::SyntaxDepth,
        R::IntegerDigits,
        R::Definitions,
        R::AliasEdges,
        R::ValueCells,
        R::DecodeSteps,
        R::TextBytes,
        R::WorldBytes,
        R::CandidateBytes,
    ] {
        // 同一预算约束三阶段。共有资源先查实际超限的最早阶段。
        let stages = [
            (S::Request, req.usage().get(resource)),
            (S::Response, r.usage().get(resource)),
            (S::Decode, candidate.usage().get(resource)),
        ];
        let used = stages.iter().map(|(_, count)| *count).max().unwrap();
        assert!(used > 0, "{resource:?}");
        let mut tight = PLAN.solver;
        resources::set_limit(&mut tight, resource, used);
        assert_eq!(run(tight).unwrap().world_bytes(), candidate.world_bytes());
        for n in [used - 1, 0] {
            let (stage, _) = stages.into_iter().find(|(_, count)| *count > n).unwrap();
            resources::set_limit(&mut tight, resource, n);
            assert_eq!(
                run(tight).err(),
                Some(SolverError::ResourceLimit { stage, resource })
            );
        }
    }
    let mut tight = PLAN.solver;
    tight.response_bytes = r.canonical_bytes().len() - 1;
    tight.candidate_bytes = candidate.canonical_bytes().len() - 1;
    let other = plan(tight).unwrap();
    let foreign = || response(&req, source.as_bytes());
    assert_eq!(
        parse_slot_solver_response(&other, foreign()).err(),
        Some(SolverError::BindingMismatch)
    );
    assert_eq!(
        decode_slot_model_world(&other, model).err(),
        Some(SolverError::BindingMismatch)
    );
    assert_eq!(
        check_slot_solver_response(r.canonical_bytes(), &other, foreign()).err(),
        Some(SolverError::ResourceLimit {
            stage: S::Response,
            resource: R::ResponseBytes
        })
    );
    assert_eq!(
        check_slot_model_world(candidate.canonical_bytes(), &other, model).err(),
        Some(SolverError::ResourceLimit {
            stage: S::Decode,
            resource: R::CandidateBytes
        })
    );
}

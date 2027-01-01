//! 先取得独立构造的两种输入，再将本次请求、响应、候选及两路观察交回核对。
use super::*;
use crate::{
    obligations::ObligationSubject,
    offline_review_limits::{PLAN, PREVIEW},
    solver::{
        OuterTermination, ProcessExit, SolverResource, SolverResponseInput, SolverStatus,
        SolverToolIdentity, check_slot_model_world, check_slot_solver_response,
        decode_slot_model_world, parse_slot_solver_response,
    },
    surface,
    verification::plan_slot_verification,
};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn checker(mode: &str, data: &[u8]) -> Vec<u8> {
    let mut child = Command::new("python3")
        .arg("-B")
        .arg(root().join("scripts/check-select-replay.py"))
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(data).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

fn frame(batch: &mut Vec<u8>, bytes: &[u8]) {
    writeln!(batch, "{}", bytes.len()).unwrap();
    batch.extend_from_slice(bytes);
}

fn replay_case(
    batch: &mut Vec<u8>,
    case: &Value,
    document: &CanonicalDocument,
    obligations: &ObligationSet,
    request: &SlotSolverRequest,
    query_generator: &GeneratorIdentity,
) {
    let label = text(case, "label");
    writeln!(batch, "{label}").unwrap();
    let stream = || SolverResponseInput {
        request_digest: request.artifact_digest(),
        stdout: text(case, "stdout").as_bytes(),
        stderr: b"",
        stdout_complete: true,
        stderr_complete: true,
        exit: ProcessExit::Exited(0),
        outer_termination: OuterTermination::None,
    };
    let parsed = parse_slot_solver_response(request, stream()).unwrap();
    assert_eq!(parsed.status(), SolverStatus::Sat);
    let response = check_slot_solver_response(parsed.canonical_bytes(), request, stream()).unwrap();
    frame(batch, response.canonical_bytes());
    let model = response.sat_model().unwrap();
    assert_eq!(model.usage().get(SolverResource::Definitions), 601);
    let generator = generator();
    let world = text(case, "world").as_bytes();
    let id = request.query().binding().obligation();
    let plain = provided(document, obligations, id, world, &generator);
    let profile = ReplayProfile::MapFilterV0_1;
    let direct = replay_target(profile, plain, PREVIEW.replay).unwrap();
    check_target_replay(direct.canonical_bytes(), profile, plain, PREVIEW.replay).unwrap();
    frame(batch, direct.canonical_bytes());
    let decoded = decode_slot_model_world(request, model);
    if matches!(label, "duplicate-active" | "outside-domain") {
        let (slot, reason) = if label == "duplicate-active" {
            (1, "duplicate-key")
        } else {
            (0, "numeric-range")
        };
        assert!(matches!(decoded, Err(SolverError::InvalidInput {
            interface, slot: i, reason: r, ..
        }) if interface == "summary" && i == slot && r == reason));
        assert_eq!(direct.outcome(), ReplayOutcome::InputRejected);
        frame(batch, &[]);
        frame(batch, &[]);
        return;
    }
    let candidate = decoded.unwrap();
    check_slot_model_world(candidate.canonical_bytes(), request, model).unwrap();
    assert_eq!(candidate.world_bytes(), world);
    assert_eq!(candidate.usage().get(SolverResource::InputSlots), 100);
    frame(batch, candidate.canonical_bytes());
    let input = SlotReplayInput {
        document,
        obligations,
        obligation_id: id,
        generator: &generator,
        world: SlotModelInput {
            query_generator,
            request,
            model,
            candidate: &candidate,
        },
    };
    let replayed = replay_slot_target(input, PREVIEW.replay).unwrap();
    check_slot_target_replay(replayed.canonical_bytes(), input, PREVIEW.replay).unwrap();
    assert_eq!(direct.result_bytes(), replayed.result_bytes());
    assert_eq!(direct.outcome(), replayed.outcome());
    assert_ne!(direct.artifact_digest(), replayed.artifact_digest());
    frame(batch, replayed.canonical_bytes());
}

#[test]
fn independent_slot_replay() {
    let original = include_str!("../../../examples/rax/review/select.rax");
    let program = surface::compile(original).unwrap();
    let mut seed = Vec::new();
    frame(&mut seed, program.document().canonical_bytes());
    frame(&mut seed, program.obligations().canonical_bytes());
    let data = checker("--prepare", &seed);
    let prepared = json::parse(&data, PLAN.obligations.ir_json).unwrap();
    let sources = array(get(&prepared, "sources"));
    let inputs = array(get(&prepared, "inputs"));
    assert_eq!(sources.len(), 8);
    assert_eq!(inputs.len(), 12);
    assert_eq!(text(&sources[0], "source"), original);
    let generator = GeneratorIdentity::new(&raw_digest(include_bytes!(
        "../../../examples/offline_review/main.rs"
    )))
    .unwrap();
    let tool = SolverToolIdentity::new(
        "macos-arm64",
        &format!("sha256:{}", "b".repeat(64)),
        &format!("sha256:{}", "c".repeat(64)),
    )
    .unwrap();
    let mut batch = Vec::new();
    for case in sources {
        let name = text(case, "name");
        writeln!(batch, "{name}").unwrap();
        let program = surface::compile(text(case, "source")).unwrap();
        let ir = program.document().canonical_bytes();
        let plan = plan_slot_verification(ir, &generator, &tool, PLAN).unwrap();
        assert_eq!(
            plan.obligations().canonical_bytes(),
            program.obligations().canonical_bytes()
        );
        frame(&mut batch, ir);
        frame(&mut batch, plan.obligations().canonical_bytes());
        let mut count = 0;
        for (target, step) in plan.steps() {
            if !matches!(
                target.subject(PLAN.obligations.ir_json).unwrap(),
                ObligationSubject::Contract { .. }
            ) || !matches!(
                target.kind(),
                ObligationKind::ContractGuarantee | ObligationKind::NumericRange
            ) {
                continue;
            }
            let crate::verification::VerificationStep::Solve(request) = step else {
                panic!("missing contract request");
            };
            count += 1;
            assert_eq!(request.query().binding().obligation(), target.id());
            writeln!(batch, "{}", target.id()).unwrap();
            for bytes in [
                request.stdin_bytes(),
                request.canonical_bytes(),
                request.symbol_bytes(),
                request.layout_bytes(),
            ] {
                frame(&mut batch, bytes);
            }
            writeln!(
                batch,
                "{} {} {} {} {}",
                request.usage().get(SolverResource::InputSlots),
                request.usage().get(SolverResource::LayoutItems),
                request.usage().get(SolverResource::ValueCells),
                request.usage().get(SolverResource::TextBytes),
                request.usage().get(SolverResource::IntegerDigits),
            )
            .unwrap();
            for input in inputs {
                replay_case(
                    &mut batch,
                    input,
                    plan.document(),
                    plan.obligations(),
                    request,
                    &generator,
                );
            }
        }
        assert_eq!(count, 3, "{name}");
    }
    println!(
        "{}",
        String::from_utf8(checker("--verify", &batch)).unwrap()
    );
}

//! 同一裸模型可在多份请求下解析。已绑定的四类原件都必须逐件重建。
use super::*;
use crate::{
    offline_review_limits::{PLAN, PREVIEW},
    replay::{
        ReplayError, ReplayInput, ReplayProfile, ReplayResource, ReplayStage, ReplayWorldInput,
        SlotModelInput, SlotReplayInput, check_slot_target_replay, check_target_replay,
        replay_slot_target, replay_target,
    },
    surface,
};

const SELECT: &str = include_str!("../../../examples/rax/review/select.rax");

fn encode(
    program: &surface::Compiled,
    position: usize,
    generator: &GeneratorIdentity,
    profile: QueryProfile,
) -> EncodedQuery {
    let obligations = program.obligations();
    encode_query(
        profile,
        program.document(),
        obligations,
        obligations.obligations()[position - 1].id(),
        generator,
        PLAN.solver.query.with_compact(PLAN.compact),
    )
    .unwrap()
}

fn inputs<'a>(
    program: &'a surface::Compiled,
    query: &'a EncodedQuery,
    tool: &'a SolverToolIdentity,
    profile: QueryProfile,
) -> SolverRequestInput<'a> {
    SolverRequestInput {
        document: program.document(),
        obligations: program.obligations(),
        obligation_id: query.binding().obligation(),
        query_profile: profile,
        query,
        generator: query.binding().generator(),
        tool,
    }
}

fn slot(
    program: &surface::Compiled,
    position: usize,
    generator: &GeneratorIdentity,
) -> SlotSolverRequest {
    let profile = QueryProfile::MapFilterV0_6;
    let query = encode(program, position, generator, profile);
    plan_slot_solver_request(
        SlotSolverProfile::Cvc5Query0_4ModelV0_1,
        inputs(program, &query, &tool(), profile),
        PLAN.solver.with_compact(PLAN.compact),
    )
    .unwrap()
}

fn noncanonical(error: Option<SolverError>, artifact: &str) {
    assert!(
        matches!(error, Some(SolverError::NonCanonical {artifact: name, ..}) if name == artifact)
    );
}

#[test]
fn equal_length_ranges_and_changed_generator_cannot_exchange_bound_artifacts() {
    let p = surface::compile(SELECT).unwrap();
    let g = generator();
    let other = GeneratorIdentity::new(&format!("sha256:{}", "f".repeat(64))).unwrap();
    let left = slot(&p, 9, &g);
    let right = slot(&p, 11, &g);
    let rebound = slot(&p, 9, &other);
    assert_eq!(left.stdin_bytes().len(), 306_624);
    assert_eq!(right.stdin_bytes().len(), left.stdin_bytes().len());
    assert_ne!(right.stdin_bytes(), left.stdin_bytes());
    assert_eq!(left.stdin_bytes(), rebound.stdin_bytes());
    let stdout = synthetic(&left, false);
    let raw = stdout.as_bytes();
    let limits = PREVIEW.replay;
    for (a, b) in [(&left, &right), (&right, &left), (&left, &rebound)] {
        let first = parse_slot_solver_response(a, response(a, raw)).unwrap();
        let second = parse_slot_solver_response(b, response(b, raw)).unwrap();
        assert_eq!(
            parse_slot_solver_response(b, response(a, raw)).err(),
            Some(SolverError::BindingMismatch)
        );
        noncanonical(
            check_slot_solver_response(first.canonical_bytes(), b, response(b, raw)).err(),
            "response",
        );
        let (ma, mb) = (first.sat_model().unwrap(), second.sat_model().unwrap());
        assert_eq!(
            decode_slot_model_world(b, ma).err(),
            Some(SolverError::BindingMismatch)
        );
        let ca = decode_slot_model_world(a, ma).unwrap();
        let cb = decode_slot_model_world(b, mb).unwrap();
        assert_eq!(ca.world_bytes(), cb.world_bytes());
        noncanonical(
            check_slot_model_world(ca.canonical_bytes(), b, mb).err(),
            "world-candidate",
        );
        let input = SlotReplayInput {
            document: p.document(),
            obligations: p.obligations(),
            obligation_id: a.query().binding().obligation(),
            generator: &other,
            world: SlotModelInput {
                query_generator: &g,
                request: a,
                model: ma,
                candidate: &ca,
            },
        };
        let new = SlotReplayInput {
            obligation_id: b.query().binding().obligation(),
            world: SlotModelInput {
                query_generator: b.query().binding().generator(),
                request: b,
                model: mb,
                candidate: &cb,
            },
            ..input
        };
        let first = replay_slot_target(input, limits).unwrap();
        let second = replay_slot_target(new, limits).unwrap();
        assert_eq!(first.result_bytes(), second.result_bytes());
        assert!(matches!(
            check_slot_target_replay(first.canonical_bytes(), new, limits),
            Err(ReplayError::NonCanonicalObservation { .. })
        ));
        // 即使所有模型件同次成套换入，仍须对照外部指定的目标和预期查询生成器。
        let exchanged = SlotReplayInput {
            world: SlotModelInput {
                query_generator: &g,
                ..new.world
            },
            ..input
        };
        assert_eq!(
            replay_slot_target(exchanged, limits).err(),
            Some(ReplayError::BindingMismatch)
        );
        let mixed = |model, candidate| SlotReplayInput {
            world: SlotModelInput {
                model,
                candidate,
                ..new.world
            },
            ..new
        };
        assert_eq!(
            replay_slot_target(mixed(ma, &cb), limits).err(),
            Some(ReplayError::Model(SolverError::BindingMismatch))
        );
        assert!(matches!(
            replay_slot_target(mixed(mb, &ca), limits),
            Err(ReplayError::Model(SolverError::NonCanonical {
                artifact: "world-candidate",
                ..
            }))
        ));
        assert!(matches!(
            check_slot_target_replay(
                first.canonical_bytes(),
                SlotReplayInput {
                    generator: &g,
                    ..input
                },
                limits
            ),
            Err(ReplayError::NonCanonicalObservation { .. })
        ));
        let mut tight = limits;
        tight.output_bytes = first.canonical_bytes().len() - 1;
        assert_eq!(
            check_slot_target_replay(first.canonical_bytes(), exchanged, tight).err(),
            Some(ReplayError::ResourceLimit {
                stage: ReplayStage::Output,
                resource: ReplayResource::OutputBytes
            })
        );
        tight = limits;
        tight.world_bytes = ca.world_bytes().len();
        replay_slot_target(input, tight).unwrap();
        tight.world_bytes -= 1;
        assert_eq!(
            replay_slot_target(input, tight).err(),
            Some(ReplayError::ResourceLimit {
                stage: ReplayStage::World,
                resource: ReplayResource::WorldBytes
            })
        );
        assert_eq!(
            replay_slot_target(exchanged, tight).err(),
            Some(ReplayError::BindingMismatch)
        );
    }
}

#[test]
fn identical_legacy_query_and_same_world_do_not_authorize_a_relabelled_source() {
    let p = surface::compile(SELECT).unwrap();
    let g = generator();
    let profile = QueryProfile::MapFilterV0_5;
    let query = encode(&p, 1, &g, profile);
    let old = plan_solver_request(
        SolverProfile::Cvc5Query0_3ModelV0_1,
        inputs(&p, &query, &tool(), profile),
        PLAN.solver.with_compact(PLAN.compact),
    )
    .unwrap();
    let new = slot(&p, 1, &g);
    assert_eq!(old.stdin_bytes(), new.stdin_bytes());
    assert_eq!(old.layout_bytes(), new.layout_bytes());
    assert_eq!(old.symbol_bytes(), new.symbol_bytes());
    let stdout = synthetic(&old, false);
    let raw = stdout.as_bytes();
    let a = parse_solver_response(&old, response(&old, raw)).unwrap();
    let b = parse_slot_solver_response(&new, response(&new, raw)).unwrap();
    assert_eq!(
        parse_solver_response(&old, response(&new, raw)).err(),
        Some(SolverError::BindingMismatch)
    );
    assert_eq!(
        parse_slot_solver_response(&new, response(&old, raw)).err(),
        Some(SolverError::BindingMismatch)
    );
    noncanonical(
        check_slot_solver_response(a.canonical_bytes(), &new, response(&new, raw)).err(),
        "response",
    );
    let ma = a.sat_model().unwrap();
    let mb = b.sat_model().unwrap();
    let ca = decode_model_world(&old, ma).unwrap();
    let cb = decode_slot_model_world(&new, mb).unwrap();
    assert_eq!(ca.world_bytes(), cb.world_bytes());
    noncanonical(
        check_model_world(cb.canonical_bytes(), &old, ma).err(),
        "world-candidate",
    );
    noncanonical(
        check_slot_model_world(ca.canonical_bytes(), &new, mb).err(),
        "world-candidate",
    );
    let input = ReplayInput {
        document: p.document(),
        obligations: p.obligations(),
        obligation_id: query.binding().obligation(),
        generator: &g,
        world: ReplayWorldInput::ModelCandidate {
            request: &old,
            model: ma,
            candidate: &ca,
        },
    };
    let slot = SlotReplayInput {
        document: input.document,
        obligations: input.obligations,
        obligation_id: input.obligation_id,
        generator: &g,
        world: SlotModelInput {
            query_generator: &g,
            request: &new,
            model: mb,
            candidate: &cb,
        },
    };
    let profile = ReplayProfile::MapFilterV0_1;
    let limits = PREVIEW.replay;
    let old_result = replay_target(profile, input, limits).unwrap();
    let new_result = replay_slot_target(slot, limits).unwrap();
    assert_eq!(old_result.result_bytes(), new_result.result_bytes());
    // 仅改变 stderr。目标、请求、stdout、世界和值都不变，观察仍绑定实际响应。
    let mut changed = response(&new, raw);
    changed.stderr = b"diagnostic\n";
    let parsed = parse_slot_solver_response(&new, changed).unwrap();
    let model = parsed.sat_model().unwrap();
    let candidate = decode_slot_model_world(&new, model).unwrap();
    assert_eq!(candidate.world_bytes(), cb.world_bytes());
    let changed = SlotReplayInput {
        world: SlotModelInput {
            model,
            candidate: &candidate,
            ..slot.world
        },
        ..slot
    };
    let observed = replay_slot_target(changed, limits).unwrap();
    assert_eq!(observed.result_bytes(), new_result.result_bytes());
    assert!(matches!(
        check_slot_target_replay(new_result.canonical_bytes(), changed, limits),
        Err(ReplayError::NonCanonicalObservation { .. })
    ));
    let direct = ReplayInput {
        world: ReplayWorldInput::Provided(cb.world_bytes()),
        ..input
    };
    let provided = replay_target(profile, direct, limits).unwrap();
    for foreign in [old_result.canonical_bytes(), provided.canonical_bytes()] {
        assert!(matches!(
            check_slot_target_replay(foreign, slot, limits),
            Err(ReplayError::NonCanonicalObservation { .. })
        ));
    }
    for original in [input, direct] {
        assert!(matches!(
            check_target_replay(new_result.canonical_bytes(), profile, original, limits),
            Err(ReplayError::NonCanonicalObservation { .. })
        ));
    }
}

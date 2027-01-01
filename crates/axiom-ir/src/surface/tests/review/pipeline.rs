//! 三份实际源码沿用离线入口的预算。分别核对逐目标能力和整份计划的首个阻塞。
//! 不调用外部工具，不把具体重放、结构推导或合成请求当作后端结果。
use super::*;
use crate::{
    effects::{EffectProfile, check_empty_effects, derive_empty_effects},
    offline_review_limits::{PLAN, PREVIEW},
    origins::{OriginProfile, check_field_origin, derive_field_origin},
    query::{QueryError, QueryProfile, QueryResource, QueryStage, encode_query},
    replay::{check_target_replay, replay_target},
    solver::{SolverProfile, SolverRequestInput, SolverToolIdentity, plan_solver_request},
    verification::{PlanError, PreviewError, plan_compact_verification, preview_verification},
};

const USAGE_ROWS: &[u8] = include_bytes!("../../../../examples/rax/usage.json");

// 在加入渲染计数前由 9fef61f 复跑取得。请求绑定目标、原件与生成器，按 P2 顺序比对。
pub(super) const PROTECTED_REQUEST: &str =
    "sha256:f1427099784c04ff8d0a31de5537299aadfc46b314ef70df23180011e77ea73e";
pub(super) const REVISIT_REQUEST: &str =
    "sha256:88dd817663bbba388e3131a4b8eb16f42944404211dcd3c72f0d00e2a92d46d5";
const SELECT_REQUESTS: [&str; 10] = [
    "sha256:ea5bf5fcc54b6eab66cc6df6515879041ea9367e4376ff12957b3559bb2acf27",
    "sha256:ac15032691e68375d1fc6dfe84aa5b95e89e59e84c72187498bd7be1c87a400d",
    "sha256:9fa6e36062963beca467e179499786dfaa0c7e213788c320ffa21e29da6592a2",
    "sha256:c3dfbb68d8c79dfae70da1e35f207bf7e565ec47225ee3d6ca40ae9270b18775",
    "sha256:769c6bc1408f8250e9b9435fe26cedbaf886f75f95b77e56d955b7f1f7487fb9",
    PROTECTED_REQUEST,
    REVISIT_REQUEST,
    "sha256:453d7b1f470645fdc0020ed85b3b76bc3218482b3eeccd55d0a51674f4a2150a",
    "sha256:c09a2293c7669d02433203de1043e31ad4b877b36491aa809f7d45ce6159a9f1",
    "sha256:29bd0538059298b4a8711777a1254b196f0b9b0f80aac7df9c54cbbb5bb156f1",
];

pub(super) fn review_generator() -> GeneratorIdentity {
    GeneratorIdentity::new(&raw_digest(include_bytes!(
        "../../../../examples/offline_review/main.rs"
    )))
    .unwrap()
}

fn structural_digest(input: ReplayInput<'_>, kind: ObligationKind) -> Option<String> {
    let ReplayInput {
        document: d,
        obligations: s,
        obligation_id: id,
        generator: g,
        ..
    } = input;
    match kind {
        // 本次已重新严格读取规范 IR。结构步骤不生成新文件。
        ObligationKind::IrStructure => Some(raw_digest(d.canonical_bytes())),
        ObligationKind::EffectEmpty => {
            let profile = EffectProfile::CoreV0_1;
            let record = derive_empty_effects(profile, d, s, id, g, PREVIEW.effects).unwrap();
            check_empty_effects(
                profile,
                record.canonical_bytes(),
                d,
                s,
                id,
                g,
                PREVIEW.effects,
            )
            .unwrap();
            Some(record.artifact_digest().into())
        }
        ObligationKind::FieldOrigin => {
            let profile = OriginProfile::CoreFieldOriginV0_1;
            let record = derive_field_origin(profile, d, s, id, g, PREVIEW.origins).unwrap();
            check_field_origin(
                profile,
                record.canonical_bytes(),
                d,
                s,
                id,
                g,
                PREVIEW.origins,
            )
            .unwrap();
            Some(record.artifact_digest().into())
        }
        _ => None,
    }
}

#[test]
fn source_to_concrete_observations() {
    let g = review_generator();
    let w02 = recorded(
        &events("J J! J J K! K K K!"),
        SECOND.strip_suffix(b"\n").unwrap(),
    );
    assert_eq!(w02.sent, JK);
    for (name, src, rows, profile, n) in [
        (
            "tally",
            TALLY,
            SECOND,
            ReplayProfile::MapFilterJoinGroupV0_3,
            9,
        ),
        (
            "select",
            SELECT,
            w02.sent.as_slice(),
            ReplayProfile::MapFilterV0_1,
            11,
        ),
        (
            "usage",
            USAGE,
            USAGE_ROWS,
            ReplayProfile::MapFilterJoinGroupV0_3,
            9,
        ),
    ] {
        let p = compile(src).unwrap();
        assert_eq!(p.profile, profile);
        let bytes = p.document().canonical_bytes();
        let doc = check_canonical_document(bytes, PREVIEW.obligations.ir_json).unwrap();
        let p2 = generate_obligations(
            &doc,
            ObligationProfile::VerificationV0_2,
            PREVIEW.obligations,
        )
        .unwrap();
        assert_eq!(p2.canonical_bytes(), p.obligations().canonical_bytes());
        let world = p.input_world(rows).unwrap();
        let preview = preview_verification(bytes, &world, &g, None, PREVIEW);
        if src == SELECT {
            let v = preview.as_ref().unwrap();
            assert_eq!(v.pending_targets().count(), n);
            assert!(v.pending_targets().all(|(_, t)| t.request.is_none()));
        } else {
            assert!(matches!(
                &preview,
                Err(PreviewError::Replay {
                    source: ReplayError::UnsupportedFeature { feature, .. }, ..
                }) if feature == "group"
            ));
        }
        println!(
            "{name} IR={} P2={} world={} profile={}",
            doc.document_id(),
            p2.artifact_digest(),
            raw_digest(&world),
            profile.as_str()
        );
        let mut structural_count = 0;
        let mut observations = 0;
        for target in p2.obligations() {
            let id = target.id();
            let loc = p.locate(src, doc.document_id(), id).unwrap();
            let kind = target.kind();
            let key = format!("{name} {}:{} {} {id}", loc.line, loc.column, kind.as_str());
            let input = ReplayInput {
                document: &doc,
                obligations: &p2,
                obligation_id: id,
                generator: &g,
                world: ReplayWorldInput::Provided(&world),
            };
            if let Some(digest) = structural_digest(input, kind) {
                structural_count += 1;
                println!("{key} structural={digest}");
                continue;
            }
            let obs = replay_target(profile, input, PREVIEW.replay).unwrap();
            assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
            check_target_replay(obs.canonical_bytes(), profile, input, PREVIEW.replay).unwrap();
            if let Ok(v) = &preview {
                let (_, t) = v.pending_targets().find(|(o, _)| o.id() == id).unwrap();
                assert_eq!(
                    obs.canonical_bytes(),
                    t.replay.observation.canonical_bytes()
                );
            }
            if kind == ObligationKind::ContractGuarantee {
                // rax 与 offline_review 的生成器声明不同，即使同样输入和结果也不能换用观察。
                let (original, _) = p.preview(&world, &generator(), LIMITS).unwrap();
                assert_eq!(original.observation.result_bytes(), obs.result_bytes());
                assert!(matches!(
                    check_target_replay(
                        original.observation.canonical_bytes(),
                        profile,
                        input,
                        PREVIEW.replay
                    ),
                    Err(ReplayError::NonCanonicalObservation { .. })
                ));
                println!("{name} rax={}", original.observation.artifact_digest());
            }
            observations += 1;
            println!("{key} observed={}", obs.artifact_digest());
        }
        assert_eq!((structural_count, observations), (5, n));
    }
}

pub(super) fn review_tool() -> SolverToolIdentity {
    // 沿用 offline_review batch 的合成声明，仅用于本地绑定。
    SolverToolIdentity::new(
        "macos-arm64",
        &format!("sha256:{}", "b".repeat(64)),
        &format!("sha256:{}", "c".repeat(64)),
    )
    .unwrap()
}

// 按原容量、原预算逐项试编，避免把整份计划的首个错误误算成每项目标的错误。
#[test]
fn compact_requests_and_plan_stop() {
    let g = review_generator();
    assert_eq!(PLAN.solver.query.max_output_bytes, 1 << 20);
    let tool = review_tool();
    for (name, src) in [("tally", TALLY), ("select", SELECT), ("usage", USAGE)] {
        let p = compile(src).unwrap();
        let doc = p.document();
        let p2 = p.obligations();
        let profile = QueryProfile::MapFilterV0_5;
        let mut planned = Vec::new();
        let mut first = None;
        for t in p2.obligations() {
            use ObligationKind::*;
            if matches!(t.kind(), IrStructure | EffectEmpty | FieldOrigin) {
                continue;
            }
            let id = t.id();
            let loc = p.locate(src, doc.document_id(), id).unwrap();
            let key = format!(
                "{name} {}:{} {} {id}",
                loc.line,
                loc.column,
                t.kind().as_str()
            );
            let q = encode_query(
                profile,
                doc,
                p2,
                id,
                &g,
                PLAN.solver.query.with_compact(PLAN.compact),
            );
            match q {
                Ok(query) => {
                    assert_eq!(src, SELECT);
                    assert_ne!(t.kind(), ContractGuarantee);
                    let request = plan_solver_request(
                        SolverProfile::Cvc5Query0_3ModelV0_1,
                        SolverRequestInput {
                            document: doc,
                            obligations: p2,
                            obligation_id: id,
                            query_profile: profile,
                            query: &query,
                            generator: &g,
                            tool: &tool,
                        },
                        PLAN.solver.with_compact(PLAN.compact),
                    )
                    .unwrap();
                    assert_eq!(request.query().binding().obligation(), id);
                    assert_eq!(request.stdin_bytes(), query.bytes());
                    assert_eq!(request.artifact_digest(), SELECT_REQUESTS[planned.len()]);
                    println!(
                        "{key} bytes={} request={}",
                        query.bytes().len(),
                        request.artifact_digest()
                    );
                    planned.push(query.bytes().len());
                }
                Err(e) => {
                    if src == SELECT {
                        assert_eq!(t.kind(), ContractGuarantee);
                        assert_eq!(
                            e,
                            QueryError::ResourceLimitAtStage {
                                resource: QueryResource::OutputBytes,
                                stage: QueryStage::Rendering,
                                obligation: id.into(),
                            }
                        );
                    } else if t.kind() == GroupConservation {
                        assert_eq!(e, QueryError::UnsupportedKind(GroupConservation));
                    } else {
                        assert!(
                            matches!(&e, QueryError::UnsupportedFeature { feature, .. } if feature == "group")
                        );
                    }
                    println!("{key} {e:?}");
                    first.get_or_insert(PlanError::Query {
                        obligation: id.into(),
                        source: e,
                    });
                }
            }
        }
        if src == SELECT {
            // 只统计逐项能规划的 stdin，保留 P2 顺序。相同长度不表示同一义务。
            assert_eq!(
                planned,
                [
                    288587, 293968, 746649, 513429, 288587, 557363, 557363, 278201, 762247, 526705
                ]
            );
        } else {
            assert!(planned.is_empty());
        }
        let plan = plan_compact_verification(doc.canonical_bytes(), &g, &tool, PLAN);
        assert_eq!(plan.err().unwrap(), first.unwrap());
    }
}

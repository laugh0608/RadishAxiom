//! 一份全新的规范 IR 生成整份计划。外来材料只参与比较。
use super::*;
use crate::{
    offline_review_limits::PLAN,
    query::{QueryResource, QueryStage},
    solver::{
        SlotSolverRequest, SolverResource, SolverStage, check_slot_solver_request,
        check_solver_request,
    },
    surface,
};

// 独立脚本逐件复算的原容量用量。改变整份限额不改变单件的请求绑定。
const TOTAL: usize = 5_717_276;
const SOURCE: &str = include_str!("../../../examples/rax/review/select.rax");
const PROFILE: SlotSolverProfile = SlotSolverProfile::Cvc5Query0_4ModelV0_1;

fn review_generator() -> GeneratorIdentity {
    GeneratorIdentity::new(&raw_digest(include_bytes!(
        "../../../examples/offline_review/main.rs"
    )))
    .unwrap()
}

fn review_tool() -> SolverToolIdentity {
    SolverToolIdentity::new(
        "macos-arm64",
        &format!("sha256:{}", "b".repeat(64)),
        &format!("sha256:{}", "c".repeat(64)),
    )
    .unwrap()
}

fn exact_plan() -> SlotVerificationPlan {
    let p = surface::compile(SOURCE).unwrap();
    let limits = VerificationLimits {
        max_total_artifact_bytes: TOTAL,
        ..PLAN
    };
    let plan = plan_slot_verification(
        p.document().canonical_bytes(),
        &review_generator(),
        &review_tool(),
        limits,
    )
    .unwrap();
    assert_eq!(
        plan.obligations().canonical_bytes(),
        p.obligations().canonical_bytes()
    );
    assert_eq!(plan.steps().len(), 16);
    assert_eq!(plan.requests().count(), 11);
    assert_eq!(plan.total_artifact_bytes(), TOTAL);
    plan
}

fn export(request: &SlotSolverRequest) -> SlotRequestArtifacts<'_> {
    SlotRequestArtifacts {
        request: RequestArtifacts {
            obligation_id: request.query().binding().obligation(),
            request_bytes: request.canonical_bytes(),
            query_bytes: request.stdin_bytes(),
        },
        symbol_bytes: request.symbol_bytes(),
        layout_bytes: request.layout_bytes(),
    }
}

fn mismatch(id: &str, artifact: &'static str, actual: &[u8], expected: &[u8]) -> PlanError {
    assert!(actual != expected);
    let offset = actual
        .iter()
        .zip(expected)
        .take_while(|(a, b)| a == b)
        .count();
    PlanError::Request {
        obligation: id.into(),
        source: SolverError::NonCanonical { artifact, offset },
    }
}

#[test]
fn handoff_checks_every_body_before_targets_stdin_symbols_and_layout() {
    let plan = exact_plan();
    let items = plan.requests().map(export).collect::<Vec<_>>();
    let check = |batch: &[SlotRequestArtifacts<'_>]| plan.check_request_artifacts(batch);
    check(&items).unwrap();
    let target = |i: usize| items[i].request.obligation_id.to_owned();
    let wrong = |i| PlanError::RequestMismatch {
        index: i,
        obligation: target(i),
    };
    for count in [0, 10, 12] {
        let mut changed = items.clone();
        changed.resize(count, items[0]);
        assert_eq!(
            check(&changed),
            Err(PlanError::RequestCount {
                expected: 11,
                actual: count
            })
        );
    }
    let mut duplicate = items.clone();
    duplicate[8] = items[7];
    assert_eq!(check(&duplicate), Err(wrong(8)));
    let mut reordered = items.clone();
    reordered.swap(5, 7);
    assert_eq!(check(&reordered), Err(wrong(5)));

    // P2 顺位 9、11 是动态列表中从零开始的 5、7。交换的四份原件分别等长。
    assert_eq!(
        items[5].request.obligation_id,
        plan.obligations().obligations()[8].id()
    );
    assert_eq!(
        items[7].request.obligation_id,
        plan.obligations().obligations()[10].id()
    );
    for (i, j) in [(5, 7), (7, 5)] {
        let (a, b) = (items[i], items[j]);
        for (x, y) in [
            (a.request.request_bytes, b.request.request_bytes),
            (a.request.query_bytes, b.request.query_bytes),
            (a.symbol_bytes, b.symbol_bytes),
            (a.layout_bytes, b.layout_bytes),
        ] {
            assert_eq!(x.len(), y.len());
            assert!(x != y);
        }
        let mut changed = items.clone();
        changed[i].request.obligation_id = b.request.obligation_id;
        assert_eq!(
            check(&changed),
            Err(PlanError::TargetMismatch {
                index: i,
                obligation: target(i)
            })
        );
        changed[i] = SlotRequestArtifacts {
            request: RequestArtifacts {
                query_bytes: b.request.query_bytes,
                ..a.request
            },
            ..a
        };
        assert_eq!(
            check(&changed),
            Err(PlanError::QueryMismatch {
                index: i,
                obligation: target(i),
                expected_bytes: 306_624,
                actual_bytes: 306_624
            })
        );
        changed[i] = SlotRequestArtifacts {
            symbol_bytes: b.symbol_bytes,
            ..a
        };
        assert_eq!(
            check(&changed),
            Err(mismatch(
                &target(i),
                "symbols",
                b.symbol_bytes,
                a.symbol_bytes
            ))
        );
        changed[i] = SlotRequestArtifacts {
            layout_bytes: b.layout_bytes,
            ..a
        };
        assert_eq!(
            check(&changed),
            Err(mismatch(
                &target(i),
                "layout",
                b.layout_bytes,
                a.layout_bytes
            ))
        );
        changed[i] = a;
        changed[i].request.request_bytes = b.request.request_bytes;
        assert_eq!(check(&changed), Err(wrong(i)));
    }

    // 多处错误按协议批次顺序定位，不能把附属制品提前到请求正文之前。
    let mut changed = items.clone();
    changed[0].symbol_bytes = &items[0].symbol_bytes[..10];
    changed[0].layout_bytes = &[];
    changed[5].request.query_bytes = &[];
    changed[10].request.request_bytes = &[];
    assert_eq!(check(&changed), Err(wrong(10)));
    changed[10] = items[10];
    assert!(matches!(
        check(&changed),
        Err(PlanError::QueryMismatch { index: 5, .. })
    ));
    changed[5] = items[5];
    assert_eq!(
        check(&changed),
        Err(mismatch(
            &target(0),
            "symbols",
            changed[0].symbol_bytes,
            items[0].symbol_bytes
        ))
    );
    changed[0].symbol_bytes = items[0].symbol_bytes;
    assert_eq!(
        check(&changed),
        Err(mismatch(&target(0), "layout", &[], items[0].layout_bytes))
    );
}

#[test]
fn rebuild_every_request_and_reject_foreign_versions_even_for_identical_artifacts() {
    let plan = exact_plan();
    let (doc, p2) = (plan.document(), plan.obligations());
    let (g, t) = (review_generator(), review_tool());
    let limits = PLAN.solver.with_compact(PLAN.compact);
    let mut unchanged = 0;
    for (position, request) in plan.requests().enumerate() {
        let id = request.query().binding().obligation();
        let current = || SolverRequestInput {
            document: doc,
            obligations: p2,
            obligation_id: id,
            query_profile: QueryProfile::MapFilterV0_6,
            query: request.query(),
            generator: &g,
            tool: &t,
        };
        let rebuilt =
            check_slot_solver_request(request.canonical_bytes(), PROFILE, current(), limits)
                .unwrap();
        assert_eq!(request.profile(), PROFILE);
        assert_eq!(request.usage(), rebuilt.usage());
        assert_eq!(request.artifact_digest(), rebuilt.artifact_digest());
        rebuilt
            .check_symbols_and_layout(request.symbol_bytes(), request.layout_bytes())
            .unwrap();
        if position == 6 {
            assert_eq!(id, p2.obligations()[9].id());
            assert_eq!(
                encode_query(
                    QueryProfile::MapFilterV0_5,
                    doc,
                    p2,
                    id,
                    &g,
                    PLAN.solver.query.with_compact(PLAN.compact)
                )
                .err(),
                Some(QueryError::ResourceLimitAtStage {
                    obligation: id.into(),
                    resource: QueryResource::OutputBytes,
                    stage: QueryStage::Rendering
                })
            );
            continue;
        }
        let profile = QueryProfile::MapFilterV0_5;
        let solver = SolverProfile::Cvc5Query0_3ModelV0_1;
        let old_query = encode_query(
            profile,
            doc,
            p2,
            id,
            &g,
            PLAN.solver.query.with_compact(PLAN.compact),
        )
        .unwrap();
        let legacy = || SolverRequestInput {
            query_profile: profile,
            query: &old_query,
            ..current()
        };
        let old = plan_solver_request(solver, legacy(), limits).unwrap();
        let regular = !matches!(position, 5 | 7);
        unchanged += usize::from(regular);
        assert_eq!(request.stdin_bytes() == old.stdin_bytes(), regular);
        assert_eq!(request.symbol_bytes() == old.symbol_bytes(), regular);
        assert_eq!(request.layout_bytes() == old.layout_bytes(), regular);
        assert_ne!(request.artifact_digest(), old.artifact_digest());
        if !regular {
            let other = plan
                .requests()
                .nth(if position == 5 { 7 } else { 5 })
                .unwrap();
            let swapped = SolverRequestInput {
                query: other.query(),
                ..current()
            };
            assert!(matches!(
                plan_slot_solver_request(PROFILE, swapped, limits),
                Err(SolverError::Query(QueryError::NonCanonicalQuery { .. }))
            ));
        }
        let offset = old
            .canonical_bytes()
            .iter()
            .zip(request.canonical_bytes())
            .position(|(a, b)| a != b)
            .unwrap();
        let error = SolverError::NonCanonical {
            artifact: "request",
            offset,
        };
        assert_eq!(
            check_slot_solver_request(old.canonical_bytes(), PROFILE, current(), limits).err(),
            Some(error.clone())
        );
        assert_eq!(
            check_solver_request(request.canonical_bytes(), solver, legacy(), limits).err(),
            Some(error)
        );
    }
    assert_eq!(unchanged, 8);
}

#[test]
fn first_shortage_rejects_the_entire_plan_without_fallback() {
    let p = surface::compile(SOURCE).unwrap();
    let ir = p.document().canonical_bytes();
    let id = |i: usize| p.obligations().obligations()[i - 1].id().to_owned();
    let run = |limits| {
        plan_slot_verification(ir, &review_generator(), &review_tool(), limits)
            .err()
            .unwrap()
    };
    for (n, obligation) in [
        (0, None),
        (ir.len() - 1, None),
        (ir.len() + p.obligations().canonical_bytes().len() - 1, None),
        (
            ir.len() + p.obligations().canonical_bytes().len(),
            Some(id(1)),
        ),
        (TOTAL - 1, Some(id(16))),
    ] {
        let limits = VerificationLimits {
            max_total_artifact_bytes: n,
            ..PLAN
        };
        assert_eq!(run(limits), PlanError::ArtifactLimit { obligation });
    }
    let mut l = PLAN;
    l.solver.query.max_output_bytes = 288_587;
    assert_eq!(
        run(l),
        PlanError::Query {
            obligation: id(2),
            source: QueryError::ResourceLimitAtStage {
                resource: QueryResource::OutputBytes,
                obligation: id(2),
                stage: QueryStage::Rendering
            }
        }
    );
    l.solver.request_bytes = 0;
    assert_eq!(
        run(l),
        PlanError::Request {
            obligation: id(1),
            source: SolverError::ResourceLimit {
                stage: SolverStage::Request,
                resource: SolverResource::RequestBytes
            }
        }
    );
    let mut l = PLAN;
    l.effects.max_steps = 0;
    assert!(matches!(run(l),PlanError::Effect{obligation,..} if obligation==id(6)));
    let mut l = PLAN;
    l.origins.max_steps = 0;
    assert!(matches!(run(l),PlanError::Origin{obligation,..} if obligation==id(8)));
}

#[test]
fn strict_ir_structural_only_and_unsupported_targets_are_not_partial_plans() {
    let run = |ir: &[u8]| plan_slot_verification(ir, &review_generator(), &review_tool(), PLAN);
    let ir = include_bytes!("../../../tests/fixtures/v0.2/migrated/type.jcs");
    let plan = run(ir).unwrap();
    assert_eq!(plan.steps().len(), 17);
    assert_eq!(plan.requests().count(), 0);
    plan.check_request_artifacts(&[]).unwrap();
    assert!(matches!(
        run(&[ir.as_slice(), b" "].concat()),
        Err(PlanError::Ir(DocumentError::NonCanonical { .. }))
    ));
    let group = include_bytes!(
        "../../../../../contracts/ir-derived-obligations/v0.2/inputs/empty-group-no-aggregates.jcs"
    );
    assert!(matches!(
        run(group),
        Err(PlanError::Query {
            source: QueryError::UnsupportedKind(ObligationKind::GroupConservation),
            ..
        })
    ));
}

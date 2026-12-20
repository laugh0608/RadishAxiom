use super::*;
use crate::{
    document::DocumentError,
    effects::{EffectError, EffectLimits, EffectResource},
    obligations::{GenerationError, ObligationResource},
    origins::{OriginError, OriginLimits, OriginResource},
    verification::{
        PlanError, VerificationLimits, VerificationPlan, VerificationStep,
        plan_compact_verification,
    },
    version::IrVersion,
};

const SMALL: &[u8] =
    include_bytes!("../../../../../contracts/map-filter-query-v0.1/inputs/minimal.jcs");
const MAP: &[u8] =
    include_bytes!("../../../../../contracts/map-filter-query-v0.1/inputs/identity.jcs");

pub(crate) fn plan_limits() -> VerificationLimits {
    let solver = limits();
    let ir_json = solver.query.ir_json;
    let effects = EffectLimits {
        ir_json,
        max_steps: 200_000,
        max_premise_edges: 500_000,
        max_path_bytes: 16_000_000,
        max_output_bytes: 32_000_000,
    };
    VerificationLimits {
        obligations: obligation_limits(ir_json),
        effects,
        origins: OriginLimits {
            ir_json,
            max_steps: effects.max_steps,
            max_premise_edges: effects.max_premise_edges,
            max_descriptors: 2_000_000,
            max_path_bytes: effects.max_path_bytes,
            max_output_bytes: effects.max_output_bytes,
        },
        solver,
        compact: compact::compact_limits(),
        max_total_artifact_bytes: 32_000_000,
    }
}

pub(crate) fn try_prepare(ir: &[u8]) -> std::result::Result<VerificationPlan, PlanError> {
    plan_compact_verification(ir, &generator(), &tool(), plan_limits())
}

pub(crate) fn prepare(ir: &[u8]) -> VerificationPlan {
    try_prepare(ir).unwrap()
}

#[test]
fn strict_ir_only_and_no_silent_skips() {
    let run = |ir: &[u8]| plan_compact_verification(ir, &generator(), &tool(), plan_limits());
    assert!(matches!(
        run(&[SMALL, b" "].concat()),
        Err(PlanError::Ir(DocumentError::NonCanonical { .. }))
    ));
    let legacy = include_bytes!(
        "../../../../../benchmarks/keyed-finite-table-v0.1/ax-b01/candidates/correct.ir.jcs"
    );
    assert!(matches!(
        run(legacy),
        Err(PlanError::Obligations(
            GenerationError::UnsupportedIrVersion(IrVersion::V0_1)
        ))
    ));
    // 先生成两项结构推导，遇到不支持的义务时仍须拒绝整份计划。
    let group = include_bytes!(
        "../../../../../contracts/ir-derived-obligations-v0.2/inputs/empty-group-no-aggregates.jcs"
    );
    assert!(matches!(
        run(group),
        Err(PlanError::Query {
            source: QueryError::UnsupportedKind(ObligationKind::GroupConservation),
            ..
        })
    ));
    for ir in [
        include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b03-correct.jcs").as_slice(),
        include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b04-correct.jcs").as_slice(),
    ] {
        let doc = check_canonical_document(ir, limits().query.ir_json).unwrap();
        let set = obligation_set(&doc, limits().query.ir_json);
        let Err(PlanError::Query { obligation, source }) = run(ir) else {
            panic!("unsupported input must fail query planning");
        };
        assert!(set.obligations().iter().any(|t| t.id() == obligation));
        assert!(matches!(
            source,
            QueryError::UnsupportedKind(_) | QueryError::UnsupportedFeature { .. }
        ));
    }
}

#[test]
fn structural_only_document_has_no_fabricated_requests() {
    let plan = prepare(include_bytes!(
        "../../../tests/fixtures/v0.2/migrated/type.jcs"
    ));
    assert_eq!(plan.steps().len(), 17);
    assert_eq!(plan.requests().count(), 0);
    plan.check_requests(&[]).unwrap();
    let other = prepare(SMALL);
    let unexpected = other.requests().next().unwrap().canonical_bytes();
    assert!(matches!(
        plan.check_requests(&[unexpected]),
        Err(PlanError::RequestCount {
            expected: 0,
            actual: 1
        })
    ));
}

#[test]
fn request_sequence_rejects_gaps_duplicates_permutations_and_foreign_bindings() {
    let plan = prepare(MAP);
    let mut batch: Vec<_> = plan
        .requests()
        .map(SolverRequest::canonical_bytes)
        .collect();
    let first = plan.requests().next().unwrap();
    let target = first.query().binding().obligation();
    assert!(batch.len() > 1);
    plan.check_requests(&batch).unwrap();
    assert!(matches!(
        plan.check_requests(&[]),
        Err(PlanError::RequestCount { actual: 0, .. })
    ));
    assert!(matches!(
        plan.check_requests(&batch[1..]),
        Err(PlanError::RequestCount { .. })
    ));
    batch.push(batch[0]);
    assert!(matches!(
        plan.check_requests(&batch),
        Err(PlanError::RequestCount { .. })
    ));
    batch.pop();
    batch.swap(0, 1);
    assert!(
        matches!(plan.check_requests(&batch), Err(PlanError::RequestMismatch { index: 0, obligation }) if obligation == target)
    );
    batch.swap(0, 1);
    batch[0] = batch[1];
    assert!(matches!(
        plan.check_requests(&batch),
        Err(PlanError::RequestMismatch { index: 0, .. })
    ));
    batch[0] = first.canonical_bytes();

    let (doc, set, legacy_query) = setup(
        "contracts/map-filter-query-v0.1/inputs/identity.jcs",
        limits(),
    );
    let legacy = super::plan(&doc, &set, &legacy_query, limits()).unwrap();
    let index = plan
        .requests()
        .position(|request| {
            request.query().binding().obligation() == legacy_query.binding().obligation()
        })
        .unwrap();
    let mut mixed = batch.clone();
    mixed[index] = legacy.canonical_bytes();
    assert!(matches!(
        plan.check_requests(&mixed),
        Err(PlanError::RequestMismatch { index: at, obligation })
            if at == index && obligation == legacy_query.binding().obligation()
    ));

    let mut changed = plan_limits();
    changed.solver.response_bytes += 1;
    let other_tool = SolverToolIdentity::new(
        "linux-arm64",
        tool().payload_digest(),
        tool().acceptance_record_digest(),
    )
    .unwrap();
    let other_generator = GeneratorIdentity::new(&format!("sha256:{}", "d".repeat(64))).unwrap();
    for other in [
        prepare(SMALL),
        plan_compact_verification(MAP, &generator(), &other_tool, plan_limits()).unwrap(),
        plan_compact_verification(MAP, &other_generator, &tool(), plan_limits()).unwrap(),
        plan_compact_verification(MAP, &generator(), &tool(), changed).unwrap(),
    ] {
        let mut mixed = batch.clone();
        mixed[0] = other.requests().next().unwrap().canonical_bytes();
        assert!(
            matches!(plan.check_requests(&mixed), Err(PlanError::RequestMismatch { index: 0, obligation }) if obligation == target)
        );
    }
}

#[test]
fn aggregate_limit_counts_all_artifacts_once_and_rejects_partial_plans() {
    let plan = prepare(SMALL);
    assert_eq!(plan.steps().len(), 4);
    assert_eq!(plan.requests().count(), 1);
    let mut total = SMALL.len() + plan.obligations().canonical_bytes().len();
    let mut last = None;
    for (target, step) in plan.steps() {
        let bytes = match step {
            VerificationStep::IrStructure => continue,
            VerificationStep::EmptyEffects(record) => record.canonical_bytes().len(),
            VerificationStep::FieldOrigin(record) => record.canonical_bytes().len(),
            VerificationStep::Solve(request) => {
                request.canonical_bytes().len()
                    + request.stdin_bytes().len()
                    + request.symbol_bytes().len()
                    + request.layout_bytes().len()
            }
        };
        last = Some(target.id());
        total += bytes;
    }
    assert_eq!(total, plan.total_artifact_bytes());
    let run = |max_total_artifact_bytes| {
        plan_compact_verification(
            SMALL,
            &generator(),
            &tool(),
            VerificationLimits {
                max_total_artifact_bytes,
                ..plan_limits()
            },
        )
    };
    let exact = run(total).unwrap();
    let requests: Vec<_> = exact
        .requests()
        .map(SolverRequest::canonical_bytes)
        .collect();
    plan.check_requests(&requests).unwrap();
    assert!(
        matches!(run(total - 1), Err(PlanError::ArtifactLimit { obligation }) if obligation.as_deref() == last)
    );
    for limit in [
        SMALL.len() - 1,
        SMALL.len() + plan.obligations().canonical_bytes().len() - 1,
    ] {
        assert!(matches!(
            run(limit),
            Err(PlanError::ArtifactLimit { obligation: None })
        ));
    }
}

#[test]
fn component_limits_preserve_stage_and_exact_target() {
    let plan = prepare(SMALL);
    let id = |kind| {
        plan.steps()
            .find(|(target, _)| target.kind() == kind)
            .unwrap()
            .0
            .id()
    };
    let run = |l| plan_compact_verification(SMALL, &generator(), &tool(), l);
    let mut l = plan_limits();
    l.obligations.max_obligations = 3;
    assert!(matches!(
        run(l),
        Err(PlanError::Obligations(GenerationError::ResourceLimit {
            resource: ObligationResource::Count,
            ..
        }))
    ));
    let mut l = plan_limits();
    l.effects.max_steps = 0;
    assert!(matches!(
        run(l),
        Err(PlanError::Effect {
            obligation,
            source: EffectError::ResourceLimit { resource: EffectResource::Steps },
        }) if obligation == id(ObligationKind::EffectEmpty)
    ));
    let mut l = plan_limits();
    l.origins.max_steps = 0;
    assert!(matches!(
        run(l),
        Err(PlanError::Origin {
            obligation,
            source: OriginError::ResourceLimit { resource: OriginResource::Steps },
        }) if obligation == id(ObligationKind::FieldOrigin)
    ));
    let mut l = plan_limits();
    l.compact.max_work_steps = 0;
    assert!(matches!(
        run(l),
        Err(PlanError::Query {
            obligation,
            source: QueryError::CompactResourceLimit { .. },
        }) if obligation == id(ObligationKind::ContractGuarantee)
    ));
    let mut l = plan_limits();
    l.solver.request_bytes = 0;
    assert!(matches!(
        run(l),
        Err(PlanError::Request {
            obligation,
            source: SolverError::ResourceLimit {
                stage: SolverStage::Request,
                resource: SolverResource::RequestBytes,
            },
        }) if obligation == id(ObligationKind::ContractGuarantee)
    ));
}

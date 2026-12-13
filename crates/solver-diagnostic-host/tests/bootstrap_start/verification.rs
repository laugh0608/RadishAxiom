use super::*;
use radishaxiom_ir::{
    effects::EffectLimits,
    obligations::ObligationKind,
    origins::OriginLimits,
    query::{GeneratorIdentity, QueryError},
    solver::{SolverBudgets, SolverError, SolverResource, SolverStage},
    verification::{
        PlanError, RequestArtifacts, VerificationLimits, VerificationPlan,
        plan_compact_verification,
    },
};
use radishaxiom_solver_diagnostic_host::{SimulationPlan, raw_digest};

const MAP: &[u8] =
    include_bytes!("../../../../contracts/map-filter-query-v0.1/inputs/identity.jcs");

fn limits() -> VerificationLimits {
    let effects = EffectLimits {
        ir_json: json_limits(),
        max_steps: 200_000,
        max_premise_edges: 500_000,
        max_path_bytes: 16_000_000,
        max_output_bytes: 32_000_000,
    };
    VerificationLimits {
        obligations: obligation_limits(),
        effects,
        origins: OriginLimits {
            ir_json: effects.ir_json,
            max_steps: effects.max_steps,
            max_premise_edges: effects.max_premise_edges,
            max_descriptors: 2_000_000,
            max_path_bytes: effects.max_path_bytes,
            max_output_bytes: effects.max_output_bytes,
        },
        solver: solver_limits(),
        compact: compact_limits(),
        max_total_artifact_bytes: 32_000_000,
    }
}

fn prepare(ir: &[u8]) -> VerificationPlan {
    plan_compact_verification(ir, &generator(), &tool(), limits()).unwrap()
}

fn artifacts(plan: &VerificationPlan) -> Vec<RequestArtifacts<'_>> {
    plan.requests()
        .map(|r| RequestArtifacts {
            obligation_id: r.query().binding().obligation(),
            request_bytes: r.canonical_bytes(),
            query_bytes: r.stdin_bytes(),
        })
        .collect()
}

fn startup(
    plan: &VerificationPlan,
    batch: &[RequestArtifacts<'_>],
    target: &str,
) -> Result<StartupDeclarationPlan, StartupPlanError> {
    StartupDeclarationPlan::from_verification_batch(
        plan,
        batch,
        target,
        &generator(),
        &tool(),
        solver_limits().with_compact(compact_limits()),
        declarations(),
    )
}

#[test]
fn other_targets_query_must_be_checked_before_the_first_startup() {
    let plan = prepare(MAP);
    let mut batch = artifacts(&plan);
    assert!(batch.len() > 1);
    let last = batch.len() - 1;
    let original = batch[last];
    let mut corrupt = original.query_bytes.to_vec();
    corrupt[0] ^= 1;
    let bodies: Vec<_> = batch.iter().map(|item| item.request_bytes).collect();
    plan.check_requests(&bodies).unwrap();
    let oversized = vec![0; PROCESS_LIMITS.stdin_bytes + 1];
    for wrong in [
        corrupt.as_slice(),
        &original.query_bytes[..original.query_bytes.len() - 1],
        batch[0].query_bytes,
        &oversized,
    ] {
        batch[last].query_bytes = wrong;
        assert_eq!(
            startup(&plan, &batch, batch[0].obligation_id).err(),
            Some(StartupPlanError::Verification(PlanError::QueryMismatch {
                index: last,
                obligation: original.obligation_id.to_owned(),
                expected_bytes: original.query_bytes.len(),
                actual_bytes: wrong.len(),
            }))
        );
    }
    batch[last] = original;
    startup(&plan, &batch, batch[0].obligation_id).unwrap();
}

#[test]
fn only_complete_ordered_batches_and_exact_backend_targets_can_be_selected() {
    let plan = prepare(MAP);
    let mut batch = artifacts(&plan);
    let expected = batch.len();
    let first = batch[0];
    let last = expected - 1;
    let run = |items: &[RequestArtifacts<'_>]| startup(&plan, items, first.obligation_id);
    batch.push(first);
    for actual in [0, last, expected + 1] {
        assert_eq!(
            run(&batch[..actual]).err(),
            Some(StartupPlanError::Verification(PlanError::RequestCount {
                expected,
                actual
            }))
        );
    }
    batch.pop();
    batch.swap(0, last);
    assert!(matches!(
        run(&batch),
        Err(StartupPlanError::Verification(PlanError::RequestMismatch { index: 0, obligation }))
            if obligation == first.obligation_id
    ));
    batch.swap(0, last);
    let original = batch[last];
    batch[last].obligation_id = first.obligation_id;
    assert!(matches!(
        run(&batch),
        Err(StartupPlanError::Verification(PlanError::TargetMismatch { index, obligation }))
            if index == last && obligation == original.obligation_id
    ));
    batch[last] = first;
    assert!(matches!(
        run(&batch),
        Err(StartupPlanError::Verification(PlanError::RequestMismatch { index, obligation }))
            if index == last && obligation == original.obligation_id
    ));
    batch[last] = original;
    let structure = plan
        .obligations()
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::IrStructure)
        .unwrap();
    for target in [structure.id(), WRONG_ADD_TARGET] {
        assert_eq!(
            startup(&plan, &batch, target).err(),
            Some(StartupPlanError::Binding {
                field: "obligation_id"
            })
        );
    }
    let structural = prepare(include_bytes!(
        "../../../axiom-ir/tests/fixtures/v0.2/migrated/type.jcs"
    ));
    assert!(matches!(
        startup(&structural, &[], first.obligation_id),
        Err(StartupPlanError::Binding {
            field: "obligation_id"
        })
    ));
}

#[test]
fn host_pins_are_independent_of_a_self_consistent_batch() {
    let plan = prepare(MAP);
    let batch = artifacts(&plan);
    let target = batch[0].obligation_id;
    let run = |g: &GeneratorIdentity, t: &SolverToolIdentity, b: SolverBudgets| {
        StartupDeclarationPlan::from_verification_batch(
            &plan,
            &batch,
            target,
            g,
            t,
            b,
            declarations(),
        )
    };
    let budgets = solver_limits().with_compact(compact_limits());
    let different = raw_digest(b"another synthetic input");
    let tool = tool();
    assert!(matches!(
        run(&GeneratorIdentity::new(&different).unwrap(), &tool, budgets),
        Err(StartupPlanError::Solver(SolverError::BindingMismatch))
    ));
    for changed in [
        SolverToolIdentity::new(tool.platform(), &different, tool.acceptance_record_digest())
            .unwrap(),
        SolverToolIdentity::new(tool.platform(), tool.payload_digest(), &different).unwrap(),
    ] {
        assert!(matches!(
            run(&generator(), &changed, budgets),
            Err(StartupPlanError::Solver(SolverError::NonCanonical {
                artifact: "request",
                ..
            }))
        ));
    }
    let mac = SolverToolIdentity::new(
        "macos-arm64",
        tool.payload_digest(),
        tool.acceptance_record_digest(),
    )
    .unwrap();
    let other = plan_compact_verification(MAP, &generator(), &mac, limits()).unwrap();
    assert!(matches!(
        StartupDeclarationPlan::from_verification_batch(
            &other,
            &artifacts(&other),
            target,
            &generator(),
            &mac,
            budgets,
            declarations()
        ),
        Err(StartupPlanError::Binding {
            field: "tool.platform"
        })
    ));

    let mut base = solver_limits();
    base.response_bytes += 1;
    let mut compact = compact_limits();
    compact.max_work_steps += 1;
    for changed in [
        base.with_compact(compact_limits()),
        solver_limits().with_compact(compact),
    ] {
        assert!(matches!(
            run(&generator(), &tool, changed),
            Err(StartupPlanError::Solver(SolverError::NonCanonical {
                artifact: "request",
                ..
            }))
        ));
    }
    assert!(matches!(
        run(&generator(), &tool, solver_limits().into()),
        Err(StartupPlanError::Solver(SolverError::Query(
            QueryError::BudgetProfileMismatch
        )))
    ));
    let mut short = budgets;
    short.base.request_bytes = batch[0].request_bytes.len() - 1;
    assert!(matches!(
        run(&generator(), &tool, short),
        Err(StartupPlanError::Solver(SolverError::ResourceLimit {
            stage: SolverStage::Request,
            resource: SolverResource::RequestBytes,
        }))
    ));
}

fn check_candidate(name: &str, plan: &VerificationPlan) {
    let batch = artifacts(plan);
    assert_eq!(plan.steps().len(), 13);
    assert_eq!(batch.len(), 9);
    let measurements = include_str!(
        "../../../../docs/query/compact-query-production-validation/ax-measurements.tsv"
    );
    let mut rows = measurements
        .lines()
        .skip(1)
        .map(|row| row.split('\t').collect::<Vec<_>>())
        .filter(|row| row[0] == name);
    let simulation = identity();
    for item in &batch {
        let planned = startup(plan, &batch, item.obligation_id).unwrap();
        let request = planned.request();
        let fields = planned.description().fields();
        let row = rows.next().unwrap();
        assert_eq!(request.query().binding().obligation(), row[7]);
        assert_eq!(request.query().binding().obligation_set_artifact(), row[3]);
        assert_eq!(request.canonical_bytes(), item.request_bytes);
        assert_eq!(request.stdin_bytes(), item.query_bytes);
        assert_eq!(raw_digest(item.query_bytes), row[9]);
        assert_eq!(fields.query_bytes, row[10].parse::<u32>().unwrap());
        assert_eq!(
            fields.query_digest,
            radishaxiom_digest::digest(item.query_bytes)
        );
        assert_eq!(
            fields.request,
            radishaxiom_digest::digest(item.request_bytes)
        );
        assert_eq!(
            fields.cli_acceptance,
            radishaxiom_digest::digest(MATERIALS[4])
        );
        assert_eq!(request.tool(), &tool());
        assert_eq!(request.process_limits(), PROCESS_LIMITS);
        assert_eq!(planned.scope(), "external-declaration-check-and-plan");
        assert_eq!(planned.description().scope(), "external-declarations-only");
        // E1 仍须单独提供模拟身份。F1 的启动声明不能充当该身份。
        let simulated = SimulationPlan::new(request, &simulation, host_limits()).unwrap();
        assert_eq!(simulated.request().stdin_bytes(), item.query_bytes);
        if item.obligation_id == WRONG_ADD_TARGET {
            assert_eq!(
                request.canonical_bytes(),
                wrong_add().request.canonical_bytes()
            );
            assert_eq!(request.query().artifact_digest(), WRONG_ADD_QUERY);
        }
    }
    assert!(rows.next().is_none());
}

#[test]
fn ax_b01_each_target_binds_its_own_request_even_when_queries_coincide() {
    let load = |name: &str| {
        let path = root().join(format!(
            "crates/axiom-ir/tests/fixtures/v0.2/migrated/{name}.jcs"
        ));
        let plan = prepare(&std::fs::read(path).unwrap());
        check_candidate(name, &plan);
        plan
    };
    load("ax-b01-wrong-drop-zero");
    let correct = load("ax-b01-correct");
    let wrong = load("ax-b01-wrong-add");
    for (plan, other) in [(&correct, &wrong), (&wrong, &correct)] {
        let mut batch = artifacts(plan);
        let mut shared = 0;
        for foreign in artifacts(other) {
            let Some(index) = batch
                .iter()
                .position(|item| item.query_bytes == foreign.query_bytes)
            else {
                continue;
            };
            shared += 1;
            let expected = batch[index];
            assert_ne!(expected.obligation_id, foreign.obligation_id);
            batch[index].request_bytes = foreign.request_bytes;
            assert!(matches!(
                startup(plan, &batch, expected.obligation_id),
                Err(StartupPlanError::Verification(PlanError::RequestMismatch { index: at, obligation }))
                    if at == index && obligation == expected.obligation_id
            ));
            batch[index] = expected;
        }
        assert_eq!(shared, 3);
    }
}

use super::*;
use radishaxiom_ir::{
    effects::EffectLimits,
    obligations::ObligationKind,
    origins::OriginLimits,
    query::{GeneratorIdentity, QueryError},
    replay::ReplayLimits,
    solver::{SolverBudgets, SolverError, SolverResource, SolverStage},
    verification::{
        OfflineBatchCandidate, OfflineBatchError, OfflineBatchHandoffItem, OfflineBatchLimits,
        OfflineBatchSummaryLimits, PlanError, PreviewLimits, RequestArtifacts, VerificationLimits,
        VerificationPlan, build_offline_batch, build_offline_batch_summary,
        check_offline_batch_handoff, plan_compact_verification, preview_verification,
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

// Even if the solver saw identical query bytes, a tail from the other
// obligation must not complete this attempt's prefix.
fn reject_foreign_tail(start: &StartupDeclarationPlan, other_request: &[u8]) {
    use radishaxiom_solver_diagnostic_host::transport::{
        StreamKind,
        bootstrap::{ReceiveError, SimulatedBootstrapReceiver},
    };
    let expected = start.description().binding([5; 32]);
    let mut other = expected.clone();
    other.request = radishaxiom_digest::digest(other_request);
    assert_ne!(expected.request, other.request);
    let ready = Ready {
        linux_ready_ns: 10,
        preparation_deadline_ns: 6_000_000_000,
        boot_digest: [6; 32],
        namespace_digest: [7; 32],
        configuration_digest: start.description().fields().configuration,
    };
    let mut rx = SimulatedBootstrapReceiver::new(expected.clone(), ready.clone());
    let mut tx = BootstrapEncoder::new(Direction::SupervisorToMac);
    for message in [
        BootstrapMessage::Ready(ready),
        BootstrapMessage::StdoutChunk(b"sa".to_vec()),
    ] {
        let bytes = tx
            .encode(&BootstrapFrame {
                binding: expected.clone(),
                message,
            })
            .unwrap();
        rx.push(&bytes).unwrap();
    }
    let tail = tx
        .encode(&BootstrapFrame {
            binding: other,
            message: BootstrapMessage::StdoutChunk(b"t\n".to_vec()),
        })
        .unwrap();
    assert_eq!(rx.push(&tail), Err(ReceiveError::Wire(WireError::Binding)));
    let receipt = rx.finish(None);
    assert_eq!(receipt.expected_binding, expected);
    assert_eq!(
        receipt.fragment,
        &tail[..BOOTSTRAP_HEADER_BYTES + BOOTSTRAP_BINDING_BYTES]
    );
    let stdout = receipt.streams.stream(StreamKind::Stdout);
    assert_eq!(stdout.bytes(), b"sa");
    assert!(!stdout.complete());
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
            let start = startup(plan, &batch, expected.obligation_id).unwrap();
            reject_foreign_tail(&start, foreign.request_bytes);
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

fn preview_limits() -> PreviewLimits {
    let base = limits();
    PreviewLimits {
        obligations: base.obligations,
        effects: base.effects,
        origins: base.origins,
        replay: ReplayLimits {
            ir_json: json_limits(),
            world_bytes: 256_000,
            world_nodes: 20_000,
            world_depth: 64,
            type_items: 20_000,
            rows: 1_000,
            value_cells: 50_000,
            evaluation_steps: 100_000,
            comparisons: 100_000,
            integer_digits: 256,
            digit_work: 50_000,
            text_bytes: 64_000,
            path_bytes: 64_000,
            output_bytes: 256_000,
        },
        max_total_artifact_bytes: base.max_total_artifact_bytes,
    }
}

fn ax_b01_hand_world() -> &'static [u8] {
    concat!(
        r#"[{"interface":"orders","rows":["#,
        r#"{"fields":[{"name":"discount_cents","value":{"kind":"int","value":"10"}},"#,
        r#"{"name":"order_id","value":{"kind":"text","value":"a"}},"#,
        r#"{"name":"state","value":{"enum_type":"sha256:80bfe4cf9146b5795f76be2fdfb807649fd9c178098ecf119e4c0f39a88a106e","kind":"enum","member":"settled"}},"#,
        r#"{"name":"subtotal_cents","value":{"kind":"int","value":"10"}}],"#,
        r#""kind":"record","record_type":"sha256:1bf6864c6e83798c5d00dba169ffc1d02da1c9032651e286fa00fe4200201210"},"#,
        r#"{"fields":[{"name":"discount_cents","value":{"kind":"int","value":"5"}},"#,
        r#"{"name":"order_id","value":{"kind":"text","value":"b"}},"#,
        r#"{"name":"state","value":{"enum_type":"sha256:80bfe4cf9146b5795f76be2fdfb807649fd9c178098ecf119e4c0f39a88a106e","kind":"enum","member":"settled"}},"#,
        r#"{"name":"subtotal_cents","value":{"kind":"int","value":"20"}}],"#,
        r#""kind":"record","record_type":"sha256:1bf6864c6e83798c5d00dba169ffc1d02da1c9032651e286fa00fe4200201210"},"#,
        r#"{"fields":[{"name":"discount_cents","value":{"kind":"int","value":"0"}},"#,
        r#"{"name":"order_id","value":{"kind":"text","value":"c"}},"#,
        r#"{"name":"state","value":{"enum_type":"sha256:80bfe4cf9146b5795f76be2fdfb807649fd9c178098ecf119e4c0f39a88a106e","kind":"enum","member":"pending"}},"#,
        r#"{"name":"subtotal_cents","value":{"kind":"int","value":"8"}}],"#,
        r#""kind":"record","record_type":"sha256:1bf6864c6e83798c5d00dba169ffc1d02da1c9032651e286fa00fe4200201210"}],"#,
        r#""table_type":"sha256:3d5153ce88a721a5d25bf704684fadb8027db3a14b25234a0a30316e1c39c68f"}]"#,
    )
    .as_bytes()
}

#[test]
fn ax_b01_offline_batch_handoff_gates_startup_declarations() {
    let generator_id = generator();
    let solver_tool = tool();
    let budgets = solver_limits().with_compact(compact_limits());
    let summary_limits = OfflineBatchSummaryLimits {
        max_candidates: 8,
        candidate: OfflineBatchLimits {
            max_entries: 64,
            max_output_bytes: 256_000,
        },
        max_output_bytes: 256_000,
    };
    let names = [
        "ax-b01-correct",
        "ax-b01-wrong-add",
        "ax-b01-wrong-drop-zero",
    ];
    let world = ax_b01_hand_world();
    let irs: Vec<_> = names
        .iter()
        .map(|name| {
            let path = root().join(format!(
                "crates/axiom-ir/tests/fixtures/v0.2/migrated/{name}.jcs"
            ));
            std::fs::read(path).unwrap()
        })
        .collect();
    let plans: Vec<_> = irs.iter().map(|ir| prepare(ir)).collect();
    let previews: Vec<_> = irs
        .iter()
        .zip(&plans)
        .map(|(ir, plan)| {
            preview_verification(ir, world, &generator_id, Some(plan), preview_limits()).unwrap()
        })
        .collect();
    let manifests: Vec<_> = plans
        .iter()
        .zip(&previews)
        .map(|(plan, preview)| {
            build_offline_batch(plan, preview, summary_limits.candidate).unwrap()
        })
        .collect();
    let request_sets: Vec<_> = plans.iter().map(artifacts).collect();
    let candidates: Vec<_> = plans
        .iter()
        .zip(&previews)
        .map(|(plan, preview)| OfflineBatchCandidate { plan, preview })
        .collect();
    let summary = build_offline_batch_summary(&candidates, summary_limits).unwrap();
    let items: Vec<_> = plans
        .iter()
        .zip(&previews)
        .zip(&manifests)
        .zip(&request_sets)
        .map(
            |(((plan, preview), manifest), reqs)| OfflineBatchHandoffItem {
                plan,
                preview,
                manifest_bytes: manifest.canonical_bytes(),
                requests: reqs,
            },
        )
        .collect();
    check_offline_batch_handoff(summary.canonical_bytes(), &items, summary_limits).unwrap();

    for item in &items {
        assert_eq!(item.requests.len(), 9);
        for req in item.requests {
            let via_handoff = StartupDeclarationPlan::from_offline_batch(
                *item,
                summary_limits.candidate,
                req.obligation_id,
                &generator_id,
                &solver_tool,
                budgets,
                declarations(),
            )
            .unwrap();
            let direct = startup(item.plan, item.requests, req.obligation_id).unwrap();
            assert_eq!(
                via_handoff.request().canonical_bytes(),
                direct.request().canonical_bytes()
            );
            assert_eq!(via_handoff.description(), direct.description());
            assert_eq!(via_handoff.scope(), "external-declaration-check-and-plan");
        }
    }

    // Mutated or cross-candidate manifest must stop startup planning before constructing a declaration.
    let target = items[0].requests[0].obligation_id;
    let mut bad_manifest = manifests[0].canonical_bytes().to_vec();
    let pos = bad_manifest
        .windows(b"missing".len())
        .position(|part| part == b"missing")
        .unwrap();
    bad_manifest[pos] = b'M';
    let mutated_item = OfflineBatchHandoffItem {
        manifest_bytes: &bad_manifest,
        ..items[0]
    };
    assert!(matches!(
        StartupDeclarationPlan::from_offline_batch(
            mutated_item,
            summary_limits.candidate,
            target,
            &generator_id,
            &solver_tool,
            budgets,
            declarations(),
        ),
        Err(StartupPlanError::OfflineBatch(
            OfflineBatchError::ManifestMismatch { .. }
        ))
    ));

    let cross_manifest_item = OfflineBatchHandoffItem {
        manifest_bytes: manifests[1].canonical_bytes(),
        ..items[0]
    };
    assert!(matches!(
        StartupDeclarationPlan::from_offline_batch(
            cross_manifest_item,
            summary_limits.candidate,
            target,
            &generator_id,
            &solver_tool,
            budgets,
            declarations(),
        ),
        Err(StartupPlanError::OfflineBatch(
            OfflineBatchError::ManifestMismatch { .. }
        ))
    ));

    let tight_limits = OfflineBatchLimits {
        max_entries: 64,
        max_output_bytes: manifests[0].canonical_bytes().len() - 1,
    };
    assert!(matches!(
        StartupDeclarationPlan::from_offline_batch(
            items[0],
            tight_limits,
            target,
            &generator_id,
            &solver_tool,
            budgets,
            declarations(),
        ),
        Err(StartupPlanError::OfflineBatch(
            OfflineBatchError::ResourceLimit { .. }
        ))
    ));

    // Intact manifest still cannot bypass request/query byte checks.
    let mut corrupt_query = request_sets[0][0].query_bytes.to_vec();
    corrupt_query[0] ^= 1;
    let mut bad_requests = request_sets[0].clone();
    bad_requests[0].query_bytes = &corrupt_query;
    let corrupt_query_item = OfflineBatchHandoffItem {
        requests: &bad_requests,
        ..items[0]
    };
    assert!(matches!(
        StartupDeclarationPlan::from_offline_batch(
            corrupt_query_item,
            summary_limits.candidate,
            target,
            &generator_id,
            &solver_tool,
            budgets,
            declarations(),
        ),
        Err(StartupPlanError::Verification(PlanError::QueryMismatch {
            index: 0,
            ..
        }))
    ));
}

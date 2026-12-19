use super::*;
use crate::json::Value;
fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    let Value::Object(m) = v else {
        panic!("object")
    };
    &m.iter().find(|(k, _, _)| k == key).unwrap().1
}
fn text(v: &Value) -> &str {
    let Value::String(s) = v else {
        panic!("string")
    };
    s
}
use crate::query::{CompactQueryLimits, CompactQueryResource as C, CompactQueryUsage};

pub(super) fn compact_limits() -> CompactQueryLimits {
    CompactQueryLimits {
        max_normalized_nodes: 2_000_000,
        max_normalized_edges: 8_000_000,
        max_scratch_cells: 100_000_000,
        max_work_steps: 1_000_000_000,
        max_temporary_bytes: 500_000_000,
        max_integer_digits: 1000,
        max_dag_depth: 100_000,
    }
}
fn input<'a>(
    d: &'a CanonicalDocument,
    s: &'a ObligationSet,
    q: &'a EncodedQuery,
    g: &'a GeneratorIdentity,
    t: &'a SolverToolIdentity,
    profile: QueryProfile,
) -> SolverRequestInput<'a> {
    SolverRequestInput {
        document: d,
        obligations: s,
        obligation_id: q.binding().obligation(),
        query_profile: profile,
        query: q,
        generator: g,
        tool: t,
    }
}
fn encode(d: &CanonicalDocument, s: &ObligationSet, id: &str, l: SolverLimits) -> EncodedQuery {
    encode_query(
        QueryProfile::MapFilterV0_5,
        d,
        s,
        id,
        &generator(),
        l.query.with_compact(compact_limits()),
    )
    .unwrap()
}
fn plan_compact(
    d: &CanonicalDocument,
    s: &ObligationSet,
    q: &EncodedQuery,
    l: SolverLimits,
) -> SolverRequest {
    plan_solver_request(
        SolverProfile::Cvc5Query0_3ModelV0_1,
        input(d, s, q, &generator(), &tool(), QueryProfile::MapFilterV0_5),
        l.with_compact(compact_limits()),
    )
    .unwrap()
}
fn pair(path: &str) -> (CanonicalDocument, ObligationSet, EncodedQuery, EncodedQuery) {
    let (d, s, old) = setup(path, limits());
    let q = encode(&d, &s, old.binding().obligation(), limits());
    (d, s, old, q)
}
#[test]
fn compact_profiles_rules_and_closed_request_members_are_bound() {
    let (d, s, old, q) = pair("contracts/map-filter-query-v0.1/inputs/identity.jcs");
    let l = limits();
    let g = generator();
    let t = tool();
    let req = plan_compact(&d, &s, &q, l);
    assert_eq!(req.profile(), SolverProfile::Cvc5Query0_3ModelV0_1);
    assert_eq!(
        SolverProfile::from_id(COMPACT_PROFILE).unwrap(),
        req.profile()
    );
    let value = crate::json::parse(req.canonical_bytes(), l.query.ir_json).unwrap();
    assert_eq!(text(get(&value, "version")), "0.2");
    assert_eq!(
        text(get(&value, "protocol_rules")),
        crate::obligations::raw_digest(COMPACT_RULES)
    );
    let query = get(&value, "query");
    assert_eq!(
        text(get(query, "query_rules")),
        q.binding().query_rules().unwrap()
    );
    let Value::Object(m) = query else {
        panic!("query")
    };
    assert_eq!(m.len(), 6);
    let c = get(get(get(&value, "limits"), "component"), "query");
    let Value::Object(m) = c else {
        panic!("limits")
    };
    assert_eq!(m.len(), 2);
    assert_eq!(req.stdin_bytes(), q.bytes());
    for (solver, profile, query) in [
        (
            SolverProfile::Cvc5Query0_2ModelV0_1,
            QueryProfile::MapFilterV0_5,
            &q,
        ),
        (
            SolverProfile::Cvc5Query0_3ModelV0_1,
            QueryProfile::MapFilterV0_4,
            &old,
        ),
        (
            SolverProfile::Cvc5Query0_3ModelV0_1,
            QueryProfile::MapFilterV0_5,
            &old,
        ),
        (
            SolverProfile::Cvc5Query0_2ModelV0_1,
            QueryProfile::MapFilterV0_4,
            &q,
        ),
    ] {
        assert!(matches!(
            plan_solver_request(
                solver,
                input(&d, &s, query, &g, &t, profile),
                l.with_compact(compact_limits())
            ),
            Err(SolverError::ProfileMismatch)
        ));
    }
    assert!(matches!(
        plan_solver_request(
            req.profile(),
            input(&d, &s, &q, &g, &t, QueryProfile::MapFilterV0_5),
            l
        ),
        Err(SolverError::Query(QueryError::BudgetProfileMismatch))
    ));
    assert!(matches!(
        plan_solver_request(
            SolverProfile::Cvc5Query0_2ModelV0_1,
            input(&d, &s, &old, &g, &t, QueryProfile::MapFilterV0_4),
            l.with_compact(compact_limits())
        ),
        Err(SolverError::Query(QueryError::BudgetProfileMismatch))
    ));
    check_solver_request(
        req.canonical_bytes(),
        req.profile(),
        input(&d, &s, &q, &g, &t, QueryProfile::MapFilterV0_5),
        l.with_compact(compact_limits()),
    )
    .unwrap();
    // 每个子树均只能由输入重建，规范合法的 JSON 也不能替换绑定。
    for key in [
        "version",
        "protocol_rules",
        "query",
        "binding",
        "symbols",
        "layout",
        "tool",
        "limits",
    ] {
        let mut v = crate::json::parse(req.canonical_bytes(), l.query.ir_json).unwrap();
        let Value::Object(m) = &mut v else {
            unreachable!()
        };
        m.iter_mut().find(|(n, _, _)| n == key).unwrap().1 = Value::Bool(true);
        let mut bytes = Vec::new();
        crate::json::encode(&v, &mut bytes);
        assert!(
            matches!(
                check_solver_request(
                    &bytes,
                    req.profile(),
                    input(&d, &s, &q, &g, &t, QueryProfile::MapFilterV0_5),
                    l.with_compact(compact_limits())
                ),
                Err(SolverError::NonCanonical { .. })
            ),
            "{key}"
        );
    }
    let other = GeneratorIdentity::new(&format!("sha256:{}", "d".repeat(64))).unwrap();
    assert!(matches!(
        plan_solver_request(
            req.profile(),
            input(&d, &s, &q, &other, &t, QueryProfile::MapFilterV0_5),
            l.with_compact(compact_limits())
        ),
        Err(SolverError::BindingMismatch)
    ));
    let mut changed = l;
    changed.tokens += 1;
    assert_ne!(
        plan_compact(&d, &s, &q, changed).artifact_digest(),
        req.artifact_digest()
    );
}
fn set_compact(c: &mut CompactQueryLimits, r: C, n: usize) {
    match r {
        C::NormalizedNodes => c.max_normalized_nodes = n,
        C::NormalizedEdges => c.max_normalized_edges = n,
        C::ScratchCells => c.max_scratch_cells = n,
        C::WorkSteps => c.max_work_steps = n,
        C::TemporaryBytes => c.max_temporary_bytes = n,
        C::IntegerDigits => c.max_integer_digits = n,
        C::DagDepth => c.max_dag_depth = n,
    }
}
fn usage(u: CompactQueryUsage, r: C) -> usize {
    match r {
        C::NormalizedNodes => u.normalized_nodes,
        C::NormalizedEdges => u.normalized_edges,
        C::ScratchCells => u.scratch_cells,
        C::WorkSteps => u.work_steps,
        C::TemporaryBytes => u.temporary_bytes,
        C::IntegerDigits => u.integer_digits,
        C::DagDepth => u.dag_depth,
    }
}
#[test]
fn compact_request_rebuild_charges_all_seven_budgets_without_fallback() {
    let (d, s, _, q) = pair("contracts/map-filter-query-v0.1/inputs/int-add.jcs");
    let g = generator();
    let t = tool();
    let l = limits();
    let u = q.compact_usage().unwrap();
    let initial = plan_compact(&d, &s, &q, l);
    for r in [
        C::NormalizedNodes,
        C::NormalizedEdges,
        C::ScratchCells,
        C::WorkSteps,
        C::TemporaryBytes,
        C::IntegerDigits,
        C::DagDepth,
    ] {
        let n = usage(u, r);
        assert!(n > 0, "{r:?}");
        let mut c = compact_limits();
        set_compact(&mut c, r, n);
        let exact = plan_solver_request(
            initial.profile(),
            input(&d, &s, &q, &g, &t, QueryProfile::MapFilterV0_5),
            l.with_compact(c),
        )
        .unwrap();
        assert_eq!(exact.stdin_bytes(), initial.stdin_bytes());
        assert_ne!(exact.artifact_digest(), initial.artifact_digest());
        set_compact(&mut c, r, n - 1);
        assert!(
            matches!(plan_solver_request(initial.profile(),input(&d,&s,&q,&g,&t,QueryProfile::MapFilterV0_5),l.with_compact(c)),Err(SolverError::Query(QueryError::CompactResourceLimit{resource,..})) if resource==r),
            "{r:?}"
        );
    }
}
#[test]
fn complete_new_models_match_old_worlds_and_enforce_exact_free_and_derived_symbols() {
    for path in [
        "contracts/map-filter-query-v0.1/inputs/identity.jcs",
        "contracts/map-filter-query-v0.1/inputs/unicode-literals.jcs",
        "contracts/solver-model-v0.1/inputs/composite.jcs",
    ] {
        let (d, s, old, q) = pair(path);
        let old = plan(&d, &s, &old, limits()).unwrap();
        let req = plan_compact(&d, &s, &q, limits());
        assert_eq!(old.query.symbols().len(), req.query.symbols().len());
        let mut previous = None;
        let mut pairs = Vec::new();
        for symbol in old.query.symbols() {
            let new = req
                .query
                .symbols()
                .iter()
                .find(|n| n.origin() == symbol.origin())
                .unwrap();
            assert_eq!(new.sort(), symbol.sort());
            pairs.push((symbol.name(), new.name()));
        }
        pairs.sort_unstable();
        for (_, new) in pairs {
            if let Some(p) = previous {
                assert!(p < new)
            }
            previous = Some(new);
        }
        let stdout = synthetic(&req, false);
        let resp = parse_solver_response(&req, response(&req, stdout.as_bytes())).unwrap();
        let candidate = decode_model_world(&req, resp.sat_model().unwrap()).unwrap();
        check_model_world(candidate.canonical_bytes(), &req, resp.sat_model().unwrap()).unwrap();
        let oldstdout = synthetic(&old, false);
        let oldresp = parse_solver_response(&old, response(&old, oldstdout.as_bytes())).unwrap();
        let oldworld = decode_model_world(&old, oldresp.sat_model().unwrap()).unwrap();
        assert_eq!(candidate.world_bytes(), oldworld.world_bytes());
        assert_ne!(candidate.artifact_digest(), oldworld.artifact_digest());
        assert!(
            check_model_world(oldworld.canonical_bytes(), &req, resp.sat_model().unwrap()).is_err()
        );
        let first = req.query.symbols()[0].name();
        let missing = stdout
            .lines()
            .filter(|line| !line.starts_with(&format!("(define-fun {first} ")))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(matches!(
            parse_solver_response(&req, response(&req, missing.as_bytes())),
            Err(SolverError::Model {
                reason: "missing-free-symbol",
                ..
            })
        ));
        let oldname = old.query.symbols()[0].name();
        let unknown = stdout.replacen(first, oldname, 1);
        assert!(parse_solver_response(&req, response(&req, unknown.as_bytes())).is_err());
        let extra = stdout.replacen("\n)", "\n(define-fun d999999999 () Bool true)\n)", 1);
        assert!(parse_solver_response(&req, response(&req, extra.as_bytes())).is_err());
        let declared = req
            .query
            .symbols()
            .iter()
            .map(|s| s.name())
            .collect::<std::collections::BTreeSet<_>>();
        for (name, sort) in &req.catalogue {
            if !declared.contains(name.as_str()) {
                assert!(
                    std::str::from_utf8(req.stdin_bytes())
                        .unwrap()
                        .contains(&format!("(define-fun {name} () {} ", sort.name()))
                );
            }
        }
        for bytes in [
            b"unknown".as_slice(),
            stdout.replacen("sat", "unknown", 1).as_bytes(),
        ] {
            let unknown = parse_solver_response(&req, response(&req, bytes)).unwrap();
            assert_eq!(unknown.status(), SolverStatus::Unknown);
            assert!(unknown.sat_model().is_none());
        }
        let mut terminated = response(&req, stdout.as_bytes());
        terminated.outer_termination = OuterTermination::Deadline;
        terminated.exit = ProcessExit::Exited(1);
        assert!(
            matches!(parse_solver_response(&req,terminated),Err(SolverError::Transport(v)) if v.primary_reason()==Some(TransportReason::Outer(OuterTermination::Deadline)))
        );
    }
}
// 只在整批构建后比对冻结测量，不从期望材料选取求解目标。
fn check_ax_b01_measurements(name: &str, plan: &crate::verification::VerificationPlan) {
    let mut expected = include_str!(
        "../../../../../docs/query/compact-query-production-validation/ax-measurements.tsv"
    )
    .lines()
    .skip(1)
    .map(|row| row.split('\t').collect::<Vec<_>>())
    .filter(|cols| cols[0] == name);
    for (target, step) in plan.steps() {
        let crate::verification::VerificationStep::Solve(request) = step else {
            continue;
        };
        let cols = expected.next().expect("unexpected backend target");
        let query = request.query();
        let binding = query.binding();
        assert_eq!(binding.ir_artifact(), cols[2]);
        assert_eq!(binding.ir_document_digest(), plan.document().document_id());
        assert_eq!(
            binding.obligation_set_artifact(),
            plan.obligations().artifact_digest()
        );
        assert_eq!(binding.obligation_set_artifact(), cols[3]);
        assert_eq!(binding.encoding_profile(), cols[4]);
        assert_eq!(target.kind().as_str(), cols[6]);
        assert_eq!(binding.obligation(), target.id());
        assert_eq!(binding.obligation(), cols[7]);
        assert_eq!(binding.query_rules(), Some(cols[8]));
        assert_eq!(query.artifact_digest(), cols[9]);
        assert_eq!(
            crate::obligations::raw_digest(request.stdin_bytes()),
            cols[9]
        );
        assert_eq!(
            request.stdin_bytes().len(),
            cols[10].parse::<usize>().unwrap()
        );
        assert!(request.stdin_bytes().len() <= 1_048_576);
        assert_eq!(binding.generator(), &generator());
        assert_eq!(request.tool(), &tool());
        assert_eq!(request.profile(), SolverProfile::Cvc5Query0_3ModelV0_1);
    }
    assert!(expected.next().is_none(), "missing backend target");
    assert_eq!(plan.requests().count(), 9);
}

#[test]
fn compact_ax_b01_original_capacity_all_supported_targets_fit_stdin() {
    use crate::verification::VerificationStep;
    let mut count = 0;
    let mut maximum = 0;
    let mut kinds = std::collections::BTreeSet::new();
    let read = |path: String| std::fs::read(root().join(path)).unwrap();
    for line in
        include_str!("../../../../../contracts/ir-derived-obligations-v0.2/cases.tsv").lines()
    {
        let cols: Vec<_> = line.split('\t').collect();
        let name = cols[0];
        if !name.starts_with("ax-b01-") {
            continue;
        }
        let ir = std::fs::read(root().join(cols[1])).unwrap();
        let plan = verification::prepare(&ir);
        assert_eq!(plan.document().canonical_bytes(), ir);
        assert_eq!(plan.document().document_id(), cols[2]);
        assert_eq!(plan.obligations().artifact_digest(), cols[8]);
        assert_eq!(
            plan.obligations().canonical_bytes(),
            read(format!(
                "contracts/ir-derived-obligations-v0.2/sets/{name}.jcs"
            ))
        );
        assert_eq!(plan.steps().len(), 13);
        check_ax_b01_measurements(name, &plan);
        let mut origins = 0;
        for (target, step) in plan.steps() {
            let (bytes, path) = match step {
                VerificationStep::IrStructure => {
                    assert_eq!(target.kind(), ObligationKind::IrStructure);
                    continue;
                }
                VerificationStep::EmptyEffects(record) => {
                    assert_eq!(target.kind(), ObligationKind::EffectEmpty);
                    (
                        record.canonical_bytes(),
                        format!("contracts/core-empty-effects-v0.1/records/{name}.jcs"),
                    )
                }
                VerificationStep::FieldOrigin(record) => {
                    assert_eq!(target.kind(), ObligationKind::FieldOrigin);
                    let path =
                        format!("contracts/core-field-origin-v0.1/records/{name}-{origins:03}.jcs");
                    origins += 1;
                    (record.canonical_bytes(), path)
                }
                VerificationStep::Solve(req) => {
                    assert_eq!(req.usage().get(SolverResource::InputSlots), 100);
                    assert_eq!(req.query().symbols().len(), 501);
                    maximum = maximum.max(req.stdin_bytes().len());
                    kinds.insert(target.kind().as_str());
                    count += 1;
                    eprintln!(
                        "P4 compact {name} {} stdin={} compact={:?}",
                        target.id(),
                        req.stdin_bytes().len(),
                        req.query().compact_usage().unwrap()
                    );
                    continue;
                }
            };
            assert_eq!(bytes, read(path));
            let value = crate::json::parse(bytes, limits().query.ir_json).unwrap();
            assert_eq!(text(get(get(&value, "binding"), "obligation")), target.id());
        }
        assert_eq!(origins, 2);
        eprintln!(
            "{name} plan total artifact bytes={}",
            plan.total_artifact_bytes()
        );
    }
    assert_eq!(count, 27);
    assert_eq!(kinds.len(), 5);
    assert!(maximum <= 1_048_576);
    eprintln!(
        "P4 compact AX-B01: {count} targets maximum stdin {maximum}, margin {}",
        1_048_576 - maximum
    );
}

#[test]
fn m1_prepares_exact_source_migration_and_nine_backend_requests() {
    use crate::{
        effects::{EffectProfile, check_empty_effects},
        migration::migrate_v0_1_to_v0_2,
        obligations::raw_digest,
        origins::{OriginProfile, check_field_origin},
        verification::VerificationStep,
    };

    let root = root();
    let source_blobs = root.join(
        "contracts/keyed-finite-table-checker-bundles-v0.1/s/chk-proof-02/bundle/blobs/sha256",
    );
    let evidence_pin = "b519aef5b208d8ef93d7559a000c56ab78eb59f99dca95ae6a7f58264c964e4d";
    let ir_pin = "8d6ec839cf3cf795539e121c488b3bc4be84a33f24ac8c349d5ceebb29e559e7";
    let source_evidence = std::fs::read(source_blobs.join(evidence_pin)).unwrap();
    let source_ir = std::fs::read(source_blobs.join(ir_pin)).unwrap();
    assert_eq!(
        raw_digest(&source_evidence),
        format!("sha256:{evidence_pin}")
    );
    assert_eq!(raw_digest(&source_ir), format!("sha256:{ir_pin}"));
    let l = verification::plan_limits();
    let json = l.obligations.ir_json;
    let evidence = crate::json::parse(&source_evidence, json).unwrap();
    let subject = get(&evidence, "subject");
    let migrated = migrate_v0_1_to_v0_2(&source_ir, json).unwrap();
    assert_eq!(text(get(subject, "ir_artifact")), raw_digest(&source_ir));
    assert_eq!(
        text(get(subject, "ir_document_digest")),
        migrated.record().source_document_id()
    );
    let d = migrated.target();
    let expected = include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b01-correct.jcs");
    assert_eq!(d.canonical_bytes(), expected);
    let plan = verification::prepare(d.canonical_bytes());
    assert_eq!(plan.document(), d);
    let s = plan.obligations();
    assert_eq!(
        s.canonical_bytes(),
        include_bytes!(
            "../../../../../contracts/ir-derived-obligations-v0.2/sets/ax-b01-correct.jcs"
        )
    );
    assert_eq!(s.obligations().len(), 13);
    let Value::Array(source_obligations) = get(&evidence, "obligations") else {
        panic!("source obligations must be an array");
    };
    assert!(source_obligations.iter().all(|source| {
        let id = text(get(source, "id"));
        s.obligations().iter().all(|target| target.id() != id)
    }));
    eprintln!(
        "M1 IR rule={} / {} target={} artifact={} p2={} mappings={}",
        migrated.record().rule_name(),
        migrated.record().rule_version(),
        d.document_id(),
        s.ir_artifact(),
        s.artifact_digest(),
        migrated.record().mappings().len(),
    );

    // The existing component vectors and plans use synthetic generator / tool identities.
    for (kind, path) in [
        (
            ObligationKind::EffectEmpty,
            "contracts/core-empty-effects-v0.1/records/ax-b01-correct.jcs",
        ),
        (
            ObligationKind::FieldOrigin,
            "contracts/core-field-origin-v0.1/records/ax-b01-correct-000.jcs",
        ),
        (
            ObligationKind::FieldOrigin,
            "contracts/core-field-origin-v0.1/records/ax-b01-correct-001.jcs",
        ),
    ] {
        let bytes = std::fs::read(root.join(path)).unwrap();
        let value = crate::json::parse(&bytes, json).unwrap();
        let target = text(get(get(&value, "binding"), "obligation"));
        let digest = match kind {
            ObligationKind::EffectEmpty => check_empty_effects(
                EffectProfile::CoreV0_1,
                &bytes,
                d,
                s,
                target,
                &generator(),
                l.effects,
            )
            .unwrap()
            .artifact_digest()
            .to_owned(),
            ObligationKind::FieldOrigin => check_field_origin(
                OriginProfile::CoreFieldOriginV0_1,
                &bytes,
                d,
                s,
                target,
                &generator(),
                l.origins,
            )
            .unwrap()
            .artifact_digest()
            .to_owned(),
            _ => unreachable!(),
        };
        eprintln!("M1 component {} {target} {digest}", kind.as_str());
    }

    check_ax_b01_measurements("ax-b01-correct", &plan);
    for (target, step) in plan.steps() {
        if let VerificationStep::Solve(request) = step {
            eprintln!(
                "M1 plan {} {} {} {} {}",
                target.kind().as_str(),
                target.id(),
                request.query().artifact_digest(),
                request.stdin_bytes().len(),
                request.artifact_digest()
            );
        }
    }
}

#[test]
fn compact_models_keep_protocol_faults_masked_payloads_and_transport_precedence() {
    let (d, s, _, q) = pair("contracts/map-filter-query-v0.1/inputs/identity.jcs");
    let req = plan_compact(&d, &s, &q, limits());
    let source = synthetic(&req, false);
    let a = input_symbol(&req, 0, None);
    let b = input_symbol(&req, 1, None);
    let cycle = replace_value(&req, &replace_value(&req, &source, &a, &b), &b, &a);
    assert!(matches!(
        parse_solver_response(&req, response(&req, cycle.as_bytes())),
        Err(SolverError::Model {
            reason: "alias-cycle",
            ..
        })
    ));
    let name = input_symbol(&req, 0, Some(3));
    let hidden = replace_value(&req, &source, &name, "999");
    let parsed = parse_solver_response(&req, response(&req, hidden.as_bytes())).unwrap();
    decode_model_world(&req, parsed.sat_model().unwrap()).unwrap();
    let active = replace_value(&req, &hidden, &a, "true");
    let parsed = parse_solver_response(&req, response(&req, active.as_bytes())).unwrap();
    assert!(matches!(
        decode_model_world(&req, parsed.sat_model().unwrap()),
        Err(SolverError::InvalidInput {
            reason: "enum-index",
            ..
        })
    ));
    let active = replace_value(&req, &source, &a, "true");
    let hidden = replace_value(&req, &active, &input_symbol(&req, 0, Some(8)), "999");
    let parsed = parse_solver_response(&req, response(&req, hidden.as_bytes())).unwrap();
    decode_model_world(&req, parsed.sat_model().unwrap()).unwrap();
    let shown = replace_value(&req, &hidden, &input_symbol(&req, 0, Some(7)), "true");
    let parsed = parse_solver_response(&req, response(&req, shown.as_bytes())).unwrap();
    assert!(matches!(
        decode_model_world(&req, parsed.sat_model().unwrap()),
        Err(SolverError::InvalidInput {
            reason: "numeric-range",
            ..
        })
    ));
    let duplicate = synthetic(&req, true);
    let parsed = parse_solver_response(&req, response(&req, duplicate.as_bytes())).unwrap();
    assert!(matches!(
        decode_model_world(&req, parsed.sat_model().unwrap()),
        Err(SolverError::InvalidInput {
            reason: "duplicate-key",
            ..
        })
    ));
    assert_eq!(
        parse_solver_response(&req, response(&req, b"unsat"))
            .unwrap()
            .status(),
        SolverStatus::Unsat
    );
    for outer in [
        OuterTermination::Deadline,
        OuterTermination::Memory,
        OuterTermination::StdoutLimit,
        OuterTermination::StderrLimit,
    ] {
        let mut observation = response(&req, b"invalid");
        observation.outer_termination = outer;
        observation.exit = ProcessExit::Exited(1);
        observation.stdout_complete = false;
        assert!(
            matches!(parse_solver_response(&req,observation),Err(SolverError::Transport(v)) if v.primary_reason()==Some(TransportReason::Outer(outer)))
        );
    }
    let mut truncated = response(&req, source.as_bytes());
    truncated.stdout_complete = false;
    assert!(
        matches!(parse_solver_response(&req,truncated),Err(SolverError::Transport(v)) if v.primary_reason()==Some(TransportReason::IncompleteStreams))
    );
    let (d, s, _, q) = pair("contracts/map-filter-query-v0.1/inputs/unicode-literals.jcs");
    let req = plan_compact(&d, &s, &q, limits());
    let source = synthetic(&req, false);
    let literals = req
        .query
        .symbols()
        .iter()
        .filter(|s| matches!(s.origin(), crate::query::SymbolOrigin::TextLiteral(_)))
        .collect::<Vec<_>>();
    let conflict = replace_value(&req, &source, literals[1].name(), "@Text_0");
    let parsed = parse_solver_response(&req, response(&req, conflict.as_bytes())).unwrap();
    assert!(matches!(
        decode_model_world(&req, parsed.sat_model().unwrap()),
        Err(SolverError::LiteralClassConflict)
    ));
}

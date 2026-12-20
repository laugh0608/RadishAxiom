use super::*;
use crate::{
    query::CompactQueryResource,
    solver::{
        SolverError, SolverProfile, SolverRequestInput, SolverToolIdentity, plan_solver_request,
    },
};

const PROFILE: QueryProfile = QueryProfile::MapFilterJoinV0_1;
const RULES: &[u8] = include_bytes!("../../../../../docs/query/map-filter-join-query-v0.1.md");

fn compact_limits() -> CompactQueryLimits {
    CompactQueryLimits {
        max_normalized_nodes: 2_000_000,
        max_normalized_edges: 4_000_000,
        max_scratch_cells: 40_000_000,
        max_work_steps: 200_000_000,
        max_temporary_bytes: 200_000_000,
        max_integer_digits: 1000,
        max_dag_depth: 100_000,
    }
}

fn budgets() -> QueryBudgets {
    limits().with_compact(compact_limits())
}

#[test]
fn python_independent_smt_and_ir_semantics_match_every_join_case_and_world() {
    let dir = std::env::temp_dir().join(format!(
        "radishaxiom-p3-join-semantics-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let gen_out = std::process::Command::new("python3")
        .arg(root().join("scripts/check-p3-join-semantics.py"))
        .arg("generate")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(
        gen_out.status.success(),
        "{}",
        String::from_utf8_lossy(&gen_out.stderr)
    );

    let manifest = std::process::Command::new("python3")
        .arg("-c")
        .arg("import json,sys; d=json.load(open(sys.argv[1])); print(json.dumps([{'name':c['name'],'ir':c['ir'],'ids':[o['id'] for o in c['targets']]} for c in d['cases']]))")
        .arg(dir.join("cases.json"))
        .output()
        .unwrap();
    assert!(manifest.status.success());
    let cases = json::parse(&manifest.stdout, json_limits()).unwrap();

    let mut total_queries = 0usize;
    for case in array(&cases) {
        let name = text(case, "name");
        let ir_bytes = std::fs::read(dir.join(text(case, "ir"))).unwrap();
        let document = check_canonical_document(&ir_bytes, json_limits()).unwrap();
        let obligations = set(&document);
        for (index, id_val) in array(get(case, "ids")).iter().enumerate() {
            let id = string(id_val);
            let query =
                encode_query(PROFILE, &document, &obligations, id, &identity(), budgets()).unwrap();
            assert_eq!(query.binding().encoding_profile(), PROFILE.as_str());
            assert_eq!(query.binding().artifact_type(), QUERY_COMPACT_ARTIFACT);
            assert_eq!(
                query.binding().query_rules(),
                Some(raw_digest(RULES).as_str())
            );
            assert!(query.compact_usage().is_some());

            // 严格往返与单字节篡改拒绝。
            let checked = check_query(
                PROFILE,
                query.bytes(),
                &document,
                &obligations,
                id,
                &identity(),
                budgets(),
            )
            .unwrap();
            assert_eq!(checked.artifact_digest(), query.artifact_digest());
            let mut tampered = query.bytes().to_vec();
            tampered[10] ^= 1;
            assert_eq!(
                check_query(
                    PROFILE,
                    &tampered,
                    &document,
                    &obligations,
                    id,
                    &identity(),
                    budgets(),
                )
                .err(),
                Some(QueryError::NonCanonicalQuery { offset: 10 })
            );

            std::fs::write(dir.join(format!("{name}-{index}.smt2")), query.bytes()).unwrap();
            std::fs::write(dir.join(format!("{name}-{index}.json")), symbols(&query)).unwrap();
            total_queries += 1;
        }
    }
    assert!(total_queries >= 20);

    let verify_out = std::process::Command::new("python3")
        .arg(root().join("scripts/check-p3-join-semantics.py"))
        .arg("verify")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(
        verify_out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&verify_out.stdout),
        String::from_utf8_lossy(&verify_out.stderr)
    );
}

#[test]
fn version_isolation_unsupported_features_and_p4a_rejection() {
    let b02_ir = include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b02-correct.jcs");
    let b02_doc = check_canonical_document(b02_ir, json_limits()).unwrap();
    let b02_set = set(&b02_doc);
    let b02_tot = b02_set
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::Totality)
        .unwrap()
        .id();

    let b02_guar = guarantee(&b02_set);

    // 1. 既有 v0.1–v0.5 必须继续拒绝 lookup_join（使用五版均支持的 contract-guarantee 测到节点扫描）。
    for old in [
        QueryProfile::MapFilterV0_1,
        QueryProfile::MapFilterV0_2,
        QueryProfile::MapFilterV0_3,
        QueryProfile::MapFilterV0_4,
    ] {
        assert!(matches!(
            encode_query(old, &b02_doc, &b02_set, b02_guar, &identity(), limits()),
            Err(QueryError::UnsupportedFeature { ref feature, .. }) if feature == "lookup_join"
        ));
    }
    assert!(matches!(
        encode_query(
            QueryProfile::MapFilterV0_5,
            &b02_doc,
            &b02_set,
            b02_guar,
            &identity(),
            budgets(),
        ),
        Err(QueryError::UnsupportedFeature { ref feature, .. }) if feature == "lookup_join"
    ));

    // 2. MapFilterJoinV0_1 缺少 CompactQueryLimits 时拒绝。
    assert_eq!(
        encode_query(PROFILE, &b02_doc, &b02_set, b02_tot, &identity(), limits()).err(),
        Some(QueryError::BudgetProfileMismatch)
    );

    // 3. MapFilterJoinV0_1 拒绝非 prove 义务（ir-structure）与未支持目标/构造（group / noninterference）。
    let ir_struct = b02_set
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::IrStructure)
        .unwrap()
        .id();
    assert_eq!(
        encode_query(
            PROFILE,
            &b02_doc,
            &b02_set,
            ir_struct,
            &identity(),
            budgets()
        )
        .err(),
        Some(QueryError::NotProve(ir_struct.to_owned()))
    );

    let b03_doc = check_canonical_document(
        include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b03-correct.jcs"),
        json_limits(),
    )
    .unwrap();
    let b03_set = set(&b03_doc);
    let b03_gc = b03_set
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::GroupConservation)
        .unwrap()
        .id();
    assert_eq!(
        encode_query(PROFILE, &b03_doc, &b03_set, b03_gc, &identity(), budgets()).err(),
        Some(QueryError::UnsupportedKind(
            ObligationKind::GroupConservation
        ))
    );
    let b03_tot = b03_set
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::Totality)
        .unwrap()
        .id();
    assert!(matches!(
        encode_query(PROFILE, &b03_doc, &b03_set, b03_tot, &identity(), budgets()),
        Err(QueryError::UnsupportedFeature { ref feature, .. }) if feature == "group"
    ));

    let b04_doc = check_canonical_document(
        include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b04-correct.jcs"),
        json_limits(),
    )
    .unwrap();
    let b04_set = set(&b04_doc);
    let b04_ni = b04_set
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::Noninterference)
        .unwrap()
        .id();
    assert_eq!(
        encode_query(PROFILE, &b04_doc, &b04_set, b04_ni, &identity(), budgets()).err(),
        Some(QueryError::UnsupportedKind(ObligationKind::Noninterference))
    );

    // 4. J4: 现有 P4-A SolverProfile 不接受 MapFilterJoinV0_1，保持隔离。
    let dir = std::env::temp_dir().join(format!("radishaxiom-p3-join-p4a-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let out = std::process::Command::new("python3")
        .arg(root().join("scripts/check-p3-join-semantics.py"))
        .arg("generate")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(out.status.success());
    let small_doc = check_canonical_document(
        &std::fs::read(dir.join("ax-b02-correct-cap2.ir.jcs")).unwrap(),
        json_limits(),
    )
    .unwrap();
    let small_set = set(&small_doc);
    let small_tot = small_set
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::Totality)
        .unwrap()
        .id();
    let small_q = encode_query(
        PROFILE,
        &small_doc,
        &small_set,
        small_tot,
        &identity(),
        budgets(),
    )
    .unwrap();
    let tool = SolverToolIdentity::new(
        "linux-arm64",
        &format!("sha256:{}", "b".repeat(64)),
        &format!("sha256:{}", "c".repeat(64)),
    )
    .unwrap();
    let solver_limits = crate::solver::tests::verification::plan_limits().solver;
    assert_eq!(
        plan_solver_request(
            SolverProfile::Cvc5Query0_3ModelV0_1,
            SolverRequestInput {
                document: &small_doc,
                obligations: &small_set,
                obligation_id: small_tot,
                query_profile: PROFILE,
                query: &small_q,
                generator: &identity(),
                tool: &tool,
            },
            solver_limits.with_compact(compact_limits()),
        )
        .err(),
        Some(SolverError::ProfileMismatch)
    );
}

#[test]
fn join_enforces_exact_off_by_one_base_and_compact_budgets() {
    let dir =
        std::env::temp_dir().join(format!("radishaxiom-p3-join-budget-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let out = std::process::Command::new("python3")
        .arg(root().join("scripts/check-p3-join-semantics.py"))
        .arg("generate")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(out.status.success());

    let document = check_canonical_document(
        &std::fs::read(dir.join("ax-b02-correct-cap2.ir.jcs")).unwrap(),
        json_limits(),
    )
    .unwrap();
    let obligations = set(&document);
    let target = guarantee(&obligations);
    let baseline = encode_query(
        PROFILE,
        &document,
        &obligations,
        target,
        &identity(),
        budgets(),
    )
    .unwrap();
    let u = baseline.usage();
    let cu = baseline.compact_usage().unwrap();

    // 基础六项资源精确差一验证。
    type BaseAdjust = fn(&mut QueryLimits, &QueryUsage);
    let base_checks: [(&str, QueryResource, BaseAdjust); 6] = [
        ("input_slots", QueryResource::InputSlots, |l, u| {
            l.max_input_slots = u.input_slots - 1;
        }),
        ("value_cells", QueryResource::ValueCells, |l, u| {
            l.max_value_cells = u.value_cells - 1;
        }),
        (
            "expression_instances",
            QueryResource::ExpressionInstances,
            |l, u| {
                l.max_expression_instances = u.expression_instances - 1;
            },
        ),
        (
            "slot_comparisons",
            QueryResource::SlotComparisons,
            |l, u| {
                l.max_slot_comparisons = u.slot_comparisons - 1;
            },
        ),
        ("smt_nodes", QueryResource::SmtNodes, |l, u| {
            l.max_smt_nodes = u.smt_nodes - 1;
        }),
        ("output_bytes", QueryResource::OutputBytes, |l, u| {
            l.max_output_bytes = u.output_bytes - 1;
        }),
    ];
    for (name, expected_res, adjust) in base_checks {
        let mut l = limits();
        adjust(&mut l, &u);
        let err = encode_query(
            PROFILE,
            &document,
            &obligations,
            target,
            &identity(),
            l.with_compact(compact_limits()),
        )
        .err();
        assert!(
            matches!(
                err,
                Some(QueryError::ResourceLimitAtStage { resource, .. }) if resource == expected_res
            ),
            "{name}: got {err:?}"
        );
    }

    // 紧凑表示资源精确差一验证。
    type CompactAdjust = fn(&mut CompactQueryLimits, &CompactQueryUsage);
    let compact_checks: [(&str, CompactQueryResource, CompactAdjust); 6] = [
        (
            "normalized_nodes",
            CompactQueryResource::NormalizedNodes,
            |c, cu| c.max_normalized_nodes = cu.normalized_nodes - 1,
        ),
        (
            "normalized_edges",
            CompactQueryResource::NormalizedEdges,
            |c, cu| c.max_normalized_edges = cu.normalized_edges - 1,
        ),
        (
            "scratch_cells",
            CompactQueryResource::ScratchCells,
            |c, cu| c.max_scratch_cells = cu.scratch_cells - 1,
        ),
        ("work_steps", CompactQueryResource::WorkSteps, |c, cu| {
            c.max_work_steps = cu.work_steps - 1
        }),
        (
            "temporary_bytes",
            CompactQueryResource::TemporaryBytes,
            |c, cu| c.max_temporary_bytes = cu.temporary_bytes - 1,
        ),
        ("dag_depth", CompactQueryResource::DagDepth, |c, cu| {
            c.max_dag_depth = cu.dag_depth - 1
        }),
    ];
    for (name, expected_res, adjust) in compact_checks {
        let mut c = compact_limits();
        adjust(&mut c, &cu);
        let err = encode_query(
            PROFILE,
            &document,
            &obligations,
            target,
            &identity(),
            limits().with_compact(c),
        )
        .err();
        assert!(
            matches!(
                err,
                Some(QueryError::CompactResourceLimit { resource, .. }) if resource == expected_res
            ),
            "{name}: got {err:?}"
        );
    }
}

#[test]
fn ax_b02_original_capacity_size_audit() {
    let mut big_base = limits();
    big_base.max_value_cells = 50_000_000;
    big_base.max_slot_comparisons = 10_000_000;
    big_base.max_smt_nodes = 50_000_000;
    big_base.max_output_bytes = 64_000_000;
    let big_compact = CompactQueryLimits {
        max_normalized_nodes: 20_000_000,
        max_normalized_edges: 40_000_000,
        max_scratch_cells: 200_000_000,
        max_work_steps: 500_000_000,
        max_temporary_bytes: 500_000_000,
        max_integer_digits: 1000,
        max_dag_depth: 100_000,
    };

    let cases = [
        (
            "ax-b02-correct",
            include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b02-correct.jcs").as_slice(),
        ),
        (
            "ax-b02-wrong-constant-tier",
            include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b02-wrong-constant-tier.jcs")
                .as_slice(),
        ),
        (
            "ax-b02-wrong-region-join",
            include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b02-wrong-region-join.jcs")
                .as_slice(),
        ),
    ];

    let mut count = 0usize;
    let mut min_bytes = usize::MAX;
    let mut max_bytes = 0usize;
    for (_, ir) in cases {
        let document = check_canonical_document(ir, json_limits()).unwrap();
        let obligations = set(&document);
        for ob in obligations.obligations() {
            if !PROFILE.supports(ob.kind()) {
                continue;
            }
            let q = encode_query(
                PROFILE,
                &document,
                &obligations,
                ob.id(),
                &identity(),
                big_base.with_compact(big_compact),
            )
            .unwrap();
            count += 1;
            min_bytes = min_bytes.min(q.bytes().len());
            max_bytes = max_bytes.max(q.bytes().len());
        }
    }
    assert_eq!(count, 12);
    // 12 份原容量（capacity=100）查询均在 1.16 MiB – 2.68 MiB 之间（超过 1 MiB P4 硬限，不自动增限）。
    assert!(min_bytes > 1024 * 1024 && max_bytes < 3 * 1024 * 1024);
}

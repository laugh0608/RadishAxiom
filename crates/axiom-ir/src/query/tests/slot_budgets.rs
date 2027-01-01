//! 原容量回归。只编码和严格重建 P3，现有 P4-A 必须在配对检查处拒绝。
use super::*;
use crate::{
    offline_review_limits::PLAN,
    query::{
        CompactQueryResource as C, QueryResource as B, QueryStage::*, compact_budget::Meter,
        render_trace::measure,
    },
    solver::{
        SolverError, SolverProfile, SolverRequestInput, SolverToolIdentity, plan_solver_request,
    },
    surface,
};

const PROFILE: QueryProfile = QueryProfile::MapFilterV0_6;
const SELECT: &str = include_str!("../../../examples/rax/review/select.rax");
// 完整 P2 第 9、10、11 项。两项范围查询等长，必须分别绑定。
const TARGETS: [&str; 3] = [
    "sha256:8f2c5514a4b2dc272dbd03166c0355370e830e6b94a4711c765e2207195f9319",
    "sha256:94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c",
    "sha256:9e2547c0e102be72822fba60deaf6a537cacd73c6cf34833b8ae83cdc6007e89",
];
const BASE: [B; 6] = [
    B::InputSlots,
    B::ValueCells,
    B::ExpressionInstances,
    B::SlotComparisons,
    B::SmtNodes,
    B::OutputBytes,
];
const COMPACT: [C; 7] = [
    C::NormalizedNodes,
    C::NormalizedEdges,
    C::ScratchCells,
    C::WorkSteps,
    C::TemporaryBytes,
    C::IntegerDigits,
    C::DagDepth,
];

fn generator() -> GeneratorIdentity {
    GeneratorIdentity::new(&raw_digest(include_bytes!(
        "../../../examples/offline_review/main.rs"
    )))
    .unwrap()
}

fn plan_limits() -> QueryBudgets {
    PLAN.solver.query.with_compact(PLAN.compact)
}

fn exact_limits(q: &EncodedQuery) -> QueryBudgets {
    let u = q.usage();
    let c = q.compact_usage().unwrap();
    QueryLimits {
        ir_json: PLAN.solver.query.ir_json,
        max_input_slots: u.input_slots,
        max_value_cells: u.value_cells,
        max_expression_instances: u.expression_instances,
        max_slot_comparisons: u.slot_comparisons,
        max_smt_nodes: u.smt_nodes,
        max_output_bytes: u.output_bytes,
    }
    .with_compact(CompactQueryLimits {
        max_normalized_nodes: c.normalized_nodes,
        max_normalized_edges: c.normalized_edges,
        max_scratch_cells: c.scratch_cells,
        max_work_steps: c.work_steps,
        max_temporary_bytes: c.temporary_bytes,
        max_integer_digits: c.integer_digits,
        max_dag_depth: c.dag_depth,
    })
}

fn base_error(resource: B, id: &str) -> QueryError {
    QueryError::ResourceLimitAtStage {
        resource,
        obligation: id.to_owned(),
        stage: if resource == B::OutputBytes {
            Rendering
        } else {
            Construction
        },
    }
}

fn check_shortages(
    id: &str,
    exact: QueryBudgets,
    encode: impl Fn(QueryBudgets) -> Result<EncodedQuery>,
) {
    for zero in [false, true] {
        for resource in BASE {
            let mut lower = exact.base;
            let value = match resource {
                B::InputSlots => &mut lower.max_input_slots,
                B::ValueCells => &mut lower.max_value_cells,
                B::ExpressionInstances => &mut lower.max_expression_instances,
                B::SlotComparisons => &mut lower.max_slot_comparisons,
                B::SmtNodes => &mut lower.max_smt_nodes,
                B::OutputBytes => &mut lower.max_output_bytes,
            };
            *value = if zero {
                0
            } else {
                value.checked_sub(1).unwrap()
            };
            let result = encode(lower.with_compact(exact.compact.unwrap()));
            assert_eq!(result.err(), Some(base_error(resource, id)), "zero={zero}");
        }
        for resource in COMPACT {
            let mut lower = exact.compact.unwrap();
            let value = match resource {
                C::NormalizedNodes => &mut lower.max_normalized_nodes,
                C::NormalizedEdges => &mut lower.max_normalized_edges,
                C::ScratchCells => &mut lower.max_scratch_cells,
                C::WorkSteps => &mut lower.max_work_steps,
                C::TemporaryBytes => &mut lower.max_temporary_bytes,
                C::IntegerDigits => &mut lower.max_integer_digits,
                C::DagDepth => &mut lower.max_dag_depth,
            };
            *value = if zero {
                0
            } else {
                value.checked_sub(1).unwrap()
            };
            let stage = match resource {
                C::NormalizedNodes | C::NormalizedEdges => Normalization,
                C::IntegerDigits | C::DagDepth => Construction,
                _ if zero => Construction,
                _ => Rendering,
            };
            assert_eq!(
                encode(exact.base.with_compact(lower)).err(),
                Some(QueryError::CompactResourceLimit {
                    resource,
                    stage,
                    obligation: id.to_owned(),
                }),
                "zero={zero}"
            );
        }
    }
    let mut several = exact;
    several.base.max_input_slots = 0;
    several.base.max_output_bytes = 0;
    several.compact.as_mut().unwrap().max_work_steps = 0;
    assert_eq!(encode(several).err(), Some(base_error(B::InputSlots, id)));
    several.base.max_input_slots = exact.base.max_input_slots;
    several.compact.as_mut().unwrap().max_scratch_cells = 0;
    assert_eq!(
        encode(several).err(),
        Some(QueryError::CompactResourceLimit {
            resource: C::ScratchCells,
            stage: Construction,
            obligation: id.to_owned(),
        })
    );
}

#[test]
fn checked_arithmetic_never_wraps_or_commits_a_failed_charge() {
    for id in TARGETS {
        let mut base = Budget {
            limits: PLAN.solver.query,
            usage: QueryUsage::default(),
            obligation: id.to_owned(),
        };
        for resource in BASE {
            base.charge(resource, 1).unwrap();
            let before = base.usage;
            let error = base.charge(resource, usize::MAX).unwrap_err();
            assert_eq!(
                stage_resource_error(PROFILE, error),
                base_error(resource, id)
            );
            assert_eq!(base.usage, before);
        }
        let mut meter = Meter::new(PLAN.compact, id.to_owned());
        for stage in [Construction, Normalization, Rendering] {
            meter.stage = stage;
            for resource in COMPACT {
                let error = QueryError::CompactResourceLimit {
                    stage,
                    resource,
                    obligation: id.to_owned(),
                };
                assert_eq!(meter.add(usize::MAX, 1, resource).unwrap_err(), error);
                assert_eq!(meter.mul(usize::MAX, 2, resource).unwrap_err(), error);
                // 位数与深度只取最大值，其余五项还要经过累计加法。
                meter.charge(resource, 1).unwrap();
                let before = meter.usage;
                assert_eq!(meter.charge(resource, usize::MAX).unwrap_err(), error);
                assert_eq!(meter.usage, before);
            }
        }
    }
}

fn reject_old_requests(d: &CanonicalDocument, s: &ObligationSet, q: &EncodedQuery) {
    let tool = SolverToolIdentity::new(
        "macos-arm64",
        &format!("sha256:{}", "b".repeat(64)),
        &format!("sha256:{}", "c".repeat(64)),
    )
    .unwrap();
    for (solver, old, limits) in [
        (
            SolverProfile::Cvc5Query0_2ModelV0_1,
            QueryProfile::MapFilterV0_4,
            PLAN.solver.into(),
        ),
        (
            SolverProfile::Cvc5Query0_3ModelV0_1,
            QueryProfile::MapFilterV0_5,
            PLAN.solver.with_compact(PLAN.compact),
        ),
    ] {
        for query_profile in [PROFILE, old] {
            let input = SolverRequestInput {
                document: d,
                obligations: s,
                obligation_id: q.binding().obligation(),
                query_profile,
                query: q,
                generator: q.binding().generator(),
                tool: &tool,
            };
            let result = plan_solver_request(solver, input, limits);
            assert!(matches!(result, Err(SolverError::ProfileMismatch)));
        }
    }
}

#[test]
fn select_three_targets_rebuild_with_exact_limits_and_reject_each_shortage() {
    let p = surface::compile(SELECT).unwrap();
    let (d, s, g) = (p.document(), p.obligations(), generator());
    let rules = raw_digest(include_bytes!(
        "../../../../../docs/query/map-filter-query-v0.6.md"
    ));
    let mut first_range = None;
    for (index, id) in TARGETS.into_iter().enumerate() {
        assert_eq!(s.obligations()[8 + index].id(), id);
        let encode = |limits: QueryBudgets| encode_query(PROFILE, d, s, id, &g, limits);
        assert_eq!(
            encode(PLAN.solver.query.into()).err(),
            Some(QueryError::BudgetProfileMismatch)
        );
        let (result, trace) = measure(id, || encode(plan_limits()));
        let q = result.unwrap();
        let (legacy, before) = measure(id, || {
            encode_query(QueryProfile::MapFilterV0_5, d, s, id, &g, plan_limits())
        });
        if index == 1 {
            assert_eq!(legacy.err(), Some(base_error(B::OutputBytes, id)));
            assert_eq!(before.accepted, 1_048_528);
        } else {
            let old = legacy.unwrap();
            assert_eq!(old.bytes().len(), 557_363);
            assert!(matches!(
                check_query(PROFILE, old.bytes(), d, s, id, &g, plan_limits()),
                Err(QueryError::NonCanonicalQuery { .. })
            ));
        }
        // 逐项核对原 DAG 费用。20,000 对槽均计八步，另计准入、来源、位置及绑定。
        let mut expected = before.construction;
        expected.work_steps += 2 * 100 * 100 * 8 + [21_176, 20_783, 21_176][index];
        expected.scratch_cells += 370;
        assert_eq!(trace.construction, expected);
        assert_eq!(trace.raw, before.raw);
        let b = q.binding();
        assert!(b.matches_target(d, s, id));
        assert_eq!(b.generator(), &g);
        assert_eq!(b.encoding_profile(), "axiom-p3-map-filter-query-v0.6");
        assert_eq!(b.artifact_type(), "axiom-smtlib2-qf-uflia-query0.4");
        assert_eq!(b.solver_dialect(), "SMT-LIB-2.6/QF_UFLIA");
        assert_eq!(b.query_rules(), Some(rules.as_str()));
        assert_eq!(q.artifact_digest(), raw_digest(q.bytes()));
        assert_eq!(q.symbols().len(), 601);
        assert_eq!(q.bytes().len(), [306_624, 329_093, 306_624][index]);
        assert!(q.bytes().len() <= 1_048_576);
        assert_eq!(
            q.usage(),
            QueryUsage {
                input_slots: 100,
                value_cells: 72_661,
                expression_instances: 7_402,
                slot_comparisons: 24_950,
                smt_nodes: [617_096, 616_397, 617_096][index],
                output_bytes: q.bytes().len(),
            }
        );
        let c = q.compact_usage().unwrap();
        assert_eq!(c.normalized_nodes, [41_566, 41_366, 41_566][index]);
        assert_eq!(c.normalized_edges, [78_660, 78_261, 78_660][index]);
        assert_eq!(c.scratch_cells, [2_392_182, 2_390_826, 2_392_182][index]);
        assert_eq!(c.work_steps, [16_940_681, 17_072_880, 16_940_785][index]);
        assert_eq!(c.temporary_bytes, [1_417_375, 1_483_557, 1_417_375][index]);
        assert_eq!(c.integer_digits, 3);
        assert_eq!(c.dag_depth, [116, 118, 116][index]);
        let exact = exact_limits(&q);
        let rebuild = |bytes: &[u8]| check_query(PROFILE, bytes, d, s, id, &g, exact);
        assert!(rebuild(q.bytes()).unwrap() == q);
        let mut changed = q.bytes().to_vec();
        let offset = changed.len() - 2;
        changed[offset] ^= 1;
        assert_eq!(
            rebuild(&changed).err(),
            Some(QueryError::NonCanonicalQuery { offset })
        );
        if index == 0 {
            first_range = Some(q.bytes().to_vec());
        } else if index == 2 {
            let other = first_range.as_ref().unwrap();
            let offset = q
                .bytes()
                .iter()
                .zip(other)
                .position(|(a, b)| a != b)
                .unwrap();
            assert_eq!(
                rebuild(other).err(),
                Some(QueryError::NonCanonicalQuery { offset })
            );
        }
        reject_old_requests(d, s, &q);
        check_shortages(id, exact, encode);
    }
}

fn regular_targets(s: &ObligationSet) -> impl Iterator<Item = &str> {
    s.obligations()
        .iter()
        .filter(|o| {
            !matches!(
                o.kind(),
                ObligationKind::IrStructure
                    | ObligationKind::EffectEmpty
                    | ObligationKind::FieldOrigin
            )
        })
        .map(|o| o.id())
        .filter(|id| !TARGETS.contains(id))
}

#[test]
fn select_eight_regular_targets_keep_bytes_and_symbols_but_change_binding() {
    let p = surface::compile(SELECT).unwrap();
    let (d, s, g) = (p.document(), p.obligations(), generator());
    assert_eq!(s.obligations().len(), 16);
    let mut count = 0;
    for id in regular_targets(s) {
        let encode = |profile| encode_query(profile, d, s, id, &g, plan_limits()).unwrap();
        let old = encode(QueryProfile::MapFilterV0_5);
        let q = encode(PROFILE);
        assert_eq!(q.artifact_digest(), old.artifact_digest());
        assert!(q.bytes() == old.bytes());
        assert!(q.symbols() == old.symbols());
        assert_eq!(q.usage(), old.usage());
        assert!(q.compact_usage().unwrap().work_steps > old.compact_usage().unwrap().work_steps);
        assert_ne!(q.binding().query_rules(), old.binding().query_rules());
        assert_eq!(q.binding().artifact_type(), QUERY_SLOT_ARTIFACT);
        reject_old_requests(d, s, &q);
        count += 1;
    }
    assert_eq!(count, 8);
}

#[test]
fn ax_b01_original_capacity_matches_all_frozen_regular_queries() {
    let measurements = include_str!(
        "../../../../../docs/query/compact-query-production-validation/ax-measurements.tsv"
    );
    let g = generator();
    for name in [
        "ax-b01-correct",
        "ax-b01-wrong-add",
        "ax-b01-wrong-drop-zero",
    ] {
        let path = format!("crates/axiom-ir/tests/fixtures/v0.2/migrated/{name}.jcs");
        let ir = std::fs::read(root().join(path)).unwrap();
        let d = check_canonical_document(&ir, PLAN.obligations.ir_json).unwrap();
        let s = generate_obligations(&d, ObligationProfile::VerificationV0_2, PLAN.obligations)
            .unwrap();
        let mut expected = measurements
            .lines()
            .map(|line| line.split('\t').collect::<Vec<_>>())
            .filter(|cols| cols[0] == name);
        let mut count = 0;
        for id in regular_targets(&s) {
            let q = encode_query(PROFILE, &d, &s, id, &g, plan_limits()).unwrap();
            let cols = expected.next().unwrap();
            let number = |index: usize| cols[index].parse::<usize>().unwrap();
            assert_eq!(q.binding().ir_artifact(), cols[2]);
            assert_eq!(q.binding().obligation_set_artifact(), cols[3]);
            assert_eq!(q.binding().obligation(), cols[7]);
            assert_eq!(q.binding().artifact_type(), QUERY_SLOT_ARTIFACT);
            assert_eq!(q.artifact_digest(), cols[9]);
            assert_eq!(q.bytes().len(), number(10));
            assert_eq!(q.symbols().len(), number(13));
            // export_query_compaction_inputs 写出的符号文件含一个末尾换行。
            let mut exported = symbols(&q);
            exported.push(b'\n');
            assert_eq!(raw_digest(&exported), cols[14]);
            assert_eq!(
                q.usage(),
                QueryUsage {
                    input_slots: number(16),
                    value_cells: number(17),
                    expression_instances: number(18),
                    slot_comparisons: number(19),
                    smt_nodes: number(20),
                    output_bytes: number(21),
                }
            );
            let c = q.compact_usage().unwrap();
            assert_eq!(c.normalized_nodes, number(28));
            assert_eq!(c.normalized_edges, number(29));
            assert!(c.work_steps > number(31));
            assert_eq!(c.integer_digits, number(33));
            assert_eq!(c.dag_depth, number(34));
            count += 1;
        }
        assert_eq!(count, 9);
        assert!(expected.next().is_none());
    }
}

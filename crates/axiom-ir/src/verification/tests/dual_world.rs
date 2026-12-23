use super::*;
use crate::{
    query::{QueryError, QueryProfile, encode_query},
    replay::{
        NoninterferenceReplayInput, NoninterferenceReplayOutcome, NoninterferenceReplayProfile,
        ReductionError, ReplayOutcome, ReplayProfile, reduce_noninterference_witness,
        tests::noninterference_dir,
    },
    solver::{
        SolverError, SolverResource, SolverStage, SolverToolIdentity,
        tests::verification::plan_limits,
    },
};
fn synthetic_tool() -> SolverToolIdentity {
    SolverToolIdentity::new(
        "linux-arm64",
        &format!("sha256:{}", "b".repeat(64)),
        &format!("sha256:{}", "c".repeat(64)),
    )
    .unwrap()
}

fn dual_limits() -> DualWorldPreviewLimits {
    let p = plan_limits();
    DualWorldPreviewLimits {
        obligations: p.obligations,
        effects: p.effects,
        origins: p.origins,
        replay: replay_limits(),
        solver: p.solver,
        compact: p.compact,
        max_total_artifact_bytes: 64_000_000,
    }
}

#[test]
fn ax_b04_original_capacity_local_dual_preview_and_stdin_size_audit() {
    let dir = noninterference_dir();
    let left = std::fs::read(dir.join("ax-b04-correct-base-boundary.left.world.jcs")).unwrap();
    let right = std::fs::read(dir.join("ax-b04-correct-base-boundary.right.world.jcs")).unwrap();
    let g = generator();
    let t = synthetic_tool();

    const STDIN_MIB: usize = 1024 * 1024;
    let cases = [
        (
            "ax-b04-correct",
            include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b04-correct.jcs").as_slice(),
            10usize,
            4usize,
            NoninterferenceReplayOutcome::TargetNotViolated,
            ReplayOutcome::TargetNotViolated,
            ReplayOutcome::TargetNotViolated,
        ),
        (
            "ax-b04-wrong-sensitive-filter",
            include_bytes!(
                "../../../tests/fixtures/v0.2/migrated/ax-b04-wrong-sensitive-filter.jcs"
            )
            .as_slice(),
            13usize,
            7usize,
            NoninterferenceReplayOutcome::TargetViolated,
            ReplayOutcome::TargetViolated,
            ReplayOutcome::TargetViolated,
        ),
        (
            "ax-b04-wrong-sensitive-priority",
            include_bytes!(
                "../../../tests/fixtures/v0.2/migrated/ax-b04-wrong-sensitive-priority.jcs"
            )
            .as_slice(),
            10usize,
            4usize,
            NoninterferenceReplayOutcome::TargetViolated,
            ReplayOutcome::TargetNotViolated,
            ReplayOutcome::TargetViolated,
        ),
    ];

    let mut total_single_world = 0usize;
    let mut under_1mib = 0usize;
    let mut over_1mib = 0usize;

    for (
        name,
        ir,
        expected_total,
        expected_single,
        expected_ni,
        expected_guarantee_left,
        expected_guarantee_right,
    ) in cases
    {
        // 1. 原单世界 plan_compact_verification 仍须严格失败关闭，不静默跳过 noninterference。
        assert!(matches!(
            plan_compact_verification(ir, &g, &t, plan_limits()),
            Err(PlanError::Query {
                source: QueryError::UnsupportedKind(ObligationKind::Noninterference),
                ..
            })
        ));

        // 2. tool = None 时，原容量（capacity=100）AX-B04 全部 10/13/10 项义务完成本机双世界预览。
        let preview = preview_dual_world_verification(
            ir,
            &left,
            &right,
            ReplayProfile::MapFilterV0_1,
            &g,
            None,
            dual_limits(),
        )
        .unwrap();
        assert_eq!(preview.steps().len(), expected_total, "{name}");
        assert_eq!(preview.single_world_requests().count(), 0, "{name}");
        assert_eq!(preview.noninterference_checks().count(), 1, "{name}");
        assert_eq!(
            preview
                .noninterference_checks()
                .next()
                .unwrap()
                .1
                .replay
                .outcome(),
            expected_ni,
            "{name}"
        );

        let mut single_count = 0usize;
        for (target, step) in preview.steps() {
            if let DualWorldStep::SingleWorld(check) = step {
                single_count += 1;
                total_single_world += 1;
                if target.kind() == ObligationKind::ContractGuarantee {
                    assert_eq!(
                        check.left_replay.observation.outcome(),
                        expected_guarantee_left,
                        "{name} left guarantee"
                    );
                    assert_eq!(
                        check.right_replay.observation.outcome(),
                        expected_guarantee_right,
                        "{name} right guarantee"
                    );
                }
                // 逐项实测原容量（capacity=100）query v0.5 实际字节数（仅用于测量审计，不放宽生产门槛）。
                let mut measure_budgets = plan_limits().solver.query;
                measure_budgets.max_output_bytes = 32_000_000;
                measure_budgets.max_smt_nodes = 10_000_000;
                let measure_compact = plan_limits().compact;
                let q = encode_query(
                    QueryProfile::MapFilterV0_5,
                    preview.document(),
                    preview.obligations(),
                    target.id(),
                    &g,
                    measure_budgets.with_compact(measure_compact),
                )
                .unwrap();
                let bytes = q.bytes().len();
                if bytes <= STDIN_MIB {
                    under_1mib += 1;
                } else {
                    over_1mib += 1;
                }
            }
        }
        assert_eq!(single_count, expected_single, "{name}");

        // 3. 在现行 1 MiB StdinBytes 硬限下请求 tool = Some(t)，AX-B04 原容量（capacity=100）
        //    因二次展开超出 1 MiB 必须失败关闭，绝不自动放宽门槛。
        let err = preview_dual_world_verification(
            ir,
            &left,
            &right,
            ReplayProfile::MapFilterV0_1,
            &g,
            Some(&t),
            dual_limits(),
        )
        .err();
        assert!(
            matches!(
                err,
                Some(DualWorldPreviewError::Preparation(PlanError::Request {
                    source: SolverError::ResourceLimit {
                        stage: SolverStage::Request,
                        resource: SolverResource::StdinBytes,
                    },
                    ..
                }))
            ),
            "{name}: expected fail-closed StdinBytes limit, got {err:?}"
        );

        let summary = preview.to_string();
        assert!(summary.contains("缺少双世界 P3 SMT 编码与实际后端结果"));
    }

    assert_eq!(total_single_world, 15);
    assert_eq!(under_1mib, 12);
    assert_eq!(over_1mib, 3);
}

#[test]
fn dual_world_preview_with_tool_plans_single_world_compact_requests_and_replays_noninterference() {
    let dir = noninterference_dir();
    let ir = std::fs::read(dir.join("pair-nested-sensitive-holds.ir.jcs")).unwrap();
    let left = std::fs::read(dir.join("pair-nested-sensitive-holds.left.world.jcs")).unwrap();
    let right = std::fs::read(dir.join("pair-nested-sensitive-holds.right.world.jcs")).unwrap();
    let g = generator();
    let t = synthetic_tool();

    // 在满足 1 MiB 门槛的 map + noninterference 程序上，tool = Some(&t) 为全部单世界目标生成
    // query v0.5 / P4-A v0.2 请求，同时显式保留 noninterference 为仅双世界重放（无 P3 请求）。
    let preview = preview_dual_world_verification(
        &ir,
        &left,
        &right,
        ReplayProfile::MapFilterV0_1,
        &g,
        Some(&t),
        dual_limits(),
    )
    .unwrap();
    assert_eq!(preview.single_world_requests().count(), 3);
    assert_eq!(preview.noninterference_checks().count(), 1);
    assert_eq!(
        preview
            .noninterference_checks()
            .next()
            .unwrap()
            .1
            .replay
            .outcome(),
        NoninterferenceReplayOutcome::TargetNotViolated
    );
    let summary = preview.to_string();
    assert!(summary.contains("已准备 3 份 query v0.5 请求"));
    assert!(summary.contains("缺少双世界 P3 SMT 编码与实际后端结果"));
}

#[test]
fn dual_world_preview_handles_group_without_tool_and_fails_closed_when_tool_requested() {
    let dir = noninterference_dir();
    let ir = std::fs::read(dir.join("pair-group-sensitive-count-leak.ir.jcs")).unwrap();
    let left = std::fs::read(dir.join("pair-group-sensitive-count-leak.left.world.jcs")).unwrap();
    let right = std::fs::read(dir.join("pair-group-sensitive-count-leak.right.world.jcs")).unwrap();
    let g = generator();
    let t = synthetic_tool();

    // tool = None + ReplayProfile::MapFilterJoinGroupV0_3：无 SMT 请求，但全部单/双世界重放成功。
    let preview = preview_dual_world_verification(
        &ir,
        &left,
        &right,
        ReplayProfile::MapFilterJoinGroupV0_3,
        &g,
        None,
        dual_limits(),
    )
    .unwrap();
    assert_eq!(preview.single_world_requests().count(), 0);
    assert_eq!(preview.noninterference_checks().count(), 1);
    assert_eq!(
        preview
            .noninterference_checks()
            .next()
            .unwrap()
            .1
            .replay
            .outcome(),
        NoninterferenceReplayOutcome::TargetViolated
    );

    // tool = Some(tool) 时，遇到 group（query v0.5 不支持）必须整批失败关闭。
    let err = preview_dual_world_verification(
        &ir,
        &left,
        &right,
        ReplayProfile::MapFilterJoinGroupV0_3,
        &g,
        Some(&t),
        dual_limits(),
    )
    .err();
    assert!(matches!(
        err,
        Some(DualWorldPreviewError::Preparation(PlanError::Query {
            source: QueryError::UnsupportedFeature { .. } | QueryError::UnsupportedKind(_),
            ..
        }))
    ));
}

#[test]
fn dual_world_preview_enforces_world_and_total_artifact_byte_limits() {
    let dir = noninterference_dir();
    let left = std::fs::read(dir.join("ax-b04-correct-base-boundary.left.world.jcs")).unwrap();
    let right = std::fs::read(dir.join("ax-b04-correct-base-boundary.right.world.jcs")).unwrap();
    let ir = include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b04-correct.jcs");
    let g = generator();

    let mut small_world = dual_limits();
    small_world.replay.world_bytes = left.len() - 1;
    assert!(matches!(
        preview_dual_world_verification(
            ir,
            &left,
            &right,
            ReplayProfile::MapFilterV0_1,
            &g,
            None,
            small_world
        ),
        Err(DualWorldPreviewError::WorldLimit { side: "left", .. })
    ));

    let baseline = preview_dual_world_verification(
        ir,
        &left,
        &right,
        ReplayProfile::MapFilterV0_1,
        &g,
        None,
        dual_limits(),
    )
    .unwrap();
    let mut exact = dual_limits();
    exact.max_total_artifact_bytes = baseline.total_artifact_bytes();
    preview_dual_world_verification(
        ir,
        &left,
        &right,
        ReplayProfile::MapFilterV0_1,
        &g,
        None,
        exact,
    )
    .unwrap();
    exact.max_total_artifact_bytes -= 1;
    assert!(matches!(
        preview_dual_world_verification(
            ir,
            &left,
            &right,
            ReplayProfile::MapFilterV0_1,
            &g,
            None,
            exact
        ),
        Err(DualWorldPreviewError::Preparation(
            PlanError::ArtifactLimit { .. }
        ))
    ));
}

#[test]
fn pair_report_binds_ordered_inputs_and_counts_all_observations() {
    let dir = noninterference_dir();
    let read = |part| {
        std::fs::read(dir.join(format!(
            "ax-b04-wrong-sensitive-priority-base-boundary.{part}.jcs"
        )))
        .unwrap()
    };
    let (ir, left, right) = (read("ir"), read("left.world"), read("right.world"));
    let g = generator();
    let mut config = dual_limits();
    config.replay.world_bytes = left.len() + right.len();
    let preview = preview_dual_world_verification(
        &ir,
        &left,
        &right,
        ReplayProfile::MapFilterJoinGroupV0_3,
        &g,
        None,
        config,
    )
    .unwrap();
    let (target, original) = preview.noninterference_checks().next().unwrap();
    let pair = NoninterferenceReplayInput {
        document: preview.document(),
        obligations: preview.obligations(),
        obligation_id: target.id(),
        generator: &g,
        world_left: &left,
        world_right: &right,
    };
    let profile = NoninterferenceReplayProfile::PairV0_1;
    let mut budget = ReductionLimits {
        replay: config.replay,
        max_attempts: 2,
        max_candidate_bytes: 1_000_000,
    };
    let pass = reduce_noninterference_witness(profile, pair, budget).unwrap();
    assert_eq!(pass.attempts, 2);
    budget.max_candidate_bytes = pass.candidate_bytes;
    let reduced = pass.reduced.unwrap();
    let singles: usize = preview
        .steps()
        .map(|(_, step)| match step {
            DualWorldStep::SingleWorld(check) => {
                check.left_replay.observation.canonical_bytes().len()
                    + check.right_replay.observation.canonical_bytes().len()
            }
            _ => 0,
        })
        .sum();
    let total = ir.len()
        + pair.obligations.canonical_bytes().len()
        + left.len()
        + right.len()
        + original.replay.canonical_bytes().len()
        + singles
        + reduced.world_left.len()
        + reduced.world_right.len()
        + reduced.observation.canonical_bytes().len();
    let show = |input, limits, bytes, output| {
        explain_pair_replay(profile, input, limits, true, bytes, output)
    };
    let report = show(pair, budget, total, 64_000).unwrap();
    assert!(report.contains(original.replay.artifact_digest()));
    assert!(report.contains(reduced.observation.artifact_digest()));
    assert_eq!(show(pair, budget, total, report.len()).unwrap(), report);
    assert!(matches!(
        show(pair, budget, total, report.len() - 1),
        Err(ExplanationError::OutputLimit)
    ));
    assert!(matches!(
        show(pair, budget, total - 1, 64_000),
        Err(ExplanationError::DualWorld(
            DualWorldPreviewError::Preparation(PlanError::ArtifactLimit {
                obligation: Some(_)
            })
        ))
    ));
    let mut small = budget;
    small.replay.world_bytes -= 1;
    assert!(matches!(
        show(pair, small, total, 64_000),
        Err(ExplanationError::Reduction {
            source: ReductionError::Original(ReplayError::ResourceLimit {
                resource: ReplayResource::WorldBytes,
                ..
            }),
            ..
        })
    ));
    let mut small = budget;
    small.max_candidate_bytes -= 1;
    assert!(matches!(
        show(pair, small, total, 64_000),
        Err(ExplanationError::Reduction {
            source: ReductionError::CandidateBytesLimit { attempt: 2 },
            ..
        })
    ));
    let mut small = budget;
    small.max_attempts -= 1;
    assert!(matches!(
        show(pair, small, total, 64_000),
        Err(ExplanationError::Reduction {
            source: ReductionError::AttemptLimit { completed: 1 },
            ..
        })
    ));

    let other = check_canonical_document(
        include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b04-correct.jcs"),
        config.obligations.ir_json,
    )
    .unwrap();
    assert!(matches!(
        show(
            NoninterferenceReplayInput {
                document: &other,
                ..pair
            },
            budget,
            total,
            64_000
        ),
        Err(ExplanationError::Reduction {
            source: ReductionError::Original(ReplayError::BindingMismatch),
            ..
        })
    ));
    let swapped = NoninterferenceReplayInput {
        world_left: &right,
        world_right: &left,
        ..pair
    };
    let reversed = show(swapped, budget, config.max_total_artifact_bytes, 64_000).unwrap();
    assert!(!reversed.contains(original.replay.artifact_digest()));
    assert!(!reversed.contains(reduced.observation.artifact_digest()));
}

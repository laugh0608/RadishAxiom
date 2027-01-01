use super::*;
use crate::{
    obligations::raw_digest,
    replay::{
        ReductionLimits, ReplayError, ReplayInput, ReplayOutcome, ReplayProfile, ReplayResource,
        ReplayStage, ReplayWorldInput, RowDiagnosis, RowIssue, check_target_replay, reduce_witness,
        tests::{generator, guarantee, hand, limits as replay_limits},
    },
    solver::tests::verification::{plan_limits, prepare},
};

mod batch;
mod dual_world;
mod explanation;
mod labels;
mod slot_export;
mod slot_plan;
mod stock;

const AX_B01: [&str; 3] = [
    "ax-b01-correct",
    "ax-b01-wrong-add",
    "ax-b01-wrong-drop-zero",
];

pub(crate) fn limits() -> PreviewLimits {
    let l = plan_limits();
    PreviewLimits {
        obligations: l.obligations,
        effects: l.effects,
        origins: l.origins,
        replay: replay_limits(),
        max_total_artifact_bytes: l.max_total_artifact_bytes,
    }
}

// 仅供测试报告逐行展示固定的单表合成输入，读取预算与直接重放一致。
fn hand_table(bytes: &[u8], interface: &str) -> crate::json::Value {
    use crate::{json, replay::text};
    let limits = replay_limits();
    let json::Value::Array(mut tables) = json::parse(
        bytes,
        json::JsonLimits {
            max_input_bytes: limits.world_bytes,
            max_values: limits.world_nodes,
            max_nesting: limits.world_depth,
        },
    )
    .unwrap() else {
        panic!("expected an input table list")
    };
    assert_eq!(tables.len(), 1);
    let table = tables.pop().unwrap();
    assert_eq!(text(&table, "interface"), interface);
    table
}

#[test]
fn ax_b01_preview_covers_the_complete_set_without_requests() {
    let g = generator();
    for name in AX_B01 {
        let (d, s, w) = hand(name);
        let preview = preview_verification(d.canonical_bytes(), &w, &g, None, limits()).unwrap();
        assert_eq!(preview.document().canonical_bytes(), d.canonical_bytes());
        assert_eq!(preview.obligations().canonical_bytes(), s.canonical_bytes());
        assert_eq!(preview.world_bytes(), w);
        assert_eq!(preview.world_digest(), raw_digest(&w));
        assert_eq!(preview.steps().len(), 13);
        assert!(
            preview
                .steps()
                .map(|(o, _)| o.id())
                .eq(s.obligations().iter().map(Obligation::id))
        );
        assert!(preview.step("missing").is_none());
        assert_eq!(preview.pending_targets().count(), 9);
        let mut counts = [0; 3];
        let mut violations = Vec::new();
        for (target, step) in preview.steps() {
            let (found, entry) = preview.step(target.id()).unwrap();
            assert!(std::ptr::eq(found, target) && std::ptr::eq(entry, step));
            match step {
                PreviewStep::IrStructure => {
                    assert_eq!(target.kind(), ObligationKind::IrStructure);
                    counts[0] += 1;
                }
                PreviewStep::EmptyEffects(record) => {
                    crate::effects::check_empty_effects(
                        EffectProfile::CoreV0_1,
                        record.canonical_bytes(),
                        &d,
                        &s,
                        target.id(),
                        &g,
                        limits().effects,
                    )
                    .unwrap();
                    counts[1] += 1;
                }
                PreviewStep::FieldOrigin(record) => {
                    crate::origins::check_field_origin(
                        OriginProfile::CoreFieldOriginV0_1,
                        record.canonical_bytes(),
                        &d,
                        &s,
                        target.id(),
                        &g,
                        limits().origins,
                    )
                    .unwrap();
                    counts[2] += 1;
                }
                PreviewStep::Solve(pending) => {
                    assert!(pending.request.is_none());
                    let replay = &pending.replay;
                    check_target_replay(
                        replay.observation.canonical_bytes(),
                        ReplayProfile::MapFilterV0_1,
                        ReplayInput {
                            document: &d,
                            obligations: &s,
                            obligation_id: target.id(),
                            generator: &g,
                            world: ReplayWorldInput::Provided(&w),
                        },
                        replay_limits(),
                    )
                    .unwrap();
                    if replay.observation.outcome() == ReplayOutcome::TargetViolated {
                        violations.push(target.id());
                        let RowDiagnosis::Explained(row) = &replay.diagnosis else {
                            panic!()
                        };
                        assert_eq!(row.obligation, target.id());
                        assert_eq!(row.key, "a");
                        match (&row.issue, name) {
                            (
                                RowIssue::ValueMismatch {
                                    expected, actual, ..
                                },
                                "ax-b01-wrong-add",
                            ) => assert_eq!((expected.as_str(), actual.as_str()), ("0", "20")),
                            (RowIssue::MissingRow, "ax-b01-wrong-drop-zero") => {}
                            _ => panic!("wrong diagnosis"),
                        }
                    } else {
                        assert_eq!(
                            replay.observation.outcome(),
                            ReplayOutcome::TargetNotViolated
                        );
                        assert_eq!(replay.diagnosis, RowDiagnosis::NotApplicable);
                    }
                }
            }
        }
        assert_eq!(counts, [1, 1, 2]);
        if name == "ax-b01-correct" {
            assert!(violations.is_empty());
        } else {
            assert_eq!(violations, [guarantee(&s)]);
        }
        let listing = preview.to_string();
        assert!(listing.contains("13 项义务，4 项结构材料，9 项缺少实际后端结果"));
        assert_eq!(listing.matches("，缺少实际后端结果").count(), 9);
        assert!(!listing.contains("已有请求"));
        eprintln!("{name}\n{listing}");
    }
}

#[test]
fn reduced_inputs_keep_the_same_target_and_distinct_observations() {
    let g = generator();
    for name in ["ax-b01-wrong-add", "ax-b01-wrong-drop-zero"] {
        let (d, s, w) = hand(name);
        let id = guarantee(&s);
        let original = preview_verification(d.canonical_bytes(), &w, &g, None, limits()).unwrap();
        let reduction = reduce_witness(
            ReplayProfile::MapFilterV0_1,
            ReplayInput {
                document: original.document(),
                obligations: original.obligations(),
                obligation_id: id,
                generator: &g,
                world: ReplayWorldInput::Provided(original.world_bytes()),
            },
            ReductionLimits {
                replay: replay_limits(),
                max_attempts: 3,
                max_candidate_bytes: 32_000,
            },
        )
        .unwrap();
        let reduced = reduction.reduced.unwrap();
        let smaller =
            preview_verification(d.canonical_bytes(), &reduced.world, &g, None, limits()).unwrap();
        assert_ne!(smaller.world_digest(), original.world_digest());
        assert_eq!(smaller.pending_targets().count(), 9);
        let (_, PreviewStep::Solve(before)) = original.step(id).unwrap() else {
            panic!()
        };
        let (_, PreviewStep::Solve(after)) = smaller.step(id).unwrap() else {
            panic!()
        };
        let report = smaller.explain(64_000).unwrap();
        assert!(report.contains(smaller.world_digest()) && report.contains(id));
        assert!(!report.contains(original.world_digest()));
        assert!(report.contains(after.replay.observation.artifact_digest()));
        assert!(!report.contains(before.replay.observation.artifact_digest()));
        assert!(report.contains(r#""order_id" = "a""#));
        assert_eq!(before.replay.diagnosis, after.replay.diagnosis);
        assert_ne!(
            before.replay.observation.artifact_digest(),
            after.replay.observation.artifact_digest()
        );
        assert_eq!(
            after.replay.observation.canonical_bytes(),
            reduced.replay.observation.canonical_bytes()
        );
        assert!(
            smaller
                .pending_targets()
                .filter(|(o, _)| o.kind() == ObligationKind::RowCoverage)
                .all(|(_, p)| p.replay.observation.outcome() == ReplayOutcome::TargetNotViolated)
        );
    }
}

#[test]
fn adding_a_plan_only_attaches_the_corresponding_requests() {
    let g = generator();
    for name in AX_B01 {
        let (d, _, w) = hand(name);
        let ir = d.canonical_bytes();
        let plan = prepare(ir);
        let direct = preview_verification(ir, &w, &g, None, limits()).unwrap();
        let attached = preview_verification(ir, &w, &g, Some(&plan), limits()).unwrap();
        assert_eq!(
            direct.total_artifact_bytes(),
            attached.total_artifact_bytes()
        );
        assert_eq!(attached.pending_targets().count(), 9);
        assert_eq!(plan.requests().count(), 9);
        let report = attached.explain(64_000).unwrap();
        assert_eq!(report.matches("待执行 ").count(), 9);
        assert!(report.contains("9 项缺少实际后端结果"));
        assert!(report.contains("独立规则或证书验证 0/12"));
        for ((o, pending), req) in attached.pending_targets().zip(plan.requests()) {
            assert!(std::ptr::eq(pending.request.unwrap(), req));
            assert!(report.contains(req.artifact_digest()));
            assert!(report.contains(req.query().artifact_digest()));
            assert_eq!(req.query().binding().obligation(), o.id());
            let (_, PreviewStep::Solve(unplanned)) = direct.step(o.id()).unwrap() else {
                panic!()
            };
            assert_eq!(
                pending.replay.observation.canonical_bytes(),
                unplanned.replay.observation.canonical_bytes()
            );
            assert_eq!(pending.replay.diagnosis, unplanned.replay.diagnosis);
        }
        assert_eq!(attached.to_string().matches("，已有请求").count(), 9);
        let other = GeneratorIdentity::new(&format!("sha256:{}", "d".repeat(64))).unwrap();
        assert!(matches!(
            preview_verification(ir, &w, &other, Some(&plan), limits()),
            Err(PreviewError::StepMismatch { .. })
        ));
    }
}

#[test]
fn plan_count_and_order_are_checked_before_exposing_any_rows() {
    let g = generator();
    let (d, s, w) = hand("ax-b01-correct");
    let ir = d.canonical_bytes();
    let mut plan = prepare(ir);
    // 仅在模块内部破坏只读计划的不变量。外部调用方没有可写的步骤入口。
    let failure = |p: &VerificationPlan| {
        preview_verification(ir, &w, &g, Some(p), limits())
            .err()
            .unwrap()
    };
    let last = plan.steps.pop().unwrap();
    assert_eq!(
        failure(&plan),
        PreviewError::StepCount {
            expected: 13,
            actual: 12
        }
    );
    plan.steps.push(last);
    plan.steps.push(VerificationStep::IrStructure);
    assert_eq!(
        failure(&plan),
        PreviewError::StepCount {
            expected: 13,
            actual: 14
        }
    );
    plan.steps.pop();
    let mismatch = |index: usize| PreviewError::StepMismatch {
        index,
        obligation: s.obligations()[index].id().to_owned(),
    };
    let mut origins = vec![];
    let mut requests = vec![];
    for (i, step) in plan.steps.iter().enumerate() {
        match step {
            VerificationStep::FieldOrigin(_) => origins.push(i),
            VerificationStep::Solve(_) => requests.push(i),
            _ => {}
        }
    }
    for pair in [&origins, &requests] {
        let (a, b) = (pair[0], pair[1]);
        plan.steps.swap(a, b);
        assert_eq!(failure(&plan), mismatch(a));
        plan.steps.swap(a, b);
    }
    // 数量和步骤类别均不变，分别重复同一个目标的推导和请求。
    let mut donor = prepare(ir);
    for pair in [&origins, &requests] {
        let (a, b) = (pair[0], pair[1]);
        std::mem::swap(&mut plan.steps[b], &mut donor.steps[a]);
        assert_eq!(failure(&plan), mismatch(b));
        std::mem::swap(&mut plan.steps[b], &mut donor.steps[a]);
    }
    plan.steps[requests[0]] = VerificationStep::IrStructure;
    assert_eq!(failure(&plan), mismatch(requests[0]));
}

#[test]
fn equal_query_bytes_cannot_substitute_for_the_right_candidate() {
    let g = generator();
    let (d, s, w) = hand("ax-b01-correct");
    let (other, _, _) = hand("ax-b01-wrong-add");
    let ir = d.canonical_bytes();
    let mut plan = prepare(ir);
    let mut foreign = prepare(other.canonical_bytes());
    let failure = |p: &VerificationPlan| {
        preview_verification(ir, &w, &g, Some(p), limits())
            .err()
            .unwrap()
    };
    assert_eq!(failure(&foreign), PreviewError::PlanBindingMismatch);
    std::mem::swap(&mut plan.obligations, &mut foreign.obligations);
    assert_eq!(failure(&plan), PreviewError::PlanBindingMismatch);
    std::mem::swap(&mut plan.obligations, &mut foreign.obligations);
    let mut shared = 0;
    for index in 0..plan.steps.len() {
        let step = &plan.steps[index];
        let other_index = foreign.steps.iter().position(|other| match (step, other) {
            (VerificationStep::Solve(a), VerificationStep::Solve(b)) => {
                a.stdin_bytes() == b.stdin_bytes()
            }
            (VerificationStep::EmptyEffects(_), VerificationStep::EmptyEffects(_))
            | (VerificationStep::FieldOrigin(_), VerificationStep::FieldOrigin(_)) => true,
            _ => false,
        });
        let Some(j) = other_index else { continue };
        if matches!(step, VerificationStep::Solve(_)) {
            shared += 1;
        }
        std::mem::swap(&mut plan.steps[index], &mut foreign.steps[j]);
        assert_eq!(
            failure(&plan),
            PreviewError::StepMismatch {
                index,
                obligation: s.obligations()[index].id().to_owned()
            }
        );
        std::mem::swap(&mut plan.steps[index], &mut foreign.steps[j]);
    }
    assert_eq!(shared, 3);
}

#[test]
fn rejection_retains_the_actual_reason_without_creating_a_success() {
    let g = generator();
    let (d, _, w) = hand("ax-b01-wrong-add");
    let (pre, _, missing) = hand("foreign-key-0");
    let duplicate =
        std::str::from_utf8(&w)
            .unwrap()
            .replacen(r#""value":"b""#, r#""value":"a""#, 1);
    for (doc, world, expected) in [
        (&d, duplicate.as_bytes(), ReplayOutcome::InputRejected),
        (&pre, missing.as_slice(), ReplayOutcome::PreRejected),
    ] {
        let p = preview_verification(doc.canonical_bytes(), world, &g, None, limits()).unwrap();
        let report = p.explain(64_000).unwrap();
        assert!(!report.contains("本次输入未违反目标"));
        assert!(p.pending_targets().next().is_some());
        for (_, pending) in p.pending_targets() {
            assert_eq!(pending.replay.observation.outcome(), expected);
            assert_eq!(pending.replay.diagnosis, RowDiagnosis::NotApplicable);
            assert!(pending.request.is_none());
        }
    }
    assert!(matches!(
        preview_verification(d.canonical_bytes(), b"bad", &g, None, limits()),
        Err(PreviewError::Replay {
            source: ReplayError::WorldFormat { .. },
            ..
        })
    ));
    assert!(matches!(
        preview_verification(
            &[d.canonical_bytes(), b" "].concat(),
            &w,
            &g,
            None,
            limits()
        ),
        Err(PreviewError::Preparation(PlanError::Ir(
            DocumentError::NonCanonical { .. }
        )))
    ));
    let unsupported = include_bytes!("../../tests/fixtures/v0.2/migrated/ax-b03-correct.jcs");
    assert!(matches!(
        preview_verification(unsupported, b"[]", &g, None, limits()),
        Err(PreviewError::Replay {
            source: ReplayError::UnsupportedFeature { .. } | ReplayError::UnsupportedKind(_),
            ..
        })
    ));
}

#[test]
fn preview_limits_cover_originals_derivations_and_observations_once() {
    let g = generator();
    let (d, s, w) = hand("ax-b01-wrong-drop-zero");
    let ir = d.canonical_bytes();
    let run = |l| preview_verification(ir, &w, &g, None, l);
    let p = run(limits()).unwrap();
    let mut bytes = ir.len() + s.canonical_bytes().len() + w.len();
    let mut last = None;
    for (target, step) in p.steps() {
        bytes += match step {
            PreviewStep::IrStructure => continue,
            PreviewStep::EmptyEffects(d) => d.canonical_bytes().len(),
            PreviewStep::FieldOrigin(d) => d.canonical_bytes().len(),
            PreviewStep::Solve(pending) => pending.replay.observation.canonical_bytes().len(),
        };
        last = Some(target.id());
    }
    assert_eq!(p.total_artifact_bytes(), bytes);
    let mut l = limits();
    l.max_total_artifact_bytes = bytes;
    assert_eq!(run(l).unwrap().total_artifact_bytes(), bytes);
    l.max_total_artifact_bytes -= 1;
    assert!(matches!(
        run(l),
        Err(PreviewError::Preparation(PlanError::ArtifactLimit { obligation }))
            if obligation.as_deref() == last
    ));
    l = limits();
    l.replay.world_bytes = w.len() - 1;
    assert!(matches!(run(l), Err(PreviewError::WorldLimit { .. })));
    l = limits();
    l.replay.output_bytes = 0;
    let first = p.pending_targets().next().unwrap().0.id();
    assert!(matches!(
        run(l),
        Err(PreviewError::Replay {
            obligation,
            source: ReplayError::ResourceLimit {
                stage: ReplayStage::Output,
                resource: ReplayResource::OutputBytes,
            },
        }) if obligation == first
    ));
    l = limits();
    l.origins.max_steps = 0;
    assert!(matches!(
        run(l),
        Err(PreviewError::Preparation(PlanError::Origin { .. }))
    ));
    l = limits();
    l.obligations.max_obligations = 12;
    assert!(matches!(
        run(l),
        Err(PreviewError::Preparation(PlanError::Obligations(
            GenerationError::ResourceLimit { .. }
        )))
    ));
}

#[test]
fn structural_only_preview_has_no_fictitious_backend_target() {
    let ir = include_bytes!("../../tests/fixtures/v0.2/migrated/type.jcs");
    let plan = prepare(ir);
    let preview = preview_verification(ir, b"[]", &generator(), Some(&plan), limits()).unwrap();
    assert!(
        preview
            .explain(64_000)
            .unwrap()
            .contains("具体输入独立复核 0/0")
    );
    assert_eq!(preview.steps().len(), 17);
    assert_eq!(preview.pending_targets().count(), 0);
    let report = preview.explain_preconditions(&[], 64_000).unwrap();
    assert!(report.contains("没有具体重放观察") && !report.contains("已有空表见证"));
    let inputs = preview.explain_input_changes(&[&preview], 64_000).unwrap();
    assert!(inputs.contains("仅有结构材料，未执行具体输入重放"));
    assert!(!inputs.contains(preview.world_digest()) && !inputs.contains("输入 1"));
    assert!(preview.to_string().contains("未执行具体输入重放"));
    assert!(!preview.to_string().contains("本次输入未违反目标"));
}

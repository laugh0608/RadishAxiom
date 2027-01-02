//! 单目标原件、精确预算与首错对照。换目标、生成器或预算后重新重放。
use super::*;
use crate::replay::{
    ReplayProfile::MapFilterJoinGroupV0_3 as PROFILE, check_target_replay, replay_target,
};

fn caps(u: &ReplayUsage) -> ReplayLimits {
    ReplayLimits {
        world_bytes: u.world_bytes,
        world_nodes: u.world_nodes,
        world_depth: u.world_depth,
        type_items: u.type_items,
        rows: u.rows,
        value_cells: u.value_cells,
        evaluation_steps: u.evaluation_steps,
        comparisons: u.comparisons,
        integer_digits: u.integer_digits,
        digit_work: u.digit_work,
        text_bytes: u.text_bytes,
        path_bytes: u.path_bytes,
        output_bytes: u.output_bytes,
        ..LIMITS
    }
}

#[test]
fn exact_one_short_and_two_short() {
    let p = compile(TALLY).unwrap();
    let world = p.input_world(SECOND).unwrap();
    let input = ReplayInput {
        document: p.document(),
        obligations: p.obligations(),
        obligation_id: TALLY_ID,
        world: ReplayWorldInput::Provided(&world),
        generator: &generator(),
    };
    let run = |limits| {
        measure(|| {
            replay_target(PROFILE, input, limits)
                .map(|o| (o.canonical_bytes().to_vec(), o.usage().clone()))
        })
    };
    // 上限也编码进观察。先用与实际用量相同的十进制宽度再量一次。
    let wide = run(LIMITS).0.unwrap().1;
    let usage = run(caps(&wide)).0.unwrap().1;
    let tight = caps(&usage);
    let plain = run(tight);
    let (tracked, reports) = observe(|| run(tight));
    assert_eq!(plain, tracked);
    assert_eq!(tracked.0.unwrap().1, usage);
    assert_eq!(tracked.1.refused, None);
    assert_eq!(reports[0][1].repeated, 6);
    println!("exact {usage:?}");
    use ReplayStage::{Evaluation, Output};
    for (limits, stage, resource) in [
        (
            ReplayLimits {
                value_cells: tight.value_cells - 1,
                ..tight
            },
            Output,
            R::ValueCells,
        ),
        (
            ReplayLimits {
                comparisons: tight.comparisons - 1,
                ..tight
            },
            Evaluation,
            R::Comparisons,
        ),
        (
            ReplayLimits {
                value_cells: tight.value_cells - 1,
                comparisons: tight.comparisons - 1,
                ..tight
            },
            Evaluation,
            R::Comparisons,
        ),
        (
            ReplayLimits {
                output_bytes: tight.output_bytes - 1,
                ..tight
            },
            Output,
            R::OutputBytes,
        ),
    ] {
        let baseline = run(limits);
        let (trial, _) = observe(|| run(limits));
        assert_eq!(baseline, trial);
        assert_eq!(trial.0, Err(ReplayError::ResourceLimit { stage, resource }));
        let (which, used, requested) = trial.1.refused.unwrap();
        assert_eq!(which, resource);
        println!("short {stage:?}/{which:?} {used} + {requested}");
        match which {
            R::ValueCells => assert_eq!(used + requested, usage.value_cells),
            R::Comparisons => assert_eq!(used + requested, usage.comparisons),
            R::OutputBytes => assert_eq!((used, requested), (0, usage.output_bytes)),
            _ => unreachable!(),
        }
    }
}

#[test]
fn original_observation_rejects_a_new_identity() {
    let p = compile(TALLY).unwrap();
    let world = p.input_world(SECOND).unwrap();
    let input = ReplayInput {
        document: p.document(),
        obligations: p.obligations(),
        obligation_id: TALLY_ID,
        world: ReplayWorldInput::Provided(&world),
        generator: &generator(),
    };
    let original = replay_target(PROFILE, input, LIMITS).unwrap();
    let range = p
        .obligations()
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::NumericRange)
        .unwrap();
    let other = application_generator();
    let (_, reports) = observe(|| {
        for changed in [
            ReplayInput {
                generator: &other,
                ..input
            },
            ReplayInput {
                obligation_id: range.id(),
                ..input
            },
        ] {
            let fresh = replay_target(PROFILE, changed, LIMITS).unwrap();
            assert_ne!(original.artifact_digest(), fresh.artifact_digest());
            assert!(matches!(
                check_target_replay(original.canonical_bytes(), PROFILE, changed, LIMITS),
                Err(ReplayError::NonCanonicalObservation { .. })
            ));
        }
        assert!(matches!(
            replay_target(
                PROFILE,
                ReplayInput {
                    obligation_id: SELECT_ID,
                    ..input
                },
                LIMITS
            ),
            Err(ReplayError::UnknownObligation(_))
        ));
        check_target_replay(original.canonical_bytes(), PROFILE, input, LIMITS).unwrap();
    });
    assert_eq!(reports.len(), 6);
    assert!(reports[4].is_empty());
    for report in reports.iter().filter(|r| !r.is_empty()) {
        assert_eq!(report.len(), 2);
        for s in report {
            assert_eq!((s.distinct, s.repeated, s.seen_success), (2, 6, 6));
        }
    }
}

#[test]
fn tenth_ordinary_in_both_projections() {
    use ReplayStage::{Evaluation, Output};
    for (k, lab, app) in [
        (
            12,
            Some((Evaluation, 999996, 6)),
            Some((Evaluation, 1000000, 5)),
        ),
        (
            13,
            Some((Evaluation, 999992, 9)),
            Some((Output, 999993, 10)),
        ),
        (18, Some((Output, 999993, 8)), Some((Output, 999944, 260))),
        (19, Some((Output, 999837, 260)), None),
        (20, None, None),
    ] {
        let flag = |i| (k - 10..k + 56).contains(&i);
        for (events, g, cutoff) in [
            (distribution(100, 1, flag), generator(), lab),
            (application(flag), application_generator(), app),
        ] {
            if let Some((stage, spent, refused)) = cutoff {
                let (_, actual) = blocked(&project(&events), &g, LIMITS, stage, R::ValueCells);
                assert_eq!(actual, (spent, refused));
            } else {
                complete("edge", events, &g);
            }
        }
    }
}

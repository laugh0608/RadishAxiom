use super::*;
use std::sync::OnceLock;

fn join_dir() -> &'static std::path::Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = temp("join-v02");
        let r = std::process::Command::new("python3")
            .arg(root().join("scripts/generate-p4b-join-vectors.py"))
            .arg(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        dir
    })
    .as_path()
}

fn replay_v02(
    doc: &CanonicalDocument,
    obligations: &ObligationSet,
    id: &str,
    world: &[u8],
    limits: ReplayLimits,
) -> Result<TargetReplayObservation> {
    replay_target(
        ReplayProfile::MapFilterJoinV0_2,
        ReplayInput {
            document: doc,
            obligations,
            obligation_id: id,
            generator: &generator(),
            world: ReplayWorldInput::Provided(world),
        },
        limits,
    )
}

fn check_v02(
    bytes: &[u8],
    doc: &CanonicalDocument,
    obligations: &ObligationSet,
    id: &str,
    world: &[u8],
    limits: ReplayLimits,
) -> Result<TargetReplayObservation> {
    check_target_replay(
        bytes,
        ReplayProfile::MapFilterJoinV0_2,
        ReplayInput {
            document: doc,
            obligations,
            obligation_id: id,
            generator: &generator(),
            world: ReplayWorldInput::Provided(world),
        },
        limits,
    )
}

fn load_case(name: &str) -> (CanonicalDocument, ObligationSet, Vec<u8>, Value) {
    let dir = join_dir();
    let (doc, obligations) = setup(dir.join(format!("{name}.ir.jcs")).to_str().unwrap());
    let world = std::fs::read(dir.join(format!("{name}.world.jcs"))).unwrap();
    let expected = json::parse(
        &std::fs::read(dir.join(format!("{name}.expected.jcs"))).unwrap(),
        limits().ir_json,
    )
    .unwrap();
    (doc, obligations, world, expected)
}

fn obligation_by_kind(obligations: &ObligationSet, kind: ObligationKind) -> &str {
    obligations
        .obligations()
        .iter()
        .find(|o| o.kind() == kind)
        .unwrap()
        .id()
}

fn target_outcome(name: &str, kind: ObligationKind) -> (TargetReplayObservation, Value) {
    let (doc, obligations, world, _) = load_case(name);
    let id = obligation_by_kind(&obligations, kind);
    let obs = replay_v02(&doc, &obligations, id, &world, limits()).unwrap();
    let parsed = json::parse(obs.canonical_bytes(), limits().ir_json).unwrap();
    (obs, parsed)
}

#[test]
fn python_oracle_matches_every_lookup_join_vector_and_strict_round_trip() {
    let dir = join_dir();
    let names = json::parse(
        &std::fs::read(dir.join("names.jcs")).unwrap(),
        limits().ir_json,
    )
    .unwrap();
    let mut checked_cases = 0usize;
    let mut checked_targets = 0usize;
    for case in array(&names) {
        let name = string(case);
        checked_cases += 1;
        let (doc, obligations, world, expected) = load_case(name);
        let targets = array(get(&expected, "targets"));
        let results = array(get(&expected, "results"));
        assert_eq!(targets.len(), results.len(), "{name}");
        for (target_id, expected_result) in targets.iter().zip(results) {
            let id = string(target_id);
            checked_targets += 1;
            let obs = replay_v02(&doc, &obligations, id, &world, limits()).unwrap();
            assert_eq!(
                obs.result_bytes(),
                encoded(expected_result),
                "{name} / {id}"
            );
            let checked = check_v02(
                obs.canonical_bytes(),
                &doc,
                &obligations,
                id,
                &world,
                limits(),
            )
            .unwrap();
            assert_eq!(checked.artifact_digest(), obs.artifact_digest());

            let parsed = json::parse(obs.canonical_bytes(), limits().ir_json).unwrap();
            assert_eq!(text(&parsed, "format"), REPLAY_ARTIFACT);
            assert_eq!(text(&parsed, "version"), "0.2");
            assert_eq!(text(&parsed, "profile"), REPLAY_PROFILE_V0_2);
            assert_eq!(text(&parsed, "rule_digest"), raw_digest(RULE_V0_2));
        }
    }
    assert_eq!(checked_cases, 31);
    assert!(checked_targets >= 100);
}

#[test]
fn ax_b02_five_hand_scenarios_match_independent_expectations() {
    // 1. base: correct holds; wrong-region-join -> join-match (matches=2) on totality & guarantee,
    //    ready=false on key-cardinality/row-coverage; wrong-constant-tier -> guarantee false only.
    for kind in [
        ObligationKind::Totality,
        ObligationKind::KeyCardinality,
        ObligationKind::RowCoverage,
        ObligationKind::ContractGuarantee,
    ] {
        let (obs, _) = target_outcome("ax-b02-correct-base", kind);
        assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
    }

    let (tot, parsed) = target_outcome("ax-b02-wrong-region-join-base", ObligationKind::Totality);
    assert_eq!(tot.outcome(), ReplayOutcome::TargetViolated);
    let cause = get(get(get(&parsed, "result"), "witness"), "cause");
    assert_eq!(text(cause, "kind"), "join-match");
    assert_eq!(text(cause, "matches"), "2");
    assert_eq!(array(get(cause, "right_keys")).len(), 2);

    let (guar, parsed) = target_outcome(
        "ax-b02-wrong-region-join-base",
        ObligationKind::ContractGuarantee,
    );
    assert_eq!(guar.outcome(), ReplayOutcome::TargetViolated);
    assert_eq!(
        text(get(get(&parsed, "result"), "witness"), "reason"),
        "program-fault"
    );
    assert_eq!(
        text(get(get(get(&parsed, "result"), "witness"), "cause"), "kind"),
        "join-match"
    );

    for rel in [ObligationKind::KeyCardinality, ObligationKind::RowCoverage] {
        let (obs, parsed) = target_outcome("ax-b02-wrong-region-join-base", rel);
        assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
        let detail = get(get(&parsed, "result"), "observation");
        assert!(matches!(get(detail, "ready"), Value::Bool(false)));
        assert_eq!(text(get(detail, "cause"), "kind"), "join-match");
    }

    for ok_kind in [
        ObligationKind::Totality,
        ObligationKind::KeyCardinality,
        ObligationKind::RowCoverage,
    ] {
        let (obs, _) = target_outcome("ax-b02-wrong-constant-tier-base", ok_kind);
        assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
    }
    let (guar, parsed) = target_outcome(
        "ax-b02-wrong-constant-tier-base",
        ObligationKind::ContractGuarantee,
    );
    assert_eq!(guar.outcome(), ReplayOutcome::TargetViolated);
    assert_eq!(
        text(get(get(&parsed, "result"), "witness"), "reason"),
        "false"
    );

    // 2. only-o2: wrong-constant-tier does not violate on this single finite input (C2 is silver).
    for kind in [
        ObligationKind::Totality,
        ObligationKind::KeyCardinality,
        ObligationKind::RowCoverage,
        ObligationKind::ContractGuarantee,
    ] {
        let (obs, _) = target_outcome("ax-b02-wrong-constant-tier-only-o2", kind);
        assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
    }

    // 3. zero-match: wrong-region-join reports matches="0", right_keys=[].
    let (tot, parsed) = target_outcome(
        "ax-b02-wrong-region-join-zero-match",
        ObligationKind::Totality,
    );
    assert_eq!(tot.outcome(), ReplayOutcome::TargetViolated);
    let cause = get(get(get(&parsed, "result"), "witness"), "cause");
    assert_eq!(text(cause, "kind"), "join-match");
    assert_eq!(text(cause, "matches"), "0");
    assert!(array(get(cause, "right_keys")).is_empty());

    // 4. wrong-unique-match: wrong-region-join uniquely matches C2 -> join totality/coverage/cardinality
    //    all hold, and ONLY contract-guarantee is violated with reason="false".
    for ok_kind in [
        ObligationKind::Totality,
        ObligationKind::KeyCardinality,
        ObligationKind::RowCoverage,
    ] {
        let (obs, _) = target_outcome("ax-b02-wrong-region-join-wrong-unique-match", ok_kind);
        assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
    }
    let (guar, parsed) = target_outcome(
        "ax-b02-wrong-region-join-wrong-unique-match",
        ObligationKind::ContractGuarantee,
    );
    assert_eq!(guar.outcome(), ReplayOutcome::TargetViolated);
    assert_eq!(
        text(get(get(&parsed, "result"), "witness"), "reason"),
        "false"
    );

    // 5. invalid: foreign key assume rejects all three candidates before join evaluation.
    for variant in ["correct", "wrong-region-join", "wrong-constant-tier"] {
        let (obs, parsed) = target_outcome(
            &format!("ax-b02-{variant}-invalid"),
            ObligationKind::Totality,
        );
        assert_eq!(obs.outcome(), ReplayOutcome::PreRejected);
        assert_eq!(text(get(&parsed, "result"), "reason"), "false");
    }
}

#[test]
fn d2_reachability_and_d3_dual_upstream_precedence_are_exact() {
    // D2: L1 multi-match, L2 unique match + int_add overflow:
    // totality first cause is L1 join-match, while numeric-range STILL detects L2 overflow with 2-row context.
    let (tot, parsed) = target_outcome("join-multi-before-arith", ObligationKind::Totality);
    assert_eq!(tot.outcome(), ReplayOutcome::TargetViolated);
    assert_eq!(
        text(get(get(get(&parsed, "result"), "witness"), "cause"), "kind"),
        "join-match"
    );
    let (range, parsed) = target_outcome("join-multi-before-arith", ObligationKind::NumericRange);
    assert_eq!(range.outcome(), ReplayOutcome::TargetViolated);
    let ctx = array(get(
        get(get(get(&parsed, "result"), "witness"), "location"),
        "context",
    ));
    assert_eq!(ctx.len(), 2);

    // D3: both left and right upstream map nodes fail -> join dependency source MUST be left.
    let (doc, obligations, world, _) = load_case("join-dep-both-fail");
    let join_id = doc
        .components()
        .analysis()
        .graph()
        .nodes()
        .iter()
        .find(|n| {
            let parsed = json::parse(doc.canonical_bytes(), limits().ir_json).unwrap();
            array(get(&parsed, "nodes")).iter().any(|node| {
                text(node, "id") == n.supplied_id()
                    && text(get(node, "definition"), "kind") == "lookup_join"
            })
        })
        .unwrap()
        .supplied_id()
        .to_owned();
    let parsed_ir = json::parse(doc.canonical_bytes(), limits().ir_json).unwrap();
    let join_def = array(get(&parsed_ir, "nodes"))
        .iter()
        .find(|n| text(n, "id") == join_id)
        .map(|n| get(n, "definition"))
        .unwrap();
    let expected_left = text(join_def, "left");
    let join_totality = obligations
        .obligations()
        .iter()
        .find(|o| {
            o.kind() == ObligationKind::Totality
                && std::str::from_utf8(o.canonical_definition())
                    .unwrap()
                    .contains(&join_id)
        })
        .unwrap()
        .id();
    let obs = replay_v02(&doc, &obligations, join_totality, &world, limits()).unwrap();
    assert_eq!(obs.outcome(), ReplayOutcome::TargetViolated);
    let parsed = json::parse(obs.canonical_bytes(), limits().ir_json).unwrap();
    let cause = get(get(get(&parsed, "result"), "witness"), "cause");
    assert_eq!(text(cause, "kind"), "dependency");
    assert_eq!(text(cause, "source"), expected_left);
}

#[test]
fn v01_stays_frozen_and_v02_rejects_unsupported_and_tampered_observations() {
    assert_eq!(
        ReplayProfile::from_id(REPLAY_PROFILE),
        Ok(ReplayProfile::MapFilterV0_1)
    );
    assert_eq!(
        ReplayProfile::from_id(REPLAY_PROFILE_V0_2),
        Ok(ReplayProfile::MapFilterJoinV0_2)
    );
    assert_eq!(
        ReplayProfile::from_id("axiom-p4-map-filter-join-replay-v0.3"),
        Err(ReplayError::UnsupportedProfile)
    );

    // v0.1 MUST keep rejecting lookup_join IRs.
    let (doc, obligations, world, _) = load_case("ax-b02-correct-base");
    let id = obligation_by_kind(&obligations, ObligationKind::Totality);
    assert!(matches!(
        replay(&doc, &obligations, id, &world, limits()),
        Err(ReplayError::UnsupportedFeature { feature, .. }) if feature == "lookup_join"
    ));

    // v0.2 MUST still reject group (AX-B03) and unsupported expressions.
    let ax_b03 = root().join("crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b03-correct.jcs");
    let (b03_doc, b03_ob) = setup(ax_b03.to_str().unwrap());
    let b03_id = obligation_by_kind(&b03_ob, ObligationKind::Totality);
    assert!(matches!(
        replay_v02(&b03_doc, &b03_ob, b03_id, b"[]", limits()),
        Err(ReplayError::UnsupportedFeature { feature, .. }) if feature == "group"
    ));

    // Strict check rejects byte tampering and v0.1/v0.2 profile cross-binding.
    let obs = replay_v02(&doc, &obligations, id, &world, limits()).unwrap();
    let mut mutated = obs.canonical_bytes().to_vec();
    mutated[0] = b' ';
    assert!(matches!(
        check_v02(&mutated, &doc, &obligations, id, &world, limits()),
        Err(ReplayError::NonCanonicalObservation { offset: 0 })
    ));

    // Same map/filter IR produces distinct v0.1 and v0.2 observations (cannot cross-verify).
    let (b01_doc, b01_ob, b01_world) = hand("ax-b01-correct");
    let b01_id = guarantee(&b01_ob);
    let v01 = replay(&b01_doc, &b01_ob, b01_id, &b01_world, limits()).unwrap();
    let v02 = replay_v02(&b01_doc, &b01_ob, b01_id, &b01_world, limits()).unwrap();
    assert_ne!(v01.canonical_bytes(), v02.canonical_bytes());
    assert!(matches!(
        check_v02(
            v01.canonical_bytes(),
            &b01_doc,
            &b01_ob,
            b01_id,
            &b01_world,
            limits()
        ),
        Err(ReplayError::NonCanonicalObservation { .. })
    ));
    assert!(matches!(
        check_target_replay(
            v02.canonical_bytes(),
            ReplayProfile::MapFilterV0_1,
            ReplayInput {
                document: &b01_doc,
                obligations: &b01_ob,
                obligation_id: b01_id,
                generator: &generator(),
                world: ReplayWorldInput::Provided(&b01_world),
            },
            limits(),
        ),
        Err(ReplayError::NonCanonicalObservation { .. })
    ));
}

#[test]
fn lookup_join_enforces_exact_off_by_one_resource_limits() {
    let (doc, obligations, world, _) = load_case("ax-b02-wrong-region-join-base");
    let id = obligation_by_kind(&obligations, ObligationKind::Totality);
    macro_rules! check_limit {
        ($field:ident, $resource:ident) => {{
            let mut l = limits();
            for _ in 0..10 {
                let obs = replay_v02(&doc, &obligations, id, &world, l).unwrap();
                let used = obs.usage().$field;
                assert!(used > 0, stringify!($field));
                if l.$field == used {
                    break;
                }
                l.$field = used;
            }
            let obs = replay_v02(&doc, &obligations, id, &world, l).unwrap();
            assert_eq!(l.$field, obs.usage().$field, stringify!($field));
            l.$field -= 1;
            assert!(
                matches!(
                    replay_v02(&doc, &obligations, id, &world, l),
                    Err(ReplayError::ResourceLimit {
                        resource: ReplayResource::$resource,
                        ..
                    })
                ),
                stringify!($field)
            );
        }};
    }
    check_limit!(comparisons, Comparisons);
    check_limit!(text_bytes, TextBytes);
    check_limit!(value_cells, ValueCells);
    check_limit!(evaluation_steps, EvaluationSteps);
    check_limit!(output_bytes, OutputBytes);

    let (ok_doc, ok_ob, ok_world, _) = load_case("ax-b02-correct-base");
    let ok_id = obligation_by_kind(&ok_ob, ObligationKind::Totality);
    let mut rows_limit = limits();
    let used_rows = replay_v02(&ok_doc, &ok_ob, ok_id, &ok_world, rows_limit)
        .unwrap()
        .usage()
        .rows;
    assert!(used_rows > 0);
    rows_limit.rows = used_rows;
    replay_v02(&ok_doc, &ok_ob, ok_id, &ok_world, rows_limit).unwrap();
    rows_limit.rows -= 1;
    assert!(matches!(
        replay_v02(&ok_doc, &ok_ob, ok_id, &ok_world, rows_limit),
        Err(ReplayError::ResourceLimit {
            resource: ReplayResource::Rows,
            ..
        })
    ));

    let (ar_doc, ar_ob, ar_world, _) = load_case("join-arith-overflow");
    let ar_id = obligation_by_kind(&ar_ob, ObligationKind::NumericRange);
    let mut path_limit = limits();
    let used_path = replay_v02(&ar_doc, &ar_ob, ar_id, &ar_world, path_limit)
        .unwrap()
        .usage()
        .path_bytes;
    assert!(used_path > 0);
    path_limit.path_bytes = used_path;
    replay_v02(&ar_doc, &ar_ob, ar_id, &ar_world, path_limit).unwrap();
    path_limit.path_bytes -= 1;
    assert!(matches!(
        replay_v02(&ar_doc, &ar_ob, ar_id, &ar_world, path_limit),
        Err(ReplayError::ResourceLimit {
            resource: ReplayResource::PathBytes,
            ..
        })
    ));
}

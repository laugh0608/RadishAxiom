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
    assert_eq!(checked_cases, 34);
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
    // 唯一命中后发生字段越界时，这一条位置确有双键。不得借给另一行的 join-match。
    let (doc, _, _, _) = load_case("join-multi-before-arith");
    let ir = json::parse(doc.canonical_bytes(), limits().ir_json).unwrap();
    for (frame, port, key) in [(&ctx[0], "left_in", "L2"), (&ctx[1], "right_in", "R3")] {
        let node = array(get(&ir, "nodes"))
            .iter()
            .find(|n| text(n, "id") == text(frame, "node"))
            .unwrap();
        assert_eq!(text(get(node, "definition"), "port"), port);
        let keys = array(get(frame, "key"));
        assert_eq!(keys.len(), 1);
        assert_eq!(text(&keys[0], "kind"), "text");
        assert_eq!(text(&keys[0], "value"), key);
    }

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

fn diagnose_v02(
    doc: &CanonicalDocument,
    obligations: &ObligationSet,
    id: &str,
    world: &[u8],
    limits: ReplayLimits,
) -> Result<DiagnosedReplay> {
    diagnose_target(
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

#[test]
fn ax_b02_nested_lookup_diagnosis_explains_enum_mismatch_without_changing_observation() {
    for case in [
        "ax-b02-wrong-constant-tier-base",
        "ax-b02-wrong-region-join-wrong-unique-match",
    ] {
        let (doc, obligations, world, _) = load_case(case);
        let id = obligation_by_kind(&obligations, ObligationKind::ContractGuarantee);
        let plain = replay_v02(&doc, &obligations, id, &world, limits()).unwrap();
        let diagnosed = diagnose_v02(&doc, &obligations, id, &world, limits()).unwrap();
        // ADR 0035 D4: 本机诊断绝不修改规范观察字节或观察用量。
        assert_eq!(
            diagnosed.observation.canonical_bytes(),
            plain.canonical_bytes()
        );
        assert_eq!(diagnosed.observation.usage(), plain.usage());
        let RowDiagnosis::Explained(row) = &diagnosed.diagnosis else {
            panic!(
                "expected Explained diagnosis for {case}, got {:?}",
                diagnosed.diagnosis
            );
        };
        assert_eq!(row.obligation, id);
        assert_eq!(row.path, ["expression", "body", "some", "some"]);
        assert_eq!(row.input, "orders");
        assert_eq!(row.key_field, "order_id");
        assert_eq!(row.key, "O1");
        assert_eq!(row.output, "order_tiers");
        assert_eq!(
            row.issue,
            RowIssue::LookupEnumMismatch {
                reference_input: "customers".into(),
                reference_key_field: "customer_id".into(),
                reference_key: "C1".into(),
                reference_field: "tier".into(),
                output_field: "tier".into(),
                enum_type: "CustomerTier".into(),
                expected: "gold".into(),
                actual: "silver".into(),
            }
        );
        let rendered = row.to_string();
        assert!(rendered.contains("expression/body/some/some"));
        assert!(rendered.contains("CustomerTier::gold"));
        assert!(rendered.contains("CustomerTier::silver"));
        assert!(rendered.contains("\"C1\""));
        assert!(rendered.contains("\"O1\""));
    }

    // 正常通过、单输入未触发、program-fault 与 PreRejected 均保持 NotApplicable。
    for case in [
        "ax-b02-correct-base",
        "ax-b02-wrong-constant-tier-only-o2",
        "ax-b02-wrong-region-join-base",
        "ax-b02-wrong-region-join-zero-match",
        "ax-b02-correct-invalid",
    ] {
        let (doc, obligations, world, _) = load_case(case);
        let id = obligation_by_kind(&obligations, ObligationKind::ContractGuarantee);
        let diagnosed = diagnose_v02(&doc, &obligations, id, &world, limits()).unwrap();
        assert_eq!(diagnosed.diagnosis, RowDiagnosis::NotApplicable, "{case}");
    }
}

#[test]
fn ax_b02_witness_reduction_preserves_enum_diagnosis_and_foreign_key_pre() {
    let generator_id = generator();
    let reduction_limits = ReductionLimits {
        replay: limits(),
        max_attempts: 32,
        max_candidate_bytes: 1_000_000,
    };

    // wrong-constant-tier-base（4 行：C1, C2, O1, O2）：
    // 第一轮先扫 customers 再扫 orders，删去 O2；第二轮删去不再被引用的 C2，缩到 2 行（C1 + O1）；第三轮不可再删。
    let (doc, obligations, world, _) = load_case("ax-b02-wrong-constant-tier-base");
    let id = obligation_by_kind(&obligations, ObligationKind::ContractGuarantee);
    let pass1 = reduce_witness(
        ReplayProfile::MapFilterJoinV0_2,
        ReplayInput {
            document: &doc,
            obligations: &obligations,
            obligation_id: id,
            generator: &generator_id,
            world: ReplayWorldInput::Provided(&world),
        },
        reduction_limits,
    )
    .unwrap();
    let reduced1 = pass1.reduced.as_ref().expect("pass 1 removes O2");
    assert_eq!(reduced1.removed_rows, 1);
    assert_eq!(reduced1.replay.diagnosis, pass1.original.diagnosis);

    let pass2 = reduce_witness(
        ReplayProfile::MapFilterJoinV0_2,
        ReplayInput {
            document: &doc,
            obligations: &obligations,
            obligation_id: id,
            generator: &generator_id,
            world: ReplayWorldInput::Provided(&reduced1.world),
        },
        reduction_limits,
    )
    .unwrap();
    let reduced2 = pass2.reduced.as_ref().expect("pass 2 removes C2");
    assert_eq!(reduced2.removed_rows, 1);
    assert_eq!(reduced2.replay.diagnosis, pass1.original.diagnosis);
    let text2 = std::str::from_utf8(&reduced2.world).unwrap();
    assert!(text2.contains("\"O1\""));
    assert!(text2.contains("\"C1\""));
    assert!(!text2.contains("\"O2\""));
    assert!(!text2.contains("\"C2\""));

    let pass3 = reduce_witness(
        ReplayProfile::MapFilterJoinV0_2,
        ReplayInput {
            document: &doc,
            obligations: &obligations,
            obligation_id: id,
            generator: &generator_id,
            world: ReplayWorldInput::Provided(&reduced2.world),
        },
        reduction_limits,
    )
    .unwrap();
    assert!(pass3.reduced.is_none());

    // wrong-region-join-wrong-unique-match（3 行：C1, C2, O1）三行均必要：
    // 删 C1 触发 PreRejected，删 C2 退化为 zero-match program-fault，删 O1 变为未违反。
    let (doc_r, ob_r, world_r, _) = load_case("ax-b02-wrong-region-join-wrong-unique-match");
    let id_r = obligation_by_kind(&ob_r, ObligationKind::ContractGuarantee);
    let kept = reduce_witness(
        ReplayProfile::MapFilterJoinV0_2,
        ReplayInput {
            document: &doc_r,
            obligations: &ob_r,
            obligation_id: id_r,
            generator: &generator_id,
            world: ReplayWorldInput::Provided(&world_r),
        },
        reduction_limits,
    )
    .unwrap();
    assert!(matches!(
        kept.original.diagnosis,
        RowDiagnosis::Explained(_)
    ));
    assert!(kept.reduced.is_none());
}

#[test]
fn nested_lookup_diagnosis_covers_missing_row_missing_ref_sensitive_and_budget() {
    // 1. 输出缺行：filter 排除了 O1 -> inner none 报 MissingRow，且 excluded_by_filter 定位该 filter。
    let (doc, obligations, world, _) = load_case("ax-b02-drop-o1");
    let id = obligation_by_kind(&obligations, ObligationKind::ContractGuarantee);
    let drop = diagnose_v02(&doc, &obligations, id, &world, limits()).unwrap();
    let RowDiagnosis::Explained(row) = &drop.diagnosis else {
        panic!("expected MissingRow diagnosis");
    };
    assert_eq!(row.path, ["expression", "body", "some", "none"]);
    assert_eq!(row.key, "O1");
    assert_eq!(row.output, "order_tiers");
    assert_eq!(row.issue, RowIssue::MissingRow);

    // 2. 无外键 assume 时引用缺失客户 C404 -> outer none 报 MissingReferenceRow。
    let (doc, obligations, world, _) = load_case("ax-b02-no-assume-missing-ref");
    let id = obligation_by_kind(&obligations, ObligationKind::ContractGuarantee);
    let missing_ref = diagnose_v02(&doc, &obligations, id, &world, limits()).unwrap();
    let RowDiagnosis::Explained(row) = &missing_ref.diagnosis else {
        panic!("expected MissingReferenceRow diagnosis");
    };
    assert_eq!(row.path, ["expression", "body", "none", "value"]);
    assert_eq!(row.key, "OX");
    assert_eq!(
        row.issue,
        RowIssue::MissingReferenceRow {
            reference_input: "customers".into(),
            reference_key_field: "customer_id".into(),
            reference_key: "C404".into(),
        }
    );
    assert!(row.to_string().contains("\"C404\""));

    // 3. 含敏感字段声明的候选仍返回 TargetViolated 观察，但诊断必须返回 Unavailable。
    let (doc, obligations, world, _) = load_case("ax-b02-sensitive-wrong-tier");
    let id = obligation_by_kind(&obligations, ObligationKind::ContractGuarantee);
    let sensitive = diagnose_v02(&doc, &obligations, id, &world, limits()).unwrap();
    assert_eq!(
        sensitive.observation.outcome(),
        ReplayOutcome::TargetViolated
    );
    assert_eq!(sensitive.diagnosis, RowDiagnosis::Unavailable);

    // 4. 仅够完成规范观察、不够诊断拷贝的预算必须在 Diagnosis 阶段显式拒绝。
    let (doc, obligations, world, _) = load_case("ax-b02-wrong-constant-tier-base");
    let id = obligation_by_kind(&obligations, ObligationKind::ContractGuarantee);
    let plain = replay_v02(&doc, &obligations, id, &world, limits()).unwrap();
    let mut tight = limits();
    tight.value_cells = plain.usage().value_cells;
    assert!(matches!(
        diagnose_v02(&doc, &obligations, id, &world, tight),
        Err(ReplayError::ResourceLimit {
            stage: ReplayStage::Diagnosis,
            resource: ReplayResource::ValueCells,
        })
    ));
}

use super::*;
use std::sync::OnceLock;

const RULE_NONINTERFERENCE_V0_1: &[u8] =
    include_bytes!("../../../../docs/query/p4-noninterference-replay-v0.1.md");

pub(crate) fn noninterference_dir() -> &'static std::path::Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = temp("noninterference-v01");
        let r = std::process::Command::new("python3")
            .arg(root().join("scripts/generate-p4b-noninterference-vectors.py"))
            .arg(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        dir
    })
    .as_path()
}

fn replay_ni(
    doc: &CanonicalDocument,
    obligations: &ObligationSet,
    id: &str,
    left: &[u8],
    right: &[u8],
    limits: ReplayLimits,
) -> Result<NoninterferenceReplayObservation> {
    replay_noninterference(
        NoninterferenceReplayProfile::PairV0_1,
        NoninterferenceReplayInput {
            document: doc,
            obligations,
            obligation_id: id,
            generator: &generator(),
            world_left: left,
            world_right: right,
        },
        limits,
    )
}

fn check_ni(
    bytes: &[u8],
    doc: &CanonicalDocument,
    obligations: &ObligationSet,
    id: &str,
    left: &[u8],
    right: &[u8],
    limits: ReplayLimits,
) -> Result<NoninterferenceReplayObservation> {
    check_noninterference_replay(
        bytes,
        NoninterferenceReplayProfile::PairV0_1,
        NoninterferenceReplayInput {
            document: doc,
            obligations,
            obligation_id: id,
            generator: &generator(),
            world_left: left,
            world_right: right,
        },
        limits,
    )
}

fn load_pair_case(name: &str) -> (CanonicalDocument, ObligationSet, Vec<u8>, Vec<u8>, Value) {
    let dir = noninterference_dir();
    let (doc, obligations) = setup(dir.join(format!("{name}.ir.jcs")).to_str().unwrap());
    let left = std::fs::read(dir.join(format!("{name}.left.world.jcs"))).unwrap();
    let right = std::fs::read(dir.join(format!("{name}.right.world.jcs"))).unwrap();
    let expected = json::parse(
        &std::fs::read(dir.join(format!("{name}.expected.jcs"))).unwrap(),
        limits().ir_json,
    )
    .unwrap();
    (doc, obligations, left, right, expected)
}

fn ni_obligation_id(obligations: &ObligationSet) -> &str {
    obligations
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::Noninterference)
        .expect("noninterference obligation")
        .id()
}

#[test]
fn python_oracle_matches_every_noninterference_vector_and_strict_round_trip() {
    let dir = noninterference_dir();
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
        let (doc, obligations, left, right, expected) = load_pair_case(name);
        let targets = array(get(&expected, "targets"));
        let results = array(get(&expected, "results"));
        assert_eq!(targets.len(), results.len(), "{name}");
        for (target_id, expected_result) in targets.iter().zip(results) {
            let id = string(target_id);
            checked_targets += 1;
            let obs = replay_ni(&doc, &obligations, id, &left, &right, limits()).unwrap();
            assert_eq!(
                obs.result_bytes(),
                encoded(expected_result),
                "{name} / {id}"
            );
            let checked = check_ni(
                obs.canonical_bytes(),
                &doc,
                &obligations,
                id,
                &left,
                &right,
                limits(),
            )
            .unwrap();
            assert_eq!(checked.artifact_digest(), obs.artifact_digest());

            let parsed = json::parse(obs.canonical_bytes(), limits().ir_json).unwrap();
            assert_eq!(text(&parsed, "format"), NONINTERFERENCE_REPLAY_ARTIFACT);
            assert_eq!(text(&parsed, "version"), "0.1");
            assert_eq!(text(&parsed, "profile"), NONINTERFERENCE_REPLAY_PROFILE);
            assert_eq!(
                text(&parsed, "rule_digest"),
                raw_digest(RULE_NONINTERFERENCE_V0_1)
            );
            assert_eq!(text(&parsed, "left_world_raw_digest"), raw_digest(&left));
            assert_eq!(text(&parsed, "right_world_raw_digest"), raw_digest(&right));
            assert_eq!(text(get(&parsed, "source"), "kind"), "provided-world-pair");
        }
    }
    assert_eq!(checked_cases, 35);
    assert_eq!(checked_targets, 35);
}

#[test]
fn ax_b04_distinguishing_pairs_separate_presence_value_control_and_rejection() {
    // 1. base/boundary: correct 通过；filter 报 row-presence-mismatch；priority 报 field-value-mismatch。
    let (doc, obligations, left, right, _) = load_pair_case("ax-b04-correct-base-boundary");
    let obs = replay_ni(
        &doc,
        &obligations,
        ni_obligation_id(&obligations),
        &left,
        &right,
        limits(),
    )
    .unwrap();
    assert_eq!(
        obs.outcome(),
        NoninterferenceReplayOutcome::TargetNotViolated
    );
    let res = json::parse(obs.result_bytes(), limits().ir_json).unwrap();
    let changed = array(get(get(&res, "observation"), "changed_sensitive_locations"));
    assert_eq!(changed.len(), 2);
    // 敏感原文绝不写入观察字节。
    let raw_text = std::str::from_utf8(obs.canonical_bytes()).unwrap();
    assert!(!raw_text.contains("a@example.test"));
    assert!(!raw_text.contains("z@example.test"));
    assert!(!raw_text.contains("different secret"));

    let (doc, obligations, left, right, _) =
        load_pair_case("ax-b04-wrong-sensitive-filter-base-boundary");
    let obs = replay_ni(
        &doc,
        &obligations,
        ni_obligation_id(&obligations),
        &left,
        &right,
        limits(),
    )
    .unwrap();
    assert_eq!(obs.outcome(), NoninterferenceReplayOutcome::TargetViolated);
    let res = json::parse(obs.result_bytes(), limits().ir_json).unwrap();
    assert_eq!(
        text(get(&res, "witness"), "reason"),
        "row-presence-mismatch"
    );

    let (doc, obligations, left, right, _) =
        load_pair_case("ax-b04-wrong-sensitive-priority-base-boundary");
    let obs = replay_ni(
        &doc,
        &obligations,
        ni_obligation_id(&obligations),
        &left,
        &right,
        limits(),
    )
    .unwrap();
    assert_eq!(obs.outcome(), NoninterferenceReplayOutcome::TargetViolated);
    let res = json::parse(obs.result_bytes(), limits().ir_json).unwrap();
    let witness = get(&res, "witness");
    assert_eq!(text(witness, "reason"), "field-value-mismatch");
    assert_eq!(text(witness, "field_label"), "public");
    assert_eq!(text(get(witness, "left_value"), "member"), "high");
    assert_eq!(text(get(witness, "right_value"), "member"), "low");

    // 2. base/note-only: 全部三个候选在此输入对上均返回 TargetNotViolated（证明有限输入未违例 != 普遍非干扰）。
    for variant in [
        "correct",
        "wrong-sensitive-filter",
        "wrong-sensitive-priority",
    ] {
        let (doc, obligations, left, right, _) =
            load_pair_case(&format!("ax-b04-{variant}-base-note-only"));
        let obs = replay_ni(
            &doc,
            &obligations,
            ni_obligation_id(&obligations),
            &left,
            &right,
            limits(),
        )
        .unwrap();
        assert_eq!(
            obs.outcome(),
            NoninterferenceReplayOutcome::TargetNotViolated,
            "{variant}"
        );
    }

    // 3. 非公开等价（public-field-mismatch / row-count / key-mismatch）独立返回 PairNotPublicEquivalent。
    for (case, expected_reason) in [
        (
            "ax-b04-correct-public-priority-diff",
            "public-field-mismatch",
        ),
        ("ax-b04-correct-drop-t2", "row-count"),
        ("pair-key-mismatch", "key-mismatch"),
        (
            "pair-undeclared-input-mismatch",
            "undeclared-input-mismatch",
        ),
        ("pair-nested-public-mismatch", "public-field-mismatch"),
    ] {
        let (doc, obligations, left, right, _) = load_pair_case(case);
        let obs = replay_ni(
            &doc,
            &obligations,
            ni_obligation_id(&obligations),
            &left,
            &right,
            limits(),
        )
        .unwrap();
        assert_eq!(
            obs.outcome(),
            NoninterferenceReplayOutcome::PairNotPublicEquivalent,
            "{case}"
        );
        let res = json::parse(obs.result_bytes(), limits().ir_json).unwrap();
        assert_eq!(text(&res, "reason"), expected_reason, "{case}");
    }

    // 4. invalid-left / invalid-right 区分 side。
    for (case, side) in [
        ("ax-b04-correct-invalid-left", "left"),
        ("ax-b04-correct-invalid-right", "right"),
    ] {
        let (doc, obligations, left, right, _) = load_pair_case(case);
        let obs = replay_ni(
            &doc,
            &obligations,
            ni_obligation_id(&obligations),
            &left,
            &right,
            limits(),
        )
        .unwrap();
        assert_eq!(obs.outcome(), NoninterferenceReplayOutcome::InputRejected);
        let res = json::parse(obs.result_bytes(), limits().ir_json).unwrap();
        assert_eq!(text(&res, "side"), side);
    }
}

#[test]
fn sensitive_output_redaction_never_leaks_secret_text() {
    for (case, secret, expected_label) in [
        (
            "pair-direct-sensitive-output-redacted",
            "SECRET_LEFT_ALPHA",
            "sensitive",
        ),
        (
            "pair-direct-sensitive-output-redacted",
            "SECRET_RIGHT_BETA",
            "sensitive",
        ),
        (
            "pair-option-record-sensitive-redacted",
            "TOP_SECRET_DO_NOT_ECHO",
            "public",
        ),
    ] {
        let (doc, obligations, left, right, _) = load_pair_case(case);
        let obs = replay_ni(
            &doc,
            &obligations,
            ni_obligation_id(&obligations),
            &left,
            &right,
            limits(),
        )
        .unwrap();
        assert_eq!(obs.outcome(), NoninterferenceReplayOutcome::TargetViolated);
        let text_bytes = std::str::from_utf8(obs.canonical_bytes()).unwrap();
        assert!(
            !text_bytes.contains(secret),
            "{case} leaked secret {secret}"
        );
        let res = json::parse(obs.result_bytes(), limits().ir_json).unwrap();
        let witness = get(&res, "witness");
        assert_eq!(text(witness, "reason"), "field-value-mismatch");
        assert_eq!(text(witness, "field_label"), expected_label);
        assert!(matches!(get(witness, "values_redacted"), Value::Bool(true)));
    }
}

#[test]
fn profile_isolation_error_boundaries_and_tamper_rejection() {
    assert_eq!(
        NoninterferenceReplayProfile::from_id(NONINTERFERENCE_REPLAY_PROFILE),
        Ok(NoninterferenceReplayProfile::PairV0_1)
    );
    assert_eq!(
        NoninterferenceReplayProfile::from_id("axiom-p4-noninterference-replay-v9.9"),
        Err(ReplayError::UnsupportedProfile)
    );

    let (doc, obligations, left, right, _) = load_pair_case("ax-b04-correct-base-boundary");
    let ni_id = ni_obligation_id(&obligations);

    // 单世界 v0.1 / v0.2 / v0.3 继续显式拒绝 Noninterference。
    for profile in [
        ReplayProfile::MapFilterV0_1,
        ReplayProfile::MapFilterJoinV0_2,
        ReplayProfile::MapFilterJoinGroupV0_3,
    ] {
        assert_eq!(
            replay_target(
                profile,
                ReplayInput {
                    document: &doc,
                    obligations: &obligations,
                    obligation_id: ni_id,
                    generator: &generator(),
                    world: ReplayWorldInput::Provided(&left),
                },
                limits(),
            )
            .err(),
            Some(ReplayError::UnsupportedKind(
                ObligationKind::Noninterference
            ))
        );
    }

    // 双世界入口拒绝非 noninterference 的 prove 义务与 check 义务。
    let guar_id = obligations
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::ContractGuarantee)
        .unwrap()
        .id();
    assert_eq!(
        replay_ni(&doc, &obligations, guar_id, &left, &right, limits()).err(),
        Some(ReplayError::UnsupportedKind(
            ObligationKind::ContractGuarantee
        ))
    );
    let ir_struct_id = obligations
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::IrStructure)
        .unwrap()
        .id();
    assert_eq!(
        replay_ni(&doc, &obligations, ir_struct_id, &left, &right, limits()).err(),
        Some(ReplayError::NotProve(ir_struct_id.into()))
    );
    assert_eq!(
        replay_ni(
            &doc,
            &obligations,
            "sha256:missing",
            &left,
            &right,
            limits()
        )
        .err(),
        Some(ReplayError::UnknownObligation("sha256:missing".into()))
    );

    // 绑定不匹配拒绝。
    let (other_doc, _, _, _, _) = load_pair_case("ax-b04-wrong-sensitive-filter-base-boundary");
    assert_eq!(
        replay_ni(&other_doc, &obligations, ni_id, &left, &right, limits()).err(),
        Some(ReplayError::BindingMismatch)
    );

    // 左右互换与单字节篡改均被 check_noninterference_replay 拒绝。
    let obs = replay_ni(&doc, &obligations, ni_id, &left, &right, limits()).unwrap();
    assert!(matches!(
        check_ni(
            obs.canonical_bytes(),
            &doc,
            &obligations,
            ni_id,
            &right,
            &left,
            limits()
        ),
        Err(ReplayError::NonCanonicalObservation { .. })
    ));
    let mut tampered = obs.canonical_bytes().to_vec();
    tampered[10] ^= 1;
    assert_eq!(
        check_ni(
            &tampered,
            &doc,
            &obligations,
            ni_id,
            &left,
            &right,
            limits()
        )
        .err(),
        Some(ReplayError::NonCanonicalObservation { offset: 10 })
    );
    let mut tiny_out = limits();
    tiny_out.output_bytes = obs.canonical_bytes().len() - 1;
    assert_eq!(
        check_ni(
            obs.canonical_bytes(),
            &doc,
            &obligations,
            ni_id,
            &left,
            &right,
            tiny_out
        )
        .err(),
        Some(ReplayError::ResourceLimit {
            stage: ReplayStage::Output,
            resource: ReplayResource::OutputBytes,
        })
    );
}

#[test]
fn exists_rows_rejected_in_dual_world_replay() {
    let dir = temp("ni-exists-rows");
    let script = r#"
import json, runpy, sys
from pathlib import Path
root = Path(sys.argv[1])
dest = Path(sys.argv[2])
IR = runpy.run_path(str(root / "scripts/generate-ir-v02-vectors.py"))
ident, norm, field = IR["identified"], IR["normal_expression"], IR["field"]
rec = IR["record_type"]([field("id", IR["TEXT"])])
tbl = ident("table-type", {"record_type": rec["id"], "primary_key": ["id"], "capacity": "4"})
inp = ident("node", {"kind": "input", "port": "items", "table_type": tbl["id"]})
mp = ident("node", {"kind": "map", "source": inp["id"], "table_type": tbl["id"],
                    "fields": [{"name": "id", "expression": IR["access"]("id")}]})
ni = ident("contract", {"kind": "noninterference", "inputs": ["items"], "outputs": ["out"]})
g = ident("contract", norm({"kind": "formula", "role": "guarantee", "expression": {
    "op": "exists_rows", "table": {"kind": "input", "name": "items"}, "body": IR["YES"]}}))
doc = IR["ordered_document"]({
    "format": "axiom-ir", "ir_version": "0.2", "digest_algorithm": "sha-256",
    "semantics": {"name": "keyed-finite-table-semantics", "sha256": IR["SEMANTICS"]},
    "effects": [], "enum_types": [], "record_types": [rec], "table_types": [tbl],
    "nodes": [inp, mp], "outputs": [{"name": "out", "node": mp["id"]}], "contracts": [ni, g],
})
(dest / "exists.ir.jcs").write_text(IR["canonical"](doc))
"#;
    let r = std::process::Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(root())
        .arg(&dir)
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let (doc, obligations) = setup(dir.join("exists.ir.jcs").to_str().unwrap());
    let ni_id = ni_obligation_id(&obligations);
    let empty_world = br#"[{"interface":"items","rows":[],"table_type":"unused"}]"#;
    let err = replay_ni(
        &doc,
        &obligations,
        ni_id,
        empty_world,
        empty_world,
        limits(),
    )
    .err();
    assert!(matches!(
        err,
        Some(ReplayError::UnsupportedFeature { ref feature, .. }) if feature == "exists_rows"
    ));
}

#[test]
fn shared_budget_enforces_exact_off_by_one_limits() {
    let (doc, obligations, left, right, _) =
        load_pair_case("ax-b04-wrong-sensitive-priority-base-boundary");
    let ni_id = ni_obligation_id(&obligations);
    let baseline = replay_ni(&doc, &obligations, ni_id, &left, &right, limits()).unwrap();
    let u = baseline.usage();
    assert_eq!(u.world_bytes, left.len() + right.len());

    let mut exact = limits();
    exact.world_bytes = u.world_bytes;
    exact.world_nodes = u.world_nodes;
    exact.rows = u.rows;
    exact.value_cells = u.value_cells;
    exact.evaluation_steps = u.evaluation_steps;
    exact.comparisons = u.comparisons;
    exact.path_bytes = u.path_bytes;
    exact.output_bytes = u.output_bytes;
    let tight_ok = replay_ni(&doc, &obligations, ni_id, &left, &right, exact).unwrap();
    let u = tight_ok.usage();

    type Adjust = fn(&mut ReplayLimits, &ReplayUsage);
    let checks: [(&str, ReplayResource, Adjust); 8] = [
        ("world_bytes", ReplayResource::WorldBytes, |l, u| {
            l.world_bytes = u.world_bytes - 1;
        }),
        ("world_nodes", ReplayResource::WorldNodes, |l, u| {
            l.world_nodes = u.world_nodes - 1;
        }),
        ("rows", ReplayResource::Rows, |l, u| {
            l.rows = u.rows - 1;
        }),
        ("value_cells", ReplayResource::ValueCells, |l, u| {
            l.value_cells = u.value_cells - 1;
        }),
        (
            "evaluation_steps",
            ReplayResource::EvaluationSteps,
            |l, u| {
                l.evaluation_steps = u.evaluation_steps - 1;
            },
        ),
        ("comparisons", ReplayResource::Comparisons, |l, u| {
            l.comparisons = u.comparisons - 1;
        }),
        ("path_bytes", ReplayResource::PathBytes, |l, u| {
            l.path_bytes = u.path_bytes - 1;
        }),
        ("output_bytes", ReplayResource::OutputBytes, |l, u| {
            l.output_bytes = u.output_bytes - 1;
        }),
    ];

    for (label, expected_res, adjust) in checks {
        let mut tight = exact;
        adjust(&mut tight, u);
        let err = replay_ni(&doc, &obligations, ni_id, &left, &right, tight).err();
        assert!(
            matches!(
                err,
                Some(ReplayError::ResourceLimit { resource, .. }) if resource == expected_res
            ),
            "{label}: got {err:?}"
        );
    }
}

#[test]
fn ax_b04_pair_reduction_shrinks_presence_and_value_leaks_to_single_ticket() {
    let gen_id = generator();
    let red_limits = ReductionLimits {
        replay: limits(),
        max_attempts: 16,
        max_candidate_bytes: 1_000_000,
    };

    // 1. wrong-sensitive-filter & wrong-sensitive-priority: 2 行输入对 (T1, T2) 同步缩减至 1 行 (T1)。
    for case in [
        "ax-b04-wrong-sensitive-filter-base-boundary",
        "ax-b04-wrong-sensitive-priority-base-boundary",
    ] {
        let (doc, obligations, left, right, _) = load_pair_case(case);
        let ni_id = ni_obligation_id(&obligations);
        let red = reduce_noninterference_witness(
            NoninterferenceReplayProfile::PairV0_1,
            NoninterferenceReplayInput {
                document: &doc,
                obligations: &obligations,
                obligation_id: ni_id,
                generator: &gen_id,
                world_left: &left,
                world_right: &right,
            },
            red_limits,
        )
        .unwrap();
        assert_eq!(red.attempts, 2, "{case}");
        let reduced = red
            .reduced
            .expect("2-row AX-B04 leak should reduce to 1 row");
        assert_eq!(reduced.removed_row_pairs, 1, "{case}");
        assert_eq!(
            reduced.observation.result_bytes(),
            red.original.result_bytes(),
            "{case}"
        );
        // 两侧均剩 1 行，且可通过严格双世界复核。
        let pl = json::parse(&reduced.world_left, limits().ir_json).unwrap();
        let pr = json::parse(&reduced.world_right, limits().ir_json).unwrap();
        assert_eq!(array(get(&array(&pl)[0], "rows")).len(), 1);
        assert_eq!(array(get(&array(&pr)[0], "rows")).len(), 1);
        check_ni(
            reduced.observation.canonical_bytes(),
            &doc,
            &obligations,
            ni_id,
            &reduced.world_left,
            &reduced.world_right,
            limits(),
        )
        .unwrap();
        // 缩减后的规范观察同样绝不回显敏感原文。
        let obs_text = std::str::from_utf8(reduced.observation.canonical_bytes()).unwrap();
        assert!(!obs_text.contains("a@example.test"));
        assert!(!obs_text.contains("z@example.test"));
    }

    // 2. 非 TargetViolated 情形一律 0 尝试且不删行。
    for case in [
        "ax-b04-correct-base-boundary",
        "ax-b04-correct-public-priority-diff",
        "ax-b04-correct-invalid-left",
        "pair-both-failed",
    ] {
        let (doc, obligations, left, right, _) = load_pair_case(case);
        let ni_id = ni_obligation_id(&obligations);
        let red = reduce_noninterference_witness(
            NoninterferenceReplayProfile::PairV0_1,
            NoninterferenceReplayInput {
                document: &doc,
                obligations: &obligations,
                obligation_id: ni_id,
                generator: &gen_id,
                world_left: &left,
                world_right: &right,
            },
            red_limits,
        )
        .unwrap();
        assert_eq!(red.attempts, 0, "{case}");
        assert!(red.reduced.is_none(), "{case}");
    }

    // 3. 所有行均必要时（group count 2 vs 1 与 lookup_join 1+1 行）保留原对且不漂移原因。
    for case in [
        "pair-group-sensitive-count-leak",
        "pair-lookup-join-termination-leak",
    ] {
        let (doc, obligations, left, right, _) = load_pair_case(case);
        let ni_id = ni_obligation_id(&obligations);
        let red = reduce_noninterference_witness(
            NoninterferenceReplayProfile::PairV0_1,
            NoninterferenceReplayInput {
                document: &doc,
                obligations: &obligations,
                obligation_id: ni_id,
                generator: &gen_id,
                world_left: &left,
                world_right: &right,
            },
            red_limits,
        )
        .unwrap();
        assert_eq!(red.attempts, 2, "{case}");
        assert!(red.reduced.is_none(), "{case}");
    }
}

#[test]
fn pair_reduction_enforces_attempt_and_candidate_bytes_limits() {
    let (doc, obligations, left, right, _) =
        load_pair_case("ax-b04-wrong-sensitive-priority-base-boundary");
    let ni_id = ni_obligation_id(&obligations);
    let input = NoninterferenceReplayInput {
        document: &doc,
        obligations: &obligations,
        obligation_id: ni_id,
        generator: &generator(),
        world_left: &left,
        world_right: &right,
    };

    assert_eq!(
        reduce_noninterference_witness(
            NoninterferenceReplayProfile::PairV0_1,
            input,
            ReductionLimits {
                replay: limits(),
                max_attempts: 1,
                max_candidate_bytes: 1_000_000,
            },
        )
        .err(),
        Some(ReductionError::AttemptLimit { completed: 1 })
    );

    assert_eq!(
        reduce_noninterference_witness(
            NoninterferenceReplayProfile::PairV0_1,
            input,
            ReductionLimits {
                replay: limits(),
                max_attempts: 16,
                max_candidate_bytes: 10,
            },
        )
        .err(),
        Some(ReductionError::CandidateBytesLimit { attempt: 1 })
    );
}

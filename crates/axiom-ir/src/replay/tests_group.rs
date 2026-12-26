use super::*;
use crate::{
    integer::Integer,
    replay::engine::{Detail, Engine, Val},
};
use std::sync::OnceLock;

#[path = "tests_group_reduction.rs"]
mod reduction;
#[path = "tests_group_sources.rs"]
mod sources;

fn group_dir() -> &'static std::path::Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = temp("group-v03");
        let r = std::process::Command::new("python3")
            .arg(root().join("scripts/generate-p4b-group-vectors.py"))
            .arg(&dir)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        dir
    })
    .as_path()
}

fn replay_v03(
    doc: &CanonicalDocument,
    obligations: &ObligationSet,
    id: &str,
    world: &[u8],
    limits: ReplayLimits,
) -> Result<TargetReplayObservation> {
    replay_target(
        ReplayProfile::MapFilterJoinGroupV0_3,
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

fn check_v03(
    bytes: &[u8],
    doc: &CanonicalDocument,
    obligations: &ObligationSet,
    id: &str,
    world: &[u8],
    limits: ReplayLimits,
) -> Result<TargetReplayObservation> {
    check_target_replay(
        bytes,
        ReplayProfile::MapFilterJoinGroupV0_3,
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
    let dir = group_dir();
    let (doc, obligations) = setup(dir.join(format!("{name}.ir.jcs")).to_str().unwrap());
    let world = std::fs::read(dir.join(format!("{name}.world.jcs"))).unwrap();
    let expected = json::parse(
        &std::fs::read(dir.join(format!("{name}.expected.jcs"))).unwrap(),
        limits().ir_json,
    )
    .unwrap();
    (doc, obligations, world, expected)
}

fn obligations_of_kind(obligations: &ObligationSet, kind: ObligationKind) -> Vec<&str> {
    obligations
        .obligations()
        .iter()
        .filter(|o| o.kind() == kind)
        .map(|o| o.id())
        .collect()
}

#[test]
fn python_oracle_matches_every_group_vector_and_strict_round_trip() {
    let dir = group_dir();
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
            let obs = replay_v03(&doc, &obligations, id, &world, limits()).unwrap();
            assert_eq!(
                obs.result_bytes(),
                encoded(expected_result),
                "{name} / {id}"
            );
            let checked = check_v03(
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
            assert_eq!(text(&parsed, "version"), "0.3");
            assert_eq!(text(&parsed, "profile"), REPLAY_PROFILE_V0_3);
            assert_eq!(text(&parsed, "rule_digest"), raw_digest(RULE_V0_3));
        }
    }
    // 原 21 组 206 项，加上 4 个世界 × 3 个候选（每个世界 9 + 12 + 12 项）。
    assert_eq!(checked_cases, 21 + 4 * 3);
    assert_eq!(checked_targets, 206 + 4 * (9 + 12 + 12));
}

#[test]
fn ax_b03_five_hand_scenarios_distinguish_direct_conservation_from_guarantee() {
    // 1. base: correct 全通过；wrong-single-group / wrong-unit-sum 各自直接来源守恒成立，仅 contract-guarantee 违例。
    for variant in ["correct", "wrong-single-group", "wrong-unit-sum"] {
        let (doc, obligations, world, _) = load_case(&format!("ax-b03-{variant}-base"));
        for ob in obligations.obligations() {
            if ob.kind().expectation() != "prove"
                || matches!(
                    ob.kind(),
                    ObligationKind::EffectEmpty | ObligationKind::FieldOrigin
                )
            {
                continue;
            }
            let obs = replay_v03(&doc, &obligations, ob.id(), &world, limits()).unwrap();
            let expect_violated =
                ob.kind() == ObligationKind::ContractGuarantee && variant != "correct";
            assert_eq!(
                obs.outcome(),
                if expect_violated {
                    ReplayOutcome::TargetViolated
                } else {
                    ReplayOutcome::TargetNotViolated
                },
                "{variant} / {:?}",
                ob.kind()
            );
        }
    }

    // 2. unit-one-only: wrong-unit-sum 全部 12 项动态目标在该有限输入上均未违反（证明有限未违反不等于普遍正确）。
    let (doc, obligations, world, _) = load_case("ax-b03-wrong-unit-sum-unit-one-only");
    for id in obligations_of_kind(&obligations, ObligationKind::ContractGuarantee) {
        let obs = replay_v03(&doc, &obligations, id, &world, limits()).unwrap();
        assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
    }

    // 3. zero-unit-event: 单笔 0 用量事件产生一组 (1, 0)，wrong-unit-sum (1, 1) 触发 guarantee 违例。
    for (variant, expected) in [
        ("correct", ReplayOutcome::TargetNotViolated),
        ("wrong-single-group", ReplayOutcome::TargetViolated),
        ("wrong-unit-sum", ReplayOutcome::TargetViolated),
    ] {
        let (doc, obligations, world, _) = load_case(&format!("ax-b03-{variant}-zero-unit-event"));
        let id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
        let obs = replay_v03(&doc, &obligations, id, &world, limits()).unwrap();
        assert_eq!(obs.outcome(), expected, "{variant}");
    }

    // 4. boundary (空表): 三候选均未违反，不为不存在的组造零值行。
    for variant in ["correct", "wrong-single-group", "wrong-unit-sum"] {
        let (doc, obligations, world, _) = load_case(&format!("ax-b03-{variant}-boundary"));
        let id = obligations_of_kind(&obligations, ObligationKind::GroupConservation)[0];
        let obs = replay_v03(&doc, &obligations, id, &world, limits()).unwrap();
        assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
    }

    // 5. invalid (重复 event_id EX): 输入主键冲突在分组前被拒绝。
    let (doc, obligations, world, _) = load_case("ax-b03-correct-invalid");
    let id = obligations_of_kind(&obligations, ObligationKind::GroupConservation)[0];
    let obs = replay_v03(&doc, &obligations, id, &world, limits()).unwrap();
    assert_eq!(obs.outcome(), ReplayOutcome::InputRejected);
}

#[test]
fn g1_aggregate_range_g2_conservation_and_g3_conditional_reachability() {
    // G1: group 三个兄弟聚合全部到达（count 未越界、Int sum 与 Fixed sum 各自越界并产生含 matched_rows="2"、不含伪 operands 的见证）。
    let (doc, obligations, world, _) = load_case("group-agg-overflow-all-siblings");
    let ranges = obligations_of_kind(&obligations, ObligationKind::NumericRange);
    assert_eq!(ranges.len(), 3);
    let mut violated_ranges = 0usize;
    let mut held_ranges = 0usize;
    for id in ranges {
        let obs = replay_v03(&doc, &obligations, id, &world, limits()).unwrap();
        let parsed = json::parse(obs.canonical_bytes(), limits().ir_json).unwrap();
        if obs.outcome() == ReplayOutcome::TargetViolated {
            violated_ranges += 1;
            let witness = get(get(&parsed, "result"), "witness");
            assert_eq!(text(witness, "matched_rows"), "2");
            let Value::Object(members) = witness else {
                panic!("expected witness object");
            };
            assert!(!members.iter().any(|(k, _, _)| k == "operands"));
            let ctx = array(get(get(witness, "location"), "context"));
            assert_eq!(ctx.len(), 1);
        } else {
            held_ranges += 1;
            let observation = get(get(&parsed, "result"), "observation");
            assert_eq!(text(observation, "instances"), "1");
        }
    }
    assert_eq!(held_ranges, 1);
    assert_eq!(violated_ranges, 2);
    let gc_id = obligations_of_kind(&obligations, ObligationKind::GroupConservation)[0];
    let gc = replay_v03(&doc, &obligations, gc_id, &world, limits()).unwrap();
    assert_eq!(gc.outcome(), ReplayOutcome::TargetNotViolated);
    let parsed = json::parse(gc.canonical_bytes(), limits().ir_json).unwrap();
    assert!(matches!(
        get(get(get(&parsed, "result"), "observation"), "ready"),
        Value::Bool(false)
    ));

    // G3: sum_where 未选中行含 v-1 越界算术，按条件可达性绝不故障。
    let (doc, obligations, world, _) = load_case("sum-where-unselected-skips-fault");
    let g_id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
    let obs = replay_v03(&doc, &obligations, g_id, &world, limits()).unwrap();
    assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);

    // G3 + G1: count_where / sum_where 自身越界产生含 matched_rows 的见证。
    let (doc, obligations, world, _) = load_case("agg-expr-both-overflow");
    let g_id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
    let obs = replay_v03(&doc, &obligations, g_id, &world, limits()).unwrap();
    assert_eq!(obs.outcome(), ReplayOutcome::TargetViolated);
    let parsed = json::parse(obs.canonical_bytes(), limits().ir_json).unwrap();
    assert_eq!(
        text(get(get(&parsed, "result"), "witness"), "reason"),
        "formula-fault"
    );
}

#[test]
fn local_injected_group_conservation_and_coverage_cover_all_five_p2_cases() {
    // 直接复现 docs/evidence/ir-derived-obligations-v0.2.md 中 S = (a,2),(b,0) 的 5 组局部区分例。
    let (doc, obligations, world, _) = load_case("ax-b03-correct-base");
    let gc_id = obligations_of_kind(&obligations, ObligationKind::GroupConservation)[0];
    let target = obligations
        .obligations()
        .iter()
        .find(|o| o.id() == gc_id)
        .unwrap();
    let ir = json::parse(doc.canonical_bytes(), limits().ir_json).unwrap();
    let def = json::parse(target.canonical_definition(), limits().ir_json).unwrap();
    let mut b = Budget::new(limits());
    let mut engine =
        Engine::new(&doc, &ir, &def, ObligationKind::GroupConservation, &mut b).unwrap();
    let _ = world; // 局部构造源行与输出行
    let group_id = text(get(&def, "subject"), "id");
    let group_def = engine.node_definition(group_id);
    let source_id = text(group_def, "source");
    let src_rec = engine.table_type(source_id).record_type.as_str();
    let out_rec = engine.table_type(group_id).record_type.as_str();
    let out_tbl = engine.table_type(group_id);

    fn make_src<'a>(
        e: &mut Engine<'a>,
        b: &mut Budget,
        rec: &'a str,
        acct: &str,
        eid: &str,
        units: &str,
    ) -> usize {
        let a = e.push(Val::Text(acct.into()), b).unwrap();
        let id = e.push(Val::Text(eid.into()), b).unwrap();
        let u = e.push(Val::Int(Integer::parse(units).unwrap()), b).unwrap();
        e.push(Val::Record(rec, vec![a, id, u]), b).unwrap()
    }
    fn make_out<'a>(
        e: &mut Engine<'a>,
        b: &mut Budget,
        rec: &'a str,
        acct: &str,
        cnt: &str,
        sum: &str,
    ) -> usize {
        let a = e.push(Val::Text(acct.into()), b).unwrap();
        let c = e.push(Val::Int(Integer::parse(cnt).unwrap()), b).unwrap();
        let s = e.push(Val::Int(Integer::parse(sum).unwrap()), b).unwrap();
        e.push(Val::Record(rec, vec![a, c, s]), b).unwrap()
    }

    let s_a = make_src(&mut engine, &mut b, src_rec, "a", "e1", "2");
    let s_b = make_src(&mut engine, &mut b, src_rec, "b", "e2", "0");
    let source_rows = vec![s_a, s_b];

    // 1. 正常基线: (a,1,2),(b,1,0) -> coverage & conservation 均成立。
    let o_a_ok = make_out(&mut engine, &mut b, out_rec, "a", "1", "2");
    let o_b_ok = make_out(&mut engine, &mut b, out_rec, "b", "1", "0");
    let (v, _) = engine
        .group_conservation_check(group_id, &source_rows, &[o_a_ok, o_b_ok], &mut b)
        .unwrap();
    assert!(!v);

    // 2. 遗漏零用量组 (a,1,2): coverage 失败（缺 b），conservation 的 count 全局和 (1 != 2) 报 global-aggregate。
    let mut exp_keys = engine
        .distinct_group_keys(group_def, &source_rows, &mut b)
        .unwrap();
    let mut act_keys = vec![engine.key(o_a_ok, out_tbl, &mut b).unwrap()];
    let cov_fail = engine
        .coverage(&mut exp_keys, &mut act_keys, &mut b)
        .unwrap();
    assert!(matches!(cov_fail, Some(("forward", _, 0))));
    let (v, detail) = engine
        .group_conservation_check(group_id, &source_rows, &[o_a_ok], &mut b)
        .unwrap();
    assert!(v);
    assert!(matches!(
        detail,
        Detail::GroupConservation {
            reason: Some("global-aggregate"),
            aggregate: "event_count",
            ..
        }
    ));

    // 3. 键覆盖正确但组和错误 (a,1,3),(b,1,0): conservation 报 group-aggregate (total_units)。
    let o_a_3 = make_out(&mut engine, &mut b, out_rec, "a", "1", "3");
    let (v, detail) = engine
        .group_conservation_check(group_id, &source_rows, &[o_a_3, o_b_ok], &mut b)
        .unwrap();
    assert!(v);
    assert!(matches!(
        detail,
        Detail::GroupConservation {
            reason: Some("group-aggregate"),
            aggregate: "total_units",
            ..
        }
    ));

    // 4. 全局和相同 (1+1=2) 但逐组错 (a,1,1),(b,1,1): conservation 仍报 group-aggregate！
    let o_a_1 = make_out(&mut engine, &mut b, out_rec, "a", "1", "1");
    let o_b_1 = make_out(&mut engine, &mut b, out_rec, "b", "1", "1");
    let (v, detail) = engine
        .group_conservation_check(group_id, &source_rows, &[o_a_1, o_b_1], &mut b)
        .unwrap();
    assert!(v);
    assert!(matches!(
        detail,
        Detail::GroupConservation {
            reason: Some("group-aggregate"),
            aggregate: "total_units",
            ..
        }
    ));

    // 5. 空 S、空 O -> coverage 与 conservation 均成立。
    let (v, _) = engine
        .group_conservation_check(group_id, &[], &[], &mut b)
        .unwrap();
    assert!(!v);
}

#[test]
fn conservation_key_budget_exhaustion_is_never_a_missing_group() {
    for case in [
        "ax-b03-correct-base",
        "group-empty-aggregates",
        "group-composite-capacity-exceeded",
    ] {
        let (doc, set, world, _) = load_case(case);
        let id = obligations_of_kind(&set, ObligationKind::GroupConservation)[0];
        let baseline = replay_v03(&doc, &set, id, &world, limits()).unwrap();
        assert_eq!(baseline.outcome(), ReplayOutcome::TargetNotViolated);
        let exact = ReplayLimits {
            comparisons: baseline.usage().comparisons,
            text_bytes: baseline.usage().text_bytes,
            ..limits()
        };
        let bounded = replay_v03(&doc, &set, id, &world, exact).unwrap();
        assert_eq!(bounded.result_bytes(), baseline.result_bytes());
        check_v03(bounded.canonical_bytes(), &doc, &set, id, &world, exact).unwrap();

        for resource in [ReplayResource::Comparisons, ReplayResource::TextBytes] {
            let mut short = exact;
            match resource {
                ReplayResource::Comparisons => short.comparisons -= 1,
                ReplayResource::TextBytes => short.text_bytes -= 1,
                _ => unreachable!(),
            }
            // 即使没有聚合字段或已有容量故障，也不能把查找失败当作空组继续核对。
            for result in [
                replay_v03(&doc, &set, id, &world, short),
                check_v03(bounded.canonical_bytes(), &doc, &set, id, &world, short),
            ] {
                assert!(
                    matches!(
                        result,
                        Err(ReplayError::ResourceLimit {
                            stage: ReplayStage::Evaluation,
                            resource: r,
                        }) if r == resource
                    ),
                    "{case} {resource:?}: {:?}",
                    result.map(|o| o.outcome())
                );
            }
        }
    }
}

#[test]
fn version_isolation_g4_exists_rows_rejection_and_exact_budgets() {
    assert_eq!(
        ReplayProfile::from_id(REPLAY_PROFILE_V0_3),
        Ok(ReplayProfile::MapFilterJoinGroupV0_3)
    );
    assert_eq!(
        ReplayProfile::from_id("axiom-p4-map-filter-join-group-replay-v0.4"),
        Err(ReplayError::UnsupportedProfile)
    );

    // v0.1 与 v0.2 仍拒绝 group 与 group-conservation。
    let (doc, obligations, world, _) = load_case("ax-b03-correct-base");
    let gc_id = obligations_of_kind(&obligations, ObligationKind::GroupConservation)[0];
    let tot_id = obligations_of_kind(&obligations, ObligationKind::Totality)[0];
    for old_profile in [
        ReplayProfile::MapFilterV0_1,
        ReplayProfile::MapFilterJoinV0_2,
    ] {
        assert!(matches!(
            replay_target(
                old_profile,
                ReplayInput {
                    document: &doc,
                    obligations: &obligations,
                    obligation_id: gc_id,
                    generator: &generator(),
                    world: ReplayWorldInput::Provided(&world),
                },
                limits(),
            ),
            Err(ReplayError::UnsupportedKind(
                ObligationKind::GroupConservation
            ))
        ));
        assert!(matches!(
            replay_target(
                old_profile,
                ReplayInput {
                    document: &doc,
                    obligations: &obligations,
                    obligation_id: tot_id,
                    generator: &generator(),
                    world: ReplayWorldInput::Provided(&world),
                },
                limits(),
            ),
            Err(ReplayError::UnsupportedFeature { feature, .. }) if feature == "group"
        ));
    }

    // G4: v0.3 继续拒绝 exists_rows（即使是死分支）。
    let unsup_path = hand_dir().join("unsupported.ir.jcs");
    let (unsup_doc, unsup_ob) = setup(unsup_path.to_str().unwrap());
    let unsup_id = guarantee(&unsup_ob);
    assert!(matches!(
        replay_v03(&unsup_doc, &unsup_ob, unsup_id, b"[]", limits()),
        Err(ReplayError::UnsupportedFeature { feature, .. }) if feature == "exists_rows"
    ));

    // v0.3 继续拒绝 noninterference 目标。
    let b04_path = root().join("crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-correct.jcs");
    let (b04_doc, b04_ob) = setup(b04_path.to_str().unwrap());
    let ni_id = obligations_of_kind(&b04_ob, ObligationKind::Noninterference)[0];
    assert!(matches!(
        replay_v03(&b04_doc, &b04_ob, ni_id, b"[]", limits()),
        Err(ReplayError::UnsupportedKind(
            ObligationKind::Noninterference
        ))
    ));

    // 跨 profile 严检拒绝（v0.2 观察不能通过 v0.3 check_target_replay）。
    let (b01_doc, b01_ob, b01_world) = hand("ax-b01-correct");
    let b01_id = guarantee(&b01_ob);
    let v02 = replay_target(
        ReplayProfile::MapFilterJoinV0_2,
        ReplayInput {
            document: &b01_doc,
            obligations: &b01_ob,
            obligation_id: b01_id,
            generator: &generator(),
            world: ReplayWorldInput::Provided(&b01_world),
        },
        limits(),
    )
    .unwrap();
    assert!(matches!(
        check_v03(
            v02.canonical_bytes(),
            &b01_doc,
            &b01_ob,
            b01_id,
            &b01_world,
            limits()
        ),
        Err(ReplayError::NonCanonicalObservation { .. })
    ));

    // 精确差一预算测试（AX-B03 base guarantee 与 group-agg-overflow-all-siblings）。
    let g_id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
    macro_rules! check_limit {
        ($d:expr, $o:expr, $id:expr, $w:expr, $field:ident, $resource:ident) => {{
            let mut l = limits();
            for _ in 0..10 {
                let obs = replay_v03($d, $o, $id, $w, l).unwrap();
                let used = obs.usage().$field;
                assert!(used > 0, stringify!($field));
                if l.$field == used {
                    break;
                }
                l.$field = used;
            }
            let obs = replay_v03($d, $o, $id, $w, l).unwrap();
            assert_eq!(l.$field, obs.usage().$field, stringify!($field));
            l.$field -= 1;
            assert!(
                matches!(
                    replay_v03($d, $o, $id, $w, l),
                    Err(ReplayError::ResourceLimit {
                        resource: ReplayResource::$resource,
                        ..
                    })
                ),
                stringify!($field)
            );
        }};
    }
    check_limit!(&doc, &obligations, g_id, &world, comparisons, Comparisons);
    check_limit!(&doc, &obligations, g_id, &world, digit_work, DigitWork);
    check_limit!(
        &doc,
        &obligations,
        g_id,
        &world,
        evaluation_steps,
        EvaluationSteps
    );
    check_limit!(&doc, &obligations, g_id, &world, value_cells, ValueCells);
    check_limit!(&doc, &obligations, g_id, &world, rows, Rows);
    check_limit!(&doc, &obligations, g_id, &world, output_bytes, OutputBytes);

    let (ov_doc, ov_ob, ov_world, _) = load_case("group-agg-overflow-all-siblings");
    let ov_id = obligations_of_kind(&ov_ob, ObligationKind::Totality)[0];
    check_limit!(&ov_doc, &ov_ob, ov_id, &ov_world, path_bytes, PathBytes);
}

#[test]
fn ax_b03_local_diagnosis_explains_missing_group_and_aggregate_mismatch_without_changing_observation()
 {
    let gen_id = generator();
    let g_input = |doc, obligations, id, world| ReplayInput {
        document: doc,
        obligations,
        obligation_id: id,
        generator: &gen_id,
        world: ReplayWorldInput::Provided(world),
    };

    // 1. correct: TargetNotViolated -> NotApplicable，规范观察原样不变。
    let (doc, obligations, world, _) = load_case("ax-b03-correct-base");
    let g_id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
    let plain = replay_v03(&doc, &obligations, g_id, &world, limits()).unwrap();
    let diag = diagnose_target(
        ReplayProfile::MapFilterJoinGroupV0_3,
        g_input(&doc, &obligations, g_id, &world),
        limits(),
    )
    .unwrap();
    assert_eq!(diag.diagnosis, RowDiagnosis::NotApplicable);
    assert_eq!(diag.observation.canonical_bytes(), plain.canonical_bytes());
    assert_eq!(diag.observation.usage(), plain.usage());

    // 2. wrong-single-group: 定位 E1 缺少分组键 account_id = "A1"。
    let (doc, obligations, world, _) = load_case("ax-b03-wrong-single-group-base");
    let g_id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
    let plain = replay_v03(&doc, &obligations, g_id, &world, limits()).unwrap();
    let diag = diagnose_target(
        ReplayProfile::MapFilterJoinGroupV0_3,
        g_input(&doc, &obligations, g_id, &world),
        limits(),
    )
    .unwrap();
    assert_eq!(diag.observation.canonical_bytes(), plain.canonical_bytes());
    assert_eq!(diag.observation.usage(), plain.usage());
    let RowDiagnosis::Explained(row) = &diag.diagnosis else {
        panic!("expected MissingGroupRow, got {:?}", diag.diagnosis);
    };
    assert_eq!(row.path, ["expression", "body", "none", "value"]);
    assert_eq!(row.input, "usage_events");
    assert_eq!(row.key_field, "event_id");
    assert_eq!(row.key, "E1");
    assert_eq!(row.output, "account_usage");
    assert_eq!(
        row.issue,
        RowIssue::MissingGroupRow {
            group_field: "account_id".into(),
            group_key: "A1".into(),
        }
    );
    let rendered = row.to_string();
    assert!(rendered.contains("account_id") && rendered.contains("A1"));

    // 3. wrong-unit-sum (base): 定位 E1 分组 A1 的 total_units (sum_where) 应为 10，实际为 2。
    let (doc, obligations, world, _) = load_case("ax-b03-wrong-unit-sum-base");
    let g_id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
    let plain = replay_v03(&doc, &obligations, g_id, &world, limits()).unwrap();
    let diag = diagnose_target(
        ReplayProfile::MapFilterJoinGroupV0_3,
        g_input(&doc, &obligations, g_id, &world),
        limits(),
    )
    .unwrap();
    assert_eq!(diag.observation.canonical_bytes(), plain.canonical_bytes());
    assert_eq!(diag.observation.usage(), plain.usage());
    let RowDiagnosis::Explained(row) = &diag.diagnosis else {
        panic!("expected AggregateMismatch, got {:?}", diag.diagnosis);
    };
    assert_eq!(row.path, ["expression", "body", "some", "and"]);
    assert_eq!(row.key, "E1");
    assert_eq!(
        row.issue,
        RowIssue::AggregateMismatch {
            group_field: "account_id".into(),
            group_key: "A1".into(),
            output_field: "total_units".into(),
            aggregate_op: "sum_where",
            expected: Integer::parse("10").unwrap(),
            actual: Integer::parse("2").unwrap(),
        }
    );
    let rendered = row.to_string();
    assert!(rendered.contains("sum_where") && rendered.contains("10") && rendered.contains("2"));

    // 4. 含敏感字段声明时必须退回 Unavailable。
    let sens_doc = with_sensitive_declaration(&doc);
    let sens_ob = super::obligations(&sens_doc);
    let sens_g = obligations_of_kind(&sens_ob, ObligationKind::ContractGuarantee)[0];
    let sens_diag = diagnose_target(
        ReplayProfile::MapFilterJoinGroupV0_3,
        g_input(&sens_doc, &sens_ob, sens_g, &world),
        limits(),
    )
    .unwrap();
    assert_eq!(sens_diag.diagnosis, RowDiagnosis::Unavailable);
}

#[test]
fn ax_b03_witness_reduction_prunes_unrelated_rows_and_preserves_exact_diagnosis() {
    let gen_id = generator();
    let red_limits = ReductionLimits {
        replay: limits(),
        max_attempts: 16,
        max_candidate_bytes: 1_000_000,
    };

    // 1. wrong-single-group (base, 3 rows E1/E2/E3) -> 缩减至 1 行 E1。
    let (doc, obligations, world, _) = load_case("ax-b03-wrong-single-group-base");
    let g_id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
    let red = reduce_witness(
        ReplayProfile::MapFilterJoinGroupV0_3,
        ReplayInput {
            document: &doc,
            obligations: &obligations,
            obligation_id: g_id,
            generator: &gen_id,
            world: ReplayWorldInput::Provided(&world),
        },
        red_limits,
    )
    .unwrap();
    assert_eq!(red.attempts, 3);
    let reduced = red.reduced.expect("single-group should reduce to 1 row");
    assert_eq!(reduced.removed_rows, 2);
    assert_eq!(reduced.replay.diagnosis, red.original.diagnosis);
    let parsed = json::parse(&reduced.world, limits().ir_json).unwrap();
    assert_eq!(array(get(&array(&parsed)[0], "rows")).len(), 1);
    check_v03(
        reduced.replay.observation.canonical_bytes(),
        &doc,
        &obligations,
        g_id,
        &reduced.world,
        limits(),
    )
    .unwrap();

    // 2. wrong-unit-sum (base, 3 rows: E1/A1, E2/A1, E3/A2) -> 删除无关账户 E3/A2，保留 A1 组 2 行。
    let (doc, obligations, world, _) = load_case("ax-b03-wrong-unit-sum-base");
    let g_id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
    let red = reduce_witness(
        ReplayProfile::MapFilterJoinGroupV0_3,
        ReplayInput {
            document: &doc,
            obligations: &obligations,
            obligation_id: g_id,
            generator: &gen_id,
            world: ReplayWorldInput::Provided(&world),
        },
        red_limits,
    )
    .unwrap();
    assert_eq!(red.attempts, 3);
    let reduced = red
        .reduced
        .expect("unit-sum should prune unrelated account A2");
    assert_eq!(reduced.removed_rows, 1);
    assert_eq!(reduced.replay.diagnosis, red.original.diagnosis);
    let parsed = json::parse(&reduced.world, limits().ir_json).unwrap();
    assert_eq!(array(get(&array(&parsed)[0], "rows")).len(), 2);
    check_v03(
        reduced.replay.observation.canonical_bytes(),
        &doc,
        &obligations,
        g_id,
        &reduced.world,
        limits(),
    )
    .unwrap();

    // 3. zero-unit-event (1 row): 已无法再删。
    let (doc, obligations, world, _) = load_case("ax-b03-wrong-unit-sum-zero-unit-event");
    let g_id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
    let red = reduce_witness(
        ReplayProfile::MapFilterJoinGroupV0_3,
        ReplayInput {
            document: &doc,
            obligations: &obligations,
            obligation_id: g_id,
            generator: &gen_id,
            world: ReplayWorldInput::Provided(&world),
        },
        red_limits,
    )
    .unwrap();
    assert_eq!(red.attempts, 1);
    assert!(red.reduced.is_none());

    // 4. correct: 0 尝试。
    let (doc, obligations, world, _) = load_case("ax-b03-correct-base");
    let g_id = obligations_of_kind(&obligations, ObligationKind::ContractGuarantee)[0];
    let red = reduce_witness(
        ReplayProfile::MapFilterJoinGroupV0_3,
        ReplayInput {
            document: &doc,
            obligations: &obligations,
            obligation_id: g_id,
            generator: &gen_id,
            world: ReplayWorldInput::Provided(&world),
        },
        red_limits,
    )
    .unwrap();
    assert_eq!(red.attempts, 0);
    assert!(red.reduced.is_none());
}

//! 在独立双输入样本中补充保证。保留原题保证与实现，另核对单独调整筛选来源。
use super::*;
use ReplayOutcome::{TargetNotViolated, TargetViolated};

const REQUIREMENT: OutputKeyRequirement<'static> = OutputKeyRequirement {
    input: "orders",
    output: "net_orders",
    key: "order_id",
};

pub(super) fn supplement<'a>(
    p: &'a VerificationPreview<'_>,
    change: impl FnOnce(&mut Value),
) -> VerificationPreview<'a> {
    let budget = limits().obligations.ir_json;
    let mut ir = json::parse(p.document().canonical_bytes(), budget).unwrap();
    let mut entry = json::parse(
        br#"{
        "id":"","definition":{"kind":"formula","role":"guarantee","expression":{
            "op":"forall_rows","table":{"kind":"output","name":"net_orders"},
            "body":{"op":"match_option","result_type":{"kind":"bool"},
                "subject":{"op":"lookup","table":{"kind":"input","name":"orders"},
                    "keys":[{"op":"field","field":"order_id","record":{"op":"bound","index":"0"}}]},
                "none":{"op":"literal_bool","value":false},
                "some":{"op":"literal_bool","value":true}}
        }}}"#,
        budget,
    )
    .unwrap();
    let def = member_mut(&mut entry, "definition");
    change(member_mut(def, "expression"));
    let id = content_id(
        &IrVersion::V0_2.domain(ContentKind::Contract),
        &encoded(def),
    );
    *member_mut(&mut entry, "id") = Value::String(id);
    array_mut(member_mut(&mut ir, "contracts")).push(entry);
    let doc = normalize_document(&encoded(&ir), budget).unwrap();
    preview_verification(
        doc.canonical_bytes(),
        p.world_bytes(),
        &generator(),
        None,
        limits(),
    )
    .unwrap()
}

pub(super) fn check_observations(p: &VerificationPreview<'_>, count: usize, failing: &[&str]) {
    assert_eq!(p.steps().len(), 12 + count);
    assert_eq!(p.pending_targets().count(), 8 + count);
    let observed = guarantees::observed(p);
    assert_eq!(observed.len(), count);
    let mut violations = 0;
    let mut coverage = 0;
    for (o, t) in p.pending_targets() {
        assert!(t.request.is_none());
        let obs = &t.replay.observation;
        if o.kind() == ObligationKind::RowCoverage {
            assert_eq!(t.replay.reason, Some("双向键匹配均成立"));
            coverage += 1;
        }
        let failed = observed
            .iter()
            .any(|(id, target, _)| failing.contains(&id.as_str()) && *target == o.id());
        assert_eq!(
            obs.outcome(),
            if failed {
                TargetViolated
            } else {
                TargetNotViolated
            }
        );
        if failed {
            assert_eq!(t.replay.reason, Some("false"));
            violations += 1;
        }
        check_target_replay(
            obs.canonical_bytes(),
            ReplayProfile::MapFilterV0_1,
            ReplayInput {
                document: p.document(),
                obligations: p.obligations(),
                obligation_id: o.id(),
                generator: &p.generator,
                world: ReplayWorldInput::Provided(p.world_bytes()),
            },
            limits().replay,
        )
        .unwrap();
    }
    assert_eq!(coverage, 2);
    assert_eq!(violations, failing.len());
}

fn check_report(report: &str, before: &VerificationPreview<'_>, after: &VerificationPreview<'_>) {
    let (original, changed) = report.split_once("候选规范与实现").unwrap();
    let summary = original.split_once("仅限本次输入").unwrap().0;
    for (label, p, section) in [("原始", before, original), ("候选", after, changed)] {
        let details = section.split_once(&format!("{label}义务与观察")).unwrap().1;
        orders::check_section(p, details);
        for (contract, target, digest) in guarantees::observed(p) {
            assert!(summary.contains(&contract));
            assert!(summary.contains(&format!("{label}目标 {target}，观察 {digest}")));
        }
        let proofs = p.steps().len() - 1;
        assert!(details.contains(&format!("独立规则或证书验证 0/{proofs}")));
        assert!(details.contains(&format!("依赖 backend-attestation 的声明 0/{proofs}")));
        for pin in [
            p.world_digest(),
            p.document().document_id(),
            p.obligations().artifact_digest(),
        ] {
            assert!(summary.contains(pin));
        }
    }
    assert_eq!(report.matches("双向键匹配均成立").count(), 4);
    for term in [
        "前提未变",
        "接口未变",
        "类型及字段标签未变",
        "逐行读取输出",
        "expression/body/none",
    ] {
        assert!(report.contains(term), "{term}");
    }
    assert!(!report.contains("超出当前可解释范围"));
}

#[test]
fn a_new_guarantee_exposes_x_before_the_source_changes() {
    let (doc, _, w) = hand(AX_B01[0]);
    for orders in [&w, &selected(&w, &[2])] {
        let world = &with_settled_x(orders);
        let base = two_inputs(&doc, world, true);
        let strict = supplement(&base, |_| {});
        let changed = two_inputs(&doc, world, false);
        let fixed = supplement(&changed, |_| {});
        let original = &guarantees::observed(&base)[0].0;
        let added = &guarantees::observed(&strict)
            .into_iter()
            .find(|(id, _, _)| id != original)
            .unwrap()
            .0;
        check_observations(&base, 1, &[]);
        check_observations(&strict, 2, &[added]);
        check_observations(&fixed, 2, &[]);

        let read = |p: &VerificationPreview<'_>| {
            computed_net_orders(p.document(), p.obligations(), world).1
        };
        let mut expected = std::collections::BTreeMap::new();
        if orders == &w {
            expected.insert("a".to_owned(), "0".to_owned());
            expected.insert("b".to_owned(), "15".to_owned());
        }
        assert_eq!(read(&fixed), expected);
        expected.insert("x".to_owned(), "8".to_owned());
        assert_eq!(read(&base), expected);
        assert_eq!(read(&strict), expected);

        let unconfirmed = base.explain_change(&strict, 64_000).unwrap();
        let addition = base
            .explain_change_with_output_key_requirement(&strict, &REQUIREMENT, 64_000)
            .unwrap();
        let repair = strict.explain_change(&fixed, 64_000).unwrap();
        for report in [&unconfirmed, &addition] {
            check_report(report, &base, &strict);
            for phrase in [
                "保证有变化",
                "节点或输出绑定未变",
                "原保证在两侧均未违反",
                r#"输出键 "x" 不在 "orders" 中，该保证未查此键"#,
                r#"输出 "order_id" = "x" 在输入 "orders" 中不存在"#,
                &format!("保留原保证 {original}"),
                &format!("单独补充保证 {added}"),
                "候选仍有 1 项违反",
            ] {
                assert!(report.contains(phrase), "{phrase}");
            }
            assert!(!report.contains("实现修正"));
        }
        assert!(
            unconfirmed.contains("是否遗漏业务约束未确定") && !unconfirmed.contains("原保证遗漏")
        );
        assert!(addition.contains("原保证遗漏") && addition.contains("来源未经认证"));
        assert_eq!(
            base.explain_change_with_output_key_requirement(&strict, &REQUIREMENT, addition.len())
                .unwrap(),
            addition
        );
        assert!(matches!(
            base.explain_change_with_output_key_requirement(
                &strict,
                &REQUIREMENT,
                addition.len() - 1
            ),
            Err(ExplanationError::OutputLimit)
        ));
        let removal = strict.explain_change(&base, 64_000).unwrap();
        check_report(&removal, &strict, &base);
        assert!(removal.contains(&format!("单独移除保证 {added}")));
        assert!(removal.contains("保证削弱") && removal.contains("输出未变"));
        assert!(removal.contains(r#"输出键 "x" 不在 "orders" 中"#));
        assert!(!removal.contains("实现修正") && !removal.contains("候选仍有"));
        check_report(&repair, &strict, &fixed);
        assert!(repair.contains("保证未变") && repair.contains("节点或输出绑定有变化"));
        assert_eq!(repair.matches("实现修正").count(), 1);
        assert!(repair.contains(r#"候选不再列出输出键 "x""#) && !repair.contains("候选仍有"));
        assert_eq!(repair.contains("输出为空，没有执行逐行查找"), orders != &w);
        if orders == &w {
            assert!(repair.contains("查到 2 行（some），未查到 1 行（none）"));
            assert!(repair.contains("查到 2 行（some），未查到 0 行（none）"));
        }
        let single = strict.explain(64_000).unwrap();
        assert!(
            single.contains("expression/body/none") && single.contains(r#"输出 "order_id" = "x""#)
        );
        eprintln!(
            "补充前后同一输出 {expected:?}，修正后 {:?}（分）\n{addition}\n{repair}",
            read(&fixed)
        );
    }
}

#[test]
fn a_different_input_must_reproduce_the_failed_lookup_not_just_the_target() {
    let (doc, _, w) = hand(AX_B01[0]);
    let original = &with_settled_x(&w);
    let base = two_inputs(&doc, original, true);
    let strict = supplement(&base, |_| {});
    let (target, old) = strict
        .pending_targets()
        .find(|(_, t)| t.replay.observation.outcome() == TargetViolated)
        .unwrap();
    let (contract, _, _) = guarantees::observed(&strict)
        .into_iter()
        .find(|(_, id, _)| *id == target.id())
        .unwrap();
    let empty = selected(&w, &[]);
    let x = other_with_settled_x(&selected(&w, &[2]));
    // 分别手选两张表的行。只删 orders 的行也可能引入新的查找失败。
    for (world, missing) in [
        (
            two_tables(&empty, other_with_settled_x(&w).as_bytes()),
            &["a", "b", "x"][..],
        ),
        (two_tables(&empty, x.as_bytes()), &["x"]),
        (two_tables(&empty, &selected(&w, &[1])), &["b"]),
        (two_tables(&empty, &empty), &[]),
    ] {
        let p = preview_verification(
            strict.document().canonical_bytes(),
            &world,
            &generator(),
            None,
            limits(),
        )
        .unwrap();
        assert_eq!(
            p.obligations().artifact_digest(),
            strict.obligations().artifact_digest()
        );
        assert_ne!(p.world_digest(), strict.world_digest());
        let failed = (!missing.is_empty()).then_some(contract.as_str());
        check_observations(&p, 2, failed.as_slice());
        let report = p.explain(64_000).unwrap();
        assert_eq!(
            report.matches("expression/body/none ·").count(),
            missing.len()
        );
        for key in missing {
            assert!(report.contains(&format!(
                r#"输出 "order_id" = "{key}" 在输入 "orders" 中不存在"#
            )));
        }
        assert_eq!(
            report.contains("输出为空，没有执行逐行查找"),
            missing.is_empty()
        );
        assert!(matches!(
            check_target_replay(
                old.replay.observation.canonical_bytes(),
                ReplayProfile::MapFilterV0_1,
                ReplayInput {
                    document: p.document(),
                    obligations: p.obligations(),
                    obligation_id: target.id(),
                    generator: &p.generator,
                    world: ReplayWorldInput::Provided(&world),
                },
                limits().replay,
            ),
            Err(ReplayError::NonCanonicalObservation { .. })
        ));
    }
}

#[test]
fn the_requirement_must_match_the_complete_output_lookup() {
    let (doc, _, w) = hand(AX_B01[0]);
    let world = &with_settled_x(&w);
    let base = two_inputs(&doc, world, true);
    let strict = supplement(&base, |_| {});
    let rejects = |p: &VerificationPreview<'_>, req: OutputKeyRequirement<'_>| {
        assert!(matches!(
            base.explain_change_with_output_key_requirement(p, &req, 64_000),
            Err(ExplanationError::Binding("output key requirement"))
        ));
    };
    rejects(&base, REQUIREMENT);
    for bad in [
        OutputKeyRequirement {
            input: "other",
            ..REQUIREMENT
        },
        OutputKeyRequirement {
            output: "orders",
            ..REQUIREMENT
        },
        OutputKeyRequirement {
            key: "net_cents",
            ..REQUIREMENT
        },
    ] {
        rejects(&strict, bad);
    }
    for method in ["other", "output", "literal", "none", "some"] {
        let candidate = supplement(&base, |root| {
            let body = member_mut(root, "body");
            let lookup = member_mut(body, "subject");
            match method {
                "other" => {
                    *member_mut(member_mut(lookup, "table"), "name") = Value::String("other".into())
                }
                "output" => {
                    let table = member_mut(lookup, "table");
                    *member_mut(table, "kind") = Value::String("output".into());
                    *member_mut(table, "name") = Value::String("net_orders".into());
                }
                "literal" => {
                    array_mut(member_mut(lookup, "keys"))[0] = json::parse(
                        br#"{"op":"literal_text","value":"x"}"#,
                        limits().obligations.ir_json,
                    )
                    .unwrap()
                }
                _ => *member_mut(member_mut(body, method), "value") = Value::Bool(method == "none"),
            }
        });
        rejects(&candidate, REQUIREMENT);
        let report = base.explain_change(&candidate, 64_000).unwrap();
        assert!(report.contains("归因未确定") && !report.contains("原保证遗漏"));
        assert!(!report.contains("单独补充保证") && !report.contains("expression/body/none"));
    }
    let different = with_settled_x(&selected(&w, &[2]));
    let different = two_inputs(&doc, &different, true);
    assert!(matches!(
        different.explain_change_with_output_key_requirement(&strict, &REQUIREMENT, 64_000),
        Err(ExplanationError::Binding("comparison world"))
    ));
    let foreign = GeneratorIdentity::new(&format!("sha256:{}", "d".repeat(64))).unwrap();
    let foreign = preview_verification(
        strict.document().canonical_bytes(),
        world,
        &foreign,
        None,
        limits(),
    )
    .unwrap();
    assert!(matches!(
        base.explain_change_with_output_key_requirement(&foreign, &REQUIREMENT, 64_000),
        Err(ExplanationError::Binding("comparison generator"))
    ));
}

#[test]
fn only_an_isolated_addition_with_a_distinguishing_input_identifies_an_omission() {
    let (doc, _, w) = hand(AX_B01[0]);
    let world = &with_settled_x(&w);
    let base = two_inputs(&doc, world, true);
    let strict = supplement(&base, |_| {});
    let unrelated = two_inputs(&doc, world, false);
    let report = unrelated
        .explain_change_with_output_key_requirement(&strict, &REQUIREMENT, 64_000)
        .unwrap();
    assert!(report.contains("节点或输出绑定有变化") && report.contains("保证有变化"));
    assert!(report.contains("归因未确定") && !report.contains("原保证遗漏"));
    let budget = limits().obligations.ir_json;
    for role in ["assume", "guarantee"] {
        let mut ir = json::parse(base.document().canonical_bytes(), budget).unwrap();
        let entry = array_mut(member_mut(&mut ir, "contracts"))
            .iter_mut()
            .find(|c| text(get(c, "definition"), "role") == role)
            .unwrap();
        let def = member_mut(entry, "definition");
        *member_mut(def, "expression") =
            json::parse(br#"{"op":"literal_bool","value":true}"#, budget).unwrap();
        let id = content_id(
            &IrVersion::V0_2.domain(ContentKind::Contract),
            &encoded(def),
        );
        *member_mut(entry, "id") = Value::String(id);
        let doc = normalize_document(&encoded(&ir), budget).unwrap();
        let before =
            preview_verification(doc.canonical_bytes(), world, &generator(), None, limits())
                .unwrap();
        let report = before
            .explain_change_with_output_key_requirement(&strict, &REQUIREMENT, 64_000)
            .unwrap();
        assert!(report.contains("归因未确定") && !report.contains("单独补充保证"));
        assert!(!report.contains("原保证遗漏") && !report.contains("实现修正"));
    }
    // 两张表具有相同的键，或两张表都为空。只有契约变化，没有区分见证。
    for rows in [&[0, 1][..], &[]] {
        let world = with_settled_x(&selected(&w, rows));
        let base = two_inputs(&doc, &world, true);
        let strict = supplement(&base, |_| {});
        check_observations(&strict, 2, &[]);
        let report = base
            .explain_change_with_output_key_requirement(&strict, &REQUIREMENT, 64_000)
            .unwrap();
        assert!(report.contains("单独补充保证") && report.contains("归因未确定"));
        assert!(!report.contains("原保证遗漏") && !report.contains("expression/body/none"));
        let removal = strict.explain_change(&base, 64_000).unwrap();
        assert!(removal.contains("归因未确定") && !removal.contains("保证削弱"));
    }
}

#[test]
fn a_remaining_or_new_unmatched_key_keeps_its_own_failure() {
    let (doc, _, w) = hand(AX_B01[0]);
    let (drop_zero, _, _) = hand(AX_B01[2]);
    let world = &two_tables(&selected(&w, &[2]), &selected(&w, &[0, 1]));
    let both = two_inputs(&doc, world, true);
    let partial = two_inputs(&drop_zero, world, true);
    let before = supplement(&both, |_| {});
    let after = supplement(&partial, |_| {});
    let report = before.explain_change(&after, 64_000).unwrap();
    check_report(&report, &before, &after);
    for phrase in [
        r#"候选不再列出输出键 "a""#,
        r#"输出键 "b" 仍在，仍违反该保证"#,
        "候选仍有 1 项违反",
    ] {
        assert!(report.contains(phrase), "{phrase}");
    }
    assert!(!report.contains("实现修正"));
    let reverse = after.explain_change(&before, 64_000).unwrap();
    assert!(reverse.contains(r#"候选新增了输入 "orders" 中不存在的输出键 "a""#));
    assert_eq!(reverse.matches("expression/body/none ·").count(), 3);
    assert!(!reverse.contains("实现修正"));
}

#[test]
fn a_key_lookup_repair_cannot_hide_an_original_amount_failure() {
    let (doc, _, w) = hand(AX_B01[1]);
    let world = &with_settled_x(&w);
    let base = two_inputs(&doc, world, true);
    let changed = two_inputs(&doc, world, false);
    let before = supplement(&base, |_| {});
    let after = supplement(&changed, |_| {});
    let addition = base
        .explain_change_with_output_key_requirement(&before, &REQUIREMENT, 64_000)
        .unwrap();
    assert!(addition.contains("候选仍有 2 项违反") && addition.contains("归因未确定"));
    assert!(!addition.contains("原保证遗漏"));
    let report = before.explain_change(&after, 64_000).unwrap();
    check_report(&report, &before, &after);
    assert_eq!(report.matches("实现修正").count(), 1);
    for phrase in [
        r#"候选不再列出输出键 "x""#,
        "候选仍有 1 项违反",
        r#"仍算错 · "order_id" = "a""#,
        r#"仍算错 · "order_id" = "b""#,
    ] {
        assert!(report.contains(phrase), "{phrase}");
    }
    let new_failure = after.explain_change(&before, 64_000).unwrap();
    assert!(new_failure.contains("候选新增违反") && new_failure.contains("候选仍有 2 项违反"));
}

#[test]
fn a_matching_key_does_not_authorize_an_unsettled_order() {
    let (doc, _, w) = hand(AX_B01[0]);
    let c = selected(&w, &[2]);
    let other = std::str::from_utf8(&c)
        .unwrap()
        .replace(r#""member":"pending""#, r#""member":"settled""#);
    let world = &two_tables(&c, other.as_bytes());
    let base = two_inputs(&doc, world, true);
    let strict = supplement(&base, |_| {});
    let original = &guarantees::observed(&base)[0].0;
    check_observations(&strict, 2, &[original]);
    let report = base
        .explain_change_with_output_key_requirement(&strict, &REQUIREMENT, 64_000)
        .unwrap();
    assert!(report.contains("expression/body/else/some") && report.contains("候选仍有 1 项违反"));
    assert!(report.contains("查到 1 行（some），未查到 0 行（none）"));
    assert!(!report.contains("expression/body/none") && !report.contains("原保证遗漏"));
}

#[test]
fn rejected_worlds_and_program_faults_do_not_establish_missing_keys() {
    let (doc, _, w) = hand(AX_B01[0]);
    let b = selected(&w, &[1]);
    let bad = String::from_utf8(b.clone())
        .unwrap()
        .replace(r#""value":"20""#, r#""value":"4""#);
    for (world, reason) in [
        (two_tables(&selected(&w, &[0, 0]), &b), "duplicate-key"),
        (two_tables(bad.as_bytes(), &b), "输入未通过前置条件检查"),
        (two_tables(&b, bad.as_bytes()), "program-fault"),
    ] {
        let base = two_inputs(&doc, &world, true);
        let strict = supplement(&base, |_| {});
        let changed = two_inputs(&doc, &world, false);
        let fixed = supplement(&changed, |_| {});
        for report in [
            base.explain_change_with_output_key_requirement(&strict, &REQUIREMENT, 64_000)
                .unwrap(),
            strict.explain_change(&fixed, 64_000).unwrap(),
        ] {
            assert!(report.contains(reason) && report.contains("归因未确定"));
            for absent in [
                "实现修正",
                "原保证遗漏",
                "expression/body/none",
                "原本未触发",
            ] {
                assert!(!report.contains(absent), "{absent}");
            }
        }
    }
}

#[test]
fn nonpublic_declarations_hide_the_requirement_and_the_output_keys() {
    let (doc, _, w) = hand(AX_B01[0]);
    let world = &with_settled_x(&w);
    let base = two_inputs(&doc, world, true);
    let strict = supplement(&base, |_| {});
    let secret = crate::replay::tests::with_sensitive_declaration(strict.document());
    let hidden = preview_verification(
        secret.canonical_bytes(),
        world,
        &generator(),
        None,
        limits(),
    )
    .unwrap();
    let (target, failure) = hidden
        .pending_targets()
        .find(|(_, t)| t.replay.observation.outcome() == TargetViolated)
        .unwrap();
    assert_eq!(failure.replay.diagnosis, RowDiagnosis::Unavailable);
    let run = reduce_witness(
        ReplayProfile::MapFilterV0_1,
        ReplayInput {
            document: hidden.document(),
            obligations: hidden.obligations(),
            obligation_id: target.id(),
            generator: &hidden.generator,
            world: ReplayWorldInput::Provided(world),
        },
        ReductionLimits {
            replay: limits().replay,
            max_attempts: 0,
            max_candidate_bytes: 0,
        },
    )
    .unwrap();
    assert!(run.reduced.is_none() && run.attempts == 0);
    for report in [
        hidden.explain(64_000).unwrap(),
        base.explain_change_with_output_key_requirement(&hidden, &REQUIREMENT, 64_000)
            .unwrap(),
        hidden.explain_change(&strict, 64_000).unwrap(),
    ] {
        assert!(report.contains("含非公开字段"));
        for phrase in [
            r#""x""#,
            "net_orders",
            "order_id",
            "外部要求",
            "expression/body/none",
        ] {
            assert!(!report.contains(phrase), "{phrase}");
        }
    }
}

#[test]
fn lookup_diagnostics_use_the_new_targets_remaining_budget() {
    let (doc, _, w) = hand(AX_B01[0]);
    let world = &two_tables(&selected(&w, &[]), &selected(&w, &[0, 1]));
    let base = two_inputs(&doc, world, true);
    let strict = supplement(&base, |_| {});
    let mut budget = limits();
    budget.replay.evaluation_steps = strict
        .pending_targets()
        .map(|(_, t)| t.replay.usage.evaluation_steps)
        .max()
        .unwrap();
    let limited = preview_verification(
        strict.document().canonical_bytes(),
        world,
        &generator(),
        None,
        budget,
    )
    .unwrap();
    let (target, _) = limited
        .pending_targets()
        .find(|(_, t)| t.replay.reason == Some("false"))
        .unwrap();
    let report = base.explain_change_with_output_key_requirement(&limited, &REQUIREMENT, 64_000);
    assert!(
        matches!(report, Err(ExplanationError::Replay {
        ref obligation, source: ReplayError::ResourceLimit {
            stage: ReplayStage::Diagnosis, resource: ReplayResource::EvaluationSteps,
        }
    }) if obligation == target.id()),
        "{report:?}"
    );
}

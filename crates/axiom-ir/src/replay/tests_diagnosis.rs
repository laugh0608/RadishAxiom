use super::*;
use crate::{document::normalize_document, normalization::content_id, version::ContentKind};

fn diagnose(
    d: &CanonicalDocument,
    s: &ObligationSet,
    id: &str,
    w: &[u8],
    l: ReplayLimits,
) -> Result<DiagnosedReplay> {
    diagnose_target(
        ReplayProfile::MapFilterV0_1,
        provided(d, s, id, w, &generator()),
        l,
    )
}

fn explained(r: &DiagnosedReplay) -> &RowViolation {
    assert_eq!(r.observation.outcome(), ReplayOutcome::TargetViolated);
    let RowDiagnosis::Explained(row) = &r.diagnosis else {
        panic!("expected a row violation, got {:?}", r.diagnosis)
    };
    let result = result(&r.observation);
    let witness = get(&result, "witness");
    assert_eq!(text(witness, "contract"), row.contract);
    assert_eq!(text(witness, "reason"), "false");
    assert_eq!(
        encoded(get(get(witness, "cause"), "path")),
        br#"["expression"]"#
    );
    assert_eq!(row.input, "orders");
    assert_eq!(row.key_field, "order_id");
    assert_eq!(row.output, "net_orders");
    row
}

fn inspect_tables<T>(
    d: &CanonicalDocument,
    s: &ObligationSet,
    w: &[u8],
    inspect: impl FnOnce(&engine::Engine<'_>, ReplayOutcome) -> T,
) -> T {
    let ir = json::parse(d.canonical_bytes(), limits().ir_json).unwrap();
    let target = s
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::ContractGuarantee)
        .unwrap();
    let def = json::parse(target.canonical_definition(), limits().ir_json).unwrap();
    let mut b = Budget::new(limits());
    let mut e = engine::Engine::new(d, &ir, &def, target.kind(), &mut b).unwrap();
    let (j, root) = Json::parse(w, &mut b).unwrap();
    let (_, outcome) = e.run(&j, root, &mut b).unwrap();
    inspect(&e, outcome)
}

fn inspect_guarantee(name: &str, inspect: impl FnOnce(&engine::Engine<'_>, ReplayOutcome)) {
    let (d, s, w) = hand(name);
    inspect_tables(&d, &s, &w, inspect);
}

// 仅供公开合成订单的展示测试。规范观察不含整张输出表，另用相同材料执行一次。
pub(crate) fn computed_net_orders(
    d: &CanonicalDocument,
    s: &ObligationSet,
    w: &[u8],
) -> (ReplayOutcome, std::collections::BTreeMap<String, String>) {
    inspect_tables(d, s, w, |e, outcome| {
        let table = &e.computed[e.interfaces[&("output", "net_orders")]];
        assert!(table.ok);
        let mut amounts = std::collections::BTreeMap::new();
        for &row in table.rows.iter() {
            let engine::Val::Text(key) = &e.values[e.field(row, "order_id")] else {
                panic!("expected order key")
            };
            let engine::Val::Int(net) = &e.values[e.field(row, "net_cents")] else {
                panic!("expected net amount")
            };
            assert!(amounts.insert(key.clone(), net.as_str().into()).is_none());
        }
        (outcome, amounts)
    })
}

#[test]
fn correct_net_amounts_are_present_in_the_computed_output() {
    inspect_guarantee("ax-b01-correct", |e, outcome| {
        assert_eq!(outcome, ReplayOutcome::TargetNotViolated);
        let out = e.interfaces[&("output", "net_orders")];
        let rows = &e.computed[out].rows;
        assert_eq!(rows.len(), 2);
        for (&row, (key, net)) in rows.iter().zip([("a", "0"), ("b", "15")]) {
            assert!(
                matches!(&e.values[e.field(row, "order_id")], engine::Val::Text(k) if k == key)
            );
            assert!(
                matches!(&e.values[e.field(row, "net_cents")], engine::Val::Int(n) if n.as_str() == net)
            );
        }
    });
}

#[test]
fn zero_stock_hand_expectations_check_the_computed_output_not_just_the_formula() {
    use ReplayOutcome::{PreRejected, TargetNotViolated, TargetViolated};
    for (name, expected, output_rows) in [
        ("stock-baseline", TargetViolated, Some(0)),
        ("stock-fixed", TargetNotViolated, Some(1)),
        ("stock-narrow", PreRejected, None),
        ("stock-weak", TargetNotViolated, Some(0)),
        ("stock-fixed-weak", TargetNotViolated, Some(1)),
    ] {
        inspect_guarantee(name, |e, outcome| {
            assert_eq!(outcome, expected, "{name}");
            let source = e.interfaces[&("input", "items")];
            let [row] = e.computed[source].rows.as_slice() else {
                panic!("one item")
            };
            assert!(matches!(&e.values[e.field(*row,"sku")],engine::Val::Text(k) if k=="A"));
            assert!(
                matches!(&e.values[e.field(*row,"status")],engine::Val::Enum(ty,i) if e.enums[ty].members[*i]=="listed")
            );
            assert!(
                matches!(&e.values[e.field(*row,"stock")],engine::Val::Int(n) if n.as_str()=="0")
            );
            let out = e.interfaces[&("output", "catalog")];
            let computed = e.computed.get(out);
            assert_eq!(computed.map(|t| t.rows.len()), output_rows, "{name}");
            if output_rows == Some(1) {
                assert_eq!(computed.unwrap().rows.as_slice(), &[*row]);
            }
        });
    }
}

#[test]
fn stock_value_guarantee_does_not_change_the_computed_catalog() {
    use ReplayOutcome::{TargetNotViolated, TargetViolated};
    for (name, expected, first) in [
        ("stock-value-presence", TargetNotViolated, "0"),
        ("stock-value-equality", TargetViolated, "0"),
        ("stock-value-fixed", TargetNotViolated, "7"),
    ] {
        inspect_guarantee(name, |e, outcome| {
            assert_eq!(outcome, expected, "{name}");
            let items = e.interfaces[&("input", "items")];
            let catalog = e.interfaces[&("output", "catalog")];
            let check = |node: &str, rows: &[(&str, &str, &str)]| {
                let actual = &e.computed[node].rows;
                assert_eq!(actual.len(), rows.len());
                for (&row, &(sku, status, stock)) in actual.iter().zip(rows) {
                    assert!(matches!(&e.values[e.field(row,"sku")],engine::Val::Text(k) if k==sku));
                    assert!(
                        matches!(&e.values[e.field(row,"status")],engine::Val::Enum(ty,i) if e.enums[ty].members[*i]==status)
                    );
                    assert!(
                        matches!(&e.values[e.field(row,"stock")],engine::Val::Int(n) if n.as_str()==stock)
                    );
                }
            };
            check(
                items,
                &[
                    ("A", "listed", "7"),
                    ("B", "listed", "0"),
                    ("C", "withdrawn", "9"),
                ],
            );
            check(catalog, &[("A", "listed", first), ("B", "listed", "0")]);
        });
        let (d, s, w) = hand(name);
        let id = guarantee(&s);
        let original = replay(&d, &s, id, &w, limits()).unwrap();
        let diagnosed = diagnose(&d, &s, id, &w, limits()).unwrap();
        assert_eq!(
            original.canonical_bytes(),
            diagnosed.observation.canonical_bytes()
        );
        assert_eq!(original.usage(), diagnosed.observation.usage());
    }
}

#[test]
fn ax_b01_guarantee_observations_keep_their_original_bytes() {
    // e25b16d 的直接 world、手算材料、测试身份与原 limits。任何 P4-B 收费漂移都改变摘要。
    for (name, pin) in [
        (
            "ax-b01-correct",
            "sha256:618c2c13e8c57145d1f92bc7a8e12b0f610a763937d016724effc00389ab599f",
        ),
        (
            "ax-b01-wrong-add",
            "sha256:3d4a6004d3f79d155939382021190c50404ce1c88c60edf6b49adf09f0811d09",
        ),
        (
            "ax-b01-wrong-drop-zero",
            "sha256:0dbc5f57e8aabf18bb6b073ad36eb8625b79b8c4fae03daf1cfcc2c0ddb7e090",
        ),
    ] {
        let (d, s, w) = hand(name);
        let id = guarantee(&s);
        let original = replay(&d, &s, id, &w, limits()).unwrap();
        let diagnosed = diagnose(&d, &s, id, &w, limits()).unwrap();
        let obs = &diagnosed.observation;
        assert_eq!(obs.artifact_digest(), pin);
        assert_eq!(obs.canonical_bytes(), original.canonical_bytes());
        assert_eq!(obs.usage(), original.usage());
        if name == "ax-b01-correct" {
            assert_eq!(diagnosed.diagnosis, RowDiagnosis::NotApplicable);
            assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
            assert_eq!(&diagnosed.usage, obs.usage());
            eprintln!("{name} 当前输入未违反所选保证");
            continue;
        }
        let row = explained(&diagnosed);
        eprintln!("{name}\n{row}");
        assert_eq!(row.obligation, id);
        assert_eq!(row.key, "a");
        if name == "ax-b01-wrong-add" {
            assert_eq!(row.path, ["expression", "body", "then", "some"]);
            let RowIssue::ValueMismatch {
                field,
                operands,
                expected,
                actual,
            } = &row.issue
            else {
                panic!()
            };
            assert_eq!(field, "net_cents");
            assert_eq!(
                operands.each_ref().map(|(f, n)| (f.as_str(), n.as_str())),
                [("subtotal_cents", "10"), ("discount_cents", "10")]
            );
            assert_eq!((expected.as_str(), actual.as_str()), ("0", "20"));
        } else {
            assert_eq!(row.path, ["expression", "body", "then", "none"]);
            assert_eq!(row.issue, RowIssue::MissingRow);
            assert!(!row.to_string().contains("net_cents"));
        }
    }
}

#[test]
fn actual_input_selects_the_row_and_branch() {
    for name in ["ax-b01-wrong-add", "ax-b01-wrong-drop-zero"] {
        let (d, s, w) = hand(name);
        let mut world = json::parse(&w, limits().ir_json).unwrap();
        let rows = array_mut(member_mut(&mut array_mut(&mut world)[0], "rows"));
        let mut pending = copy(&rows[2]);
        *member_mut(field_mut(&mut pending, "order_id"), "value") = Value::String("a".into());
        rows[0] = pending;
        for only_b in [false, true] {
            if only_b {
                let rows = array_mut(member_mut(&mut array_mut(&mut world)[0], "rows"));
                rows.truncate(2);
                rows.remove(0);
            }
            let r = diagnose(&d, &s, guarantee(&s), &encoded(&world), limits()).unwrap();
            if name == "ax-b01-wrong-add" {
                let row = explained(&r);
                assert_eq!(row.key, "b");
                let RowIssue::ValueMismatch {
                    expected, actual, ..
                } = &row.issue
                else {
                    panic!()
                };
                assert_eq!((expected.as_str(), actual.as_str()), ("15", "25"));
            } else {
                assert_eq!(r.observation.outcome(), ReplayOutcome::TargetNotViolated);
                assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
            }
        }
        let key = "新键\n\"";
        *member_mut(field_mut(row_mut(&mut world), "order_id"), "value") =
            Value::String(key.into());
        *member_mut(field_mut(row_mut(&mut world), "discount_cents"), "value") =
            Value::String("20".into());
        let r = diagnose(&d, &s, guarantee(&s), &encoded(&world), limits()).unwrap();
        let row = explained(&r);
        assert_eq!(row.key, key);
        assert!(!row.to_string().contains(key));
        if name == "ax-b01-wrong-add" {
            let RowIssue::ValueMismatch {
                expected, actual, ..
            } = &row.issue
            else {
                panic!()
            };
            assert_eq!((expected.as_str(), actual.as_str()), ("0", "40"));
        } else {
            assert_eq!(row.issue, RowIssue::MissingRow);
        }
    }
}

#[test]
fn only_the_selected_formula_can_supply_a_row() {
    for name in [
        "ax-b01-correct",
        "ax-b01-wrong-add",
        "ax-b01-wrong-drop-zero",
        "two-guarantees",
    ] {
        let (d, s, w) = hand(name);
        let mut checked = 0;
        for target in s.obligations() {
            let id = target.id();
            let r = diagnose(&d, &s, id, &w, limits());
            match target.kind() {
                ObligationKind::IrStructure => {
                    assert!(matches!(r, Err(ReplayError::NotProve(_))));
                    continue;
                }
                ObligationKind::EffectEmpty | ObligationKind::FieldOrigin => {
                    assert!(
                        matches!(r, Err(ReplayError::UnsupportedKind(k)) if k == target.kind())
                    );
                    continue;
                }
                _ => {}
            }
            let r = r.unwrap();
            let old = replay(&d, &s, id, &w, limits()).unwrap();
            assert_eq!(old.canonical_bytes(), r.observation.canonical_bytes());
            if target.kind() == ObligationKind::RowCoverage {
                assert_eq!(old.outcome(), ReplayOutcome::TargetNotViolated);
            }
            if old.outcome() == ReplayOutcome::TargetViolated {
                assert_eq!(target.kind(), ObligationKind::ContractGuarantee);
                if name == "two-guarantees" {
                    assert_eq!(r.diagnosis, RowDiagnosis::Unavailable);
                } else {
                    assert_eq!(explained(&r).obligation, id);
                }
            } else {
                assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
            }
            checked += 1;
        }
        if name.starts_with("ax-b01") {
            assert_eq!(checked, 9);
        }
    }
}

#[test]
fn input_pre_and_binding_failures_cannot_supply_a_row() {
    let (d, s, w) = hand("ax-b01-wrong-add");
    let id = guarantee(&s);
    let mut world = json::parse(&w, limits().ir_json).unwrap();
    *member_mut(field_mut(row_mut(&mut world), "discount_cents"), "value") =
        Value::String("11".into());
    let r = diagnose(&d, &s, id, &encoded(&world), limits()).unwrap();
    assert_eq!(r.observation.outcome(), ReplayOutcome::PreRejected);
    let original = result(&r.observation);
    assert_eq!(
        r.rejected_assumption
            .map(|i| d.components().analysis().contracts()[i].supplied_id()),
        Some(text(&original, "contract"))
    );
    let mut limited = limits();
    limited.value_cells = r.observation.usage().value_cells;
    let input = encoded(&world);
    // limits 也写入观察，完整字节只在相同预算下比较。
    let plain = replay(&d, &s, id, &input, limits()).unwrap();
    assert_eq!(plain.canonical_bytes(), r.observation.canonical_bytes());
    let tight = replay(&d, &s, id, &input, limited).unwrap();
    let diagnosed = diagnose(&d, &s, id, &input, limited).unwrap();
    assert_eq!(tight.usage(), &diagnosed.usage);
    assert_eq!(
        tight.canonical_bytes(),
        diagnosed.observation.canonical_bytes()
    );
    assert_eq!(tight.result_bytes(), plain.result_bytes());
    assert_ne!(tight.artifact_digest(), plain.artifact_digest());
    assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
    let rows = array_mut(member_mut(&mut array_mut(&mut world)[0], "rows"));
    rows.insert(1, copy(&rows[0]));
    let r = diagnose(&d, &s, id, &encoded(&world), limits()).unwrap();
    assert_eq!(r.observation.outcome(), ReplayOutcome::InputRejected);
    assert!(r.rejected_assumption.is_none());
    assert_eq!(text(&result(&r.observation), "reason"), "duplicate-key");
    assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
    let (other, _, _) = hand("ax-b01-correct");
    assert!(matches!(
        diagnose(&other, &s, id, &w, limits()),
        Err(ReplayError::BindingMismatch)
    ));
    assert!(matches!(
        diagnose(&d, &s, "absent", &w, limits()),
        Err(ReplayError::UnknownObligation(_))
    ));
    assert!(matches!(
        diagnose(&d, &s, id, b"not JSON", limits()),
        Err(ReplayError::WorldFormat { .. })
    ));
}

pub(super) fn changed_guarantee(
    d: &CanonicalDocument,
    change: impl FnOnce(&mut Value),
) -> (CanonicalDocument, ObligationSet) {
    let mut ir = json::parse(d.canonical_bytes(), limits().ir_json).unwrap();
    let entry = array_mut(member_mut(&mut ir, "contracts"))
        .iter_mut()
        .find(|c| text(get(c, "definition"), "role") == "guarantee")
        .unwrap();
    let def = member_mut(entry, "definition");
    change(member_mut(member_mut(def, "expression"), "body"));
    let new_id = content_id(
        &IrVersion::V0_2.domain(ContentKind::Contract),
        &encoded(def),
    );
    *member_mut(entry, "id") = Value::String(new_id);
    let changed = normalize_document(&encoded(&ir), limits().ir_json).unwrap();
    let changed_set = obligations(&changed);
    (changed, changed_set)
}

#[test]
fn only_the_executed_arm_can_explain_failure() {
    let (d, _, w) = hand("ax-b01-correct");
    // 两臂结构相同，只有未结算的 c 走 else 并找不到输出。
    let (both, s) = changed_guarantee(&d, |body| {
        *member_mut(body, "else") = copy(get(body, "then"));
    });
    let r = diagnose(&both, &s, guarantee(&s), &w, limits()).unwrap();
    let row = explained(&r);
    assert_eq!(row.key, "c");
    assert_eq!(row.path, ["expression", "body", "else", "none"]);
    assert_eq!(row.issue, RowIssue::MissingRow);

    // 同一行条件为假，else 直接返回 false。此时没有执行输出查找。
    let (literal, s) = changed_guarantee(&d, |body| {
        *member_mut(body, "else") = copy(get(get(body, "then"), "none"));
    });
    let report = explanation(&literal, &w);
    assert!(report.contains("表达式超出当前可解释范围"));
    assert!(!report.contains("即使结果为零"));
    let r = diagnose(&literal, &s, guarantee(&s), &w, limits()).unwrap();
    assert_eq!(r.observation.outcome(), ReplayOutcome::TargetViolated);
    assert_eq!(r.diagnosis, RowDiagnosis::Unavailable);
}

#[test]
fn an_unexpected_row_requires_an_executed_lookup_and_an_allowed_absence() {
    let (d, _, w) = hand("ax-b01-correct");
    // 两个分支结构相同。a 在 then 实际命中，不能按结构归给 else。
    let (both, s) = changed_guarantee(&d, |body| {
        *member_mut(body, "then") = copy(get(body, "else"));
    });
    let r = diagnose(&both, &s, guarantee(&s), &w, limits()).unwrap();
    let row = explained(&r);
    assert_eq!(row.key, "a");
    assert_eq!(row.path, ["expression", "body", "then", "some"]);
    assert_eq!(row.issue, RowIssue::UnexpectedRow);
    assert!(r.excluded_by_filter.is_none());

    // 若命中与缺席都为假，不能据此建议移除行。
    let (always_false, s) = changed_guarantee(&d, |body| {
        let branch = member_mut(body, "then");
        *member_mut(branch, "some") = copy(get(branch, "none"));
    });
    let r = diagnose(&always_false, &s, guarantee(&s), &w, limits()).unwrap();
    assert_eq!(r.observation.outcome(), ReplayOutcome::TargetViolated);
    assert_eq!(r.diagnosis, RowDiagnosis::Unavailable);
}

fn explanation(d: &CanonicalDocument, w: &[u8]) -> String {
    use crate::verification::{preview_verification, tests::limits};
    preview_verification(d.canonical_bytes(), w, &generator(), None, limits())
        .unwrap()
        .explain(64_000)
        .unwrap()
}

#[test]
fn sensitive_declarations_suppress_row_details() {
    let (d, _, w) = hand("ax-b01-wrong-add");
    let (unexpected, _) = changed_guarantee(&d, |body| {
        *member_mut(body, "then") = copy(get(body, "else"));
    });
    for doc in [d, unexpected] {
        check_sensitive_declarations(doc, &w);
    }
}

pub(crate) fn with_sensitive_declaration(d: &CanonicalDocument) -> CanonicalDocument {
    let mut ir = json::parse(d.canonical_bytes(), limits().ir_json).unwrap();
    let records = array_mut(member_mut(&mut ir, "record_types"));
    let mut extra = copy(&records[0]);
    let def = member_mut(&mut extra, "definition");
    let fields = array_mut(member_mut(def, "fields"));
    *member_mut(&mut fields[0], "label") = Value::String("sensitive".into());
    let id = content_id(
        &IrVersion::V0_2.domain(ContentKind::RecordType),
        &encoded(def),
    );
    *member_mut(&mut extra, "id") = Value::String(id);
    records.push(extra);
    normalize_document(&encoded(&ir), limits().ir_json).unwrap()
}

fn check_sensitive_declarations(original: CanonicalDocument, w: &[u8]) {
    let d = with_sensitive_declaration(&original);
    let preview = |doc: &CanonicalDocument| {
        crate::verification::preview_verification(
            doc.canonical_bytes(),
            w,
            &generator(),
            None,
            crate::verification::tests::limits(),
        )
        .unwrap()
    };
    let (before, after) = (preview(&original), preview(&d));
    let preconditions = after.explain_preconditions(&[], 64_000).unwrap();
    assert!(preconditions.contains("含非公开字段"));
    for hidden in [
        "discount_cents",
        "subtotal_cents",
        "有合法非空输入见证",
        after.world_digest(),
    ] {
        assert!(!preconditions.contains(hidden));
    }
    for (a, b) in [(&before, &after), (&after, &before)] {
        let diff = a.explain_change(b, 64_000).unwrap();
        assert!(diff.contains("类型及字段标签有变化") && diff.contains("归因未确定"));
        assert!(!diff.contains("order_id") && !diff.contains("实际为"));
        assert!(!diff.contains("键来自输入") && !diff.contains("输出键"));
    }
    let report = explanation(&d, w);
    assert!(report.contains("含非公开字段"));
    for hidden in [
        "order_id",
        "settled",
        "net_cents",
        "实际为",
        "键来自输入",
        "输出键",
    ] {
        assert!(!report.contains(hidden));
    }
    let s = obligations(&d);
    let r = diagnose(&d, &s, guarantee(&s), w, limits()).unwrap();
    assert_eq!(r.observation.outcome(), ReplayOutcome::TargetViolated);
    assert_eq!(r.diagnosis, RowDiagnosis::Unavailable);
}

#[test]
fn faults_take_precedence_even_after_a_false_row() {
    let (d, s, w) = hand("ax-b01-wrong-add");
    let mut world = json::parse(&w, limits().ir_json).unwrap();
    let rows = array_mut(member_mut(&mut array_mut(&mut world)[0], "rows"));
    *member_mut(field_mut(&mut rows[1], "subtotal_cents"), "value") =
        Value::String("100000".into());
    let program = diagnose(&d, &s, guarantee(&s), &encoded(&world), limits()).unwrap();
    assert_eq!(program.diagnosis, RowDiagnosis::NotApplicable);
    assert_eq!(
        text(get(&result(&program.observation), "witness"), "reason"),
        "program-fault"
    );

    // 交换契约内的减法操作数。a 仍违反等式，b 计算 5 - 20 越界，整条公式必须报告故障。
    let (changed, changed_set) = changed_guarantee(&d, |body| {
        let sub = member_mut(member_mut(member_mut(body, "then"), "some"), "right");
        let left = copy(get(sub, "left"));
        *member_mut(sub, "left") = copy(get(sub, "right"));
        *member_mut(sub, "right") = left;
    });
    let r = diagnose(
        &changed,
        &changed_set,
        guarantee(&changed_set),
        &w,
        limits(),
    )
    .unwrap();
    assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
    assert_eq!(
        text(get(&result(&r.observation), "witness"), "reason"),
        "formula-fault"
    );

    // 只留 a 时可解释差值。加回 b 后不能把故障前的部分查找当成这次的保证结果。
    use crate::verification::{preview_verification, tests::limits as preview_limits};
    let a = selected(&w, &[0]);
    let [one, all] = [&a, &w].map(|world| {
        preview_verification(
            changed.canonical_bytes(),
            world,
            &generator(),
            None,
            preview_limits(),
        )
        .unwrap()
    });
    let report = one.explain_input_changes(&[&all, &one], 64_000).unwrap();
    assert!(report.contains("数学结果 -15 超出 [0, 100000]"));
    assert!(report.contains("formula-fault，指向范围见证"));
    assert_eq!(report.matches("指向范围见证").count(), 1);
    assert!(!report.contains("program-fault"));
    let guarantee = report.split_once("其余义务与结构材料").unwrap().0;
    let (_, tail) = guarantee.split_once("  输入 2 ·").unwrap();
    let (fault, again) = tail.split_once("  输入 3 ·").unwrap();
    assert!(fault.contains("formula-fault") && !fault.contains("差值不符"));
    assert_eq!(guarantee.matches("违反原因与上次不同").count(), 2);
    assert!(again.contains("差值不符") && !again.contains("首处诊断与上次相同"));

    // 改回正确等式和实现，不能据此把前一侧的公式故障归给映射加法。
    let (correct, _, _) = hand("ax-b01-correct");
    let fixed = preview_verification(
        correct.canonical_bytes(),
        &w,
        &generator(),
        None,
        preview_limits(),
    )
    .unwrap();
    let comparison = all.explain_change(&fixed, 64_000).unwrap();
    assert!(comparison.contains("保证有变化") && comparison.contains("归因未确定"));
    assert!(comparison.contains("formula-fault，指向范围见证"));
    assert!(!comparison.contains("实现修正") && !comparison.contains("加法越界"));
}

#[test]
fn diagnosis_cannot_exceed_the_remaining_budget() {
    for name in ["ax-b01-wrong-add", "stock-value-equality"] {
        check_diagnosis_budget(name);
    }
}

fn check_diagnosis_budget(name: &str) {
    let (d, s, w) = hand(name);
    let id = guarantee(&s);
    let run = |l| diagnose(&d, &s, id, &w, l);
    let full = run(limits()).unwrap();
    assert_eq!(
        full.usage.text_bytes,
        full.observation.usage().text_bytes + 1
    );
    macro_rules! boundary {
        ($field:ident, $resource:ident) => {{
            let mut l = limits();
            l.$field = full.usage.$field;
            // 预算值也会编码进观察，缩短其十进制表示会影响用量。
            l.$field = run(l).unwrap().usage.$field;
            let exact = run(l).unwrap();
            assert_eq!(exact.usage.$field, l.$field);
            assert_eq!(exact.diagnosis, full.diagnosis);
            l.$field -= 1;
            replay(&d, &s, id, &w, l).unwrap();
            assert!(matches!(
                run(l),
                Err(ReplayError::ResourceLimit {
                    stage: ReplayStage::Diagnosis,
                    resource: ReplayResource::$resource
                })
            ));
        }};
    }
    boundary!(text_bytes, TextBytes);
    boundary!(value_cells, ValueCells);
    boundary!(evaluation_steps, EvaluationSteps);
    let mut l = limits();
    l.output_bytes = 0;
    assert!(matches!(
        run(l),
        Err(ReplayError::ResourceLimit {
            stage: ReplayStage::Output,
            resource: ReplayResource::OutputBytes
        })
    ));
}

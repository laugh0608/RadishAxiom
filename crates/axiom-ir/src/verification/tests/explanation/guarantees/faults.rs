//! 两份输出各自的映射与全图首个故障须分别核对。
use super::*;
use crate::replay::array;
use ObligationKind::{ContractGuarantee, KeyCardinality, NumericRange, RowCoverage, Totality};

fn stages(w: &[u8]) -> [VerificationPreview<'_>; 4] {
    let [correct, add, drop_zero] = AX_B01;
    let mixed = partial::mixed(w);
    [
        paired_with(add, mixed.document(), w),
        paired_with(correct, mixed.document(), w),
        paired(add, drop_zero, w),
        paired(correct, drop_zero, w),
    ]
}

fn summary(page: &str) -> &str {
    page.split_once("原始规范与实现").unwrap().0
}

#[test]
fn a_shared_addition_is_one_fault_even_when_two_guarantees_cannot_run() {
    let [_, b] = overflow_worlds();
    let [correct, add, _] = AX_B01;
    let original = paired(add, add, &b);
    let both = paired(correct, correct, &b);
    for (a, c, repaired, remaining) in [
        (correct, add, "net_orders", "net_copy"),
        (add, correct, "net_copy", "net_orders"),
    ] {
        let partial = paired(a, c, &b);
        let first = compare_counts(&original, &partial, [11, 15], 4);
        let last = compare_counts(&partial, &both, [15, 11], 0);
        let first = summary(&first);
        let last = summary(&last);
        if repaired == "net_orders" {
            eprintln!("{first}\n{last}");
        }
        assert!(first.contains("全图仍有程序故障，首个故障仍在同一映射"));
        assert!(first.contains("原始按节点核对 1 处输出映射，其中 1 处越界"));
        assert!(first.contains("候选按节点核对 2 处输出映射，其中 1 处越界"));
        assert!(first.contains(&format!("映射恢复 · 输出 {repaired:?}")));
        assert!(first.contains(&format!("映射仍越界 · 输出 {remaining:?}")));
        assert_eq!(first.matches("保证未执行").count(), 4);
        assert!(!first.contains("实际 99991"));
        assert!(last.contains("全图恢复求值"));
        assert!(last.contains("候选按节点核对 1 处输出映射，其中 0 处越界"));
        assert!(last.contains(&format!("映射恢复 · 输出 {remaining:?}")));
        assert!(last.contains(&format!("映射仍可求值 · 输出 {repaired:?}")));
        assert_eq!(last.matches("要求 99991，实际 99991").count(), 2);
        let reverse = compare_counts(&partial, &original, [15, 11], 4);
        assert!(reverse.contains(&format!("映射新增越界 · 输出 {repaired:?}")));
        assert!(reverse.contains("候选按节点核对 1 处输出映射，其中 1 处越界"));
        assert!(!reverse.contains("候选新增程序故障"));
    }
    let direct = compare_counts(&original, &both, [11, 11], 0);
    let page = summary(&direct);
    assert_eq!(page.matches("范围见证来自观察").count(), 1);
    assert_eq!(page.matches("越界，见观察").count(), 1);
    assert_eq!(page.matches("保证对照 ").count(), 2);
    assert_eq!(page.matches("候选保证已执行，结果为真").count(), 2);
    assert_eq!(page.matches("要求 99991，实际 99991").count(), 2);
    let reverse = compare_counts(&both, &original, [11, 11], 4);
    assert!(reverse.contains("候选新增程序故障"));
    assert_eq!(summary(&reverse).matches("越界，见观察").count(), 1);
    assert_eq!(summary(&reverse).matches("候选保证未执行").count(), 2);
}

fn section<'a>(page: &'a str, contract: &str) -> &'a str {
    summary(page)
        .split_once(&format!("保证对照 {contract}\n"))
        .unwrap()
        .1
        .split("\n保证对照 ")
        .next()
        .unwrap()
}

// 从本侧观察正文的 cause.location 回查范围见证，包含上下文和类型化行键。
// 不能只根据目标的排列、契约查找的表名或两个报告恰好相同的金额推断。
fn check_bindings(p: &VerificationPreview<'_>, page: &str, label: &str) {
    let budget = limits().obligations.ir_json;
    let ir = json::parse(p.document().canonical_bytes(), budget).unwrap();
    let outputs = array(get(&ir, "outputs"));
    let mut locations = Vec::new();
    for (o, t) in p.pending_targets() {
        if o.kind() == NumericRange && t.replay.observation.outcome() == TargetViolated {
            let raw = json::parse(t.replay.observation.result_bytes(), budget).unwrap();
            let loc = get(get(&raw, "witness"), "location");
            let key = &array(get(&array(get(loc, "context"))[0], "key"))[0];
            let node = text(loc, "anchor");
            let owners = outputs
                .iter()
                .filter(|x| text(x, "node") == node)
                .map(|x| format!("{:?}", text(x, "name")))
                .collect::<Vec<_>>()
                .join("、");
            let source = format!(
                "首个程序故障来自映射 {node}（输出 {owners}，行键 {:?}），范围观察 {}",
                text(key, "value"),
                t.replay.observation.artifact_digest()
            );
            locations.push((encoded(loc), source));
        }
    }
    let mut causes = Vec::new();
    for (contract, target, digest) in observed(p) {
        let block = section(page, &contract);
        assert!(block.contains(&format!("{label}目标 {target}，观察 {digest}")));
        let g = array(get(&ir, "contracts"))
            .iter()
            .find(|c| text(c, "id") == contract)
            .unwrap();
        let expr = get(get(g, "definition"), "expression");
        let lookup = get(get(get(expr, "body"), "then"), "subject");
        let name = text(get(lookup, "table"), "name");
        let output = outputs.iter().find(|x| text(x, "name") == name).unwrap();
        let node = text(output, "node");
        assert!(block.contains(&format!("· 输出 {name:?}，来源节点")));
        assert!(block.contains(&format!("{label}映射 {node}")));
        let marker = format!("  {label}映射 {node} · ");
        let maps = summary(page).split("\n保证对照 ").next().unwrap();
        assert_eq!(maps.matches(&marker).count(), 1);
        let local = maps
            .split_once(&marker)
            .unwrap()
            .1
            .lines()
            .take(3)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(local.lines().next().unwrap().contains(&format!("{name:?}")));
        let mut checked = 0;
        for (o, t) in p.pending_targets() {
            let raw = json::parse(t.replay.observation.result_bytes(), budget).unwrap();
            let violated = t.replay.observation.outcome() == TargetViolated;
            let detail = get(&raw, if violated { "witness" } else { "observation" });
            let id = o.id();
            match o.kind() {
                ContractGuarantee if id == target => {
                    if !locations.is_empty() {
                        assert_eq!(text(detail, "reason"), "program-fault");
                        let cause = encoded(get(get(detail, "cause"), "location"));
                        let (_, pin) = locations.iter().find(|(loc, _)| *loc == cause).unwrap();
                        assert!(block.contains(&format!("{label}保证未执行，{pin}")));
                        causes.push(cause);
                    } else {
                        assert!(block.contains(&format!(
                            "{label}保证已执行，结果为{}",
                            if violated { "假" } else { "真" }
                        )));
                    }
                }
                NumericRange => {
                    let def = json::parse(o.canonical_definition(), budget).unwrap();
                    let subject = get(&def, "subject");
                    if text(subject, "id") == contract {
                        let n = text(detail, "instances");
                        assert!(block.contains(&format!("保证内减法 {id} 到达 {n} 次")));
                    } else if text(subject, "id") == node {
                        assert!(local.contains(&format!("范围 {id}")));
                        if violated {
                            assert!(local.contains(&format!(
                                "越界，见观察 {}",
                                t.replay.observation.artifact_digest()
                            )));
                        } else {
                            assert!(local.contains(&format!(
                                "到达 {} 次，未越界",
                                text(detail, "instances")
                            )));
                        }
                    } else {
                        continue;
                    }
                }
                Totality if text(detail, "node") == node => {
                    assert!(local.contains(&format!(
                        "总性 {id} {}",
                        if violated { "违反" } else { "未违反" }
                    )));
                }
                KeyCardinality | RowCoverage if text(detail, "node") == node => {
                    let (role, passed) = if o.kind() == RowCoverage {
                        ("行覆盖", "双向匹配")
                    } else {
                        ("键与容量", "唯一且未超容量")
                    };
                    let ready = matches!(get(detail, "ready"), Value::Bool(true));
                    assert!(local.contains(&format!(
                        "{role} {id} {}",
                        if ready { passed } else { "不适用" }
                    )));
                }
                _ => continue,
            }
            checked += 1;
        }
        assert_eq!(checked, 6);
    }
    if !locations.is_empty() {
        assert_eq!(causes.len(), 2);
        assert_eq!(causes[0], causes[1]);
    }
}

fn compare(a: &VerificationPreview<'_>, b: &VerificationPreview<'_>, remaining: usize) -> String {
    compare_counts(a, b, [18, 18], remaining)
}

fn compare_counts(
    a: &VerificationPreview<'_>,
    b: &VerificationPreview<'_>,
    counts: [usize; 2],
    remaining: usize,
) -> String {
    let page = a.explain_change(b, 96_000).unwrap();
    assert_ne!(
        a.obligations().artifact_digest(),
        b.obligations().artifact_digest()
    );
    let (old, new) = page
        .split_once("原始义务与观察")
        .unwrap()
        .1
        .split_once("候选规范与实现")
        .unwrap();
    for ((p, label, details), n) in [(a, "原始", old), (b, "候选", new)].into_iter().zip(counts)
    {
        assert!(summary(&page).contains(p.obligations().artifact_digest()));
        assert_eq!(p.steps().len(), n + 6);
        assert_eq!(p.pending_targets().count(), n);
        for (o, step) in p.steps() {
            assert!(details.contains(o.id()));
            if let PreviewStep::Solve(t) = step {
                assert!(details.contains(t.replay.observation.artifact_digest()));
            }
        }
        for pin in [
            format!("6 项结构材料，{n} 项具体观察，{n} 项缺少实际后端结果"),
            format!("具体输入独立复核 0/{n}"),
            format!("依赖 backend-attestation 的声明 0/{}", n + 5),
            format!("独立规则或证书验证 0/{}", n + 5),
        ] {
            assert!(details.contains(&pin), "{pin}");
        }
        check_bindings(p, &page, label);
    }
    for pin in [
        "前提未变",
        "保证未变",
        "接口未变",
        "类型及字段标签未变",
        a.world_digest(),
    ] {
        assert!(summary(&page).contains(pin));
    }
    assert_eq!(summary(&page).matches("保证对照 ").count(), 2);
    assert_eq!(
        b.pending_targets()
            .filter(|(_, t)| t.replay.observation.outcome() == TargetViolated)
            .count(),
        remaining
    );
    if remaining > 0 {
        assert!(page.contains(&format!("候选仍有 {remaining} 项违反")));
    } else {
        assert!(!page.contains("候选仍有"));
    }
    page
}

#[test]
fn one_map_recovers_before_either_guarantee_can_run() {
    let [_, b] = overflow_worlds();
    let [both, main, copy, fixed] = stages(&b);
    for (one, name) in [(&main, "net_orders"), (&copy, "net_copy")] {
        let first = compare(&both, one, 4);
        let second = compare(one, &fixed, 0);
        for page in [&first, &second] {
            eprintln!("{}", summary(page));
        }
        assert!(first.contains(&format!("映射恢复 · 输出 {name:?}")));
        assert!(first.contains("全图仍有程序故障"));
        assert_eq!(summary(&first).matches("保证未执行").count(), 4);
        let (_, findings) = summary(&first).split_once("全图仍有程序故障").unwrap();
        assert_eq!(findings.matches("不适用").count(), 6);
        assert!(first.contains(if name == "net_orders" {
            "首个故障仍在同一映射"
        } else {
            "首个故障已转到另一映射"
        }));
        assert!(!summary(&first).contains("实际 99991") && !summary(&first).contains("查输出"));
        assert!(!first.contains("实现修正"));
        assert!(second.contains("候选的 2 条保证均已执行"));
        assert_eq!(
            summary(&second).matches("候选保证已执行，结果为真").count(),
            2
        );
        assert_eq!(
            summary(&second).matches("要求 99991，实际 99991").count(),
            2
        );
    }
}

#[test]
fn both_subtractions_can_succeed_while_the_copy_omits_a_zero_amount() {
    let [w, _] = overflow_worlds();
    let [both, main, copy, fixed] = stages(&w);
    for one in [&main, &copy] {
        let first = compare(&both, one, 4);
        assert!(summary(&first).contains(r#"行键 "a" 越界"#));
        assert!(summary(&first).contains(r#"行键 "b" 越界"#));
        assert!(!summary(&first).contains("缺行") && !summary(&first).contains("实际 0"));
        let last = compare(one, &fixed, 1);
        let summary = summary(&last);
        assert!(summary.contains("全图恢复求值"));
        assert_eq!(summary.matches("候选保证已执行，结果为假").count(), 1);
        assert_eq!(summary.matches("候选保证已执行，结果为真").count(), 1);
        assert_eq!(summary.matches("要求 99991，实际 99991").count(), 2);
        for (contract, target, _) in observed(&fixed) {
            let block = section(&last, &contract);
            let (_, PreviewStep::Solve(t)) = fixed.step(target).unwrap() else {
                panic!()
            };
            if let RowDiagnosis::Explained(row) = &t.replay.diagnosis {
                assert_eq!(row.output, "net_copy");
                assert_eq!(row.key, "a");
                assert_eq!(row.issue, RowIssue::MissingRow);
                assert!(block.contains("候选保证已执行，结果为假"));
                assert!(block.contains(r#"缺行 · "order_id" = "a"（expression/body/then/none）"#));
                assert!(block.contains(t.replay.excluded_by_filter.as_ref().unwrap()));
                assert!(!block.contains("实际 0"));
            } else {
                assert_eq!(t.replay.observation.outcome(), TargetNotViolated);
                assert!(block.contains("候选保证已执行，结果为真"));
                assert!(block.contains(r#""a" 的 "net_cents" 要求 0，实际 0"#));
                assert!(block.contains("到达 2 次"));
                assert!(!block.contains("缺行"));
            }
        }
        assert!(!summary.contains("实现修正") && !summary.contains("新增缺行"));
    }
    let direct = compare(&both, &fixed, 1);
    assert_eq!(summary(&direct).matches("映射恢复 ·").count(), 2);
    eprintln!("{}", summary(&direct));
}

fn only_main_overflows() -> String {
    let [w, _] = overflow_worlds();
    // a 仍使主表越界。副表排除了 a，计算 b 时 25 和 15 都在范围内。
    String::from_utf8(w)
        .unwrap()
        .replace(r#""value":"99996""#, r#""value":"20""#)
}

#[test]
fn changing_inputs_cannot_carry_a_row_diagnosis_across_a_program_fault() {
    let middle = only_main_overflows();
    let normal = middle.replace(r#""value":"60000""#, r#""value":"10""#);
    let mixed = partial::mixed(normal.as_bytes());
    let [first, blocked, last] =
        [&normal, &middle, &normal].map(|s| paired_with(AX_B01[1], mixed.document(), s.as_bytes()));
    let report = first
        .explain_input_changes(&[&blocked, &last], 96_000)
        .unwrap();
    inputs::check_series(&report, &[&first, &blocked, &last]);
    assert_eq!(first.world_digest(), last.world_digest());
    assert_ne!(first.world_digest(), blocked.world_digest());
    for (target, t) in first.pending_targets() {
        let (_, PreviewStep::Solve(repeated)) = last.step(target.id()).unwrap() else {
            panic!()
        };
        assert_eq!(
            t.replay.observation.artifact_digest(),
            repeated.replay.observation.artifact_digest()
        );
    }
    let mut digests = std::collections::BTreeSet::new();
    for (p, n) in [(&first, 2), (&blocked, 4), (&last, 2)] {
        let mut violations = 0;
        for (_, t) in p.pending_targets() {
            let obs = &t.replay.observation;
            violations += usize::from(obs.outcome() == TargetViolated);
            digests.insert(obs.artifact_digest());
        }
        assert_eq!(violations, n);
    }
    assert_eq!(digests.len(), 36);
    for (_, target, _) in observed(&first) {
        let section = inputs::target_section(&report, target);
        let (before, rest) = section.split_once("  输入 2 ·").unwrap();
        let (during, after) = rest.split_once("  输入 3 ·").unwrap();
        assert_eq!(section.matches("违反原因与上次不同").count(), 2);
        assert!(during.contains("program-fault"));
        assert!(!during.contains("查输出") && !during.contains("实际 25"));
        for part in [before, after] {
            assert!(part.contains(r#""b" 的 "net_cents" 要求 15，实际 25"#));
            assert!(!part.contains("首处诊断与上次相同"));
        }
    }
    assert!(!report.contains("部分修正") && !report.contains("映射恢复"));
}

#[test]
fn changing_a_non_overflowing_sum_does_not_establish_a_repaired_amount() {
    let input = only_main_overflows();
    let [both, main, copy, fixed] = stages(input.as_bytes());
    let forward = compare(&both, &copy, 4);
    let reverse = compare(&copy, &both, 4);
    for page in [&forward, &reverse] {
        let blocked = summary(page);
        assert!(blocked.contains(r#"算式改变，两侧均未越界 · 输出 "net_copy""#));
        assert!(blocked.contains("全图仍有程序故障"));
        assert!(blocked.contains("至少一侧未执行保证"));
        assert_eq!(blocked.matches("保证未执行").count(), 4);
        assert!(!blocked.contains("实际 15") && !blocked.contains("实际 25"));
        assert!(!blocked.contains("部分修正") && !blocked.contains("映射恢复"));
    }

    // 先恢复主表时，同一条保证下的首处缺行不能掩盖另一行的金额错误。
    let first = compare(&both, &main, 1);
    let first = summary(&first);
    eprintln!("{}\n{first}", summary(&forward));
    assert!(first.contains(r#"映射仍可求值 · 输出 "net_copy""#));
    assert!(first.contains(r#"缺行 · "order_id" = "a""#));
    assert!(first.contains(r#""b" 的 "net_cents" 要求 15，实际 25"#));
    assert!(first.contains(r#""b" 的 "net_cents" 要求 15，实际 15"#));
    assert!(!first.contains("部分修正"));
    let next = main.explain_change(&fixed, 96_000).unwrap();
    assert!(next.contains(r#"仍缺行 · "order_id" = "a" 两侧均未列出"#));
    assert!(next.contains(r#"部分修正 · "order_id" = "b" 的 "net_cents" 从 25 恢复为 15"#));
    assert!(next.contains("候选仍有 1 项违反"));

    // 两处一起改，或最后恢复主表，只有候选做了查找，不能补造旧值。
    for p in [&both, &copy] {
        let last = compare(p, &fixed, 1);
        let page = summary(&last);
        assert!(page.contains(r#"映射恢复 · 输出 "net_orders""#));
        assert!(!page.contains(r#"映射恢复 · 输出 "net_copy""#));
        assert!(page.contains(r#"缺行 · "order_id" = "a""#));
        assert_eq!(page.matches("要求 15，实际 15").count(), 2);
        assert!(!page.contains("实际 25") && !page.contains("部分修正"));
    }
}

#[test]
fn a_filtered_out_amount_is_not_a_second_repair() {
    let [both, _] = overflow_worlds();
    let a = selected(&both, &[0]);
    let [failed, main, _, mixed] = stages(&a);
    let page = compare(&failed, &main, 1);
    let findings = summary(&page);
    assert!(findings.contains(r#"映射恢复 · 输出 "net_orders""#));
    assert!(findings.contains(r#"算式未触发 · 输出 "net_copy""#));
    assert!(findings.contains(r#""a" 的 "net_cents" 要求 0，实际 0"#));
    assert!(findings.contains(r#"缺行 · "order_id" = "a""#));
    // 两处都改成减法时，第二张映射的算式前后均未执行，不能声称修好两张表。
    let report = compare(&failed, &mixed, 1);
    assert!(summary(&report).contains(r#"映射恢复 · 输出 "net_orders""#));
    assert!(summary(&report).contains(r#"算式未触发 · 输出 "net_copy""#));
    assert!(!summary(&report).contains(r#"映射恢复 · 输出 "net_copy""#));
    assert!(!summary(&report).contains("实现修正"));
}

#[test]
fn reversing_or_moving_a_fault_does_not_restore_the_whole_program() {
    let [_, b] = overflow_worlds();
    let [both, main, copy, fixed] = stages(&b);
    let introduced = compare(&fixed, &main, 4);
    assert!(introduced.contains("候选新增程序故障"));
    assert!(introduced.contains(r#"映射新增越界 · 输出 "net_copy""#));
    assert_eq!(
        summary(&introduced)
            .matches("原始保证已执行，结果为真")
            .count(),
        2
    );
    assert_eq!(summary(&introduced).matches("候选保证未执行").count(), 2);
    let another = compare(&main, &both, 6);
    assert!(another.contains(r#"映射新增越界 · 输出 "net_orders""#));
    assert!(another.contains(r#"映射仍越界 · 输出 "net_copy""#));
    let moved = compare(&main, &copy, 4);
    assert!(moved.contains("首个故障已转到另一映射"));
    assert!(moved.contains(r#"映射恢复 · 输出 "net_copy""#));
    assert!(moved.contains(r#"映射新增越界 · 输出 "net_orders""#));
    for report in [&introduced, &another, &moved] {
        assert!(!report.contains("实现修正") && !report.contains("全图恢复求值"));
        assert!(!report.contains("候选保证已执行"));
    }
}

#[test]
fn mixed_changes_and_unrelated_observations_do_not_identify_a_map_repair() {
    let [both, b] = overflow_worlds();
    let [failed, one, _, fixed] = stages(&b);
    let other = stages(&both);
    assert!(matches!(
        failed.explain_change(&other[1], 96_000),
        Err(ExplanationError::Binding("comparison world"))
    ));
    let g = GeneratorIdentity::new(&format!("sha256:{}", "f".repeat(64))).unwrap();
    let foreign =
        preview_verification(one.document().canonical_bytes(), &b, &g, None, limits()).unwrap();
    assert!(matches!(
        failed.explain_change(&foreign, 96_000),
        Err(ExplanationError::Binding("comparison generator"))
    ));
    // 两个端口共用节点、改变来源、改成分支运算都可能在 b 上同样得到正确值。
    let all = unexpected::include_all(AX_B01[0], &b);
    let branch = partial::partial(false, &b);
    for candidate in [
        paired(AX_B01[0], AX_B01[0], &b),
        paired_with(AX_B01[0], all.document(), &b),
        paired_with(AX_B01[0], branch.document(), &b),
    ] {
        assert!(
            candidate
                .pending_targets()
                .all(|(_, t)| t.replay.observation.outcome() == TargetNotViolated)
        );
        let page = failed.explain_change(&candidate, 96_000).unwrap();
        assert!(page.contains("归因未确定") && !page.contains("映射恢复"));
        assert!(!page.contains("实现修正"));
    }
    let hidden = crate::replay::tests::with_sensitive_declaration(fixed.document());
    let private =
        preview_verification(hidden.canonical_bytes(), &b, &generator(), None, limits()).unwrap();
    let report = failed.explain_change(&private, 96_000).unwrap();
    assert!(report.contains("含非公开字段") && report.contains("归因未确定"));
    for secret in [
        "net_copy",
        "net_orders",
        "100001",
        "范围见证",
        "行键",
        "映射恢复",
    ] {
        assert!(!report.contains(secret), "{secret}");
    }
    assert!(
        failed
            .pending_targets()
            .chain(private.pending_targets())
            .all(|(_, t)| !report.contains(t.replay.observation.artifact_digest()))
    );
}

#[test]
fn the_first_fault_does_not_authorize_replay_of_a_blocked_guarantee() {
    let [_, b] = overflow_worlds();
    let [both, main, _, fixed] = stages(&b);
    let limited = |p: &VerificationPreview<'_>| {
        let mut budget = limits();
        budget.replay.evaluation_steps = p
            .pending_targets()
            .map(|(_, t)| t.replay.usage.evaluation_steps)
            .max()
            .unwrap();
        preview_verification(
            p.document().canonical_bytes(),
            &b,
            &generator(),
            None,
            budget,
        )
        .unwrap()
    };
    let one = limited(&main);
    let page = both.explain_change(&one, 96_000).unwrap();
    assert_eq!(page, both.explain_change(&one, page.len()).unwrap());
    // 限额属于观察原件。语义结果相同也不能引用原预算下的观察摘要。
    for (o, t) in one.pending_targets() {
        let (_, PreviewStep::Solve(old)) = main.step(o.id()).unwrap() else {
            panic!()
        };
        assert_eq!(
            t.replay.observation.result_bytes(),
            old.replay.observation.result_bytes()
        );
        assert!(page.contains(t.replay.observation.artifact_digest()));
        assert!(!page.contains(old.replay.observation.artifact_digest()));
    }
    assert!(matches!(
        both.explain_change(&one, page.len() - 1),
        Err(ExplanationError::OutputLimit)
    ));
    let done = limited(&fixed);
    for (a, b) in [(&one, &done), (&done, &one)] {
        let error = a.explain_change(b, 96_000).unwrap_err();
        let ExplanationError::Replay { obligation, source } = error else {
            panic!("expected a target-specific replay limit")
        };
        assert!(observed(&done).iter().any(|(_, id, _)| *id == obligation));
        assert_eq!(
            source,
            ReplayError::ResourceLimit {
                stage: ReplayStage::Diagnosis,
                resource: ReplayResource::EvaluationSteps,
            }
        );
    }
}

use super::{cases::*, *};

fn stopped(result: Review<Report>, expected: Stop) {
    assert_eq!(result.unwrap_err(), expected);
}

#[test]
fn binding_must_match_both_completed_previews_not_just_contract_ids() {
    let w = world("ABC");
    let old = program("original");
    let candidate = program("partial");
    let left = preview(old.document(), &w);
    let (right, result) = trial(&left, candidate.document(), &w, caps());
    let mut report = result.unwrap();
    assert_eq!(
        report.entries[0].source.goal.contract,
        report.candidate.goal.contract
    );
    assert_ne!(
        report.entries[0].source.goal.target,
        report.candidate.goal.target
    );
    let other = preview(program("repair").document(), &w);
    for (a, b) in [(&left, &other), (&other, &right), (&right, &left)] {
        assert_eq!(report.validate(a, b), Err(Stop::Binding));
    }
    // 每次只交换一项，不能靠另一个失配字段拒绝。
    macro_rules! swap {
        ($($part:ident).+) => {{
            std::mem::swap(&mut report.entries[0].source.$($part).+,&mut report.candidate.$($part).+);
            assert_eq!(report.validate(&left,&right),Err(Stop::Binding));
            std::mem::swap(&mut report.entries[0].source.$($part).+,&mut report.candidate.$($part).+);
            report.validate(&left,&right).unwrap();
        }}
    }
    swap!(ir);
    swap!(obligations);
    swap!(goal.target);
    swap!(observation);
    report.candidate.goal.contract = report.candidate.goal.target.clone();
    assert_eq!(report.validate(&left, &right), Err(Stop::Binding));

    stopped(
        trial(&left, candidate.document(), &world("AB"), caps()).1,
        Stop::Binding,
    );
    let other_generator = GeneratorIdentity::new(&format!("sha256:{}", "b".repeat(64))).unwrap();
    stopped(
        probe(
            &left,
            candidate.document().canonical_bytes(),
            &w,
            &other_generator,
            preview_limits(),
            caps(),
        )
        .unwrap()
        .1,
        Stop::Binding,
    );
    // 从真实观察单独换入另一次执行，封套仍是合法的 P4-B。
    let (goal, _) = binding::targets(&right).next().unwrap();
    let (_, other_observation) = binding::targets(&other).next().unwrap();
    let g = generator();
    let input = provided(right.document(), right.obligations(), goal.id(), &w, &g);
    assert_eq!(
        Binding::from_run(input, &other_observation.replay, limits().ir_json),
        Err(Stop::Binding)
    );
}

#[test]
fn interface_types_labels_and_material_are_required_before_using_the_tables() {
    let w = world("ABC");
    let old = program("original");
    let left = preview(old.document(), &w);
    let renamed = source("repair").replace("times", "schedule_out");
    let capacity = source("repair").replace(
        "table Times key(id) capacity(3)",
        "table Times key(id) capacity(4)",
    );
    let error = compile(&capacity).expect_err("容量不一致应在编译时拒绝");
    assert!(error.to_string().contains("结果表与来源表容量必须一致"));
    let changed = source("repair").replace("warn", "alarm");
    for src in [renamed, changed] {
        let candidate = compile(&src).unwrap();
        stopped(
            trial(&left, candidate.document(), &w, caps()).1,
            Stop::Interface,
        );
    }
    let sensitive = with_sensitive_declaration(old.document());
    stopped(trial(&left, &sensitive, &w, caps()).1, Stop::Interface);
    stopped(
        trial(&preview(&sensitive, &w), &sensitive, &w, caps()).1,
        Stop::NonPublic,
    );
    let mut ir = json::parse(old.document().canonical_bytes(), limits().ir_json).unwrap();
    array_mut(member_mut(&mut ir, "contracts"))
        .retain(|c| text(get(c, "definition"), "role") == "assume");
    let no_goal = crate::document::normalize_document(&encoded(&ir), limits().ir_json).unwrap();
    stopped(trial(&left, &no_goal, &w, caps()).1, Stop::NoMaterial);
    stopped(
        trial(&preview(&no_goal, &w), old.document(), &w, caps()).1,
        Stop::NoMaterial,
    );
}

#[test]
fn input_precondition_and_program_failures_never_use_partial_tables() {
    let abc = world("ABC");
    let original = source("original");
    let narrow = source("narrow");
    stopped(check(&narrow, &original, &abc), Stop::OriginalExcluded);
    stopped(check(&original, &narrow, &abc), Stop::CandidateExcluded);
    stopped(
        check(&original, &original, &selected(&abc, &[0, 0])),
        Stop::InvalidInput,
    );
    stopped(
        check(&original, &original, &selected(&abc, &[])),
        Stop::Empty,
    );
    let (stock, _, w) = hand("stock-baseline");
    let (fault, _, _) = hand("stock-pre-fault");
    for (old, new) in [(&stock, &fault), (&fault, &stock)] {
        stopped(trial(&preview(old, &w), new, &w, caps()).1, Stop::PreFault);
    }
    // A、B 可计算，C 的提醒使用 8 - 90。保留程序故障，前两行不构成表。
    let failed = source("repair").replace("warn: t.depart - t.lead", "warn: t.gap - t.depart");
    let w = compile(&original)
        .unwrap()
        .input_world(rows("ABC").replace("\"70\"", "\"5\"").as_bytes())
        .unwrap();
    stopped(check(&original, &failed, &w), Stop::ProgramFault);
}

pub(super) fn fault_pair() -> (String, String, String) {
    let safe_projection = |name| {
        source(name)
            .replace("t.gap <= t.depart and ", "")
            .replace("gate: t.depart - t.gap", "gate: t.depart")
    };
    let abc = rows("ABC").replace("\"8\"", "\"91\"");
    (safe_projection("repair"), safe_projection("weak"), abc)
}

#[test]
fn later_formula_fault_supersedes_false_but_missing_rows_skip_the_subtraction() {
    let (original, candidate, abc) = fault_pair();
    // A 的首次比较为假，C 的 90 - 91 真正执行时才是公式故障。
    let old = compile(&original).unwrap();
    let w = old.input_world(abc.as_bytes()).unwrap();
    let (right, result) = trial(
        &preview(old.document(), &w),
        compile(&candidate).unwrap().document(),
        &w,
        caps(),
    );
    assert_eq!(
        binding::targets(&right).next().unwrap().1.replay.reason,
        None
    );
    assert_eq!(result.unwrap().single(), &Finding::FormulaFault);
    // 对调两侧。候选自己的保证求值故障，仍保留其观察；
    // 已完成的表满足旧的存在性要求，也不能据此断言修复。
    let weak = compile(&candidate).unwrap();
    let (faulty, out) = trial(&preview(weak.document(), &w), old.document(), &w, caps());
    assert_eq!(
        binding::targets(&faulty).next().unwrap().1.replay.reason,
        Some("formula-fault")
    );
    assert_eq!(out.unwrap().single(), &Finding::Holds);
    let missing = abc.replace("\"service\":\"C\"", "\"service\":\"D\"");
    assert_ne!(missing, abc);
    let w = old.input_world(missing.as_bytes()).unwrap();
    assert!(matches!(
        check(&original, &candidate, &w).unwrap().single(),
        Finding::False(_)
    ));
    let w = world("missing");
    let report = check(&source("original"), &source("repair"), &w).unwrap();
    assert_eq!(report.single(), &Finding::False(RowDiagnosis::Unavailable));
}

#[test]
fn a_valid_observation_cannot_authorize_another_runs_computed_table() {
    let w = world("ABC");
    let left = preview(program("original").document(), &w);
    let right = preview(program("partial").document(), &w);
    let g = generator();
    let (target, pending) = binding::targets(&right).next().unwrap();
    let input = provided(right.document(), right.obligations(), target.id(), &w, &g);
    let ir = json::parse(right.document().canonical_bytes(), limits().ir_json).unwrap();
    let def = json::parse(target.canonical_definition(), limits().ir_json).unwrap();
    let this = Engine::new(
        right.document(),
        &ir,
        &def,
        target.kind(),
        &mut Budget::new(limits()),
    )
    .unwrap();
    // 同保证异实现、同实现异输入、原件全部相同但另一次执行。
    for (name, case) in [("repair", "ABC"), ("partial", "AB"), ("partial", "ABC")] {
        let origin = Origin::new(ReplayProfile::MapFilterV0_1, input, &this);
        let candidate = program(name);
        let foreign_ir =
            json::parse(candidate.document().canonical_bytes(), limits().ir_json).unwrap();
        let goal = candidate.guarantee().unwrap();
        let other_def = json::parse(goal.canonical_definition(), limits().ir_json).unwrap();
        let mut b = Budget::new(limits());
        let mut foreign = Engine::new(
            candidate.document(),
            &foreign_ir,
            &other_def,
            goal.kind(),
            &mut b,
        )
        .unwrap();
        assert_eq!(foreign.target_anchor, this.target_anchor);
        let (data, root) = Json::parse(&world(case), &mut b).unwrap();
        foreign.run(&data, root, &mut b).unwrap();
        assert!(
            foreign
                .computed
                .values()
                .all(|table| table.ready && table.ok)
        );
        let task = Task::prepare(&left, caps()).unwrap();
        stopped(
            origin.consume(task, foreign, &pending.replay),
            Stop::Binding,
        );
    }
}

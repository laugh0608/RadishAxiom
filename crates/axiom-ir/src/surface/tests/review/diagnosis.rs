//! 仅供库测试复跑。报告只摘录已核对的公开源码、摘要和计数，不打印输入或返回行。
use super::*;
use crate::{
    obligations::ObligationSubject,
    offline_review_limits::{P2, REPORT},
    replay::{ReplayResource, ReplayStage, RowDiagnosis, check_target_replay, tests::metering},
    verification::{ExplanationError, explain_obligation_context},
};

mod queries;

struct Case<'a> {
    source: &'a str,
    program: Compiled,
}

impl<'a> Case<'a> {
    fn new(name: &str, source: &'a str, goal: &str) -> Self {
        let program = compile(source).unwrap();
        assert_eq!(program.source_digest(), raw_digest(source.as_bytes()));
        let doc = check_canonical_document(program.document().canonical_bytes(), JSON).unwrap();
        let set = generate_obligations(&doc, ObligationProfile::VerificationV0_2, P2).unwrap();
        assert!(program.obligations() == &set);
        assert_eq!(program.guarantee().unwrap().id(), goal);
        println!(
            "\n{name} 源码={}\nIR={}\nP2={}",
            program.source_digest(),
            doc.document_id(),
            set.artifact_digest()
        );
        Self { source, program }
    }

    // 行列和摘录只校验结果。先沿本次完整目标回查原文与规范 IR，不按行号或文本搜索。
    fn site(&self, id: &str, position: (usize, usize), first_line: &str) -> ObligationSubject {
        let p = &self.program;
        let doc = p.document();
        let set = p.obligations();
        let loc = p.locate(self.source, doc.document_id(), id).unwrap();
        let context = explain_obligation_context(doc, set, id, JSON, REPORT).unwrap();
        let item = set.obligations().iter().find(|o| o.id() == id).unwrap();
        let subject = item.subject(JSON).unwrap();
        if let ObligationSubject::Contract { id, .. } | ObligationSubject::Node { id, .. } =
            &subject
        {
            assert!(context.contains(id));
        }
        let excerpt = self.source[loc.bytes].lines().next().unwrap();
        assert_eq!((loc.line, loc.column), position);
        assert_eq!(excerpt, first_line);
        println!(
            "  {}:{}  {excerpt}  {} {id}",
            loc.line,
            loc.column,
            item.kind().as_str()
        );
        subject
    }
}

// 与 scripts/test-rax-repair.py 逐字相同的合成输入和单处修改。
const A: &[u8] =
    br#"{"summary":[{"bucket":"A","calls":"3","normal":"3","first":"1","minimum":"2"}]}
"#;
const B: &[u8] =
    br#"{"summary":[{"bucket":"B","calls":"3","normal":"2","first":"1","minimum":"2"}]}
"#;
const FAULT: &str = "sha256:e2c3d04ffb3d1de24bf16139eb9ffb8b33c40544a9e9b03e88ead0db4a155e5c";
const REQUIRED: &str = "sha256:ebbe78922d42f250b30b9cde4b5202c0b473600ec97bcd263be467428b976faf";
const ASSIGNED: &str = "sha256:6aba4aeeb70ff88a373908bee1a48689e5f0254441f194996ea36d6fb0a8770f";
const ORIGIN: &str = "sha256:5c1e1e5f6d4afd7340ce7757f5e5613ace96d0bd478c040a9a73862d9e3b205b";

fn observe(case: &Case<'_>, name: &str, rows: &[u8], expected: ReplayOutcome) -> DiagnosedReplay {
    let p = &case.program;
    let g = generator();
    let world = p.input_world(rows).unwrap();
    let (result, output) = p.preview(&world, &g, LIMITS).unwrap();
    let obs = &result.observation;
    let input = ReplayInput {
        document: p.document(),
        obligations: p.obligations(),
        obligation_id: p.guarantee().unwrap().id(),
        generator: &g,
        world: ReplayWorldInput::Provided(&world),
    };
    check_target_replay(obs.canonical_bytes(), p.profile, input, LIMITS).unwrap();
    assert_eq!(obs.outcome(), expected);
    assert_eq!(output.is_empty(), expected == ReplayOutcome::TargetViolated);
    println!(
        "P4-B {name} world={} 预期 {expected:?} 实际 {:?}  ValueCells={}/{}\n观察={}",
        raw_digest(&world),
        obs.outcome(),
        obs.usage().value_cells,
        LIMITS.value_cells,
        obs.artifact_digest()
    );
    result
}

#[test]
fn select_violation_and_source_binding() {
    use ReplayOutcome::{TargetNotViolated, TargetViolated};
    println!("P4-B 指定输入 · rax 生成器={}", generator().source_digest());
    let good = Case::new("select.rax", SELECT, SELECT_ID);
    let root = good.site(SELECT_ID, (19, 5), "forall g in summary {");
    let original_a = observe(&good, "A", A, TargetNotViolated);
    let original = observe(&good, "B", B, TargetNotViolated);

    let blank = format!("\n{SELECT}");
    let moved = Case::new("select.rax 开头加一空行", &blank, SELECT_ID);
    assert_eq!(
        moved.site(SELECT_ID, (20, 5), "forall g in summary {"),
        root
    );
    let p = &good.program;
    let ir = p.document().document_id();
    assert_eq!(moved.program.document().document_id(), ir);
    assert!(moved.program.obligations() == p.obligations());
    assert!(p.locate(&blank, ir, SELECT_ID).is_err());
    assert!(moved.program.locate(SELECT, ir, SELECT_ID).is_err());
    let shifted = observe(&moved, "B", B, TargetNotViolated);
    assert!(shifted.observation.canonical_bytes() == original.observation.canonical_bytes());
    println!("旧源码位置拒绝复用。重编后保证下移一行，观察字节相同。");

    let old = "revisit: g.normal - g.first";
    assert_eq!(SELECT.matches(old).count(), 1);
    let src = SELECT.replace(old, "revisit: g.calls - g.first");
    let bad = Case::new("select.rax 错绑副本", &src, FAULT);
    let b = &bad.program;
    assert_eq!(bad.site(FAULT, (19, 5), "forall g in summary {"), root);
    assert!(p.locate(SELECT, ir, FAULT).is_err());
    assert!(
        b.locate(&src, b.document().document_id(), SELECT_ID)
            .is_err()
    );
    assert!(b.locate(&src, ir, FAULT).is_err());
    assert!(
        b.locate(&src, b.document().document_id(), &FAULT[..19])
            .is_err()
    );
    assert!(matches!(
        explain_obligation_context(b.document(), p.obligations(), SELECT_ID, JSON, REPORT),
        Err(ExplanationError::Binding("IR / P2"))
    ));

    let control = observe(&bad, "A", A, TargetNotViolated);
    let failed = observe(&bad, "B", B, TargetViolated);
    assert_eq!(failed.reason, Some("false"));
    assert!(matches!(failed.diagnosis, RowDiagnosis::Unavailable));
    let sites = b.failure_locations(&src, &failed).unwrap();
    assert!(sites.row.is_none() && sites.equality.is_none() && sites.implementation.is_none());
    // A 上两份实现的结果相同。即使观察结果一致，也不能借用另一份程序的原件。
    assert!(original_a.observation.result_bytes() == control.observation.result_bytes());
    for (rows, other) in [(A, original_a), (B, original), (B, control)] {
        let world = b.input_world(rows).unwrap();
        let input = ReplayInput {
            document: b.document(),
            obligations: b.obligations(),
            obligation_id: FAULT,
            generator: &generator(),
            world: ReplayWorldInput::Provided(&world),
        };
        assert!(matches!(
            check_target_replay(
                other.observation.canonical_bytes(),
                b.profile,
                input,
                LIMITS
            ),
            Err(ReplayError::NonCanonicalObservation { .. })
        ));
    }
    println!("仅确认 B 上保证为假。没有成功行或可靠逐行解释。以下是人工核对位置，未执行这些目标。");
    bad.site(REQUIRED, (24, 34), "g.normal - g.first");
    bad.site(ASSIGNED, (36, 18), "g.calls - g.first");
    assert!(matches!(bad.site(ORIGIN, (36, 18), "g.calls - g.first"),
        ObligationSubject::Field { interface, name } if interface == "review" && name == "revisit"));
    println!(
        "下一步按原保证核对 revisit 的赋值。A 未区分两种写法，旧目标、错配 IR / P2 与观察均拒绝复用。"
    );
}

#[test]
fn tally_replay_stages() {
    use ReplayStage::{Evaluation, Output};
    const SUM: &str = "sha256:664f5bfe7708f1a8c681213b12ab1ab8ae6df830fbb8dcca346953dccd5d331f";
    let case = Case::new("tally.rax", TALLY, TALLY_ID);
    let p = &case.program;
    let g = generator();
    println!(
        "P4-B 同组百条 · rax 生成器={} ValueCells 上限={}",
        g.source_digest(),
        LIMITS.value_cells
    );
    let goal = case.site(TALLY_ID, (16, 5), "forall e in events {");
    assert_eq!(LIMITS.value_cells, 1_000_000);
    for (name, ordinary, expected) in [
        (
            "early",
            (|i| i < 66) as fn(usize) -> bool,
            Some((Evaluation, 999_996, 5, Some(77))),
        ),
        ("all", |_| true, Some((Evaluation, 999_989, 12, Some(75)))),
        ("mixed", |i| i % 3 != 0, Some((Output, 999_944, 71, None))),
        ("late", |i| i >= 34, None),
    ] {
        let events = costs::distribution(100, 1, ordinary);
        let world = p.input_world(&project(&events)).unwrap();
        let req = Request {
            program: p,
            source: TALLY,
            target: TALLY_ID,
            world: &world,
            generator: &g,
            port: "summary",
            limits: LIMITS,
        };
        let before = runs();
        let (result, m) = metering::measure(|| req.run());
        assert_eq!(runs() - before, 1);
        println!("{name} world={}", raw_digest(&world));
        let Some((stage, used, requested, interrupted)) = expected else {
            let delivery = result.unwrap();
            let obs = delivery.observation();
            assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
            assert_eq!((m.denied, m.target), (None, Some(987_650)));
            assert_eq!(delivery.usage().value_cells, 990_025);
            println!(
                "  预期取表成功，实际 {:?} 观察={} 取表累计={}。到此为止，未绑定。",
                obs.outcome(),
                obs.artifact_digest(),
                delivery.usage().value_cells
            );
            continue;
        };
        let Some(Error::Replay(ReplayError::ResourceLimit {
            stage: actual,
            resource,
        })) = result.err()
        else {
            panic!("未复现 {name} 的预算拒绝");
        };
        assert_eq!((actual, resource), (stage, ReplayResource::ValueCells));
        let (spent, denied) = m.denied.unwrap();
        assert_eq!(
            (spent, denied, m.interrupted_sum),
            (used, requested, interrupted)
        );
        assert!(spent <= LIMITS.value_cells && spent + denied > LIMITS.value_cells);
        println!(
            "  预期 {stage:?}，实际 {actual:?} / {resource:?} 已扣 {spent}，拒绝追加 {denied}。无观察或交接表。"
        );
        if actual == Output {
            assert_eq!(m.target, Some(999_366));
            println!(
                "  目标计算结束于 {}，查观察构造。不能据此定位到某个表达式或输入行。",
                m.target.unwrap()
            );
        } else {
            assert_eq!((m.target, m.sum.calls), (None, 99));
            println!("  目标未完成。第 100 遍求和中断，只回查同一保证内的扫描，不推断违规行。");
            let sum = case.site(
                SUM,
                (21, 33),
                "events.sum_where(t => t.bucket == e.bucket, t => t.ordinary)",
            );
            assert!(matches!((&goal, sum),
                (ObligationSubject::Contract { id, .. }, ObligationSubject::Contract { id: other, .. }) if *id == other));
        }
    }
}

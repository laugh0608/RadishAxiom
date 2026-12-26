//! 灯光排练单的直接减法合取。核对普通诊断、规范观察与删行重放。
use super::*;
use crate::{
    query::GeneratorIdentity,
    replay::{
        ReplayOutcome::{InputRejected, PreRejected, TargetNotViolated, TargetViolated},
        ReplayProfile::MapFilterV0_1,
        ReplayWorldInput, check_target_replay, diagnose_target, preview, replay_target,
        tests::{generator, limits, with_sensitive_declaration},
    },
    surface::{Compiled, compile},
};

mod preconditions;
mod reduction;

const ORIGINAL: &str = include_str!("../../../tests/fixtures/lighting/original.rax");
const FIXED: &str = include_str!("../../../tests/fixtures/lighting/repaired.rax");
const MIXED: &str = include_str!("../../../tests/fixtures/lighting/mixed.json");

fn inspect(input: ReplayInput<'_>, budget: ReplayLimits) -> Result<DiagnosedReplay> {
    let diagnosed = diagnose_target(MapFilterV0_1, input, budget)?;
    let plain = replay_target(MapFilterV0_1, input, budget)?;
    assert_eq!(
        diagnosed.observation.canonical_bytes(),
        plain.canonical_bytes()
    );
    let checked = check_target_replay(
        diagnosed.observation.canonical_bytes(),
        MapFilterV0_1,
        input,
        budget,
    )?;
    assert_eq!(diagnosed.observation.usage(), checked.usage());
    if let RowDiagnosis::Explained(row) = &diagnosed.diagnosis {
        assert_eq!(row.obligation, input.obligation_id);
        assert_eq!(diagnosed.reason, Some("false"));
        let (shown, output) = preview::evaluate(MapFilterV0_1, input, budget, None)?;
        assert!(output.is_empty());
        assert_eq!(shown.diagnosis, diagnosed.diagnosis);
        assert_eq!(shown.reason, diagnosed.reason);
        assert_eq!(shown.observation.canonical_bytes(), plain.canonical_bytes());
    }
    Ok(diagnosed)
}

fn provided<'a>(p: &'a Compiled, world: &'a [u8], g: &'a GeneratorIdentity) -> ReplayInput<'a> {
    ReplayInput {
        document: p.document(),
        obligations: p.obligations(),
        obligation_id: p.guarantee().unwrap().id(),
        generator: g,
        world: ReplayWorldInput::Provided(world),
    }
}

fn trial(source: &str, rows: &str, budget: ReplayLimits) -> Result<DiagnosedReplay> {
    let p = compile(source).unwrap();
    let world = p.input_world(rows.as_bytes()).unwrap();
    inspect(provided(&p, &world, &generator()), budget)
}

fn assert_spot(t: &DiagnosedReplay, key: &str, field: &str, expected: &str, actual: &str) {
    assert_eq!(t.observation.outcome(), TargetViolated);
    let RowDiagnosis::Explained(row) = &t.diagnosis else {
        panic!("expected failure on {key}")
    };
    assert_eq!(row.path, ["expression", "body", "some", "and"]);
    assert_eq!(row.conjunct_index, Some(usize::from(field == "rise")));
    assert_eq!(
        (
            row.input.as_str(),
            row.key_field.as_str(),
            row.key.as_str(),
            row.output.as_str()
        ),
        ("cues", "cue_id", key, "fades")
    );
    let RowIssue::ValueMismatch {
        field: name,
        expected: want,
        actual: got,
        ..
    } = &row.issue
    else {
        panic!("missing integer difference")
    };
    assert_eq!(
        (name.as_str(), want.as_str(), got.as_str()),
        (field, expected, actual)
    );
}

#[test]
fn two_implementations_fail_on_the_same_row_with_different_values() {
    let other = ORIGINAL.replace("fall: c.last - c.first", "fall: c.peak");
    for (name, source, actual) in [("original", ORIGINAL, "4"), ("E", other.as_str(), "2")] {
        let t = trial(source, MIXED, limits()).unwrap();
        assert_spot(&t, "L2", "fall", "3", actual);
        println!("{name} · {:?}", t.diagnosis);
        println!("plain {:?} total {:?}", t.observation.usage(), t.usage);
    }
    let fixed = trial(FIXED, MIXED, limits()).unwrap();
    assert_eq!(fixed.observation.outcome(), TargetNotViolated);
    assert_eq!(fixed.diagnosis, RowDiagnosis::NotApplicable);
}

fn cue(key: &str, [first, peak, last]: [u8; 3]) -> String {
    format!(r#"{{"cue_id":"{key}","first":"{first}","peak":"{peak}","last":"{last}"}}"#)
}

fn sheet(rows: &[String]) -> String {
    format!(r#"{{"cues":[{}]}}"#, rows.join(","))
}

#[test]
fn compare_with_split_replay_at_either_position() {
    // 这一映射与前提逐行独立。固定一笔两版都正确的指令，另一笔枚举 56 组合法刻度。
    let other = ORIGINAL.replace("fall: c.last - c.first", "fall: c.peak");
    for (source, use_peak, failures) in [(ORIGINAL, false, 35), (other.as_str(), true, 50)] {
        let p = compile(source).unwrap();
        let g = generator();
        for index in 0..2 {
            let keys = ["L1", "L2"];
            let mut rows = keys.map(|k| cue(k, [2, 2, 4]));
            let mut count = 0;
            for a in 0..=5 {
                for b in a..=5 {
                    for c in b..=5 {
                        rows[index] = cue(keys[index], [a, b, c]);
                        let pair = p.input_world(sheet(&rows).as_bytes()).unwrap();
                        let one = p
                            .input_world(sheet(&rows[index..=index]).as_bytes())
                            .unwrap();
                        let split =
                            diagnose_target(MapFilterV0_1, provided(&p, &one, &g), limits())
                                .unwrap();
                        let joined = inspect(provided(&p, &pair, &g), limits()).unwrap();
                        assert_eq!(joined.observation.outcome(), split.observation.outcome());
                        let expected = c - b;
                        let actual = if use_peak { b } else { c - a };
                        if actual == expected {
                            assert_eq!(split.observation.outcome(), TargetNotViolated);
                            assert_eq!(joined.diagnosis, RowDiagnosis::NotApplicable);
                        } else {
                            count += 1;
                            assert_eq!(split.diagnosis, joined.diagnosis);
                            assert_spot(
                                &joined,
                                keys[index],
                                "fall",
                                &expected.to_string(),
                                &actual.to_string(),
                            );
                        }
                    }
                }
            }
            assert_eq!(count, failures);
        }
    }
}

#[test]
fn conjunction_order_operand_direction_and_two_failing_rows() {
    let reversed = ORIGINAL.replace(
        "f.rise == c.peak - c.first\n                and f.fall == c.last - c.peak",
        "c.last - c.peak == f.fall and c.peak - c.first == f.rise",
    );
    assert_ne!(reversed, ORIGINAL);
    let switched = trial(&reversed, MIXED, limits()).unwrap();
    assert_spot(&switched, "L2", "fall", "3", "4");
    assert_eq!(
        switched.diagnosis,
        trial(ORIGINAL, MIXED, limits()).unwrap().diagnosis
    );

    let bad_rise = FIXED.replace("rise: c.peak - c.first", "rise: c.peak");
    let second = sheet(&[cue("L1", [0, 2, 4]), cue("L2", [1, 2, 5])]);
    assert_spot(
        &trial(&bad_rise, &second, limits()).unwrap(),
        "L2",
        "rise",
        "1",
        "2",
    );
    // 首行和次行都失败，首行两个字段都错。按规范 IR 中的比较次序只给第一处。
    let both = ORIGINAL.replace("rise: c.peak - c.first", "rise: c.peak");
    let pair = sheet(&[cue("A", [1, 2, 5]), cue("B", [2, 4, 4])]);
    assert_spot(
        &trial(&both, &pair, limits()).unwrap(),
        "A",
        "fall",
        "3",
        "4",
    );
    assert_spot(
        &trial(&bad_rise, &pair, limits()).unwrap(),
        "A",
        "rise",
        "1",
        "2",
    );
}

#[test]
fn no_equality_for_rejection_fault_or_an_unsupported_clause() {
    let duplicate = sheet(&[cue("L1", [1, 2, 5]), cue("L1", [2, 2, 4])]);
    let narrow = ORIGINAL.replace("c.first <= c.peak", "c.first == c.peak");
    let weak = ORIGINAL.replace("f.fall == c.last - c.peak", "c.last - c.peak <= f.fall");
    let unsupported = ORIGINAL.replace("f.fall == c.last - c.peak", "f.fall <= c.last - c.peak");
    let overflow = ORIGINAL.replace("fall: c.last - c.first", "fall: c.last + c.first");
    let fault = ORIGINAL.replace("f.fall == c.last - c.peak", "f.fall == c.last + c.first");
    let later = sheet(&[cue("L1", [1, 2, 3]), cue("L2", [1, 2, 5])]);
    // 第一行的保证为假，第二行求和越界，最终必须优先报告公式故障。
    assert_eq!(
        trial(&fault, &sheet(&[cue("L1", [1, 2, 3])]), limits())
            .unwrap()
            .reason,
        Some("false")
    );
    for (source, rows, outcome, reason) in [
        (
            ORIGINAL,
            duplicate.as_str(),
            InputRejected,
            Some("duplicate-key"),
        ),
        (&narrow, MIXED, PreRejected, Some("false")),
        (&weak, MIXED, TargetNotViolated, None),
        (ORIGINAL, r#"{"cues":[]}"#, TargetNotViolated, None),
        (&overflow, MIXED, TargetViolated, Some("program-fault")),
        (&fault, &later, TargetViolated, Some("formula-fault")),
        (&unsupported, MIXED, TargetViolated, Some("false")),
    ] {
        let t = trial(source, rows, limits()).unwrap();
        assert_eq!(t.observation.outcome(), outcome);
        assert_eq!(t.reason, reason);
        let unavailable = outcome == TargetViolated && reason == Some("false");
        assert_eq!(
            t.diagnosis,
            if unavailable {
                RowDiagnosis::Unavailable
            } else {
                RowDiagnosis::NotApplicable
            }
        );
    }
}

#[test]
fn even_an_unused_sensitive_declaration_blocks_details() {
    use crate::obligations::{ObligationProfile, generate_obligations};
    let p = compile(ORIGINAL).unwrap();
    let world = p.input_world(MIXED.as_bytes()).unwrap();
    let doc = with_sensitive_declaration(p.document());
    let set = generate_obligations(
        &doc,
        ObligationProfile::VerificationV0_2,
        crate::verification::tests::limits().obligations,
    )
    .unwrap();
    let t = inspect(
        ReplayInput {
            document: &doc,
            obligations: &set,
            obligation_id: crate::replay::tests::guarantee(&set),
            world: ReplayWorldInput::Provided(&world),
            generator: &generator(),
        },
        limits(),
    )
    .unwrap();
    assert_eq!(t.reason, Some("false"));
    assert_eq!(t.diagnosis, RowDiagnosis::Unavailable);
}

#[test]
fn charge_to_remaining_diagnosis_budget_or_return_no_detail() {
    let t = trial(ORIGINAL, MIXED, limits()).unwrap();
    let total = &t.usage;
    let mut exact = ReplayLimits {
        evaluation_steps: total.evaluation_steps,
        value_cells: total.value_cells,
        text_bytes: total.text_bytes,
        ..limits()
    };
    // 观察自身编码了 limits。缩短数字会改变编码开销，按新用量收敛后再核对恰限。
    let p = compile(ORIGINAL).unwrap();
    let world = p.input_world(MIXED.as_bytes()).unwrap();
    let g = generator();
    let input = provided(&p, &world, &g);
    for _ in 0..10 {
        let used = inspect(input, exact).unwrap().usage;
        if exact.value_cells == used.value_cells {
            break;
        }
        exact.value_cells = used.value_cells;
    }
    let bounded = inspect(input, exact).unwrap();
    assert_eq!(bounded.usage.value_cells, exact.value_cells);
    assert_eq!(bounded.usage.evaluation_steps, exact.evaluation_steps);
    assert_eq!(bounded.usage.text_bytes, exact.text_bytes);
    assert_eq!(bounded.diagnosis, t.diagnosis);
    assert_eq!(
        bounded.observation.result_bytes(),
        t.observation.result_bytes()
    );
    let repeated = inspect(input, exact).unwrap();
    assert_eq!(bounded.usage, repeated.usage);
    assert_eq!(
        bounded.observation.canonical_bytes(),
        repeated.observation.canonical_bytes()
    );
    for resource in [R::EvaluationSteps, R::ValueCells, R::TextBytes] {
        let mut short = exact;
        match resource {
            R::EvaluationSteps => short.evaluation_steps -= 1,
            R::ValueCells => short.value_cells -= 1,
            R::TextBytes => short.text_bytes -= 1,
            _ => unreachable!(),
        }
        assert_eq!(
            replay_target(MapFilterV0_1, input, short).unwrap().usage(),
            bounded.observation.usage()
        );
        assert!(matches!(
            diagnose_target(MapFilterV0_1, input, short),
            Err(ReplayError::ResourceLimit { stage: ReplayStage::Diagnosis, resource: r }) if r == resource
        ));
        assert!(matches!(
            preview::evaluate(MapFilterV0_1, input, short, None),
            Err(ReplayError::ResourceLimit { stage: ReplayStage::Diagnosis, resource: r }) if r == resource
        ));
    }
}

// 与比较表记录的末次事件分开检查。同一行的嵌套查找不应改写合取首错。
fn trace_fields(p: &Compiled, world: &[u8], compare: bool) -> (String, Option<RowIssue>) {
    use crate::{json, replay::flat::Json};
    let target = p.guarantee().unwrap();
    let ir = json::parse(p.document().canonical_bytes(), limits().ir_json).unwrap();
    let def = json::parse(target.canonical_definition(), limits().ir_json).unwrap();
    let mut b = Budget::new(limits());
    let (j, root) = Json::parse(world, &mut b).unwrap();
    let mut e = Engine::new(p.document(), &ir, &def, target.kind(), &mut b).unwrap();
    e.trace = Some(RowTrace::new(compare));
    let (result, outcome) = e.run(&j, root, &mut b).unwrap();
    assert_eq!(outcome, TargetViolated);
    let trace = e.trace.as_ref().unwrap();
    let Some((_, Some(Event::Equality(eq, _, _)))) = trace.first else {
        panic!("missing first clause")
    };
    let field = bound_field(get(eq, "left"), "0")
        .or_else(|| bound_field(get(eq, "right"), "0"))
        .unwrap()
        .to_owned();
    let diagnosis = e.diagnose(&result, target.id(), &mut b).unwrap();
    let ordinary =
        diagnose_target(MapFilterV0_1, provided(p, world, &generator()), limits()).unwrap();
    assert_eq!(diagnosis, ordinary.diagnosis);
    let last = trace.rows.as_ref().and_then(|rows| {
        let (row, Some(Event::Equality(eq, left, right))) = rows.last().copied()? else {
            return None;
        };
        e.mismatch(row, eq, left, right, &mut b).unwrap()
    });
    (field, last)
}

#[test]
fn last_comparison_is_not_a_failure_witness() {
    let p = compile(ORIGINAL).unwrap();
    let world = p.input_world(MIXED.as_bytes()).unwrap();
    let (field, last) = trace_fields(&p, &world, true);
    assert_eq!(field, "fall");
    let Some(RowIssue::ValueMismatch {
        field,
        expected,
        actual,
        ..
    }) = last
    else {
        panic!("missing final difference expression")
    };
    assert_eq!(
        (field.as_str(), expected.as_str(), actual.as_str()),
        ("rise", "1", "1")
    );
    let ordinary =
        diagnose_target(MapFilterV0_1, provided(&p, &world, &generator()), limits()).unwrap();
    assert_spot(&ordinary, "L2", "fall", "3", "4");
}

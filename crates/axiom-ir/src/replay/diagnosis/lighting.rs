//! 灯光排练单的测试内试读。直接读取普通诊断本次冻结的首个不相等的比较现场，
//! 不重算表达式，不借用表对照模式最后一次比较的值，不改变普通诊断或规范观察。
use super::*;
use crate::{
    query::GeneratorIdentity,
    replay::{
        ReplayOutcome::{InputRejected, PreRejected, TargetNotViolated, TargetViolated},
        ReplayProfile::MapFilterV0_1,
        ReplayWorldInput, check_target_replay, diagnose_target, run,
        tests::{generator, limits, with_sensitive_declaration},
    },
    surface::{Compiled, compile},
};

const ORIGINAL: &str = include_str!("../../../tests/fixtures/lighting/original.rax");
const FIXED: &str = include_str!("../../../tests/fixtures/lighting/repaired.rax");
const MIXED: &str = include_str!("../../../tests/fixtures/lighting/mixed.json");

impl Engine<'_> {
    pub(in crate::replay) fn lighting_equality(
        &self,
        result: &Observation<'_>,
        obligation: &str,
        b: &mut Budget,
    ) -> Result<Option<RowViolation>> {
        // 某行先得 false、后续行再出故障时，保证最终没有正常算出真假。
        let Observation::Violated {
            detail:
                Detail::Guarantee {
                    reason: Some("false"),
                    contract,
                    ..
                },
        } = result
        else {
            return Ok(None);
        };
        let Some(RowTrace {
            root: Some(root),
            first: Some((row, Some(Event::Equality(eq, left, right)))),
            rows: None,
            ..
        }) = &self.trace
        else {
            return Ok(None);
        };
        b.stage = ReplayStage::Diagnosis;
        if !self.public_fields(b)? || *contract != self.target_anchor {
            return Ok(None);
        }
        let table = get(root, "table");
        let body = get(root, "body");
        let Some((output, key)) = row_lookup(body, "output") else {
            return Ok(None);
        };
        let input = text(table, "name");
        if text(table, "kind") != "input" || !boolean(get(body, "none"), false) {
            return Ok(None);
        }
        let src = self.interfaces[&("input", input)];
        let dst = self.interfaces[&("output", output)];
        let map = self.node_definition(dst);
        if text(map, "kind") != "map"
            || text(map, "source") != src
            || self.table_type(src).primary_key != [key]
            || self.table_type(dst).primary_key != [key]
        {
            return Ok(None);
        }

        let some = get(body, "some");
        if text(some, "op") != "and" {
            return Ok(None);
        }
        // 用本次求值记录的表达式指针确认直接子句，不按源码行号或左右顺序猜测。
        let mut found = false;
        for clause in array(get(some, "values")) {
            b.step()?;
            if text(clause, "op") != "eq" {
                return Ok(None);
            }
            found |= ptr::eq(*eq, clause);
        }
        if !found {
            return Ok(None);
        }
        // mismatch 以绑定方向区分输出字段与输入差值，读取的两侧是本次比较的值索引。
        let Some(issue @ RowIssue::ValueMismatch { .. }) =
            self.mismatch(*row, eq, *left, *right, b)?
        else {
            return Ok(None);
        };
        let Val::Text(value) = &self.values[self.field(*row, key)] else {
            return Ok(None);
        };
        Ok(Some(RowViolation {
            obligation: b.copy(obligation)?,
            contract: b.copy(contract)?,
            path: ["expression", "body", "some", "and"],
            input: b.copy(input)?,
            output: b.copy(output)?,
            key_field: b.copy(key)?,
            key: b.text_copy(value)?,
            issue,
        }))
    }
}

struct Trial {
    ordinary: DiagnosedReplay,
    spot: Option<RowViolation>,
    total: ReplayUsage,
}

fn inspect(input: ReplayInput<'_>, budget: ReplayLimits) -> Result<Trial> {
    let mut spot = None;
    let traced = run(
        MapFilterV0_1,
        input,
        budget,
        Trace::FirstEquality(&mut spot),
    )?;
    // 以下额外重放只作回归对照。定位完成时原 Engine 已释放。
    let ordinary = diagnose_target(MapFilterV0_1, input, budget)?;
    assert_eq!(
        traced.observation.canonical_bytes(),
        ordinary.observation.canonical_bytes()
    );
    assert_eq!(traced.diagnosis, ordinary.diagnosis);
    assert_eq!(traced.reason, ordinary.reason);
    let checked = check_target_replay(
        traced.observation.canonical_bytes(),
        MapFilterV0_1,
        input,
        budget,
    )?;
    assert_eq!(traced.observation.usage(), checked.usage());
    if let Some(row) = &spot {
        assert_eq!(row.obligation, input.obligation_id);
        assert_eq!(ordinary.diagnosis, RowDiagnosis::Unavailable);
        assert_eq!(ordinary.reason, Some("false"));
    }
    Ok(Trial {
        ordinary,
        spot,
        total: traced.usage,
    })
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

fn trial(source: &str, rows: &str, budget: ReplayLimits) -> Result<Trial> {
    let p = compile(source).unwrap();
    let world = p.input_world(rows.as_bytes()).unwrap();
    inspect(provided(&p, &world, &generator()), budget)
}

fn assert_spot(t: &Trial, key: &str, field: &str, expected: &str, actual: &str) {
    assert_eq!(t.ordinary.observation.outcome(), TargetViolated);
    let row = t.spot.as_ref().unwrap();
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
        println!("{name} · {}", t.spot.unwrap());
        println!("ordinary {:?} total {:?}", t.ordinary.usage, t.total);
    }
    let fixed = trial(FIXED, MIXED, limits()).unwrap();
    assert_eq!(fixed.ordinary.observation.outcome(), TargetNotViolated);
    assert!(fixed.spot.is_none());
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
                        assert_eq!(
                            joined.ordinary.observation.outcome(),
                            split.observation.outcome()
                        );
                        let expected = c - b;
                        let actual = if use_peak { b } else { c - a };
                        if actual == expected {
                            assert_eq!(split.observation.outcome(), TargetNotViolated);
                            assert!(joined.spot.is_none());
                        } else {
                            count += 1;
                            assert_eq!(split.diagnosis, RowDiagnosis::Unavailable);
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
        switched.spot,
        trial(ORIGINAL, MIXED, limits()).unwrap().spot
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
            .ordinary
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
        assert_eq!(t.ordinary.observation.outcome(), outcome);
        assert_eq!(t.ordinary.reason, reason);
        assert!(t.spot.is_none());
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
    assert_eq!(t.ordinary.reason, Some("false"));
    assert!(t.spot.is_none());
}

#[test]
fn charge_to_remaining_diagnosis_budget_or_return_no_detail() {
    let t = trial(ORIGINAL, MIXED, limits()).unwrap();
    let total = &t.total;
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
        let used = inspect(input, exact).unwrap().total;
        if exact.value_cells == used.value_cells {
            break;
        }
        exact.value_cells = used.value_cells;
    }
    let bounded = inspect(input, exact).unwrap();
    assert_eq!(bounded.total.value_cells, exact.value_cells);
    assert_eq!(bounded.total.evaluation_steps, exact.evaluation_steps);
    assert_eq!(bounded.total.text_bytes, exact.text_bytes);
    assert_eq!(bounded.spot, t.spot);
    assert_eq!(
        bounded.ordinary.observation.result_bytes(),
        t.ordinary.observation.result_bytes()
    );
    let repeated = inspect(input, exact).unwrap();
    assert_eq!(bounded.total, repeated.total);
    assert_eq!(
        bounded.ordinary.observation.canonical_bytes(),
        repeated.ordinary.observation.canonical_bytes()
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
            diagnose_target(MapFilterV0_1, input, short).unwrap().usage,
            bounded.ordinary.usage
        );
        let mut spot = None;
        assert!(matches!(
            run(MapFilterV0_1, input, short, Trace::FirstEquality(&mut spot)),
            Err(ReplayError::ResourceLimit { stage: ReplayStage::Diagnosis, resource: r }) if r == resource
        ));
        assert!(spot.is_none());
    }
}

// 对照模式记每行最后一次比较。它会把同一失败行后面通过的相等比较也记下来。
#[test]
fn last_comparison_is_not_a_failure_witness() {
    use crate::{json, replay::flat::Json};
    let p = compile(ORIGINAL).unwrap();
    let target = p.guarantee().unwrap();
    let ir = json::parse(p.document().canonical_bytes(), limits().ir_json).unwrap();
    let def = json::parse(target.canonical_definition(), limits().ir_json).unwrap();
    let world = p.input_world(MIXED.as_bytes()).unwrap();
    let mut b = Budget::new(limits());
    let (j, root) = Json::parse(&world, &mut b).unwrap();
    let mut e = Engine::new(p.document(), &ir, &def, target.kind(), &mut b).unwrap();
    e.trace = Some(RowTrace::new(true));
    let (result, outcome) = e.run(&j, root, &mut b).unwrap();
    assert_eq!(outcome, TargetViolated);
    let Some((row, Some(Event::Equality(eq, left, right)))) = e.trace.as_ref().unwrap().first
    else {
        panic!("missing comparison")
    };
    let Some(RowIssue::ValueMismatch {
        field,
        expected,
        actual,
        ..
    }) = e.mismatch(row, eq, left, right, &mut b).unwrap()
    else {
        panic!("expected a difference expression")
    };
    assert_eq!(
        (field.as_str(), expected.as_str(), actual.as_str()),
        ("rise", "1", "1")
    );
    assert!(
        e.lighting_equality(&result, target.id(), &mut b)
            .unwrap()
            .is_none()
    );
}

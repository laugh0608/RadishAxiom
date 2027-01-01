//! 普通入口的逐段账目。进入引擎的次数直接来自测试探针，不能由返回状态推断。
use super::{Error, Failure, FromField, Mapping, Program, Step, Target, pair, single};
use crate::{
    replay::{
        ReplayError, ReplayLimits, ReplayResource as R, ReplayStage, ReplayUsage,
        tests::{generator, preview_conflict::runs},
    },
    surface::{compile, tests::review::LIMITS},
};

pub(super) const W02: &[u8] = include_bytes!("../../../tests/fixtures/agent-review/second.json");
const SUMMARY: &[u8] = br#"{"summary":[{"bucket":"J","calls":"4","normal":"3"},{"bucket":"K","calls":"4","normal":"2"}]}"#;
const REVIEW: &[u8] = br#"{"review":[{"bucket":"J","protected_count":"1","revisit":"2"},{"bucket":"K","protected_count":"2","revisit":"1"}]}"#;
pub(super) const POLICY: Mapping<'_> = &[
    ("bucket", FromField::Same("bucket")),
    ("calls", FromField::Same("calls")),
    ("normal", FromField::Same("normal")),
    ("first", FromField::Constant("1")),
    ("minimum", FromField::Constant("2")),
];
const MAX: usize = 65_536;

pub(super) fn tally(limits: ReplayLimits) -> Program<'static> {
    Program {
        source: include_str!("../../../examples/rax/review/tally.rax"),
        input: "events",
        output: "summary",
        target: Target::Exact(
            "sha256:ae38adc2c2c9c73535f6f75e970bdd6dfcfbd3313d2ebbaf65cb71df083d7283",
        ),
        limits,
    }
}

pub(super) fn select(limits: ReplayLimits) -> Program<'static> {
    Program {
        source: include_str!("../../../examples/rax/review/select.rax"),
        input: "summary",
        output: "review",
        target: Target::Exact(
            "sha256:94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c",
        ),
        limits,
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Ledger {
    base: [ReplayUsage; 2],
    summary: ReplayUsage,
    total: [ReplayUsage; 2],
}

fn measure(first: ReplayLimits, second: ReplayLimits) -> Result<Ledger, Failure> {
    let before = runs();
    let mut tally_base = ReplayUsage::default();
    let mut summary = ReplayUsage::default();
    let mut binding = ReplayUsage::default();
    let result = pair(
        tally(first),
        W02,
        &generator(),
        |table| {
            assert_eq!(runs() - before, 1);
            assert_eq!(table.rows, SUMMARY);
            tally_base = table.observation.usage().clone();
            summary = table.usage.clone();
            Some((select(second), POLICY))
        },
        |bound| {
            assert_eq!(runs() - before, 1);
            assert_eq!(bound.rows.len(), 145);
            binding = bound.usage.clone();
            true
        },
        |table| {
            assert_eq!(runs() - before, 2);
            assert_eq!(table.rows, REVIEW);
            Some((table.observation.usage().clone(), table.usage.clone()))
        },
    );
    match &result {
        Err(failure) if failure.step == Step::First || failure.step == Step::Bind => {
            assert_eq!(runs() - before, 1);
            assert_eq!(binding, ReplayUsage::default());
        }
        _ => assert_eq!(runs() - before, 2),
    }
    let (select_base, review) = result?;
    Ok(Ledger {
        base: [tally_base, select_base],
        summary,
        total: [binding, review],
    })
}

#[test]
fn each_export_uses_its_own_remainder_and_binding_uses_the_first() {
    let log = measure(LIMITS, LIMITS).unwrap();
    // 原观察长度固定。按两行的实际字段名和值计算取表字节，另计两次导出和一次绑定。
    let summary_capture = 2 * ("bucketcallsnormal".len() + 3);
    let review_capture = 2 * ("bucketprotected_countrevisit".len() + 3);
    assert_eq!(log.base[0].output_bytes, 1771);
    assert_eq!(log.base[1].output_bytes, 1755);
    assert_eq!(
        log.summary.output_bytes,
        1771 + summary_capture + SUMMARY.len()
    );
    assert_eq!(log.total[0].output_bytes, log.summary.output_bytes + 145);
    assert_eq!(
        log.total[1].output_bytes,
        1755 + review_capture + REVIEW.len()
    );
    assert_eq!(log.summary.rows, log.base[0].rows + 4);
    assert_eq!(log.total[0].rows, log.summary.rows + 2);
    assert_eq!(log.total[1].rows, log.base[1].rows + 4);
    // 原路径的取表和绑定仍计费。每次新导出另访两行共六格、端口一次和六对字段名及值。
    for (actual, old_cells, old_steps, old_work, old_bytes, port, payload) in [
        (
            &log.total[0],
            13793,
            2549,
            219,
            497,
            "summary",
            summary_capture,
        ),
        (&log.total[1], 5690, 1380, 24, 76, "review", review_capture),
    ] {
        assert_eq!(actual.value_cells, old_cells + 6);
        assert_eq!(actual.evaluation_steps, old_steps + 2 + 1 + 2 * 6);
        assert_eq!(actual.comparisons, old_work + 6);
        assert_eq!(actual.text_bytes, old_bytes + port.len() + payload);
    }
}

fn caps(used: &ReplayUsage) -> ReplayLimits {
    ReplayLimits {
        type_items: used.type_items,
        rows: used.rows,
        value_cells: used.value_cells,
        evaluation_steps: used.evaluation_steps,
        comparisons: used.comparisons,
        digit_work: used.digit_work,
        text_bytes: used.text_bytes,
        output_bytes: used.output_bytes,
        ..LIMITS
    }
}

fn denied(first: ReplayLimits, second: ReplayLimits, step: Step, stage: ReplayStage, resource: R) {
    let failure = measure(first, second).unwrap_err();
    assert_eq!(failure.step, step);
    assert_eq!(
        failure.error,
        Error::Replay(ReplayError::ResourceLimit { stage, resource })
    );
}

fn short(mut budget: ReplayLimits, resource: R) -> ReplayLimits {
    let limit = match resource {
        R::TypeItems => &mut budget.type_items,
        R::Rows => &mut budget.rows,
        R::ValueCells => &mut budget.value_cells,
        R::EvaluationSteps => &mut budget.evaluation_steps,
        R::Comparisons => &mut budget.comparisons,
        R::DigitWork => &mut budget.digit_work,
        R::TextBytes => &mut budget.text_bytes,
        R::OutputBytes => &mut budget.output_bytes,
        _ => unreachable!("测试只调整取表或绑定追加消耗的资源"),
    };
    *limit -= 1;
    budget
}

#[test]
fn exact_budgets_one_short_and_first_failure() {
    use ReplayStage::{Diagnosis, Output};
    let wide = measure(LIMITS, LIMITS).unwrap();
    // 观察中含限额十进制位数，先缩短再按相同位数测量。不能用原长度直接减一。
    let measured = measure(caps(&wide.total[0]), caps(&wide.total[1])).unwrap();
    let [a, b] = measured.total.each_ref().map(caps);
    assert_eq!(measure(a, b).unwrap(), measured);
    for resource in [
        R::TypeItems,
        R::Rows,
        R::ValueCells,
        R::EvaluationSteps,
        R::Comparisons,
        R::DigitWork,
        R::TextBytes,
        R::OutputBytes,
    ] {
        denied(short(a, resource), b, Step::Bind, Diagnosis, resource);
        denied(a, short(b, resource), Step::Second, Diagnosis, resource);
    }
    // 第一段还未导出完、绑定多项同时不足、第二段还未导出完。
    let first_short = ReplayLimits {
        output_bytes: measured.summary.output_bytes - 1,
        ..a
    };
    let bind_short = ReplayLimits {
        type_items: measured.summary.type_items,
        rows: measured.summary.rows,
        output_bytes: measured.summary.output_bytes,
        ..a
    };
    let second_short = short(b, R::OutputBytes);
    denied(
        first_short,
        second_short,
        Step::First,
        Diagnosis,
        R::OutputBytes,
    );
    denied(
        bind_short,
        second_short,
        Step::Bind,
        Diagnosis,
        R::TypeItems,
    );
    denied(
        ReplayLimits {
            output_bytes: 0,
            ..a
        },
        b,
        Step::First,
        Output,
        R::OutputBytes,
    );
    denied(
        a,
        ReplayLimits {
            output_bytes: 0,
            ..b
        },
        Step::Second,
        Output,
        R::OutputBytes,
    );
    assert_eq!(measure(a, b).unwrap(), measured);
}

#[test]
fn first_input_cap_and_escaped_export_cap_are_independent() {
    let source = include_str!("../../../examples/rax/hello.rax");
    let compiled = compile(source).unwrap();
    let program = || Program {
        source,
        input: "seeds",
        output: "greetings",
        target: Target::Exact(compiled.guarantee().unwrap().id()),
        limits: LIMITS,
    };
    let mut empty = br#"{"seeds":[]}"#.to_vec();
    empty.resize(MAX, b' ');
    let before = runs();
    single(program(), &empty, &generator(), |_| Some(())).unwrap();
    empty.push(b' ');
    let failure = single(program(), &empty, &generator(), |_| -> Option<()> {
        panic!("行输入超限")
    })
    .unwrap_err();
    assert_eq!(failure.step, Step::First);
    assert_eq!(failure.error, Error::RowLimit);
    assert_eq!(runs() - before, 1);
    // “萝”占三个 UTF-8 字节，换行在 JSON 转义后占两个字节。导出多一字节时输入仍合规。
    let mut exact_cost = 0;
    for excess in [0, 1, 0] {
        let skeleton = r#"{"greetings":[{"id":"萝\n","message":"Hello World"}]}"#;
        let key = "x".repeat(MAX + excess - skeleton.len());
        let rows = format!(r#"{{"seeds":[{{"id":"{key}萝\n"}}]}}"#);
        assert!(rows.len() < MAX);
        let mut p = program();
        // 收紧到与实际用量相同的六位数，避免重放观察因限额变短而缩小。
        p.limits.output_bytes = 999_999;
        let res = single(p, rows.as_bytes(), &generator(), |table| {
            assert_eq!(
                table.rows,
                skeleton.replace('萝', &format!("{key}萝")).as_bytes()
            );
            Some((table.rows.len(), table.usage.output_bytes))
        });
        if excess == 0 {
            let (len, cost) = res.unwrap();
            assert_eq!(len, MAX);
            exact_cost = cost;
        } else {
            let failure = res.unwrap_err();
            assert_eq!(failure.step, Step::First);
            assert_eq!(failure.error, Error::RowLimit);
            // 多一个键字节使取表、导出各增一。在最后同一块同时超限，先报原重放资源。
            let mut concurrent = program();
            concurrent.limits.output_bytes = exact_cost + 1;
            let failure =
                single(concurrent, rows.as_bytes(), &generator(), |_| Some(())).unwrap_err();
            assert_eq!(failure.step, Step::First);
            assert_eq!(
                failure.error,
                Error::Replay(ReplayError::ResourceLimit {
                    stage: ReplayStage::Diagnosis,
                    resource: R::OutputBytes,
                })
            );
        }
    }
}

#[test]
fn receiver_input_cap_checked_before_approval() {
    let skeleton =
        br#"{"summary":[{"bucket":"","calls":"1","first":"1","minimum":"2","normal":"1"}]}"#;
    for excess in [0, 1, 0] {
        let bucket = "x".repeat(MAX + excess - skeleton.len());
        let rows = format!(r#"{{"events":[{{"bucket":"{bucket}","eid":"E01","ordinary":"1"}}]}}"#);
        assert!(rows.len() < MAX);
        let before = runs();
        let result = pair(
            tally(LIMITS),
            rows.as_bytes(),
            &generator(),
            |table| {
                assert!(table.rows.len() < MAX);
                Some((select(LIMITS), POLICY))
            },
            |bound| {
                assert_eq!(excess, 0);
                assert_eq!(bound.rows.len(), MAX);
                true
            },
            |table| Some(table.rows == br#"{"review":[]}"#),
        );
        if excess == 0 {
            assert!(result.unwrap());
            assert_eq!(runs() - before, 2);
        } else {
            let failure = result.unwrap_err();
            assert_eq!(failure.step, Step::Bind);
            assert_eq!(failure.error, Error::RowLimit);
            assert_eq!(runs() - before, 1);
        }
    }
}

#[test]
fn preflight_is_debited_before_capture_and_failure_retains_observation() {
    // 原观察用 18 个类型项和 10 行。单独预检可通过，合计类型项和下一次取行会同时不足。
    let budget = ReplayLimits {
        type_items: 30,
        rows: 10,
        ..LIMITS
    };
    let before = runs();
    let error = single(tally(budget), W02, &generator(), |_| Some(())).unwrap_err();
    assert_eq!(runs() - before, 1);
    assert_eq!(
        error.error,
        Error::Replay(ReplayError::ResourceLimit {
            stage: ReplayStage::Diagnosis,
            resource: R::TypeItems,
        })
    );
    let record = error.trace.unwrap().record.unwrap();
    assert_eq!(record.usage.type_items, 18);
    assert_eq!(record.usage.rows, 10);
    assert_eq!(record.usage, record.total);
    let error = single(
        tally(ReplayLimits { rows: 10, ..LIMITS }),
        W02,
        &generator(),
        |_| Some(()),
    )
    .unwrap_err();
    assert_eq!(
        error.error,
        Error::Replay(ReplayError::ResourceLimit {
            stage: ReplayStage::Diagnosis,
            resource: R::Rows,
        })
    );
    let record = error.trace.unwrap().record.unwrap();
    assert!(record.total.type_items > record.usage.type_items);
    assert_eq!(record.total.rows, 10);
}

#[test]
fn zero_limits_do_not_grant_fresh_budget() {
    for (resource, limits) in [
        (
            R::TypeItems,
            ReplayLimits {
                type_items: 0,
                ..LIMITS
            },
        ),
        (R::Rows, ReplayLimits { rows: 0, ..LIMITS }),
        (
            R::ValueCells,
            ReplayLimits {
                value_cells: 0,
                ..LIMITS
            },
        ),
        (
            R::EvaluationSteps,
            ReplayLimits {
                evaluation_steps: 0,
                ..LIMITS
            },
        ),
        (
            R::Comparisons,
            ReplayLimits {
                comparisons: 0,
                ..LIMITS
            },
        ),
        (
            R::DigitWork,
            ReplayLimits {
                digit_work: 0,
                ..LIMITS
            },
        ),
        (
            R::IntegerDigits,
            ReplayLimits {
                integer_digits: 0,
                ..LIMITS
            },
        ),
        (
            R::TextBytes,
            ReplayLimits {
                text_bytes: 0,
                ..LIMITS
            },
        ),
        (
            R::OutputBytes,
            ReplayLimits {
                output_bytes: 0,
                ..LIMITS
            },
        ),
    ] {
        let before = runs();
        let failure = single(tally(limits), W02, &generator(), |_| Some(())).unwrap_err();
        assert_eq!(runs() - before, usize::from(resource != R::TypeItems));
        assert!(
            matches!(failure.error, Error::Replay(ReplayError::ResourceLimit{resource: r,..}) if resource==r),
            "{failure:?}"
        );
    }
    measure(LIMITS, LIMITS).unwrap();
}

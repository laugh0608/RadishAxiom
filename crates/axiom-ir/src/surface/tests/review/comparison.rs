//! 不把旁记的数值送回重放。分别运行原路径与带统计的同一请求，核对两次交接。
use super::*;
use crate::replay::{
    ReplayResource as R, ReplayStage,
    tests::{
        metering::measure,
        opportunities::{Stats, observe},
    },
};
use composition::{Output, Program, Step, Target};
use costs::distribution;
use resources::{application, application_generator};

mod controls;
mod limits;

#[derive(Debug, PartialEq, Eq)]
struct Delivery {
    observation: Vec<u8>,
    usage: ReplayUsage,
    total: ReplayUsage,
    rows: Vec<u8>,
}

impl Delivery {
    fn read(output: Output<'_>) -> Self {
        assert_eq!(
            output.observation.outcome(),
            ReplayOutcome::TargetNotViolated
        );
        Self {
            observation: output.observation.canonical_bytes().to_vec(),
            usage: output.observation.usage().clone(),
            total: output.usage.clone(),
            rows: output.rows.to_vec(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Pair {
    summary: Option<Delivery>,
    bound: Option<(Vec<u8>, ReplayUsage)>,
    result: Result<Delivery, (Step, Error)>,
}

fn pair(rows: &[u8], g: &GeneratorIdentity, limits: ReplayLimits) -> Pair {
    let tally = Program {
        source: TALLY,
        input: "events",
        output: "summary",
        target: Target::Exact(TALLY_ID),
        limits,
    };
    let select = Program {
        source: SELECT,
        input: "summary",
        output: "review",
        target: Target::Exact(SELECT_ID),
        limits: LIMITS,
    };
    let mut summary = None;
    let mut bound = None;
    let result = composition::pair(
        tally,
        rows,
        g,
        |out| {
            summary = Some(Delivery::read(out));
            Some((select, POLICY))
        },
        |sent| {
            assert_eq!(sent.mapping.len(), POLICY.len());
            assert!(POLICY.iter().all(|source| sent.mapping.contains(source)));
            bound = Some((sent.rows.to_vec(), sent.usage.clone()));
            true
        },
        |out| Some(Delivery::read(out)),
    )
    .map_err(|failure| {
        if failure.step == Step::First {
            assert!(failure.trace.unwrap().record.is_none());
        }
        (failure.step, failure.error)
    });
    Pair {
        summary,
        bound,
        result,
    }
}

// C 只用原始合成事件逐键核算，独立构造两表和五列输入，绝不提供给被测路径。
fn expected(events: &[Event]) -> Counts {
    let mut totals = Counts::new();
    for e in events {
        let (calls, normal) = totals.entry(e.bucket.clone()).or_default();
        *calls += 1;
        *normal += usize::from(e.ordinary);
    }
    totals
}

fn verify(pair: &Pair, totals: &Counts) {
    let mut summary = vec![];
    let mut bound = vec![];
    let mut review = vec![];
    for (bucket, &(n, o)) in totals {
        summary.push(format!(
            r#"{{"bucket":"{bucket}","calls":"{n}","normal":"{o}"}}"#
        ));
        bound.push(format!(
            r#"{{"bucket":"{bucket}","calls":"{n}","first":"1","minimum":"2","normal":"{o}"}}"#
        ));
        if o >= 2 {
            review.push(format!(
                r#"{{"bucket":"{bucket}","protected_count":"{}","revisit":"{}"}}"#,
                n - o,
                o - 1
            ));
        }
    }
    for (port, rows, bytes) in [
        ("summary", summary, &pair.summary.as_ref().unwrap().rows),
        ("summary", bound, &pair.bound.as_ref().unwrap().0),
        ("review", review, &pair.result.as_ref().unwrap().rows),
    ] {
        assert_eq!(
            *bytes,
            format!(r#"{{"{port}":[{}]}}"#, rows.join(",")).as_bytes()
        );
    }
}

fn complete(name: &str, events: Vec<Event>, g: &GeneratorIdentity) {
    let input = project(&events);
    let run = || pair(&input, g, LIMITS);
    let before = runs();
    let plain = run();
    let (tracked, reports) = observe(run);
    assert_eq!(runs() - before, 4);
    assert_eq!(plain, tracked);
    let totals = expected(&events);
    verify(&tracked, &totals);
    let [first, next] = reports.as_slice() else {
        panic!("两段各一次")
    };
    assert!(next.is_empty());
    let n = events.len();
    let groups = totals.len();
    println!("{name} {first:?}");
    if n == 0 {
        assert!(first.is_empty());
        return;
    }
    let hits = totals.values().map(|(size, _)| size * size).sum::<usize>();
    let [count, sum] = first.as_slice() else {
        panic!("预期计数和求和各一处")
    };
    assert_eq!((count.op, sum.op), ("count", "sum"));
    for stat in first {
        assert_eq!(stat.excluded, None);
        assert_eq!((stat.calls, stat.distinct, stat.complete), (n, groups, n));
        assert_eq!((stat.seen_success, stat.repeated), (n - groups, n - groups));
        assert_eq!(
            (stat.rows, stat.matches, stat.repeated_rows),
            (n * n, hits, n * (n - groups))
        );
    }
    assert_eq!(
        (count.adds, sum.adds, sum.repeated_adds),
        (0, hits, hits - n)
    );
}

#[test]
fn complete_scans_and_handoff() {
    let g = generator();
    complete("empty", vec![], &g);
    for (name, n, groups) in [
        ("one", 1, 1),
        ("small", 50, 1),
        ("near", 99, 1),
        ("split", 100, 2),
        ("unique", 100, 100),
    ] {
        complete(name, distribution(n, groups, |_| true), &g);
    }
    complete("required", distribution(100, 1, |_| false), &g);
    complete("late", distribution(100, 1, |i| i >= 34), &g);
    complete(
        "app-late",
        application(|i| i >= 34),
        &application_generator(),
    );
    let mut reversed = distribution(100, 100, |_| true);
    for (i, e) in reversed.iter_mut().enumerate() {
        e.bucket = format!("A{:02}", 99 - i);
    }
    complete("reverse-groups", reversed, &g);
    complete("W01", events("A B A B B! C C! A D E F G!"), &g);
    complete("W02", events("J J! J J K! K K K!"), &g);
}

fn blocked(
    input: &[u8],
    g: &GeneratorIdentity,
    limits: ReplayLimits,
    stage: ReplayStage,
    resource: R,
) -> (Vec<Stats>, (usize, usize)) {
    let run = || measure(|| pair(input, g, limits));
    let before = runs();
    let plain = run();
    let (tracked, mut reports) = observe(run);
    assert_eq!(runs() - before, 2);
    assert_eq!(plain, tracked);
    let (pair, meter) = tracked;
    assert_eq!(
        pair.result,
        Err((
            Step::First,
            Error::Replay(ReplayError::ResourceLimit { stage, resource })
        ))
    );
    assert!(pair.summary.is_none() && pair.bound.is_none());
    assert_eq!(reports.len(), 1);
    let (which, spent, denied) = meter.refused.unwrap();
    assert_eq!(which, resource);
    (reports.pop().unwrap(), (spent, denied))
}

#[test]
fn previous_success_does_not_clear_a_denial() {
    use ReplayStage::{Evaluation, Output};
    for (name, events, g, stage, refusal, matched) in [
        (
            "mixed",
            distribution(100, 1, |i| i % 3 != 0),
            generator(),
            Output,
            (999944, 71),
            100,
        ),
        (
            "early",
            distribution(100, 1, |i| i < 66),
            generator(),
            Evaluation,
            (999996, 5),
            77,
        ),
        (
            "all",
            distribution(100, 1, |_| true),
            generator(),
            Evaluation,
            (999989, 12),
            75,
        ),
        (
            "app-mixed",
            application(|i| i % 3 != 0),
            application_generator(),
            Output,
            (999973, 71),
            100,
        ),
        (
            "app-early",
            application(|i| i < 66),
            application_generator(),
            Evaluation,
            (999999, 6),
            82,
        ),
        (
            "app-all",
            application(|_| true),
            application_generator(),
            Evaluation,
            (999999, 2),
            80,
        ),
    ] {
        let (first, denied) = blocked(&project(&events), &g, LIMITS, stage, R::ValueCells);
        println!("{name} {denied:?} {first:?}");
        assert_eq!(denied, refusal);
        let [count, sum] = first.as_slice() else {
            panic!("两处聚合")
        };
        for s in &first {
            assert_eq!((s.calls, s.distinct, s.seen_success), (100, 1, 99));
            assert_eq!(s.repeated, s.complete - 1);
        }
        assert_eq!((count.complete, count.rows), (100, 10000));
        assert_eq!(sum.complete, if stage == Output { 100 } else { 99 });
        assert_eq!(sum.matches, 9900 + matched);
        assert_eq!(sum.adds, sum.matches - usize::from(stage == Evaluation));
    }
    complete("fresh", application(|i| i >= 34), &application_generator());
}

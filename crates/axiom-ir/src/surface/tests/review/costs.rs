//! 在原限额下比较不同分布。只观察现有请求，不重试失败，不产生半份结果。
use super::*;
use crate::replay::{
    ReplayResource, ReplayStage,
    tests::metering::{Meter, measure},
};

fn measured<'a>(
    name: &str,
    request: &'a Request<'_>,
    failure: Option<ReplayStage>,
) -> (Option<handoff::Delivery<'a>>, Meter) {
    let before = runs();
    let (result, m) = measure(|| request.run());
    assert_eq!(runs() - before, 1);
    let port = request.port;
    let prefix = format!(
        "{name} {port} world={} input={} pre={} nodes={}",
        raw_digest(request.world),
        m.input,
        m.pre - m.input,
        m.nodes - m.pre
    );
    let scans = format!(
        "count={:?} sum={:?} interrupted_sum={:?}",
        m.count, m.sum, m.interrupted_sum
    );
    if let Some(stage) = failure {
        let reason = ReplayError::ResourceLimit {
            stage,
            resource: ReplayResource::ValueCells,
        };
        assert_eq!(result.err(), Some(Error::Replay(reason)));
        let (spent, denied) = m.denied.unwrap();
        assert!(spent <= LIMITS.value_cells && spent + denied > LIMITS.value_cells);
        assert_eq!(m.target.is_some(), stage == ReplayStage::Output);
        println!(
            "{prefix} target_end={:?} stopped={stage:?} spent={spent} denied={denied} {scans}",
            m.target
        );
        return (None, m);
    }
    let table = result.unwrap();
    assert_eq!(m.denied, None);
    assert_eq!(m.interrupted_sum, None);
    let target = m.target.unwrap();
    let output = table.observation().usage().value_cells;
    let copy = table.usage().value_cells;
    println!(
        "{prefix} target={} output={} copy={} total={copy} {scans} observation={}",
        target - m.nodes,
        output - target,
        copy - output,
        table.observation().artifact_digest()
    );
    // 另走一次未启用计量的既有预览，只作对照，不能作为任一段的输入。
    let baseline = request
        .program
        .preview(request.world, request.generator, request.limits)
        .unwrap()
        .0;
    assert_eq!(
        table.observation().canonical_bytes(),
        baseline.observation.canonical_bytes()
    );
    assert_eq!(table.observation().usage(), baseline.observation.usage());
    (Some(table), m)
}

// 独立按标记的前缀和位数核算。限本例同组百条、四字节事件键、0/1 和 0..=100。
fn check_single_bucket(events: &[Event], m: &Meter) {
    let mut prefix = 0usize;
    let mut adds = 0;
    for e in events {
        let digits = prefix.to_string().len();
        prefix += usize::from(e.ordinary);
        adds += 3 * (digits + 2) + prefix.to_string().len();
    }
    assert_eq!((m.input, m.pre), (64889, 64889));
    assert_eq!(m.nodes - m.pre, 220 + adds);
    // 每遍扫描 100 行，每行谓词 34。计数另存三位结果，求和逐行读值并相加。
    assert_eq!(
        (m.count.calls, m.count.cells),
        (100, 100 * (34 * 100 + 7 + 3))
    );
    assert_eq!(m.sum.cells, m.sum.calls * (34 * 100 + 7 + 11 * 100 + adds));
    if let Some(end) = m.target {
        assert_eq!(end - m.nodes, m.count.cells + m.sum.cells + 7116);
    } else {
        assert_eq!(m.sum.calls, 99);
        assert!(m.interrupted_sum.is_some());
    }
}

pub(super) fn distribution(
    n: usize,
    groups: usize,
    ordinary: impl Fn(usize) -> bool,
) -> Vec<Event> {
    (0..n)
        .map(|i| Event {
            id: format!("E{i:03}"),
            bucket: match groups {
                1 => "A".into(),
                2 => ["A", "B"][i % 2].into(),
                _ => format!("A{:02}", i % groups),
            },
            ordinary: ordinary(i),
        })
        .collect()
}

fn sample(
    name: &str,
    n: usize,
    groups: usize,
    ordinary: impl Fn(usize) -> bool,
    failure: Option<ReplayStage>,
) -> Meter {
    let events = distribution(n, groups, ordinary);
    let mut expected = Counts::new();
    for e in &events {
        let pair = expected.entry(e.bucket.clone()).or_default();
        pair.0 += 1;
        pair.1 += usize::from(e.ordinary);
    }
    let g = generator();
    let tally = compile(TALLY).unwrap();
    let world = tally.input_world(&project(&events)).unwrap();
    let first = Request {
        program: &tally,
        source: TALLY,
        target: TALLY_ID,
        world: &world,
        generator: &g,
        port: "summary",
        limits: LIMITS,
    };
    let (table, m) = measured(name, &first, failure);
    if groups == 1 && n == 100 {
        check_single_bucket(&events, &m);
    }
    if m.target.is_some() {
        let matched: usize = expected.values().map(|(size, _)| size * size).sum();
        for scan in [&m.count, &m.sum] {
            assert_eq!((scan.calls, scan.rows, scan.matches), (n, n * n, matched));
        }
    }
    if let Some(mut output) = table {
        checked(output.rows(&first).unwrap(), ["calls", "normal"], &expected).unwrap();
        let select = compile(SELECT).unwrap();
        let before = output.usage().clone();
        let sent = output.bind(&first, &select, "summary", POLICY).unwrap();
        // 计入行数、每对相邻键、每行的行槽与三个字段、字段名和内容。
        let copied = expected.len().to_string().len()
            + 2 * expected.len().saturating_sub(1)
            + expected
                .iter()
                .map(|(key, (n, o))| key.len() + n.to_string().len() + o.to_string().len() + 21)
                .sum::<usize>();
        let observed = output.observation().usage().value_cells;
        assert_eq!(observed - m.target.unwrap(), 2347);
        assert_eq!(before.value_cells - observed, copied);
        assert_eq!(output.usage().value_cells - before.value_cells, 7);
        println!(
            "{name} bind={} encoded={} total={}",
            output.usage().value_cells - before.value_cells,
            sent.bytes().len(),
            output.usage().value_cells
        );
        assert_eq!(
            output.usage().output_bytes - before.output_bytes,
            sent.bytes().len()
        );
        let world = sent.world(&select).unwrap();
        let second = Request {
            program: &select,
            source: SELECT,
            target: SELECT_ID,
            world: &world,
            generator: &g,
            port: "review",
            limits: LIMITS,
        };
        let (review, _) = measured(name, &second, None);
        let candidates = expected
            .into_iter()
            .filter(|(_, (_, o))| *o >= 2)
            .map(|(k, (n, o))| (k, (o - 1, n - o)))
            .collect();
        checked(
            review.unwrap().rows(&second).unwrap(),
            ["revisit", "protected_count"],
            &candidates,
        )
        .unwrap();
    }
    m
}

#[test]
fn distributions() {
    for (name, n, groups) in [
        ("small", 50, 1),
        ("near", 99, 1),
        ("split", 100, 2),
        ("unique", 100, 100),
    ] {
        sample(name, n, groups, |_| true, None);
    }
    sample("zero", 100, 1, |_| false, None);
    let late = sample("late", 100, 1, |i| i >= 34, None);
    let mixed = sample("mixed", 100, 1, |i| i % 3 != 0, Some(ReplayStage::Output));
    assert_eq!(mixed.target, Some(999366));
    assert_eq!(mixed.target.unwrap() - late.target.unwrap(), 116 * 101);
    assert_eq!(mixed.denied, Some((999944, 71)));
    let early = sample("early", 100, 1, |i| i < 66, Some(ReplayStage::Evaluation));
    assert_eq!(early.denied, Some((999996, 5)));
    assert_eq!(early.interrupted_sum, Some(77));
    let all = sample("all", 100, 1, |_| true, Some(ReplayStage::Evaluation));
    assert_eq!(all.denied, Some((999989, 12)));
    assert_eq!(all.interrupted_sum, Some(75));
}

#[test]
fn account_usage() {
    let p = compile(USAGE).unwrap();
    let g = generator();
    let world = p
        .input_world(include_bytes!("../../../../examples/rax/usage.json"))
        .unwrap();
    let req = Request {
        program: &p,
        source: USAGE,
        target: p.guarantee().unwrap().id(),
        world: &world,
        generator: &g,
        port: "account_usage",
        limits: LIMITS,
    };
    let (_, m) = measured("usage", &req, None);
    assert_eq!((m.count.rows, m.sum.rows, m.sum.matches), (9, 9, 5));
}

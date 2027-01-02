//! 固定百条同组的计费边界。用同一请求路径分别接收库测试与应用投影。
use super::*;
use crate::replay::{
    ReplayResource, ReplayStage,
    tests::metering::{Meter, measure},
};

pub(super) fn application(ordinary: impl Fn(usize) -> bool) -> Vec<Event> {
    let mut keys: Vec<_> = (1..=100).map(|i| format!("E{i:02}")).collect();
    keys.sort();
    assert_eq!(keys[9..12], ["E10", "E100", "E11"]);
    keys.into_iter()
        .enumerate()
        .map(|(i, id)| Event {
            id,
            bucket: "J".into(),
            ordinary: ordinary(i),
        })
        .collect()
}

// 与普通交接探针的 Open 帧对齐，库内原基线仍用 rax 入口身份。
pub(super) fn application_generator() -> GeneratorIdentity {
    GeneratorIdentity::new(
        "sha256:24f4d8b7e45fbd85ecec287f308e53d75cc4aad3a6c416e5844d922b9a60ba23",
    )
    .unwrap()
}

fn run(rows: &[u8], generator: &GeneratorIdentity, expected: Result<&str, ReplayError>) -> Meter {
    let tally = compile(TALLY).unwrap();
    let world = tally.input_world(rows).unwrap();
    let request = Request {
        program: &tally,
        source: TALLY,
        target: TALLY_ID,
        world: &world,
        generator,
        port: "summary",
        limits: LIMITS,
    };
    let (result, meter) = measure(|| request.run());
    let digest = raw_digest(&world);
    match expected {
        Err(reason) => {
            assert_eq!(
                result.err(),
                Some(Error::Replay(reason)),
                "{digest} {meter:?}"
            );
            println!("{digest} {meter:?}");
        }
        Ok(bucket) => {
            let delivery = result.unwrap();
            checked(
                delivery.rows(&request).unwrap(),
                ["calls", "normal"],
                &Counts::from([(bucket.into(), (100, 66))]),
            )
            .unwrap();
            let observation = delivery.observation();
            assert_eq!(
                observation.usage().value_cells,
                meter.target.unwrap() + 2347
            );
            assert_eq!(
                delivery.usage().value_cells,
                observation.usage().value_cells + 28
            );
            println!("{digest} {meter:?} {}", observation.artifact_digest());
        }
    }
    meter
}

fn over(stage: ReplayStage) -> ReplayError {
    ReplayError::ResourceLimit {
        stage,
        resource: ReplayResource::ValueCells,
    }
}

#[test]
fn tenth_ordinary() {
    // 普通数固定为 66，第十条位于第 k 行（从 1 开始）。只有该次加法从一位变成两位。
    const LIBRARY: usize = 64889;
    const APPLICATION: usize = LIBRARY - 3 * 99;
    for k in 10..=44 {
        let flag = |i: usize| (k - 10..k + 56).contains(&i);
        let adds = (k - 1) * 10 + 11 + (100 - k) * 14;
        for (events, input, g) in [
            (costs::distribution(100, 1, flag), LIBRARY, generator()),
            (application(flag), APPLICATION, application_generator()),
        ] {
            let end = input + 220 + adds + 100 * (3410 + 4507 + adds) + 7116;
            let expected = if end > LIMITS.value_cells {
                Err(over(ReplayStage::Evaluation))
            } else if end + 2347 > LIMITS.value_cells {
                Err(over(ReplayStage::Output))
            } else {
                Ok(events[0].bucket.as_str())
            };
            println!("k={k} input={input} expected={expected:?}");
            let m = run(&project(&events), &g, expected);
            assert_eq!(
                (m.input, m.pre, m.nodes),
                (input, input, input + 220 + adds)
            );
            assert_eq!(m.target, (end <= LIMITS.value_cells).then_some(end));
            // 相邻输入的首错不同。即使都在 Output 停止，拒绝的位置也不能合并。
            match (input, k) {
                (LIBRARY, 13) => assert_eq!(m.denied, Some((999992, 9))),
                (APPLICATION, 13) => assert_eq!(m.denied, Some((999993, 10))),
                (LIBRARY, 19) => assert_eq!(m.denied, Some((999837, 260))),
                (APPLICATION, 18) => assert_eq!(m.denied, Some((999944, 260))),
                _ => {}
            }
            assert_eq!(m.count.calls, 100);
            assert_eq!(m.sum.calls, if m.target.is_some() { 100 } else { 99 });
            assert_eq!(m.sum.cells, m.sum.calls * (4507 + adds));
        }
    }
}

#[test]
fn canonical_order() {
    let g = application_generator();
    let mut events = application(|i| i % 3 != 0);
    let canonical = project(&events);
    let mixed = run(&canonical, &g, Err(over(ReplayStage::Output)));
    assert_eq!(mixed.target, Some(999069));
    assert_eq!(mixed.denied, Some((999973, 71)));
    events.reverse();
    assert_eq!(project(&events), canonical);
    assert_eq!(
        run(&project(&events), &g, Err(over(ReplayStage::Output))),
        mixed
    );
    let raw = encode_events(&events);
    assert_ne!(raw, canonical);
    let failed = run(&raw, &g, Err(ReplayError::NonCanonicalWorld { offset: 0 }));
    assert_eq!(failed, Meter::default());
}

#[test]
fn evaluation_cutoffs() {
    for (events, matches, denied) in [
        (application(|i| i < 66), 82, 6),
        (application(|_| true), 80, 2),
    ] {
        let m = run(
            &project(&events),
            &application_generator(),
            Err(over(ReplayStage::Evaluation)),
        );
        assert_eq!(m.target, None);
        assert_eq!((m.count.calls, m.sum.calls), (100, 99));
        assert_eq!(m.interrupted_sum, Some(matches));
        assert_eq!(m.denied, Some((999999, denied)));
    }
}

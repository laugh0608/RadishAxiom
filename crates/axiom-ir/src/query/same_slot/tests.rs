//! 直接扰动内部绑定和槽来源。不可把这些合成项当作已经检查的 IR。
use super::*;
use crate::{
    offline_review_limits::PLAN,
    query::{Budget, QueryStage, QueryUsage},
};

fn data(term: Term) -> Data {
    Data {
        layout: 0,
        lanes: [term].into(),
        start: 0,
    }
}

#[test]
fn probe_prepays_eight_steps_even_for_a_contradiction() {
    let mut arena = Arena::new(Budget {
        limits: PLAN.solver.query,
        usage: QueryUsage::default(),
        obligation: "sha256:test".into(),
    })
    .unwrap();
    arena.enable_compact(PLAN.compact).unwrap();
    let probe = Probe {
        row: 0,
        term: 2,
        offset: 0,
    };
    for (slot, key, expected) in [
        (0, 2, Ok(1)),
        (1, 3, Ok(0)),
        (0, 3, Err(MISMATCH)),
        (1, 2, Err(MISMATCH)),
    ] {
        let out = Slot {
            active: 1,
            data: data(key),
        };
        let before = arena.slot_meter().unwrap().usage.work_steps;
        assert_eq!(probe.local(&out, slot, &mut arena, 1), expected);
        assert_eq!(arena.slot_meter().unwrap().usage.work_steps, before + 8);
    }
    let meter = arena.slot_meter().unwrap();
    meter.limits.max_work_steps = meter.usage.work_steps + 7;
    let error = meter.error(CompactQueryResource::WorkSteps);
    let wrong = Slot {
        active: 1,
        data: data(3),
    };
    assert_eq!(probe.local(&wrong, 0, &mut arena, 1), Err(error));
}

#[test]
fn positional_checks_fail_closed_on_wrong_activity_key_site_depth_or_count() {
    let mut meter = Meter::new(PLAN.compact, "test".into());
    meter.stage = QueryStage::Construction;
    let [quantifier, yes, no] = [Value::Bool(true), Value::Bool(true), Value::Bool(true)];
    let slot = Slot {
        active: 1,
        data: data(2),
    };
    let mut guard = Guard {
        port: "in",
        key: "k",
        quantifier: &quantifier,
        sites: [&yes, &no],
        origins: vec![Origin {
            active: 1,
            key: 2,
            filtered: Some(3),
        }],
        output_offset: Some(0),
        row: 0,
        branch: None,
    };
    assert_eq!(
        guard.enter(&quantifier, 1, &slot, &mut meter),
        Err(MISMATCH)
    );
    let other = Slot {
        active: 4,
        data: data(2),
    };
    assert_eq!(
        guard.enter(&quantifier, 0, &other, &mut meter),
        Err(MISMATCH)
    );
    guard.enter(&quantifier, 0, &slot, &mut meter).unwrap();
    for (site, depth, key, n) in [
        (&no, 1, 2, 1),
        (&yes, 2, 2, 1),
        (&yes, 1, 8, 1),
        (&yes, 1, 2, 2),
    ] {
        assert_eq!(
            guard.probe(site, depth, &[data(key)], n, &mut meter).err(),
            Some(MISMATCH)
        );
    }
    guard.probe(&yes, 1, &[data(2)], 1, &mut meter).unwrap();
    assert_eq!(guard.finish(&mut meter), Err(MISMATCH));
    guard.probe(&no, 1, &[data(2)], 1, &mut meter).unwrap();
    guard.finish(&mut meter).unwrap();
    assert_eq!(
        guard.probe(&no, 1, &[data(2)], 1, &mut meter).err(),
        Some(MISMATCH)
    );
}

//! 只在测试内按指定的提醒冲突轨迹计量候选。这里不选择冲突，也不调用首错缩减器。
use super::{limits, selected};
use crate::{
    replay::{
        Budget, ReductionError, ReplayResource, ReplayStage,
        flat::{Json, Part},
    },
    surface::compile,
};

const REPAIR: &str = include_str!("../../../tests/fixtures/trips/repair.rax");

#[derive(Default)]
struct Calls {
    measured: usize,
    encoded: usize,
}

impl Calls {
    fn measure(&mut self, world: &Json, tape: &[Part]) -> usize {
        self.measured += 1;
        world.tape_length(tape).unwrap()
    }

    fn encode(&mut self, world: &Json, tape: &[Part], length: usize) -> Vec<u8> {
        self.encoded += 1;
        let bytes = world.encode_tape(tape, length);
        assert_eq!(bytes.len(), length);
        bytes
    }
}

fn scan(
    original: &[u8],
    attempts: usize,
    byte_limit: usize,
    calls: &mut Calls,
) -> Result<Vec<Vec<u8>>, ReductionError> {
    let mut budget = Budget::new(limits());
    budget.stage = ReplayStage::Reduction;
    let (mut world, root) = Json::parse(original, &mut budget).unwrap();
    let table = world.array(root).unwrap()[0];
    let rows = world.get(table, "rows").unwrap();
    let mut remaining = byte_limit;
    let mut bodies = Vec::new();
    // 下标相对上一次保留的输入。先试 A、B、C，只删 B。末轮从 AC 再试 A、C。
    for round in [
        &[(0, false), (1, true), (1, false)][..],
        &[(0, false), (1, false)],
    ] {
        for &(index, accept) in round {
            let completed = bodies.len();
            if completed == attempts {
                return Err(ReductionError::AttemptLimit { completed });
            }
            let removed = world.array_mut(rows).unwrap().remove(index);
            let tape = world.tape(root, &mut budget).unwrap();
            budget
                .charge(ReplayResource::EvaluationSteps, tape.len())
                .unwrap();
            let length = calls.measure(&world, &tape);
            remaining =
                remaining
                    .checked_sub(length)
                    .ok_or(ReductionError::CandidateBytesLimit {
                        attempt: completed + 1,
                    })?;
            budget
                .charge(ReplayResource::EvaluationSteps, tape.len())
                .unwrap();
            bodies.push(calls.encode(&world, &tape, length));
            if !accept {
                world.array_mut(rows).unwrap().insert(index, removed);
            }
        }
    }
    Ok(bodies)
}

#[test]
fn every_trial_including_the_last_scan_must_fit_before_encoding() {
    let p = compile(REPAIR).unwrap();
    // 每个候选行恰好包含一次 B 键或对它的引用。五次试删共七行。
    // 最后一例追加双引号、反斜线、换行和 U+001F，规范编码多 2+2+2+6 字节。
    for (suffix, total) in [
        (String::new(), 3611),
        ("班".repeat(256), 8987),
        (r#"\"\\\n\u001f"#.to_owned(), 3611 + 7 * 12),
    ] {
        let rows = format!(
            r#"{{"trips":[
            {{"id":"A","service":"B{suffix}","depart":"72","gap":"5","lead":"5","buffer":"1"}},
            {{"id":"B{suffix}","service":"A","depart":"70","gap":"5","lead":"5","buffer":"2"}},
            {{"id":"C","service":"B{suffix}","depart":"90","gap":"23","lead":"25","buffer":"3"}}]}}"#
        );
        let original = p.input_world(rows.as_bytes()).unwrap();
        let mut calls = Calls::default();
        let bodies = scan(&original, 5, total, &mut calls).unwrap();
        assert_eq!((calls.measured, calls.encoded), (5, 5));
        let expected = [&[1, 2][..], &[0, 2], &[0], &[2], &[0]].map(|ids| selected(&original, ids));
        assert_eq!(bodies, expected);

        // 对每个前缀分别少给一次或一个字节。不能给未接受的候选退款，也不能跨轮重置。
        let mut prefix = 0;
        for (i, candidate) in expected.iter().enumerate() {
            prefix += candidate.len();
            let mut calls = Calls::default();
            assert_eq!(
                scan(&original, i, total, &mut calls),
                Err(ReductionError::AttemptLimit { completed: i })
            );
            assert_eq!((calls.measured, calls.encoded), (i, i));
            let mut calls = Calls::default();
            assert_eq!(
                scan(&original, 5, prefix - 1, &mut calls),
                Err(ReductionError::CandidateBytesLimit { attempt: i + 1 })
            );
            assert_eq!((calls.measured, calls.encoded), (i + 1, i));
        }
        assert_eq!(prefix, total);
        if total > 8192 {
            // Python 试验的默认上限只能容纳长键的前四次试删。
            let mut calls = Calls::default();
            assert_eq!(
                scan(&original, 5, 8192, &mut calls),
                Err(ReductionError::CandidateBytesLimit { attempt: 5 })
            );
            assert_eq!((calls.measured, calls.encoded), (5, 4));
        }
    }
}

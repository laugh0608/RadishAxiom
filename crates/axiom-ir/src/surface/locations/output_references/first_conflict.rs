//! 只对照固定班次的手算冲突和执行首错。保留原保证，另测两式都要求 gate 的变体。
use super::*;
use crate::{
    json,
    replay::{ReplayOutcome, array, get, text},
};

const REPAIR: &str = include_str!("../../../../tests/fixtures/trips/repair.rax");
// 三行均查 C。按行键、发车、检票提前量、提醒提前量列出。
const ABC: [(char, u8, u8, u8); 3] = [('A', 72, 5, 5), ('B', 70, 3, 5), ('C', 70, 5, 5)];

type Origin = (char, usize);

fn world_abc(p: &Compiled, last_buffer: u8) -> Vec<u8> {
    let rows = ABC.map(|(id, depart, gap, lead)| {
        let buffer = match id {
            'A' => 1,
            'B' => 2,
            _ => last_buffer,
        };
        format!(
            r#"{{"id":"{id}","service":"C","depart":"{depart}","gap":"{gap}","lead":"{lead}","buffer":"{buffer}"}}"#
        )
    });
    p.input_world(format!(r#"{{"trips":[{}]}}"#, rows.join(",")).as_bytes())
        .unwrap()
}

// 手算三行对 C 的两项要求。只用本次编译的规范子句确定各自约束的字段。
// 枚举全部矛盾对，按后一条来源优先、前一条次优排序。
fn pairs(p: &Compiled, row_count: usize) -> Vec<(Origin, Origin)> {
    let ir = json::parse(p.document().canonical_bytes(), limits().ir_json).unwrap();
    let post = array(get(&ir, "contracts"))
        .iter()
        .map(|c| get(c, "definition"))
        .find(|d| text(d, "role") == "guarantee")
        .unwrap();
    let body = get(get(post, "expression"), "body");
    let terms = array(get(get(body, "some"), "values"));
    assert_eq!(terms.len(), 2);
    let mut demands = Vec::new();
    let rows = ABC.map(|(id, depart, gap, lead)| (id, [depart - gap, depart - lead]));
    assert_eq!(rows, [('A', [67, 67]), ('B', [67, 65]), ('C', [65, 65])]);
    for &(key, values) in &rows[..row_count] {
        for (index, term) in terms.iter().enumerate() {
            let difference = get(term, "right");
            assert_eq!(text(get(difference, "left"), "field"), "depart");
            assert_eq!(
                text(get(difference, "right"), "field"),
                ["gap", "lead"][index]
            );
            demands.push((
                (key, index),
                text(get(term, "left"), "field"),
                values[index],
            ));
        }
    }
    let mut conflicts = Vec::new();
    for (i, &(a, field, value)) in demands.iter().enumerate() {
        for &(b, other, required) in &demands[i + 1..] {
            if field == other && value != required {
                conflicts.push((a, b));
            }
        }
    }
    conflicts.sort_unstable_by_key(|&(a, b)| (b, a));
    conflicts
}

#[test]
fn first_conflicting_pair_is_stable_even_if_the_first_lookup_misses() {
    let g = generator();
    let shared = REPAIR.replace("s.warn", "s.gate");
    for (source, field, first, total) in [
        (REPAIR, "warn", (('A', 1), ('B', 1)), 4),
        (&shared, "gate", (('A', 0), ('B', 1)), 9),
    ] {
        let base = compile(source).unwrap();
        let abc = world_abc(&base, 3);
        let ab = selected(&abc, &[0, 1]);
        let reordered = source.replace(
            &format!(
                "s.gate == t.depart - t.gap\n                and t.depart - t.lead == s.{field}"
            ),
            &format!(
                "s.{field} == t.depart - t.lead\n                and t.depart - t.gap == s.gate"
            ),
        );
        assert_ne!(source, reordered);
        for src in [source, &reordered] {
            let p = compile(src).unwrap();
            assert_eq!(
                p.document().canonical_bytes(),
                base.document().canonical_bytes()
            );
            assert_eq!(
                p.obligations().canonical_bytes(),
                base.obligations().canonical_bytes()
            );
            let (r, _) = p.preview(&abc, &g, limits()).unwrap();
            assert_eq!(r.observation.outcome(), ReplayOutcome::TargetViolated);
            let conflicts = pairs(&p, 3);
            assert_eq!(conflicts.len(), total);
            assert_eq!(conflicts[0], first);
            // 原保证下 A[0] 和 C[0] 虽也冲突，后一条来源 C[0] 晚于 B[1]。
            // 变体下 A[0]、A[1]、B[0] 都与 B[1] 冲突，取最早的 A[0]。
            assert!(conflicts.contains(&(('A', 0), ('C', 0))));
            if field == "gate" {
                assert_eq!(conflicts[1], (('A', 1), ('B', 1)));
                assert_eq!(conflicts[2], (('B', 0), ('B', 1)));
            }
            // 实际程序按行键映射，始终先报 A[0] 查 C 的检票时刻错误。
            let failure = row(&r);
            assert_eq!(
                (failure.key.as_str(), failure.conjunct_index),
                ("A", Some(0))
            );
            assert_eq!(
                failure.reference.as_ref().unwrap().state,
                ReferenceState::Hit { key: "C".into() }
            );
            let loc = p.failure_locations(src, &r).unwrap();
            let (eq, values) = if src == source {
                ("s.gate == t.depart - t.gap", ("65", "67"))
            } else {
                ("t.depart - t.gap == s.gate", ("67", "65"))
            };
            assert_eq!(&src[loc.equality.unwrap().bytes], eq);
            assert_eq!(loc.values, Some(values));

            // 去掉 C，A 先查不到行，两条要求仍必须由同一个输出行满足。
            let (missing, _) = p.preview(&ab, &g, limits()).unwrap();
            assert_eq!(missing.observation.outcome(), ReplayOutcome::TargetViolated);
            assert_eq!(missing.reason, Some("false"));
            assert_eq!(missing.diagnosis, RowDiagnosis::Unavailable);
            assert_eq!(pairs(&p, 2)[0], first);
        }
    }
}

#[test]
fn the_first_two_rows_cannot_establish_eligibility_for_the_whole_input() {
    let g = generator();
    for src in [REPAIR, &REPAIR.replace("s.warn", "s.gate")] {
        let p = compile(src).unwrap();
        let invalid = world_abc(&p, 71);
        let valid = world_abc(&p, 3);
        assert_eq!(selected(&invalid, &[0, 1]), selected(&valid, &[0, 1]));
        let (r, output) = p.preview(&invalid, &g, limits()).unwrap();
        assert!(output.is_empty());
        assert_eq!(r.observation.outcome(), ReplayOutcome::PreRejected);
        assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
        let f = p.precondition_failure(src, &r).unwrap().unwrap();
        assert_eq!((f.key, f.left, f.right), (r#""C""#, "71", "70"));
        assert_eq!(&src[f.condition.bytes], "t.buffer <= t.depart");
        assert!(p.failure_locations(src, &r).unwrap().row.is_none());
        // 输入世界须已按主键排列，重放入口不会擅自重排后再作判断。
        assert!(matches!(
            p.preview(&selected(&valid, &[1, 0, 2]), &g, limits()),
            Err(ReplayError::NonCanonicalWorld { .. })
        ));
    }
}

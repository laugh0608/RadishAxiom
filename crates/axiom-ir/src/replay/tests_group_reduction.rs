//! 同一输出字段的两个聚合只差谓词，删行后首个失败子句不能变。
use super::*;
use crate::surface::{Compiled, compile};

const PROFILE: ReplayProfile = ReplayProfile::MapFilterJoinGroupV0_3;

#[test]
fn count_preserves_the_failing_predicate() {
    check_predicate("event_count", "count_where", "");
}

#[test]
fn sum_preserves_the_failing_predicate() {
    check_predicate("total_units", "sum_where", ", u => u.units");
}

fn grouped(claim: &str) -> Compiled {
    let source = include_str!("../../examples/rax/usage.rax");
    let (head, body) = source.split_once("some(g) =>").unwrap();
    let (_, tail) = body.split_once('}').unwrap();
    compile(&format!("{head}some(g) => {claim}}}{tail}")).unwrap()
}

fn check_predicate(field: &str, op: &str, value: &str) {
    // 源码先写 A3，规范合取先比较 A2。
    let clause = |account: &str| {
        format!(r#"g.{field} == usage_events.{op}(u => u.account_id == "{account}"{value})"#)
    };
    let program = grouped(&format!("{} and {}", clause("A3"), clause("A2")));
    let world = program
        .input_world(
            br#"{"usage_events":[
                {"event_id":"E1","account_id":"A1","units":"1"},
                {"event_id":"E2","account_id":"A2","units":"1"},
                {"event_id":"E3","account_id":"A2","units":"1"},
                {"event_id":"E4","account_id":"A3","units":"1"},
                {"event_id":"E5","account_id":"A3","units":"1"},
                {"event_id":"E6","account_id":"A4","units":"1"}
            ]}"#,
        )
        .unwrap();
    let g = generator();
    let input = provided(
        program.document(),
        program.obligations(),
        program.guarantee().unwrap().id(),
        &world,
        &g,
    );
    let budget = ReductionLimits {
        replay: limits(),
        max_attempts: 6,
        max_candidate_bytes: 6 * world.len(),
    };
    let run = reduce_witness(PROFILE, input, budget).unwrap();
    let original = &run.original;
    assert_eq!(
        original.observation.outcome(),
        ReplayOutcome::TargetViolated
    );
    check_target_replay(
        original.observation.canonical_bytes(),
        PROFILE,
        input,
        limits(),
    )
    .unwrap();
    let RowDiagnosis::Explained(first) = &original.diagnosis else {
        panic!("missing first aggregate comparison")
    };
    assert_eq!(first.key, "E1");
    assert_eq!(first.conjunct_index, Some(0));
    assert!(matches!(&first.issue, RowIssue::AggregateMismatch {
        group_field, group_key, output_field, aggregate_op, expected, actual, ..
    } if group_field == "account_id" && group_key == "A1" && output_field == field
        && *aggregate_op == op && expected.as_str() == "2" && actual.as_str() == "1"));

    // 遍历全部 64 个子集。要保留 E1 上的 A2 首错，E1、E2、E3 必须都在。
    // 只删 E2 或 E3 时 A2 通过，A3 仍失败，连规范结果正文也和原来相同。
    for mask in 0..64 {
        let ids = (0..6).filter(|i| mask & (1 << i) != 0).collect::<Vec<_>>();
        let subset = selected(&world, &ids);
        let candidate = diagnose_target(
            PROFILE,
            ReplayInput {
                world: ReplayWorldInput::Provided(&subset),
                ..input
            },
            limits(),
        )
        .unwrap();
        if matches!(mask, 0b111101 | 0b111011) {
            let RowDiagnosis::Explained(other) = &candidate.diagnosis else {
                panic!("missing second aggregate comparison")
            };
            assert_eq!(other.key, first.key);
            assert_eq!(other.conjunct_index, Some(1));
            assert_eq!(other.issue, first.issue);
            assert_eq!(
                candidate.observation.result_bytes(),
                original.observation.result_bytes()
            );
        }
        assert_eq!(
            candidate.diagnosis == original.diagnosis,
            mask & 7 == 7,
            "{ids:?}"
        );
    }

    assert_eq!(run.attempts, 6);
    let reduced = run.reduced.unwrap();
    assert_eq!(reduced.removed_rows, 3);
    assert_eq!(reduced.world, selected(&world, &[0, 1, 2]));
    assert_eq!(reduced.replay.diagnosis, original.diagnosis);
    let retained = ReplayInput {
        world: ReplayWorldInput::Provided(&reduced.world),
        ..input
    };
    let bytes = reduced.replay.observation.canonical_bytes();
    check_target_replay(bytes, PROFILE, retained, limits()).unwrap();
    let again = reduce_witness(PROFILE, retained, budget).unwrap();
    assert_eq!(again.attempts, 3);
    assert!(again.reduced.is_none());
    assert_eq!(again.original.diagnosis, original.diagnosis);
    assert_eq!(again.original.observation.canonical_bytes(), bytes);

    let report = crate::verification::explain_direct_replay(
        PROFILE,
        input,
        ReductionLimits {
            max_attempts: 9,
            max_candidate_bytes: 9 * world.len(),
            ..budget
        },
        true,
        64_000,
    )
    .unwrap();
    assert!(report.contains("规范合取子句 values[0]"));
    assert!(report.contains("同一目标复核一致，合计删除 3 行"));
    assert!(report.contains("删行尝试 9 次"));
    assert!(report.contains(std::str::from_utf8(&reduced.world).unwrap()));
}

// 规范顺序先比较 event_count 的上界，再比较 total_units 的聚合等式。
// 非等式先失败时不能拿后面的等式代替它。非等式成立时仍能解释汇总差异。
#[test]
fn a_passing_non_equality_must_not_hide_an_aggregate_failure() {
    let g = generator();
    for (count, explained) in [("g.event_count", true), ("0", false)] {
        let program = grouped(&format!(
            r#"g.event_count <= {count} and
            g.total_units == usage_events.sum_where(u => u.account_id == "A2", u => u.units)"#
        ));
        let world = program
            .input_world(br#"{"usage_events":[{"event_id":"E1","account_id":"A1","units":"1"}]}"#)
            .unwrap();
        let input = provided(
            program.document(),
            program.obligations(),
            program.guarantee().unwrap().id(),
            &world,
            &g,
        );
        let result = diagnose_target(PROFILE, input, limits()).unwrap();
        assert_eq!(result.reason, Some("false"));
        if explained {
            let RowDiagnosis::Explained(row) = result.diagnosis else {
                panic!("missing aggregate")
            };
            assert_eq!(row.conjunct_index, Some(1));
            assert!(
                matches!(row.issue, RowIssue::AggregateMismatch { expected, actual, .. }
                    if expected.as_str() == "0" && actual.as_str() == "1")
            );
        } else {
            assert_eq!(result.diagnosis, RowDiagnosis::Unavailable);
        }
    }
}

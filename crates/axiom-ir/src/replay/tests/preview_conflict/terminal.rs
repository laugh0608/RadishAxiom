//! 同一生成器、源码、世界和限额。标题也必须从这一次诊断的余额中扣除。
use super::{budget::ROWS, *};
use crate::replay::ReplayUsage;

fn compare_modes(
    p: &Compiled,
    world: &[u8],
    cap: ReplayLimits,
    short: Option<ReplayResource>,
) -> ReplayUsage {
    let preview = |enabled| {
        let before = (RUNS.get(), CHECKS.get());
        let terminal = p
            .preview_for_terminal(world, &generator(), cap, enabled)
            .unwrap();
        assert_eq!((RUNS.get(), CHECKS.get()), (before.0 + 1, before.1 + 1));
        terminal
    };
    let off = preview(false);
    let on = preview(true);
    assert!(off.conflict_hint().is_none());
    assert_eq!(off.output(), on.output());
    assert_original(on.replay(), off.replay());
    let original = off.replay().conflict.as_ref().unwrap();
    let report = on.replay().conflict.as_ref().unwrap();
    assert!(matches!(original.outcome, Outcome::Pair(_)));
    assert_eq!(original.display.len(), 326);
    let loc = p.failure_locations(REPAIR, on.replay()).unwrap();
    if on.replay().diagnosis == RowDiagnosis::Unavailable {
        assert!(loc.row.is_none() && loc.values.is_none() && loc.equality.is_none());
    } else {
        assert_eq!(loc.values, Some(("65", "67")));
        assert_eq!(
            &REPAIR[loc.equality.unwrap().bytes],
            "s.gate == t.depart - t.gap"
        );
    }
    if let Some(resource) = short {
        assert!(on.conflict_hint().is_none());
        assert_eq!(report.outcome, Outcome::Exhausted(resource));
        assert!(report.binding.is_none() && report.display.is_empty());
    } else {
        let (title, body) = on.conflict_hint().unwrap();
        assert_eq!(title, "规范冲突 · 本次输入的两条要求无法同时满足\n");
        assert_eq!(title.len(), 62);
        assert_eq!(body, original.display);
        assert!(std::ptr::eq(body, report.display.as_str()));
        assert_eq!(body.matches('\n').count(), 2);
        assert!(body.ends_with('\n'));
        assert_eq!(report.outcome, original.outcome);
        assert!(report.binding.as_ref().unwrap().matches(p, on.replay()));
        let mut expected = original.total.clone();
        expected.evaluation_steps += 1;
        expected.value_cells += title.len();
        expected.output_bytes += title.len();
        assert_eq!(report.total, expected);
        assert_eq!(
            report.total.output_bytes - on.replay().usage.output_bytes,
            388
        );
    }
    report.total.clone()
}

#[test]
fn title_must_fit_in_the_same_budget_even_when_both_lines_already_fit() {
    let p = compile(REPAIR).unwrap();
    let world = p.input_world(ROWS.as_bytes()).unwrap();
    let missing = crate::replay::tests::selected(&world, &[0, 1]);
    for w in [&world, &missing] {
        let total = compare_modes(&p, w, limits(), None);
        macro_rules! check {
            ($field:ident, $resource:ident) => {{
                // 限额本身进入观察，先校准十进制位数。
                let mut cap = limits();
                cap.$field = total.$field;
                for _ in 0..4 {
                    let used = compare_modes(&p, w, cap, None).$field;
                    if used == cap.$field {
                        break;
                    }
                    cap.$field = used;
                }
                assert_eq!(compare_modes(&p, w, cap, None).$field, cap.$field);
                cap.$field -= 1;
                let used = compare_modes(&p, w, cap, Some(ReplayResource::$resource));
                assert!(used.$field <= cap.$field);
            }};
        }
        check!(evaluation_steps, EvaluationSteps);
        check!(value_cells, ValueCells);
        check!(output_bytes, OutputBytes);
    }
}

#[test]
fn original_output_exhaustion_is_still_an_error_without_a_conflict_scan() {
    let p = compile(REPAIR).unwrap();
    let w = p.input_world(ROWS.as_bytes()).unwrap();
    let cap = ReplayLimits {
        output_bytes: 0,
        ..limits()
    };
    let before = CHECKS.get();
    for enabled in [false, true] {
        assert!(matches!(
            p.preview_for_terminal(&w, &generator(), cap, enabled),
            Err(ReplayError::ResourceLimit {
                stage: ReplayStage::Output,
                resource: ReplayResource::OutputBytes
            })
        ));
        assert_eq!(CHECKS.get(), before);
    }
}

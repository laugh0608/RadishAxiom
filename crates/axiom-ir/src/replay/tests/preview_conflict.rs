//! 直接检查正式预览的私有返回值。测试线程只计执行次数，不收集或传递诊断。
mod budget;
mod changes;
mod display;
mod range;
mod scan;
mod scope;
mod terminal;

use super::{generator, limits};
pub(crate) use crate::replay::conflict::Outcome;
use crate::{
    replay::{
        DiagnosedReplay, ReplayError, ReplayLimits, ReplayOutcome, ReplayResource, ReplayStage,
        Result, RowDiagnosis, conflict::Report,
    },
    surface::{Compiled, compile},
};
use std::cell::Cell;

const REPAIR: &str = include_str!("../../../tests/fixtures/trips/repair.rax");

thread_local! {
    static RUNS: Cell<usize> = const { Cell::new(0) };
    pub(in crate::replay) static CHECKS: Cell<usize> = const { Cell::new(0) };
}

pub(in crate::replay) fn entered() {
    RUNS.set(RUNS.get() + 1);
}

pub(crate) fn runs() -> usize {
    RUNS.get()
}

fn observed(p: &Compiled, world: &[u8], cap: ReplayLimits) -> Result<(DiagnosedReplay, String)> {
    let before = RUNS.get();
    let checks = CHECKS.get();
    let result = p.preview(world, &generator(), cap);
    assert_eq!(RUNS.get(), before + 1);
    let requested = result.as_ref().is_ok_and(|(r, _)| {
        r.reason == Some("false") && r.observation.outcome() == ReplayOutcome::TargetViolated
    });
    assert_eq!(CHECKS.get(), checks + usize::from(requested));
    result
}

pub(crate) fn inspect(p: &Compiled, world: &[u8], cap: ReplayLimits) -> (DiagnosedReplay, Report) {
    compare(p, world, cap, false)
}

fn compare(
    p: &Compiled,
    world: &[u8],
    cap: ReplayLimits,
    scan_only: bool,
) -> (DiagnosedReplay, Report) {
    let mut actual = checked_preview(p, world, cap, scan_only);
    let report = *actual.conflict.take().expect("缺少规范检查结果");
    if scan_only {
        assert_eq!(report.total.output_bytes, actual.usage.output_bytes);
        assert!(report.display.is_empty());
    } else if matches!(report.outcome, Outcome::Pair(_)) {
        assert_eq!(report.display.lines().count(), 2);
        assert_eq!(
            report.total.output_bytes,
            actual.usage.output_bytes + report.display.len()
        );
    } else {
        assert!(report.display.is_empty());
    }
    assert_eq!(report.total.rows, actual.usage.rows);
    assert_eq!(
        report.binding.is_some(),
        matches!(report.outcome, Outcome::Pair(_))
    );
    if let Some(binding) = &report.binding {
        assert!(binding.matches(p, &actual));
        assert_eq!(binding.source, p.source_digest());
        assert_eq!(binding.target, p.guarantee().unwrap().id());
        assert_eq!(binding.observation, actual.observation.artifact_digest());
    }
    (actual, report)
}

fn checked_preview(
    p: &Compiled,
    world: &[u8],
    cap: ReplayLimits,
    scan_only: bool,
) -> DiagnosedReplay {
    let (original, text) = p.preview_base(world, &generator(), cap, false).unwrap();
    assert!(original.conflict.is_none());
    let (actual, rendered) = if scan_only {
        p.preview_base(world, &generator(), cap, true)
    } else {
        observed(p, world, cap)
    }
    .unwrap();
    assert_original(&actual, &original);
    assert_eq!(rendered, text);
    assert_eq!(
        actual.conflict.is_some(),
        actual.reason == Some("false")
            && actual.observation.outcome() == ReplayOutcome::TargetViolated
    );
    actual
}

fn assert_original(actual: &DiagnosedReplay, original: &DiagnosedReplay) {
    assert_eq!(
        actual.observation.canonical_bytes(),
        original.observation.canonical_bytes()
    );
    assert_eq!(actual.observation.usage(), original.observation.usage());
    assert_eq!(actual.usage, original.usage);
    assert_eq!(actual.diagnosis, original.diagnosis);
    match (&actual.preview_binding, &original.preview_binding) {
        (Some(a), Some(o)) => {
            assert_eq!(a.source_digest, o.source_digest);
            assert_eq!(a.observation_digest, o.observation_digest);
            assert_eq!(a.reference_clause, o.reference_clause);
        }
        (None, None) => {}
        _ => panic!("附加检查改变了原预览的源码绑定"),
    }
    assert_eq!(actual.rejected_assumption, original.rejected_assumption);
    assert_eq!(actual.reason, original.reason);
    assert_eq!(actual.excluded_by_filter, original.excluded_by_filter);
}

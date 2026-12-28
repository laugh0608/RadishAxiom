//! 以独立样例核对仓内复核路径，不给被测路径提供候选表或预期结论。
mod binding;
mod cases;
mod comparison;
mod failures;
mod isolation;
mod trips;

use super::*;
use crate::{
    replay::original_guarantees::*,
    surface::compile,
    verification::{VerificationPreview, preview_verification, tests::limits as preview_limits},
};
use ReplayResource as R;
use binding::Binding;
use engine::Engine;
use std::cell::Cell;
use trips::{rows, source};

fn caps() -> Caps {
    Caps {
        material: 1 << 20,
        work: limits(),
    }
}

// 只统计转换次数。计数不参与任务选择或结果传递。
thread_local! {
    static EVALUATIONS: Cell<usize> = const { Cell::new(0) };
}

pub(in crate::replay) fn count_evaluation() {
    EVALUATIONS.set(EVALUATIONS.get() + 1);
}

impl Report {
    fn single(&self) -> &Finding {
        assert_eq!(self.entries.len(), 1);
        &self.entries[0].finding
    }
}

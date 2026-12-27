//! 可选的本机规范检查。只从原执行已完成的预算继续，不改观察或缩减身份。
mod scan;

use super::{
    Budget, ReplayError, ReplayResource, ReplayStage, ReplayUsage, Result, engine::Engine,
};

pub(crate) const CLAUSES: [&str; 2] = [
    "expression/body/some/values/0",
    "expression/body/some/values/1",
];

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Demand {
    pub row: String,
    pub clause: usize,
    pub key: String,
    pub field: String,
    pub operands: [(String, String); 2],
    pub required: String,
    pub path: String,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
    NotApplicable,
    Unsupported,
    NonPublic,
    OutOfRange,
    NoConflict,
    Exhausted(ReplayResource),
    Pair([Box<Demand>; 2]),
}

#[derive(Debug)]
pub(crate) struct Binding {
    pub source: String,
    pub observation: String,
    pub target: String,
    pub contract: String,
    pub query: String,
}

#[derive(Debug)]
pub(crate) struct Report {
    pub outcome: Outcome,
    pub binding: Option<Binding>,
    /// 包含原预览、附加扫描和展示的累计消耗。原诊断用量不变。
    pub total: ReplayUsage,
    /// 仅供本机内部查看，不混入成功结果表或规范观察。
    pub display: String,
}

impl Report {
    pub(super) fn check(
        engine: &Engine<'_>,
        base: &Budget,
        source: &str,
        target: &str,
        observation: &str,
    ) -> Result<Self> {
        #[cfg(test)]
        super::tests::preview_conflict::CHECKS.with(|n| n.set(n.get() + 1));
        let mut b = Budget {
            limits: base.limits,
            usage: base.usage.clone(),
            stage: ReplayStage::Diagnosis,
        };
        let (outcome, binding) = match scan::review(engine, source, target, observation, &mut b) {
            Ok(result) => result,
            Err(ReplayError::ResourceLimit {
                stage: ReplayStage::Diagnosis,
                resource,
            }) => (Outcome::Exhausted(resource), None),
            Err(other) => return Err(other),
        };
        Ok(Self {
            outcome,
            binding,
            total: b.usage,
            display: String::new(),
        })
    }
}

//! 只有源码预览能指定一条已核对形状的前提。求值中只借用现有索引，
//! 等严格求值结束并固定规范观察，才从最终拒绝的契约读取首个失败比较。
use super::{DisplayBudget, scalar};
use crate::replay::{
    Budget, ReplayStage, Result, TargetReplayObservation,
    engine::{Context, Engine, Observation},
};

#[derive(Clone, Copy)]
pub(crate) struct Precondition<'a> {
    pub contract: &'a str,
    pub source_digest: &'a str,
    pub unique: &'a dyn Fn(&str, Option<usize>) -> bool,
}

pub(crate) struct RejectedComparison {
    pub source_digest: String,
    pub observation_digest: String,
    pub contract: String,
    pub conjunct: Option<usize>,
    pub key: String,
    pub left: String,
    pub right: String,
}

struct Comparison {
    conjunct: Option<usize>,
    key: usize,
    left: usize,
    right: usize,
}

pub(in crate::replay) struct PreTrace<'a> {
    pre: Precondition<'a>,
    first: Option<Comparison>,
}

impl<'a> PreTrace<'a> {
    pub(in crate::replay) fn new(pre: Precondition<'a>) -> Self {
        Self { pre, first: None }
    }

    pub(in crate::replay) fn reject(
        &mut self,
        anchor: &str,
        path: &[String],
        context: &[Context<'_>],
        left: usize,
        right: usize,
    ) {
        if self.first.is_some() || anchor != self.pre.contract {
            return;
        }
        let [row] = context else { return };
        let [key] = row.key.as_slice() else { return };
        let [root, body, rest @ ..] = path else {
            return;
        };
        if root != "expression" || body != "body" {
            return;
        }
        let conjunct = match rest {
            [] => None,
            [values, i] if values == "values" => Some(i.parse().expect("canonical array index")),
            _ => return,
        };
        self.first = Some(Comparison {
            conjunct,
            key: *key,
            left,
            right,
        });
    }
}

impl Engine<'_> {
    pub(in crate::replay) fn precondition_failure(
        &self,
        result: &Observation<'_>,
        observation: &TargetReplayObservation,
        b: &mut Budget,
    ) -> Result<Option<Box<RejectedComparison>>> {
        let (
            Some(PreTrace {
                pre,
                first: Some(first),
            }),
            Observation::Pre {
                contract,
                reason: "false",
                ..
            },
        ) = (&self.precondition, result)
        else {
            return Ok(None);
        };
        // 即使首错来源重复也不能改选后面的比较。没有唯一来源就不复制键值。
        if *contract != pre.contract || !(pre.unique)(contract, first.conjunct) {
            return Ok(None);
        }
        b.stage = ReplayStage::Diagnosis;
        if !self.public_fields(b)? {
            return Ok(None);
        }
        let mut display = |index| {
            let mut text = String::new();
            scalar(
                self,
                index,
                &mut DisplayBudget {
                    text: &mut text,
                    budget: b,
                },
            )?;
            Ok(text)
        };
        let key = display(first.key)?;
        let left = display(first.left)?;
        let right = display(first.right)?;
        Ok(Some(Box::new(RejectedComparison {
            source_digest: b.copy(pre.source_digest)?,
            observation_digest: b.copy(observation.artifact_digest())?,
            contract: b.copy(contract)?,
            conjunct: first.conjunct,
            key,
            left,
            right,
        })))
    }
}

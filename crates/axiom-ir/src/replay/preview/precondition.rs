//! 源码预览只跟踪一条已核对形状的前提。求值时借用索引，等规范观察固定后
//! 才为最终被拒绝的前提复制展示值。查找键来自实际请求，不从连接条件反推。
use super::{DisplayBudget, scalar};
use crate::replay::{
    Budget, ReplayStage, Result, TargetReplayObservation,
    engine::{Context, Engine, Observation},
};

#[derive(Clone, Copy)]
pub(crate) struct Precondition<'a> {
    pub contract: &'a str,
    pub source_digest: &'a str,
    pub unique: &'a dyn Fn(&str, &PreIssue<usize>) -> bool,
}

pub(crate) enum PreIssue<T> {
    Missing {
        query: T,
    },
    Comparison {
        query: Option<T>,
        conjunct: Option<usize>,
        left: T,
        right: T,
    },
}

pub(crate) struct PreRejection {
    pub source_digest: String,
    pub observation_digest: String,
    pub contract: String,
    pub key: String,
    pub issue: PreIssue<String>,
}

pub(in crate::replay) struct PreTrace<'a> {
    pre: Precondition<'a>,
    // 只接收当前行的单次查找。即使查询值与行键相同，也保留两者各自的索引。
    hit: Option<usize>,
    pending: Option<PreIssue<usize>>,
    first: Option<(usize, PreIssue<usize>)>,
}

impl<'a> PreTrace<'a> {
    pub(in crate::replay) fn new(pre: Precondition<'a>) -> Self {
        Self {
            pre,
            hit: None,
            pending: None,
            first: None,
        }
    }

    pub(in crate::replay) fn lookup(
        &mut self,
        anchor: &str,
        path: &[String],
        keys: &[usize],
        found: bool,
    ) {
        if anchor != self.pre.contract
            || self.first.is_some()
            || path != ["expression", "body", "subject"]
        {
            return;
        }
        let [query] = keys else { return };
        if found {
            self.hit = Some(*query);
        } else {
            // 仅显式 none => false 在允许范围内。仍须等这一行和整个前提求值完成。
            self.pending = Some(PreIssue::Missing { query: *query });
        }
    }

    pub(in crate::replay) fn reject(
        &mut self,
        anchor: &str,
        path: &[String],
        left: usize,
        right: usize,
    ) {
        if self.first.is_some() || self.pending.is_some() || anchor != self.pre.contract {
            return;
        }
        let [root, body, rest @ ..] = path else {
            return;
        };
        if root != "expression" || body != "body" {
            return;
        }
        let rest = match (self.hit, rest) {
            (Some(_), [arm, rest @ ..]) if arm == "some" => rest,
            (None, rest) => rest,
            _ => return,
        };
        let conjunct = match rest {
            [] => None,
            [values, i] if values == "values" => Some(i.parse().expect("canonical array index")),
            _ => return,
        };
        self.pending = Some(PreIssue::Comparison {
            query: self.hit,
            conjunct,
            left,
            right,
        });
    }

    pub(in crate::replay) fn finish_row(&mut self, anchor: &str, row: &Context<'_>, holds: bool) {
        if self.first.is_some() || anchor != self.pre.contract {
            return;
        }
        self.hit = None;
        let pending = self.pending.take();
        if !holds && let ([key], Some(issue)) = (row.key.as_slice(), pending) {
            self.first = Some((*key, issue));
        }
    }
}

impl Engine<'_> {
    pub(in crate::replay) fn precondition_failure(
        &self,
        result: &Observation<'_>,
        observation: &TargetReplayObservation,
        b: &mut Budget,
    ) -> Result<Option<Box<PreRejection>>> {
        let (
            Some(PreTrace {
                pre,
                first: Some((key, issue)),
                ..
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
        if *contract != pre.contract || !(pre.unique)(contract, issue) {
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
        let key = display(*key)?;
        let issue = match *issue {
            PreIssue::Missing { query } => PreIssue::Missing {
                query: display(query)?,
            },
            PreIssue::Comparison {
                query,
                conjunct,
                left,
                right,
            } => PreIssue::Comparison {
                query: query.map(&mut display).transpose()?,
                conjunct,
                left: display(left)?,
                right: display(right)?,
            },
        };
        Ok(Some(Box::new(PreRejection {
            source_digest: b.copy(pre.source_digest)?,
            observation_digest: b.copy(observation.artifact_digest())?,
            contract: b.copy(contract)?,
            key,
            issue,
        })))
    }
}

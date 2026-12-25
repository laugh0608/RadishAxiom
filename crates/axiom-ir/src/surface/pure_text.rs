//! 仓内纯文本入口。类型本身限定无参 main、公开 Text、空效果和一次字面量返回。
//! 不生成表 IR、世界、旧 P2 身份或 Evidence。
use super::{Location, SOURCE_LIMIT, ast::Span, position, raw_digest};

#[cfg(test)]
mod tests;

// 语义结构只包含两个独立的可变部分。源码摘要和位置永远不参与任务比较。
#[derive(Debug, PartialEq, Eq)]
struct Candidate {
    expected: String,
    returned: String,
}

#[derive(Debug)]
pub(super) struct TextSpans {
    pub signature: Span,
    pub effects: Span,
    pub guarantee: Span,
    pub body: Span,
}

#[derive(Debug)]
pub struct TextEntry {
    source_digest: String,
    candidate: Candidate,
    spans: TextSpans,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextGoal {
    Entry,
    EmptyEffects,
    UniqueReturn,
    Postcondition,
}

/// 目标只在当前原型进程中有效。不能凭名称、下标或外部 ID 构造。
#[derive(Debug, Clone, Copy)]
pub struct TextTarget<'a> {
    owner: &'a TextEntry,
    goal: TextGoal,
}

impl TextTarget<'_> {
    pub fn goal(&self) -> TextGoal {
        self.goal
    }
}

#[derive(Debug)]
pub enum TextOutcome<'a> {
    Satisfied(&'a str),
    Violated {
        expected: &'a str,
        returned: &'a str,
        guarantee: Location,
        body: Location,
    },
}

impl TextEntry {
    pub(super) fn new(source: &str, expected: String, returned: String, spans: TextSpans) -> Self {
        Self {
            source_digest: raw_digest(source.as_bytes()),
            candidate: Candidate { expected, returned },
            spans,
        }
    }

    pub fn source_digest(&self) -> &str {
        &self.source_digest
    }

    pub fn same_task(&self, other: &Self) -> bool {
        self.candidate.expected == other.candidate.expected
    }

    pub fn same_candidate(&self, other: &Self) -> bool {
        self.candidate == other.candidate
    }

    pub fn targets(&self) -> [TextTarget<'_>; 4] {
        use TextGoal::*;
        [Entry, EmptyEffects, UniqueReturn, Postcondition]
            .map(|goal| TextTarget { owner: self, goal })
    }

    fn check_source(&self, source: &str) -> Result<(), &'static str> {
        if source.len() > SOURCE_LIMIT || raw_digest(source.as_bytes()) != self.source_digest {
            return Err("来源已变化，请重新检查纯文本程序");
        }
        Ok(())
    }

    pub fn locate(&self, source: &str, target: TextTarget<'_>) -> Result<Location, &'static str> {
        self.check_source(source)?;
        if self.source_digest != target.owner.source_digest || !self.same_candidate(target.owner) {
            return Err("纯文本目标与当前来源或候选不一致");
        }
        Ok(self.location(source, target.goal))
    }

    fn location(&self, source: &str, goal: TextGoal) -> Location {
        let bytes = match goal {
            TextGoal::Entry => &self.spans.signature,
            TextGoal::EmptyEffects => &self.spans.effects,
            TextGoal::UniqueReturn => &self.spans.body,
            TextGoal::Postcondition => &self.spans.guarantee,
        };
        let (line, column) = position(source, bytes.start);
        Location {
            line,
            column,
            bytes: bytes.clone(),
        }
    }

    /// 无参调用恰好返回一次，空串也必须比较。这里只有原值，不执行终端编码。
    pub fn evaluate(&self, source: &str) -> Result<TextOutcome<'_>, &'static str> {
        self.check_source(source)?;
        let Candidate { expected, returned } = &self.candidate;
        if returned == expected {
            Ok(TextOutcome::Satisfied(returned))
        } else {
            Ok(TextOutcome::Violated {
                expected,
                returned,
                guarantee: self.location(source, TextGoal::Postcondition),
                body: self.location(source, TextGoal::UniqueReturn),
            })
        }
    }
}

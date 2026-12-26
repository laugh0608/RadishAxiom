//! 封闭的纯文本原型。表达式按位置绑定，只有 Text 值，所有函数均为纯函数。
//! 名字供投影、位置供诊断。两者均不参与实现比较。不生成表 IR 或 Evidence。
use super::{Location, SOURCE_LIMIT, ast::Span, raw_digest};

mod eval;
#[cfg(test)]
mod machine;
pub(super) mod rules;
#[cfg(test)]
mod tests;
mod view;

#[derive(Debug, PartialEq, Eq)]
struct Candidate {
    expected: String,
    functions: Vec<Function>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Function {
    pub arity: usize,
    pub locals: Vec<Expression>,
    pub returned: Expression,
}

// 非空，按源码顺序拼接。形参和局部值在函数内连续编号。
pub(super) type Expression = Vec<Term>;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Term {
    Literal(String),
    Slot(usize),
    Call {
        function: usize,
        args: Vec<Expression>,
    },
}

#[derive(Debug)]
pub(super) struct Names {
    pub name: String,
    pub slots: Vec<String>,
}

#[derive(Debug)]
pub struct TextEntry {
    source_digest: String,
    candidate: Candidate,
    names: Vec<Names>,
    sites: Vec<(TextGoal, Location)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextGoal {
    Entry,
    Helper,
    EmptyEffects,
    UniqueReturn,
    HelperReturn,
    Postcondition,
    Binding,
    Call(usize),
    Concat,
}

/// 目标仅在此进程有效。角色、来源和候选均由构造者固定。
#[derive(Debug, Clone, Copy)]
pub struct TextTarget<'a> {
    owner: &'a TextEntry,
    goal: TextGoal,
    location: &'a Location,
    definition: Option<&'a Location>,
}

impl TextTarget<'_> {
    pub fn goal(&self) -> TextGoal {
        self.goal
    }

    pub fn location(&self) -> &Location {
        self.location
    }

    pub fn definition(&self) -> Option<&Location> {
        self.definition
    }
}

#[derive(Debug)]
pub enum TextOutcome<'a> {
    Satisfied(String),
    Violated {
        expected: &'a str,
        returned: String,
        guarantee: Location,
        body: Location,
    },
}

/// 结构变化和本次求值分别核对。新要求下成功不能代替重查旧要求。
#[derive(Debug)]
pub struct TextComparison {
    pub guarantee_changed: bool,
    pub implementation_changed: bool,
    pub old_meets_old: bool,
    pub new_meets_old: bool,
    pub new_meets_new: bool,
}

impl Candidate {
    // 两侧的原件由入口分别核对。基线总是左侧，不从新保证推断修复。
    fn compare(&self, revised: &Self) -> Result<TextComparison, &'static str> {
        let original = self.run()?;
        let result = revised.run()?;
        Ok(TextComparison {
            guarantee_changed: self.expected != revised.expected,
            implementation_changed: self.functions != revised.functions,
            old_meets_old: original == self.expected,
            new_meets_old: result == self.expected,
            new_meets_new: result == revised.expected,
        })
    }
}

impl TextEntry {
    pub(super) fn new(
        source: &str,
        expected: String,
        functions: Vec<Function>,
        names: Vec<Names>,
        mut spans: Vec<(TextGoal, Span)>,
    ) -> Self {
        // 目标可能互相嵌套。按起点扫一次 UTF-8，避免为每个调用重读全部源码。
        spans.sort_by_key(|(_, span)| span.start);
        let (mut prev, mut line, mut column) = (0, 1, 1);
        let sites = spans
            .into_iter()
            .map(|(goal, bytes)| {
                for c in source[prev..bytes.start].chars() {
                    if c == '\n' {
                        line += 1;
                        column = 1;
                    } else {
                        column += 1;
                    }
                }
                prev = bytes.start;
                (
                    goal,
                    Location {
                        line,
                        column,
                        bytes,
                    },
                )
            })
            .collect();
        Self {
            source_digest: raw_digest(source.as_bytes()),
            candidate: Candidate {
                expected,
                functions,
            },
            names,
            sites,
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

    pub fn compare(
        &self,
        source: &str,
        revised: &Self,
        revised_source: &str,
    ) -> Result<TextComparison, &'static str> {
        self.check_source(source)?;
        revised.check_source(revised_source)?;
        self.candidate.compare(&revised.candidate)
    }

    pub fn targets(&self) -> Vec<TextTarget<'_>> {
        // 定义在调用之前。按函数编号关联，保留相同函数的每一处调用。
        let mut definitions = Vec::new();
        self.sites
            .iter()
            .map(|(goal, location)| {
                if *goal == TextGoal::Helper {
                    definitions.push(location);
                }
                let definition = match goal {
                    TextGoal::Call(index) => definitions.get(*index).copied(),
                    _ => None,
                };
                TextTarget {
                    owner: self,
                    goal: *goal,
                    location,
                    definition,
                }
            })
            .collect()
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
        Ok(target.location.clone())
    }

    fn location(&self, kind: TextGoal) -> Result<Location, &'static str> {
        self.sites
            .iter()
            .find(|(goal, _)| *goal == kind)
            .map(|(_, loc)| loc.clone())
            .ok_or("纯文本目标缺少对应位置")
    }

    /// 入口仅求值一次。空串也必须比较。这里只处理原值，不执行终端编码。
    pub fn evaluate(&self, source: &str) -> Result<TextOutcome<'_>, &'static str> {
        self.check_source(source)?;
        let expected = &self.candidate.expected;
        let returned = self.candidate.run()?;
        if &returned == expected {
            Ok(TextOutcome::Satisfied(returned))
        } else {
            Ok(TextOutcome::Violated {
                expected,
                returned,
                guarantee: self.location(TextGoal::Postcondition)?,
                body: self.location(TextGoal::UniqueReturn)?,
            })
        }
    }
}

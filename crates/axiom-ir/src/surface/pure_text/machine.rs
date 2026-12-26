//! 位置与局部符号引用的测试对照。只接收调用者给出的完整字节，无文件、命令或公共格式。
use super::{
    Candidate, Names, TextComparison, TextEntry, TextGoal, raw_digest, view::ProjectionError,
};
use crate::json::{JsonError, JsonLimits};

mod bounds;
mod decode;
mod edits;
mod symbol_tests;
mod tests;

use decode::{parse, parse_symbols};

const LIMITS: JsonLimits = JsonLimits {
    max_input_bytes: 64 * 1024,
    max_values: 16_384,
    max_nesting: 128,
};

#[derive(Debug, PartialEq, Eq)]
enum Failure {
    Json(JsonError),
    Static { path: String, reason: &'static str },
    Stale,
    MissingSite,
    Eval(&'static str),
    Projection(ProjectionError),
}

type Checked<T> = Result<T, Failure>;

#[derive(Debug)]
struct Machine {
    digest: String,
    candidate: Candidate,
    sites: Vec<Site>,
}

// 路径只属于机器原件。来源类型与源码的 TextTarget 分开，不能混用。
#[derive(Debug, PartialEq, Eq)]
struct Site {
    goal: TextGoal,
    path: String,
    definition: Option<String>,
}

#[derive(Debug, Clone, Copy)]
struct Target<'a> {
    owner: &'a Machine,
    site: &'a Site,
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome<'a> {
    Satisfied(String),
    Violated {
        expected: &'a str,
        returned: String,
        guarantee: &'a str,
        body: &'a str,
    },
}

impl Machine {
    fn checked(&self, input: &[u8]) -> Checked<&Candidate> {
        if input.len() > LIMITS.max_input_bytes || self.digest != raw_digest(input) {
            return Err(Failure::Stale);
        }
        Ok(&self.candidate)
    }

    fn targets(&self) -> impl Iterator<Item = Target<'_>> {
        self.sites.iter().map(|site| Target { owner: self, site })
    }

    fn locate<'a>(&self, input: &[u8], target: Target<'a>) -> Checked<&'a Site> {
        self.checked(input)?;
        if self.digest != target.owner.digest || self.candidate != target.owner.candidate {
            return Err(Failure::Stale);
        }
        Ok(target.site)
    }

    fn path(&self, goal: TextGoal) -> Checked<&str> {
        self.sites
            .iter()
            .find(|s| s.goal == goal)
            .map(|s| s.path.as_str())
            .ok_or(Failure::MissingSite)
    }

    fn evaluate(&self, input: &[u8]) -> Checked<Outcome<'_>> {
        let candidate = self.checked(input)?;
        let returned = candidate.run().map_err(Failure::Eval)?;
        if returned == candidate.expected {
            Ok(Outcome::Satisfied(returned))
        } else {
            Ok(Outcome::Violated {
                expected: &candidate.expected,
                returned,
                guarantee: self.path(TextGoal::Postcondition)?,
                body: self.path(TextGoal::UniqueReturn)?,
            })
        }
    }

    fn view(&self, input: &[u8]) -> Checked<(String, TextEntry)> {
        let candidate = self.checked(input)?;
        let names = candidate
            .functions
            .iter()
            .enumerate()
            .map(|(i, f)| Names {
                name: if i + 1 == candidate.functions.len() {
                    "main".into()
                } else {
                    format!("f{i}")
                },
                slots: (0..f.arity + f.locals.len())
                    .map(|n| {
                        if n < f.arity {
                            format!("p{n}")
                        } else {
                            format!("v{n}")
                        }
                    })
                    .collect(),
            })
            .collect::<Vec<_>>();
        let source = candidate.render(&names).map_err(Failure::Projection)?;
        let projected = candidate.read_back(&source).map_err(Failure::Projection)?;
        Ok((source, projected))
    }
}

// 只有调用方能选择基线。每份原件先核对自己的来源，再比较实现和两条保证。
enum Original<'a> {
    Source(&'a TextEntry, &'a str),
    Machine(&'a Machine, &'a [u8]),
}

impl<'a> Original<'a> {
    fn checked(self) -> Checked<&'a Candidate> {
        match self {
            Self::Source(entry, source) => {
                entry.check_source(source).map_err(|_| Failure::Stale)?;
                Ok(&entry.candidate)
            }
            Self::Machine(machine, input) => machine.checked(input),
        }
    }

    fn compare(self, revised: Self) -> Checked<TextComparison> {
        self.checked()?
            .compare(revised.checked()?)
            .map_err(Failure::Eval)
    }
}

//! 只为能从语法确定拒绝含义的前提提供局部提示。实际行和所选分支来自本次求值。
use super::{Compiled, Location, Locations, LookupForm, Origin, PreconditionKind, Span};
use crate::{
    replay::{DiagnosedReplay, ReplayOutcome, preview::PreIssue},
    surface::ast::{Expr, Kind, Op},
};

fn comparisons(e: &Expr, row: &str, allow_le: bool) -> bool {
    match &e.kind {
        Kind::Binary(Op::And, a, b) => {
            comparisons(a, row, allow_le) && comparisons(b, row, allow_le)
        }
        Kind::Binary(op, a, b) if matches!(op, Op::Eq) || allow_le && matches!(op, Op::Le) => {
            // 每条比较至少一侧读取指定行。排除嵌套比较、否定和受遮盖的文本字面量。
            let sides = [a, b];
            sides
                .iter()
                .any(|x| matches!(&x.kind, Kind::Member(owner, _) if owner.text == row))
                && sides
                    .iter()
                    .all(|x| matches!(x.kind, Kind::Member(..) | Kind::Bool(_)))
        }
        _ => false,
    }
}

fn supported(body: &Expr, outer: &str) -> Option<PreconditionKind> {
    let Kind::Match {
        key,
        none,
        row,
        some,
        ..
    } = &body.kind
    else {
        return comparisons(body, outer, true).then_some(PreconditionKind::Direct);
    };
    // 类型检查已限定右输入表，且禁止行名遮蔽。缺席要求必须同时核对两个分支。
    if !matches!(&key.kind, Kind::Member(owner, _) if owner.text == outer) {
        return None;
    }
    match (&none.kind, &some.kind) {
        (Kind::Bool(true), Kind::Bool(false)) => Some(PreconditionKind::RequireMiss),
        (Kind::Bool(false), Kind::Bool(true)) => Some(PreconditionKind::RequireHit),
        (Kind::Bool(false), _) if comparisons(some, &row.text, false) => {
            Some(PreconditionKind::RequireHit)
        }
        _ => None,
    }
}

// 同一个解析过程用于复制值前的唯一性检查和展示，避免歧义时只隐藏部分位置。
enum Located<'s, 'v, T> {
    Missing {
        lookup: &'s Span,
        query: &'v T,
    },
    Unexpected {
        lookup: &'s Span,
        query: &'v T,
    },
    Comparison {
        lookup: Option<(&'s Span, &'v T)>,
        condition: &'s Span,
        left: &'v T,
        right: &'v T,
    },
}

impl Locations {
    pub(in crate::surface) fn record_assumption(&mut self, id: String, expr: &Expr) {
        self.precondition = Some(expr.span.clone());
        if let Kind::Forall { row, body, .. } = &expr.kind
            && let Some(kind) = supported(body, &row.text)
        {
            self.traced_assumption = Some((id, kind));
        }
    }

    pub(in crate::surface) fn unique_rejection(&self, id: &str, issue: &PreIssue<usize>) -> bool {
        self.resolve(id, issue).is_some()
    }

    fn resolve<'s, 'v, T>(
        &'s self,
        id: &str,
        issue: &'v PreIssue<T>,
    ) -> Option<Located<'s, 'v, T>> {
        let paths = self.anchors.get(id)?;
        let unique = |path: &str| paths.get(path).filter(|origin| origin.unique);
        // 隐式布尔分支只有方法名区间。无论哪种写法，都只用完整调用回指查找。
        let call = |shorthand| {
            let subject = unique("expression/body/subject")?;
            let form = subject.lookup?;
            (form == LookupForm::Explicit || form == shorthand).then_some(&subject.span)
        };
        let body = "expression/body";
        unique(body)?;
        let (query, conjunct, left, right) = match issue {
            PreIssue::Missing { query } => {
                unique("expression/body/none")?;
                return Some(Located::Missing {
                    lookup: call(LookupForm::MustFind)?,
                    query,
                });
            }
            PreIssue::Unexpected { query } => {
                unique("expression/body/some")?;
                return Some(Located::Unexpected {
                    lookup: call(LookupForm::MustMiss)?,
                    query,
                });
            }
            PreIssue::Comparison {
                query,
                conjunct,
                left,
                right,
            } => (query, conjunct, left, right),
        };
        let (lookup, root) = match query {
            Some(query) => {
                let subject = call(LookupForm::MustFind)?;
                unique("expression/body/some")?;
                (Some((subject, query)), "expression/body/some")
            }
            None => (None, body),
        };
        let path = match conjunct {
            None => root.to_owned(),
            Some(i) => format!("{root}/values/{i}"),
        };
        let Origin {
            span, comparison, ..
        } = unique(&path)?;
        let op = (*comparison)?;
        // 等式可能换边，值按原始操作数区间排列。非等式不允许换边。
        let a = &unique(&format!("{path}/left"))?.span;
        let b = &unique(&format!("{path}/right"))?.span;
        let (left, right) = if a.end <= b.start {
            (left, right)
        } else if matches!(op, Op::Eq) && b.end <= a.start {
            (right, left)
        } else {
            return None;
        };
        Some(Located::Comparison {
            lookup,
            condition: span,
            left,
            right,
        })
    }
}

/// 仅用于当前源码的本机预览。值按源码左右顺序展示，文本已加引号和转义。
#[derive(Debug)]
pub struct PreconditionFailure<'a> {
    pub condition: Location,
    pub key: &'a str,
    pub left: &'a str,
    pub right: &'a str,
}

/// 缺行与意外命中都没有失败等式。query 为实际查找键，key 为外层行键。
#[derive(Debug)]
pub enum PreconditionDiagnostic<'a> {
    Direct(PreconditionFailure<'a>),
    Missing {
        lookup: Location,
        key: &'a str,
        query: &'a str,
    },
    Unexpected {
        lookup: Location,
        key: &'a str,
        query: &'a str,
    },
    Mismatch {
        lookup: Location,
        query: &'a str,
        failure: PreconditionFailure<'a>,
    },
}

impl Compiled {
    pub fn precondition_location(&self, source: &str) -> Result<Location, &'static str> {
        self.local(
            source,
            self.locations
                .precondition
                .as_ref()
                .ok_or("本候选没有前提")?,
        )
    }

    /// 只返回实际执行且失败的比较，不为缺行或意外命中构造等式。
    pub fn precondition_failure<'a>(
        &self,
        source: &str,
        replay: &'a DiagnosedReplay,
    ) -> Result<Option<PreconditionFailure<'a>>, &'static str> {
        Ok(match self.precondition_diagnostic(source, replay)? {
            Some(
                PreconditionDiagnostic::Direct(failure)
                | PreconditionDiagnostic::Mismatch { failure, .. },
            ) => Some(failure),
            _ => None,
        })
    }

    /// 无唯一来源时连同行键、查找键和两侧值一起隐藏，只保留前提位置。
    pub fn precondition_diagnostic<'a>(
        &self,
        source: &str,
        replay: &'a DiagnosedReplay,
    ) -> Result<Option<PreconditionDiagnostic<'a>>, &'static str> {
        let Some(f) = &replay.precondition else {
            return Ok(None);
        };
        if !self.same_source(source)
            || f.source_digest != self.source_digest
            || replay.observation.artifact_digest() != f.observation_digest
            || replay.observation.outcome() != ReplayOutcome::PreRejected
            || replay.reason != Some("false")
            || self.locations.traced_assumption.as_ref().map(|(id, _)| id) != Some(&f.contract)
        {
            return Err("源码、前提或观察与本次诊断不一致");
        }
        let Some(site) = self.locations.resolve(&f.contract, &f.issue) else {
            return Ok(None);
        };
        let key = &f.key;
        Ok(Some(match site {
            Located::Missing { lookup, query } => PreconditionDiagnostic::Missing {
                lookup: Location::at(source, lookup),
                key,
                query,
            },
            Located::Unexpected { lookup, query } => PreconditionDiagnostic::Unexpected {
                lookup: Location::at(source, lookup),
                key,
                query,
            },
            Located::Comparison {
                lookup,
                condition,
                left,
                right,
            } => {
                let failure = PreconditionFailure {
                    condition: Location::at(source, condition),
                    key,
                    left,
                    right,
                };
                match lookup {
                    None => PreconditionDiagnostic::Direct(failure),
                    Some((span, query)) => PreconditionDiagnostic::Mismatch {
                        lookup: Location::at(source, span),
                        query,
                        failure,
                    },
                }
            }
        }))
    }
}

//! 冲突双方的源码回指独立于执行首错。没有唯一原文时只省去该侧的位置。
mod terminal;
pub use terminal::TerminalPreview;

use super::{Compiled, Location, Locations, LookupForm, Op, Origin};
use crate::replay::{
    Budget, DiagnosedReplay, ReplayError, ReplayLimits, ReplayOutcome, ReplayResource as R,
    ReplayStage,
    conflict::{Binding, CLAUSES, Demand, Outcome},
};
use std::fmt::{self, Write};

const CALL: &str = "expression/body/subject";

#[derive(Debug)]
pub(super) struct Site {
    pub lookup: Location,
    pub equality: Location,
    pub difference: Location,
    pub field: Location,
    pub difference_first: bool,
}

impl Locations {
    // 只索引查找和两个等式及左右项的起点。编译时沿有序偏移走一次源码，
    // 不保留原文或逐字符数组。与 position 一样按 Unicode 标量计列。
    pub(in crate::surface) fn index_conflict_positions(&mut self, source: &str) {
        for paths in self.anchors.values().filter(|p| p.contains_key(CLAUSES[1])) {
            let mut remember = |path: &str| {
                if let Some(origin) = paths.get(path) {
                    self.conflict_positions.insert(origin.span.start, (0, 0));
                }
            };
            remember(CALL);
            for path in CLAUSES {
                remember(path);
                remember(&format!("{path}/left"));
                remember(&format!("{path}/right"));
            }
        }
        let (mut offset, mut line, mut column) = (0, 1, 1);
        for (&start, point) in &mut self.conflict_positions {
            for c in source[offset..start].chars() {
                if c == '\n' {
                    line += 1;
                    column = 1;
                } else {
                    column += 1;
                }
            }
            *point = (line, column);
            offset = start;
        }
    }

    pub(super) fn conflict_site(
        &self,
        contract: &str,
        demand: &Demand,
        b: &mut Budget,
    ) -> Result<Option<Site>, ReplayError> {
        b.step()?;
        let paths = self
            .anchors
            .get(contract)
            .ok_or(ReplayError::BindingMismatch)?;
        let unique = |name: &str| paths.get(name).filter(|o| o.unique);
        // 外层、分支、调用和当前等式必须分别唯一。不要改选后面的冲突。
        b.charge(R::EvaluationSteps, 4)?;
        let (Some(_), Some(_), Some(call), Some(eq)) = (
            unique("expression/body"),
            unique("expression/body/some"),
            unique(CALL),
            unique(&demand.path),
        ) else {
            return Ok(None);
        };
        if call.lookup != Some(LookupForm::Explicit) || !matches!(eq.operator, Some(Op::Eq)) {
            return Ok(None);
        }
        let mut child = |suffix: &str| -> Result<Option<&Origin>, ReplayError> {
            b.step()?;
            let n = demand
                .path
                .len()
                .checked_add(suffix.len())
                .ok_or_else(|| b.error(R::PathBytes))?;
            b.charge(R::PathBytes, n)?;
            b.charge(R::ValueCells, n)?;
            Ok(unique(&format!("{}{suffix}", demand.path)))
        };
        let (Some(l), Some(r)) = (child("/left")?, child("/right")?) else {
            return Ok(None);
        };
        let (sub, field) = match (l.operator, r.operator) {
            (Some(Op::Sub), None) => (l, r),
            (None, Some(Op::Sub)) => (r, l),
            _ => return Ok(None),
        };
        let difference_first = if sub.span.end <= field.span.start {
            true
        } else if field.span.end <= sub.span.start {
            false
        } else {
            return Ok(None);
        };
        let mut locate = |origin: &Origin| -> Result<Location, ReplayError> {
            b.step()?;
            b.charge(R::ValueCells, 1)?;
            let &(line, column) = self
                .conflict_positions
                .get(&origin.span.start)
                .ok_or(ReplayError::Internal("missing source coordinate"))?;
            Ok(Location {
                line,
                column,
                bytes: origin.span.clone(),
            })
        };
        Ok(Some(Site {
            lookup: locate(call)?,
            equality: locate(eq)?,
            field: locate(field)?,
            difference: locate(sub)?,
            difference_first,
        }))
    }
}

impl Binding {
    #[cfg(test)]
    pub(crate) fn matches(&self, p: &Compiled, replay: &DiagnosedReplay) -> bool {
        p.guarantee()
            .is_ok_and(|goal| self.matches_target(p, replay, goal.id()))
    }

    fn matches_target(&self, p: &Compiled, replay: &DiagnosedReplay, target: &str) -> bool {
        replay.observation.outcome() == ReplayOutcome::TargetViolated
            && replay.reason == Some("false")
            && self.source == p.source_digest()
            && self.observation == replay.observation.artifact_digest()
            && self.target == target
    }
}

impl Compiled {
    pub(in crate::surface) fn present_conflict(
        &self,
        replay: &mut DiagnosedReplay,
        target: &str,
        limits: ReplayLimits,
    ) -> Result<(), ReplayError> {
        let Some(mut report) = replay.conflict.take() else {
            return Ok(());
        };
        if let Outcome::Pair(pair) = &report.outcome {
            let binding = report
                .binding
                .as_ref()
                .filter(|b| b.matches_target(self, replay, target))
                .ok_or(ReplayError::BindingMismatch)?;
            let mut budget = Budget {
                limits,
                usage: report.total,
                stage: ReplayStage::Diagnosis,
            };
            match self.render_conflict(binding, pair, &mut budget) {
                Ok(text) => report.display = text,
                Err(ReplayError::ResourceLimit {
                    stage: ReplayStage::Diagnosis,
                    resource,
                }) => {
                    report.outcome = Outcome::Exhausted(resource);
                    report.binding = None;
                    report.display.clear();
                }
                Err(other) => return Err(other),
            }
            report.total = budget.usage;
        }
        replay.conflict = Some(report);
        Ok(())
    }

    fn render_conflict(
        &self,
        binding: &Binding,
        pair: &[Box<Demand>; 2],
        b: &mut Budget,
    ) -> Result<String, ReplayError> {
        let mut output = String::new();
        for d in pair {
            let site = self.locations.conflict_site(&binding.contract, d, b)?;
            // 计入读取两个 Text 键的成本。转义、标点和行列按实际写出的字节计费。
            b.charge(R::TextBytes, d.row.len())?;
            b.charge(R::TextBytes, d.key.len())?;
            let [(x, a), (y, c)] = &d.operands;
            let mut writer = Writer {
                b,
                output: &mut output,
                error: None,
            };
            write!(
                writer,
                "规范要求 · 行键 {:?} · 子句 {} · {}={:?} · {} = {} · {}({}) − {}({})",
                d.row, d.clause, binding.query, d.key, d.field, d.required, x, a, y, c
            )
            .map_err(|_| writer.failure())?;
            if let Some(s) = site {
                let order = if s.difference_first { "左" } else { "右" };
                writeln!(
                    writer,
                    " · 查找 {}:{} · 等式 {}:{} · 减法在{order} {}:{} · 字段 {}:{}",
                    s.lookup.line,
                    s.lookup.column,
                    s.equality.line,
                    s.equality.column,
                    s.difference.line,
                    s.difference.column,
                    s.field.line,
                    s.field.column,
                )
                .map_err(|_| writer.failure())?;
            } else {
                writeln!(writer, " · 无唯一位置").map_err(|_| writer.failure())?;
            }
        }
        Ok(output)
    }
}

// 逐段先收费再复制。任一侧失败就丢弃整个本次缓冲，保留确切资源类别与已用量。
struct Writer<'a> {
    b: &'a mut Budget,
    output: &'a mut String,
    error: Option<ReplayError>,
}

impl Writer<'_> {
    fn failure(&mut self) -> ReplayError {
        self.error
            .take()
            .unwrap_or(ReplayError::Internal("format conflict"))
    }
}

impl Write for Writer<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.b
            .step()
            .and_then(|()| self.b.charge(R::OutputBytes, s.len()))
            .and_then(|()| self.b.charge(R::ValueCells, s.len()))
            .map_err(|error| {
                self.error = Some(error);
                fmt::Error
            })?;
        self.output.push_str(s);
        Ok(())
    }
}

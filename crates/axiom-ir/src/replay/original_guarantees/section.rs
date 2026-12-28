use super::*;
use std::fmt::Write;

pub(in crate::replay) const HEADING: &str = "\n用原保证复核本次候选输出\n";

// 独立缓冲区。逐次写入前检查 UTF-8 字节，包含行诊断、转义和末尾换行。
pub(in crate::replay) struct Section {
    pub(in crate::replay) text: String,
    pub(in crate::replay) limit: usize,
}

impl Write for Section {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        if part.len() > self.limit - self.text.len() {
            return Err(fmt::Error);
        }
        self.text.push_str(part);
        Ok(())
    }
}

// 附加段按整体交付，任何停止原因都不能改写主报告或冒充复核通过。
pub(in crate::replay) fn append(
    text: &mut String,
    limit: usize,
    left: &VerificationPreview<'_>,
    right: &VerificationPreview<'_>,
    review: &Review<Report>,
) -> Review<ReplayUsage> {
    let report = review.as_ref().map_err(Clone::clone)?;
    let available = limit.checked_sub(text.len()).ok_or(Stop::ReportLimit)?;
    let (extra, usage) = report.section(left, right, available)?;
    text.push_str(&extra);
    Ok(usage)
}

impl Report {
    fn write(&self, out: &mut Section, right: &VerificationPreview<'_>) -> fmt::Result {
        out.write_str(HEADING)?;
        writeln!(
            out,
            "仅限本次输入，保留两侧各自的观察，不能据此认定修复或契约等价。"
        )?;
        writeln!(
            out,
            "取表所用候选目标 {}，观察 {}",
            self.candidate.goal.target, self.candidate.observation
        )?;
        for (goal, pending) in binding::targets(right) {
            if pending.replay.reason == Some("formula-fault") {
                writeln!(out, "候选保证 {} 自身公式求值失败。", goal.id())?;
            }
        }
        for entry in &self.entries {
            let goal = &entry.source.goal;
            writeln!(out, "原保证目标 {}，契约 {}", goal.target, goal.contract)?;
            match &entry.finding {
                Finding::Holds => writeln!(out, "本次输出满足这项原保证。")?,
                Finding::FormulaFault => writeln!(out, "原保证公式求值失败，无法判定真假。")?,
                Finding::False(RowDiagnosis::Explained(row)) => {
                    writeln!(out, "本次输出违反这项原保证。\n{row}")?;
                }
                Finding::False(RowDiagnosis::Unavailable) => {
                    writeln!(out, "本次输出违反这项原保证，缺少可靠的逐行解释。")?;
                }
                Finding::False(RowDiagnosis::NotApplicable) => return Err(fmt::Error),
            }
        }
        Ok(())
    }

    pub(in crate::replay) fn section(
        &self,
        left: &VerificationPreview<'_>,
        right: &VerificationPreview<'_>,
        available: usize,
    ) -> Review<(String, ReplayUsage)> {
        self.validate(left, right)?;
        let mut budget = Budget {
            stage: ReplayStage::Diagnosis,
            limits: self.limits,
            usage: self.work.clone(),
        };
        let remaining = self
            .limits
            .output_bytes
            .checked_sub(self.work.output_bytes)
            .ok_or(Stop::Work(R::OutputBytes))?;
        let mut out = Section {
            text: String::new(),
            limit: remaining.min(available),
        };
        self.write(&mut out, right).map_err(|_| {
            if available < remaining {
                Stop::ReportLimit
            } else {
                Stop::Work(R::OutputBytes)
            }
        })?;
        budget.charge(R::OutputBytes, out.text.len())?;
        Ok((out.text, budget.usage))
    }
}

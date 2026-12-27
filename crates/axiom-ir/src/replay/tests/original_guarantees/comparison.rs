//! 只模拟未传外部字段要求的 compare。主报告先返回，复核无法交付时保留原文。
use super::{cases::*, *};
use crate::verification::ExplanationError;

mod precedence;
use std::{fmt::Write, io::Read};

use crate::offline_review_limits::{PREVIEW, REPORT as LIMIT};
const HEADING: &str = "\n用原保证复核本次候选输出\n";

// 独立缓冲区。逐次写入前检查 UTF-8 字节，包含行诊断、转义和末尾换行。
struct Section {
    text: String,
    limit: usize,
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
                Finding::False(RowDiagnosis::NotApplicable) => unreachable!("已核对诊断"),
            }
        }
        Ok(())
    }

    pub(super) fn section(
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
        let remaining = self.limits.output_bytes - self.work.output_bytes;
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

fn base(
    left: &VerificationPreview<'_>,
    right: &VerificationPreview<'_>,
    limit: usize,
) -> std::result::Result<String, ExplanationError> {
    let mut out = Section {
        text: String::new(),
        limit,
    };
    writeln!(
        out,
        "仓内离线审阅 · IR v0.2 · P2 VerificationV0_2 · 不生成 Evidence"
    )?;
    writeln!(out, "未提供外部字段要求，漏标未确定。")?;
    writeln!(
        out,
        "未执行求解器 · 缺少实际结果的目标，原始 {} 项，候选 {} 项。",
        left.pending_targets().count(),
        right.pending_targets().count()
    )?;
    let change = left.explain_change(right, limit - out.text.len())?;
    out.text.push_str(&change);
    Ok(out.text)
}

#[derive(Debug)]
struct Comparison {
    text: String,
    extra: Review<ReplayUsage>,
}

// 先按完整上限生成原报告，复核不能挤占它的空间，也不能覆盖它的错误。
fn compare(
    left: &VerificationPreview<'_>,
    right: &VerificationPreview<'_>,
    result: &Review<Report>,
    limit: usize,
) -> std::result::Result<Comparison, ExplanationError> {
    let mut text = base(left, right, limit)?;
    let extra = result.as_ref().map_err(Clone::clone).and_then(|report| {
        let (section, usage) = report.section(left, right, limit - text.len())?;
        text.push_str(&section);
        Ok(usage)
    });
    Ok(Comparison { text, extra })
}

fn cli_generator() -> GeneratorIdentity {
    let source = include_bytes!("../../../../examples/offline_review/main.rs");
    GeneratorIdentity::new(&raw_digest(source)).unwrap()
}

pub(super) fn assert_original_only(
    left: &VerificationPreview<'_>,
    control: &VerificationPreview<'_>,
    right: &VerificationPreview<'_>,
    result: &Review<Report>,
    stop: &Stop,
) {
    let main = base(left, control, LIMIT).unwrap();
    let comparison = compare(left, right, result, LIMIT).unwrap();
    assert_eq!(comparison.extra.as_ref().unwrap_err(), stop);
    assert_eq!(comparison.text, main);
    assert!(!comparison.text.contains(HEADING));
}

#[test]
fn original_report_is_unchanged_for_every_matrix_entry() {
    let g = cli_generator();
    let mut baseline = Vec::new();
    let mut counts = [0; 3];
    for (name, expected) in trips::MATRIX {
        let old = program(if name == "only-gate" {
            "repair"
        } else {
            "original"
        });
        let candidate = program(name);
        let before = old.document().canonical_bytes();
        let after = candidate.document().canonical_bytes();
        for (case, cell) in trips::CASES.into_iter().zip(expected.split_whitespace()) {
            let w = world(case);
            let preview = |ir| preview_verification(ir, &w, &g, None, PREVIEW).unwrap();
            let left = preview(before);
            let control = base(&left, &preview(after), LIMIT).unwrap();
            if let Some(dir) = std::env::var_os("RADISHAXIOM_COMPARE_BASELINES") {
                let path = std::path::PathBuf::from(dir).join(format!("{name}-{case}.txt"));
                let file = std::fs::File::open(path).unwrap();
                assert!(file.metadata().unwrap().is_file());
                let mut raw = Vec::new();
                file.take(LIMIT as u64 + 1).read_to_end(&mut raw).unwrap();
                assert!(
                    raw == control.as_bytes(),
                    "compare 输出发生变化 {name} {case}"
                );
            }
            baseline.extend_from_slice(&(control.len() as u64).to_be_bytes());
            baseline.extend_from_slice(control.as_bytes());
            let (right, result) = probe(&left, after, &w, &g, PREVIEW, caps()).unwrap();
            let complete = compare(&left, &right, &result, LIMIT).unwrap();
            let tail = complete.text.strip_prefix(&control).unwrap();
            if cell == "2-" {
                counts[2] += 1;
                assert_eq!(complete.extra, Err(Stop::CandidateExcluded));
                assert!(tail.is_empty());
                continue;
            }
            assert_eq!(complete.extra.unwrap().output_bytes, tail.len());
            assert!(tail.starts_with(HEADING));
            assert!(tail.contains(old.guarantee().unwrap().id()));
            assert!(tail.contains(candidate.guarantee().unwrap().id()));
            let pass = cell == "0P";
            counts[usize::from(!pass)] += 1;
            assert_eq!(tail.contains("满足这项原保证"), pass);
            assert_eq!(tail.contains("违反这项原保证"), !pass);
        }
    }
    assert_eq!(counts, [5, 25, 5]);
    eprintln!("compare baseline 35 {}", raw_digest(&baseline));
}

#[test]
fn deleted_warning_shows_only_the_original_failed_clause_and_its_operands() {
    let w = world("ABC");
    let left = preview(program("misbound").document(), &w);
    let (right, result) = trial(&left, program("deleted-warn").document(), &w, caps());
    let control = base(&left, &right, LIMIT).unwrap();
    assert!(control.contains("归因未确定"));
    let comparison = compare(&left, &right, &result, LIMIT).unwrap();
    let tail = comparison.text.strip_prefix(&control).unwrap();
    assert_eq!(tail.len(), comparison.extra.unwrap().output_bytes);
    for detail in [
        "规范合取子句 values[1]",
        "查询字段 \"service\"，查找键 \"C\"",
        "输出 \"times\" 命中行 \"id\" = \"C\"",
        "输入行 \"C\" 的操作数 \"depart\" = 90，\"lead\" = 12",
        "输出 \"times\" 的 \"warn\" 应为 78，实际为 82",
    ] {
        assert_eq!(tail.matches(detail).count(), 1, "{tail}");
    }
    assert!(!tail.contains("values[0]"));
    assert!(!tail.contains("实现修正"));
}

#[test]
fn two_guarantees_share_one_atomic_section_after_the_entire_main_report() {
    let w = world("ABC");
    let g = cli_generator();
    let doc = isolation::two_guarantees();
    let candidate = program("weak");
    let left = preview_verification(doc.canonical_bytes(), &w, &g, None, PREVIEW).unwrap();
    let ir = candidate.document().canonical_bytes();
    let run = |cap| probe(&left, ir, &w, &g, PREVIEW, cap).unwrap();
    let (right, result) = run(caps());
    let control = base(&left, &right, LIMIT).unwrap();
    let at = |n| compare(&left, &right, &result, n);
    let full = at(LIMIT).unwrap();
    let section = full.text.strip_prefix(&control).unwrap();
    let bytes = section.len();
    let total = full.text.len();
    eprintln!(
        "double guarantee: original={} extra={bytes} total={total}",
        control.len()
    );
    assert_eq!(full.extra.as_ref().unwrap().output_bytes, bytes);
    assert_eq!(section.matches("原保证目标 ").count(), 2);
    assert_eq!(section.matches("满足这项原保证").count(), 1);
    assert_eq!(section.matches("违反这项原保证").count(), 1);
    let exact = at(total).unwrap();
    assert_eq!(exact.text, full.text);
    assert_eq!(exact.extra, full.extra);
    for n in [control.len(), control.len() + HEADING.len(), total - 1] {
        let short = at(n).unwrap();
        assert_eq!(short.extra, Err(Stop::ReportLimit));
        assert_eq!(short.text, control);
    }
    for n in [0, control.len() - 1] {
        assert!(matches!(at(n), Err(ExplanationError::OutputLimit)));
    }

    // 附加预算和展示总上限独立。两次都不允许留下半条行诊断或首项结论。
    let mut exact = caps();
    exact.work.output_bytes = bytes;
    let (right, result) = run(exact);
    let limited = compare(&left, &right, &result, total).unwrap();
    assert_eq!(limited.text, full.text);
    assert_eq!(limited.extra, full.extra);
    let mut short = exact;
    short.work.output_bytes -= 1;
    let mut exhausted = exact;
    exhausted.work.evaluation_steps = full.extra.unwrap().evaluation_steps - 1;
    let mut no_material = exact;
    no_material.material = 0;
    for (cap, stop) in [
        (short, Stop::Work(R::OutputBytes)),
        (exhausted, Stop::Work(R::EvaluationSteps)),
        (no_material, Stop::MaterialLimit),
    ] {
        let (right, result) = run(cap);
        let limited = compare(&left, &right, &result, LIMIT).unwrap();
        assert_eq!(limited.extra, Err(stop));
        assert_eq!(limited.text, control);
        assert!(matches!(
            compare(&left, &right, &result, control.len() - 1),
            Err(ExplanationError::OutputLimit)
        ));
    }
}

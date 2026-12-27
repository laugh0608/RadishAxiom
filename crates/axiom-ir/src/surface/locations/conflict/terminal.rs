//! 仓内表转换的终端视图。规范冲突仅作为原执行诊断之后的附加提示。
use super::{
    Budget, Compiled, DiagnosedReplay, Outcome, ReplayError, ReplayLimits, ReplayStage, Write,
    Writer,
};
use crate::query::GeneratorIdentity;

const TITLE: &str = "规范冲突 · 本次输入的两条要求无法同时满足\n";

/// 只读借用同一次预览的结果，调用者不能替换观察或另行指定提示的限额。
pub struct TerminalPreview {
    replay: DiagnosedReplay,
    output: String,
    title: Option<String>,
}

impl TerminalPreview {
    pub fn replay(&self) -> &DiagnosedReplay {
        &self.replay
    }

    pub fn output(&self) -> &str {
        &self.output
    }

    /// 返回已计入预算的标题和两条要求，均含行末换行。未返回提示不代表规范相容。
    pub fn conflict_hint(&self) -> Option<(&str, &str)> {
        let title = self.title.as_deref()?;
        let report = self.replay.conflict.as_ref()?;
        Some((title, &report.display))
    }
}

impl Compiled {
    /// 只执行一次源码预览。显式请求时才用剩余额度准备终端标题。
    pub fn preview_for_terminal(
        &self,
        world: &[u8],
        generator: &GeneratorIdentity,
        limits: ReplayLimits,
        show_conflict: bool,
    ) -> Result<TerminalPreview, ReplayError> {
        let (mut replay, output) = self.preview(world, generator, limits)?;
        let mut title = None;
        // 不接收分离的报告、源码或另给的展示限额。绑定核验由同次 preview 完成。
        if show_conflict
            && let Some(report) = replay.conflict.as_mut()
            && matches!(report.outcome, Outcome::Pair(_))
        {
            if report.binding.is_none() || report.display.is_empty() {
                return Err(ReplayError::BindingMismatch);
            }
            let mut budget = Budget {
                limits,
                usage: report.total.clone(),
                stage: ReplayStage::Diagnosis,
            };
            let mut text = String::new();
            let mut writer = Writer {
                b: &mut budget,
                output: &mut text,
                error: None,
            };
            match writer.write_str(TITLE).map_err(|_| writer.failure()) {
                Ok(()) => title = Some(text),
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
        Ok(TerminalPreview {
            replay,
            output,
            title,
        })
    }
}

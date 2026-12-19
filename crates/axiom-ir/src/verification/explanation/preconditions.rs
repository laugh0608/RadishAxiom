//! 按具体输入审阅前提。只对已检查 IR 中同一输入字段的直接整数上下界作结构判断。
use super::*;
use crate::{
    integer::Integer,
    replay::{DiagnosedReplay, ReplayOutcome},
};
use std::collections::BTreeMap;

pub(super) enum Admission {
    Invalid,
    Rejected,
    Empty,
    Nonempty,
}

pub(super) fn admission(r: &DiagnosedReplay) -> Admission {
    match r.observation.outcome() {
        ReplayOutcome::InputRejected => Admission::Invalid,
        ReplayOutcome::PreRejected => Admission::Rejected,
        // 目标违反也意味着本次输入已通过模式和前提检查。
        ReplayOutcome::TargetNotViolated | ReplayOutcome::TargetViolated => {
            if r.has_input_rows {
                Admission::Nonempty
            } else {
                Admission::Empty
            }
        }
    }
}

impl Admission {
    pub(super) fn description(&self) -> &'static str {
        match self {
            Self::Invalid => "输入检查未通过",
            Self::Rejected => "前提检查未通过",
            Self::Empty => "全部输入表为空且满足前提",
            Self::Nonempty => "有合法非空输入见证",
        }
    }
}

fn assumptions(ir: &Value) -> impl Iterator<Item = &Value> {
    array(get(ir, "contracts")).iter().filter(|c| {
        let d = get(c, "definition");
        text(d, "kind") == "formula" && text(d, "role") == "assume"
    })
}

#[derive(Default)]
struct Bounds<'a> {
    above: Option<(Integer, &'a str)>,
    at_most: Option<(Integer, &'a str)>,
}

// 比较数学整数，不能按字符串或宿主定长整数排序。只检查顶层全称公式，
// 不把条件分支、不同字段或不同表上的限制合并。
fn write_conflicts(ir: &Value, out: &mut Report) -> Result<bool, ExplanationError> {
    let mut fields = BTreeMap::new();
    for c in assumptions(ir) {
        let Some((port, body)) = claims::input_rows(get(c, "definition")) else {
            continue;
        };
        let Some((field, bound)) = claims::integer_bound(body) else {
            continue;
        };
        let pair = fields.entry((port, field)).or_insert_with(Bounds::default);
        let id = text(c, "id");
        match bound {
            claims::Limit::Above(v) => {
                let n = Integer::parse(v).expect("checked integer literal");
                if pair.above.as_ref().is_none_or(|(old, _)| n > *old) {
                    pair.above = Some((n, id));
                }
            }
            claims::Limit::AtMost(v) => {
                let n = Integer::parse(v).expect("checked integer literal");
                if pair.at_most.as_ref().is_none_or(|(old, _)| n < *old) {
                    pair.at_most = Some((n, id));
                }
            }
        }
    }
    let mut conflict = false;
    for ((port, field), bounds) in fields {
        if let (Some((lower, a)), Some((upper, b))) = (bounds.above, bounds.at_most)
            && lower >= upper
        {
            conflict = true;
            writeln!(
                out,
                "逐行前提冲突 · 输入 {port:?} 的 {field:?} 必须同时 > {}（契约 {a}）和 <= {}（契约 {b}）。该表有行时无法同时满足，空表上这两条全称条件均为真。",
                lower.as_str(),
                upper.as_str()
            )?;
        }
    }
    Ok(conflict)
}

impl VerificationPreview<'_> {
    /// 对照同一候选的多份直接输入。self 为首份，后续预览须绑定相同 IR、P2 和生成器。
    pub fn explain_preconditions(
        &self,
        additional: &[&VerificationPreview<'_>],
        max_output_bytes: usize,
    ) -> Result<String, ExplanationError> {
        for p in additional {
            if self.document().canonical_bytes() != p.document().canonical_bytes()
                || self.obligations() != p.obligations()
            {
                return Err(ExplanationError::Binding("preconditions IR / P2"));
            }
            if self.generator != p.generator {
                return Err(ExplanationError::Binding("preconditions generator"));
            }
        }
        let mut out = Report {
            body: String::new(),
            limit: max_output_bytes,
        };
        writeln!(
            out,
            "前提审查 · IR {}，原件 {}，P2 {}，重放规则 {REPLAY_PROFILE}，生成器声明 {}",
            self.document().document_id(),
            self.obligations().ir_artifact(),
            self.obligations().artifact_digest(),
            self.generator.source_digest()
        )?;
        if self.pending_targets().next().is_none() {
            writeln!(out, "没有具体重放观察，前提可满足性与非空性均未确定。")?;
            return Ok(out.body);
        }
        if !self.public_fields() {
            writeln!(out, "含非公开字段，省略前提与输入详情，不作非空性判断。")?;
            return Ok(out.body);
        }
        let ir = json::parse(self.document().canonical_bytes(), self.ir_limits)
            .map_err(ExplanationError::Json)?;
        for c in assumptions(&ir) {
            claims::write_contract(c, &mut out)?;
        }
        self.write_preconditions(&ir, additional, &mut out)?;
        writeln!(
            out,
            "仅作本机规范审查，不评价所有输入上的转换正确性，不产生后端结果或独立证明。"
        )?;
        Ok(out.body)
    }

    pub(super) fn write_preconditions(
        &self,
        ir: &Value,
        additional: &[&VerificationPreview<'_>],
        out: &mut Report,
    ) -> Result<(), ExplanationError> {
        let (mut empty, mut nonempty) = (false, false);
        for (index, p) in std::iter::once(self)
            .chain(additional.iter().copied())
            .enumerate()
        {
            // 同一预览所有目标共用输入检查和前提。引用首项观察，一份输入只计一次。
            let (target, t) = p.pending_targets().next().ok_or(ExplanationError::Binding(
                "missing precondition observation",
            ))?;
            let r = &t.replay;
            let status = admission(r);
            writeln!(
                out,
                "输入 {} {} · {} · {}",
                index + 1,
                p.world_digest(),
                if r.has_input_rows {
                    "至少一张表有行"
                } else {
                    "空表"
                },
                status.description()
            )?;
            match status {
                Admission::Empty => empty = true,
                Admission::Nonempty => nonempty = true,
                Admission::Invalid | Admission::Rejected => {
                    if let Some(i) = r.rejected_assumption {
                        let id = text(&array(get(ir, "contracts"))[i], "id");
                        write!(out, "  首个拒绝前提 {id} ·")?;
                    }
                    if let Some(reason) = r.reason {
                        write!(out, "  {}", describe_reason(reason))?;
                    }
                    writeln!(out, "，未执行转换。")?;
                }
            }
            writeln!(
                out,
                "  引用目标 {} 的观察 {}",
                target.id(),
                r.observation.artifact_digest()
            )?;
        }
        let conflict = write_conflicts(ir, out)?;
        let single = self
            .document()
            .components()
            .analysis()
            .graph()
            .nodes()
            .iter()
            .filter(|n| n.input_port().is_some())
            .count()
            == 1;
        let finding = match (empty, nonempty, conflict && single) {
            (_, true, true) => {
                return Err(ExplanationError::Binding("conflicting nonempty witness"));
            }
            (true, _, true) => "单输入表的上下界冲突，且空表已通过全部前提。仅空表可满足前提。",
            (false, _, true) => {
                "单输入表的上下界冲突，非空输入不可能通过。尚未观察到合法空表，整体可满足性未确定。"
            }
            (_, true, false) => "已观察到合法非空输入。目标是否违反另行判断。",
            (true, false, false) => {
                "已有空表见证，非空性未确定。空表通过不能说明存在合法非空输入。"
            }
            (false, false, false) => "前提可满足性与非空性均未确定。不能从样本被拒绝推断无解。",
        };
        writeln!(out, "{finding}")?;
        Ok(())
    }
}

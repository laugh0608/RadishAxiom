//! 同一具体输入上的规范审查。只使用两个已完整重建的预览，不迁移旧目标或旧结论。
use super::*;
use crate::{
    contracts::{ContractKind, FormulaRole},
    nodes::NodeGraphAnalysis,
    replay::{DiagnosedReplay, ReplayOutcome},
};
use std::collections::BTreeSet;

fn contracts<'a>(p: &'a VerificationPreview<'_>, role: FormulaRole) -> BTreeSet<&'a str> {
    p.document()
        .components()
        .analysis()
        .contracts()
        .iter()
        .filter(|c| c.kind() == &ContractKind::Formula { role })
        .map(|c| c.supplied_id())
        .collect()
}

// 输出节点身份属于实现。只改谓词会改变该身份，但不一定改变输出接口。
fn interfaces(graph: &NodeGraphAnalysis) -> BTreeSet<(&str, &str, &str)> {
    let inputs = graph
        .nodes()
        .iter()
        .filter_map(|n| Some(("input", n.input_port()?, n.table_type())));
    let outputs = graph.outputs().iter().map(|o| {
        (
            "output",
            o.name.as_str(),
            graph.nodes()[o.node].table_type(),
        )
    });
    inputs.chain(outputs).collect()
}

fn outputs(graph: &NodeGraphAnalysis) -> BTreeSet<(&str, &str)> {
    graph
        .outputs()
        .iter()
        .map(|o| (o.name.as_str(), graph.nodes()[o.node].supplied_id()))
        .collect()
}

struct Changes {
    assumptions: bool,
    added_one_assumption: bool,
    guarantees: bool,
    implementation: bool,
    interfaces: bool,
    types: bool,
}

impl Changes {
    fn between(before: &VerificationPreview<'_>, after: &VerificationPreview<'_>) -> Self {
        let a = before.document().components();
        let b = after.document().components();
        let (x, y) = (a.analysis().graph(), b.analysis().graph());
        let old = contracts(before, FormulaRole::Assume);
        let new = contracts(after, FormulaRole::Assume);
        Self {
            assumptions: old != new,
            added_one_assumption: new.len() == old.len() + 1 && old.is_subset(&new),
            guarantees: contracts(before, FormulaRole::Guarantee)
                != contracts(after, FormulaRole::Guarantee),
            implementation: a.nodes() != b.nodes() || outputs(x) != outputs(y),
            interfaces: interfaces(x) != interfaces(y),
            // 完整记录声明含字段名、值类型和标签，包括未直接输出的字段。
            types: x.types() != y.types(),
        }
    }

    fn write(&self, out: &mut Report) -> fmt::Result {
        for (name, changed) in [
            ("前提", self.assumptions),
            ("保证", self.guarantees),
            ("节点或输出绑定", self.implementation),
            ("接口", self.interfaces),
            ("类型及字段标签", self.types),
        ] {
            writeln!(out, "  {name}{}", if changed { "有变化" } else { "未变" })?;
        }
        Ok(())
    }
}

fn single_requirement(ir: &Value) -> Option<claims::Presence<'_>> {
    let mut guarantees = array(get(ir, "contracts"))
        .iter()
        .map(|c| get(c, "definition"))
        .filter(|d| text(d, "kind") == "formula" && text(d, "role") == "guarantee");
    let rule = claims::presence(guarantees.next()?)?;
    guarantees.next().is_none().then_some(rule)
}

fn guarantee<'a>(p: &'a VerificationPreview<'_>) -> Option<&'a DiagnosedReplay> {
    p.pending_targets()
        .find(|(o, _)| o.kind() == ObligationKind::ContractGuarantee)
        .map(|(_, t)| &t.replay)
}

fn finding(
    before: &VerificationPreview<'_>,
    after: &VerificationPreview<'_>,
    original: &Value,
    candidate: &Value,
    delta: &Changes,
) -> Option<&'static str> {
    if delta.types || delta.interfaces {
        return None;
    }
    let rule = single_requirement(original)?;
    let changed = single_requirement(candidate)?;
    let old = guarantee(before)?;
    let new = guarantee(after)?;
    let RowDiagnosis::Explained(row) = &old.diagnosis else {
        return None;
    };
    if row.issue != RowIssue::MissingRow || row.path != ["expression", "body", "then", "none"] {
        return None;
    }
    match (delta.implementation, delta.assumptions, delta.guarantees) {
        (true, false, false) if new.observation.outcome() == ReplayOutcome::TargetNotViolated => {
            Some("实现修正 · 原前提与保证未变。同一输入下原键已恢复，原缺行不再重现。")
        }
        (false, true, false)
            if new.observation.outcome() == ReplayOutcome::PreRejected
                && new.reason == Some("false")
                && delta.added_one_assumption =>
        {
            Some("前提收窄 · 新增前提排除了原见证，未执行转换。原要求下的缺行仍未修复。")
        }
        (false, false, true)
            if changed.adds_positive_guard(&rule)
                && new.observation.outcome() == ReplayOutcome::TargetNotViolated =>
        {
            Some(
                "保证削弱 · 实现未变，原键仍缺行。新增的正值条件使该键失去出现保证，须由所有者确认。",
            )
        }
        _ => None,
    }
}

impl VerificationPreview<'_> {
    fn write_observations(&self, out: &mut Report) -> fmt::Result {
        let (mut invalid, mut rejected, mut holds, mut violated) = (0usize, 0usize, 0usize, 0usize);
        for (_, t) in self.pending_targets() {
            match t.replay.observation.outcome() {
                ReplayOutcome::InputRejected => invalid += 1,
                ReplayOutcome::PreRejected => rejected += 1,
                ReplayOutcome::TargetNotViolated => holds += 1,
                ReplayOutcome::TargetViolated => violated += 1,
            }
        }
        let observations = invalid + rejected + holds + violated;
        writeln!(
            out,
            "  {} 项结构材料，{observations} 项本机观察（输入拒绝 {invalid}，前提未通过 {rejected}，未违反 {holds}，违反 {violated}）",
            self.steps().len() - observations
        )?;
        for (target, step) in self
            .steps()
            .filter(|(t, _)| t.kind() == ObligationKind::ContractGuarantee)
        {
            self.write_step(out, target, step)?;
            if let PreviewStep::Solve(t) = step {
                writeln!(out, "  观察 {}", t.replay.observation.artifact_digest())?;
                if let Some(reason) = t.replay.reason {
                    writeln!(out, "  观察依据 · {}", describe_reason(reason))?;
                }
                if let Some(filter) = &t.replay.excluded_by_filter {
                    writeln!(out, "  筛选节点 {filter} 未选中该行。")?;
                }
            }
        }
        Ok(())
    }

    /// 对照两份预览各自的 P2 和观察。只对可定位的单键存在要求给出见证级归因。
    pub fn explain_change(
        &self,
        candidate: &VerificationPreview<'_>,
        max_output_bytes: usize,
    ) -> Result<String, ExplanationError> {
        if self.world_bytes() != candidate.world_bytes() {
            return Err(ExplanationError::Binding("comparison world"));
        }
        if self.generator != candidate.generator {
            return Err(ExplanationError::Binding("comparison generator"));
        }
        let mut out = Report {
            body: String::new(),
            limit: max_output_bytes,
        };
        writeln!(
            out,
            "同一直接输入 {}，重放规则 {REPLAY_PROFILE}，生成器声明 {}",
            self.world_digest(),
            self.generator.source_digest()
        )?;
        let delta = Changes::between(self, candidate);
        delta.write(&mut out)?;
        let public = self.public_fields() && candidate.public_fields();
        for (label, p) in [("原始", self), ("候选", candidate)] {
            writeln!(
                out,
                "{label} IR {}，原件 {}，P2 {}（{} 项义务）",
                p.document().document_id(),
                p.obligations().ir_artifact(),
                p.obligations().artifact_digest(),
                p.steps().len()
            )?;
            if public {
                p.write_observations(&mut out)?;
            }
        }
        if !public {
            writeln!(
                out,
                "含非公开字段，仅列结构差异。省略两侧表达式与行详情，归因未确定。"
            )?;
            return Ok(out.body);
        }
        let original = json::parse(self.document().canonical_bytes(), self.ir_limits)
            .map_err(ExplanationError::Json)?;
        let changed = json::parse(candidate.document().canonical_bytes(), candidate.ir_limits)
            .map_err(ExplanationError::Json)?;
        if let (Some((_, a)), Some((_, b))) = (
            self.pending_targets().next(),
            candidate.pending_targets().next(),
        ) {
            // 相同的输入原件已经按 P4-B 的独立预算读取，不用 IR 预算重复解析。
            if !a.replay.has_input_rows {
                writeln!(out, "本次输入表均为空，不能作为合法非空输入见证。")?;
            } else {
                // 输入检查和前提先于具体目标，且对同一份预览的所有目标一致。
                for (label, t) in [("原始", a), ("候选", b)] {
                    let status = match t.replay.observation.outcome() {
                        ReplayOutcome::InputRejected => "输入检查未通过",
                        ReplayOutcome::PreRejected => "前提检查未通过",
                        ReplayOutcome::TargetNotViolated | ReplayOutcome::TargetViolated => {
                            "有合法非空输入见证"
                        }
                    };
                    writeln!(out, "{label}契约 · {status}")?;
                }
            }
        }
        let conclusion = finding(self, candidate, &original, &changed, &delta)
            .unwrap_or("归因未确定 · 没有可单独归因的缺行见证，仅列差异与观察。");
        writeln!(
            out,
            "{conclusion}\n仅限本次输入，未判定全局等价或全输入正确性，未取得实际后端结果。"
        )?;
        for (label, ir) in [("原始", &original), ("候选", &changed)] {
            writeln!(out, "\n{label}规范与实现")?;
            claims::write(ir, &mut out, label)?;
        }
        Ok(out.body)
    }
}

//! 同一具体输入上的规范审查。只使用两个已完整重建的预览，不迁移旧目标或旧结论。
use super::*;
use crate::{
    contracts::{ContractKind, FormulaRole, InterfaceKind},
    expressions::tables::Interfaces,
    nodes::NodeGraphAnalysis,
    replay::{DiagnosedReplay, ReplayOutcome},
};
use std::collections::BTreeSet;

/// 调用方另给的要求。输入行满足枚举条件时，输出须按同名主键保留同名字段值。
/// 只用于本机规范审查，不参与生成保证、求值或判定 Evidence。
#[derive(Clone, Copy)]
pub struct FieldPreservationRequirement<'a> {
    pub input: &'a str,
    pub output: &'a str,
    pub key: &'a str,
    pub condition_field: &'a str,
    pub condition_member: &'a str,
    pub field: &'a str,
}

impl FieldPreservationRequirement<'_> {
    fn bind(
        &self,
        graph: &NodeGraphAnalysis,
        rule: Option<claims::Presence<'_>>,
        out: &mut Report,
    ) -> Result<(), ExplanationError> {
        let ports = Interfaces::new(graph);
        if !rule.is_some_and(|r| r.matches(self))
            || ![
                (InterfaceKind::Input, self.input),
                (InterfaceKind::Output, self.output),
            ]
            .into_iter()
            .all(|(kind, name)| {
                ports
                    .get(kind, name)
                    .is_some_and(|(_, t)| t.primary_key == [self.key])
            })
        {
            return Err(ExplanationError::Binding("field preservation requirement"));
        }
        writeln!(
            out,
            "外部要求（调用方提供，来源未经认证）· 输入 {:?} 中 {:?} = {:?} 时，输出 {:?} 须按 {:?} 保留原 {:?} 值。",
            self.input,
            self.condition_field,
            self.condition_member,
            self.output,
            self.key,
            self.field
        )?;
        Ok(())
    }
}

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

fn single_guarantee(ir: &Value) -> Option<&Value> {
    let mut guarantees = array(get(ir, "contracts"))
        .iter()
        .map(|c| get(c, "definition"))
        .filter(|d| text(d, "kind") == "formula" && text(d, "role") == "guarantee");
    let rule = guarantees.next()?;
    guarantees.next().is_none().then_some(rule)
}

fn guarantee<'a>(p: &'a VerificationPreview<'_>) -> Option<&'a DiagnosedReplay> {
    p.pending_targets()
        .find(|(o, _)| o.kind() == ObligationKind::ContractGuarantee)
        .map(|(_, t)| &t.replay)
}

// 仅当两侧唯一保证完全相同，且只改变了实现，才把新观察用于解释原键。
// 候选的全称保证成立时，同一输入行必然走原分支，查到该键且满足原减法等式。
fn write_difference_finding(
    before: &VerificationPreview<'_>,
    after: &VerificationPreview<'_>,
    delta: &Changes,
    out: &mut Report,
) -> Option<fmt::Result> {
    if !delta.implementation
        || delta.assumptions
        || delta.guarantees
        || delta.types
        || delta.interfaces
    {
        return None;
    }
    let old = guarantee(before)?;
    let new = guarantee(after)?;
    if new.observation.outcome() != ReplayOutcome::TargetNotViolated {
        return None;
    }
    if old.observation.outcome() == ReplayOutcome::TargetNotViolated && old.has_input_rows {
        return Some(writeln!(
            out,
            "归因未确定 · 两侧均未违反该保证。本次输入原本未触发错误，不能据此认定修正。"
        ));
    }
    let RowDiagnosis::Explained(row) = &old.diagnosis else {
        return None;
    };
    let (key_field, key) = (&row.key_field, &row.key);
    match (&row.issue, row.path) {
        (
            RowIssue::ValueMismatch {
                field,
                expected,
                actual,
                ..
            },
            ["expression", "body", "then", "some"],
        ) => Some(writeln!(
            out,
            "实现修正 · 按同一输入和保证，{key_field:?} = {key:?} 的 {field:?} 从 {} 恢复为 {}。",
            actual.as_str(),
            expected.as_str()
        )),
        (RowIssue::MissingRow, ["expression", "body", "then", "none"]) => Some(writeln!(
            out,
            "实现修正 · 按同一输入和保证，{key_field:?} = {key:?} 的行已恢复，且输出值符合原减法等式。"
        )),
        _ => None,
    }
}

fn presence_finding(
    before: &VerificationPreview<'_>,
    after: &VerificationPreview<'_>,
    original: Option<claims::Presence<'_>>,
    candidate: Option<claims::Presence<'_>>,
    delta: &Changes,
    requirement: Option<&FieldPreservationRequirement<'_>>,
) -> Option<&'static str> {
    if delta.types || delta.interfaces {
        return None;
    }
    let rule = original?;
    let changed = candidate?;
    let old = guarantee(before)?;
    let new = guarantee(after)?;
    let mismatch = |r: &DiagnosedReplay| {
        matches!(&r.diagnosis, RowDiagnosis::Explained(row)
            if row.path == ["expression", "body", "then", "some"]
                && matches!(row.issue, RowIssue::FieldMismatch { .. }))
    };
    if !delta.assumptions
        && !delta.implementation
        && delta.guarantees
        && changed.adds_equality(&rule)
        && old.observation.outcome() == ReplayOutcome::TargetNotViolated
        && mismatch(new)
    {
        return Some(if requirement.is_some() {
            "对照外部要求，原保证遗漏字段相等约束。原保证只要求键出现，本次未违反。相同实现和输入违反补充后的保证。"
        } else {
            "原保证只要求键出现，本次未违反。相同实现和输入违反新增的字段相等约束。缺少外部要求，是否遗漏业务约束未确定。"
        });
    }
    if delta.implementation
        && !delta.assumptions
        && !delta.guarantees
        && mismatch(old)
        && new.observation.outcome() == ReplayOutcome::TargetNotViolated
    {
        return Some("实现修正 · 原前提与保证未变。同一输入下原键的输出值已与要求的输入字段相等。");
    }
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
    fn write_comparison_header(&self, label: &str, out: &mut Report) -> fmt::Result {
        writeln!(
            out,
            "{label} IR {}，原件 {}，P2 {}（{} 项义务）",
            self.document().document_id(),
            self.obligations().ir_artifact(),
            self.obligations().artifact_digest(),
            self.steps().len()
        )
    }

    fn write_observations(&self, out: &mut Report, detailed: bool) -> fmt::Result {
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
        if detailed {
            return Ok(());
        }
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

    /// 对照两份预览各自的 P2 和观察。只对可定位的单键要求给出见证级归因。
    pub fn explain_change(
        &self,
        candidate: &VerificationPreview<'_>,
        max_output_bytes: usize,
    ) -> Result<String, ExplanationError> {
        self.compare(candidate, None, max_output_bytes)
    }

    /// 对照独立要求。公开候选的唯一保证须精确对应所给要求，错绑时拒绝。
    pub fn explain_change_with_requirement(
        &self,
        candidate: &VerificationPreview<'_>,
        requirement: &FieldPreservationRequirement<'_>,
        max_output_bytes: usize,
    ) -> Result<String, ExplanationError> {
        self.compare(candidate, Some(requirement), max_output_bytes)
    }

    fn compare(
        &self,
        candidate: &VerificationPreview<'_>,
        requirement: Option<&FieldPreservationRequirement<'_>>,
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
        let sides = [("原始", self), ("候选", candidate)];
        if !self.public_fields() || !candidate.public_fields() {
            for (label, p) in sides {
                p.write_comparison_header(label, &mut out)?;
            }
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
        let left = single_guarantee(&original);
        let right = single_guarantee(&changed);
        let original_rule = left.and_then(claims::presence);
        let rule = right.and_then(claims::presence);
        // 仅对原有单键存在要求保留精简报告。其他目标有违反时必须展开。
        let detailed = original_rule.is_none()
            || rule.is_none()
            || sides.iter().any(|(_, p)| {
                p.pending_targets().any(|(o, t)| {
                    o.kind() != ObligationKind::ContractGuarantee
                        && t.replay.observation.outcome() == ReplayOutcome::TargetViolated
                })
            });
        for (label, p) in sides {
            p.write_comparison_header(label, &mut out)?;
            p.write_observations(&mut out, detailed)?;
        }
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
                    let status = preconditions::admission(&t.replay).description();
                    writeln!(out, "{label}契约 · {status}")?;
                }
            }
        }
        if let Some(req) = requirement {
            req.bind(
                candidate.document().components().analysis().graph(),
                rule,
                &mut out,
            )?;
        }
        if left.and_then(claims::difference).is_some()
            && right.and_then(claims::difference).is_some()
            && let Some(result) = write_difference_finding(self, candidate, &delta, &mut out)
        {
            result?;
        } else {
            let conclusion =
                presence_finding(self, candidate, original_rule, rule, &delta, requirement)
                    .unwrap_or("归因未确定 · 没有可单独归因的区分见证，仅列差异与观察。");
            writeln!(out, "{conclusion}")?;
        }
        writeln!(
            out,
            "仅限本次输入，未判定全局等价或全输入正确性，未取得实际后端结果。"
        )?;
        if detailed {
            let remaining = candidate
                .pending_targets()
                .filter(|(_, t)| t.replay.observation.outcome() == ReplayOutcome::TargetViolated)
                .count();
            if remaining > 0 {
                writeln!(
                    out,
                    "候选仍有 {remaining} 项违反，见下方候选的逐项目标和观察。"
                )?;
            }
        }
        for (label, p, ir) in [("原始", self, &original), ("候选", candidate, &changed)] {
            writeln!(out, "\n{label}规范与实现")?;
            claims::write(ir, &mut out, label)?;
            if detailed {
                writeln!(out, "\n{label}义务与观察")?;
                p.write_targets_and_coverage(&mut out, true)?;
            }
        }
        Ok(out.body)
    }
}

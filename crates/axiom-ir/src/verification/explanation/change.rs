//! 同一具体输入上的规范审查。只使用两个已完整重建的预览，不迁移旧目标或旧结论。
mod arithmetic;
mod inputs;
mod output_keys;
mod range;
pub use output_keys::OutputKeyRequirement;

use super::*;
use crate::{
    contracts::{ContractKind, FormulaRole, InterfaceKind},
    expressions::tables::Interfaces,
    nodes::NodeGraphAnalysis,
    replay::{
        DiagnosedReplay, ReplayInput, ReplayOutcome, ReplayWorldInput,
        diagnosis::{
            ComparedRow, ComparedTable, KeyLookup, OutputKeys, RowCheck, TableReview, compare_table,
        },
    },
};
use std::collections::{BTreeMap, BTreeSet};

enum Requirement<'a> {
    Field(&'a FieldPreservationRequirement<'a>),
    OutputKey(&'a OutputKeyRequirement<'a>),
}

fn same_primary_key(graph: &NodeGraphAnalysis, input: &str, output: &str, key: &str) -> bool {
    let ports = Interfaces::new(graph);
    [
        (InterfaceKind::Input, input),
        (InterfaceKind::Output, output),
    ]
    .into_iter()
    .all(|(kind, name)| {
        ports
            .get(kind, name)
            .is_some_and(|(_, t)| t.primary_key == [key])
    })
}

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
        if !rule.is_some_and(|r| r.matches(self))
            || !same_primary_key(graph, self.input, self.output, self.key)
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
    fn implementation_only(&self) -> bool {
        self.implementation
            && !self.assumptions
            && !self.guarantees
            && !self.types
            && !self.interfaces
    }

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

struct Guarantee<'a> {
    preview: &'a VerificationPreview<'a>,
    definition: &'a Value,
    target: &'a str,
    replay: &'a DiagnosedReplay,
}

// P2 目标 ID 绑定整个 IR。先在各自的预览内按 subject.id 一一对应保证和观察，
// 再按契约 ID 跨侧对照。排序位置、相同的行键及同一契约下的数值范围目标均不能代替。
fn guarantees<'a>(
    p: &'a VerificationPreview<'_>,
    ir: &'a Value,
) -> Result<BTreeMap<&'a str, Guarantee<'a>>, ExplanationError> {
    let mut formulas: BTreeMap<_, _> = array(get(ir, "contracts"))
        .iter()
        .filter_map(|c| {
            let d = get(c, "definition");
            (text(d, "kind") == "formula" && text(d, "role") == "guarantee")
                .then(|| (text(c, "id"), d))
        })
        .collect();
    let mut bound = BTreeMap::new();
    for (o, t) in p
        .pending_targets()
        .filter(|(o, _)| o.kind() == ObligationKind::ContractGuarantee)
    {
        let def =
            json::parse(o.canonical_definition(), p.ir_limits).map_err(ExplanationError::Json)?;
        let subject = get(&def, "subject");
        let (id, definition) = formulas
            .remove_entry(text(subject, "id"))
            .ok_or(ExplanationError::Binding("guarantee target"))?;
        bound.insert(
            id,
            Guarantee {
                preview: p,
                definition,
                target: o.id(),
                replay: &t.replay,
            },
        );
    }
    if !formulas.is_empty() {
        return Err(ExplanationError::Binding("missing guarantee target"));
    }
    Ok(bound)
}

impl Guarantee<'_> {
    fn replay_table(
        &self,
        lookup: KeyLookup<'_>,
        review: TableReview,
    ) -> Result<ComparedTable, ExplanationError> {
        let p = self.preview;
        if !matches!(
            (self.replay.observation.outcome(), self.replay.reason),
            (ReplayOutcome::TargetNotViolated, None)
                | (ReplayOutcome::TargetViolated, Some("false"))
        ) {
            return Ok(ComparedTable::default());
        }
        compare_table(
            ReplayInput {
                document: p.document(),
                obligations: p.obligations(),
                obligation_id: self.target,
                generator: &p.generator,
                world: ReplayWorldInput::Provided(p.world_bytes()),
            },
            p.replay_limits,
            self.replay,
            lookup,
            review,
        )
        .map_err(|source| ExplanationError::Replay {
            obligation: self.target.to_owned(),
            source,
        })
    }

    fn review_table(
        &self,
        rule: &claims::Difference<'_>,
        label: &str,
        collect_rows: bool,
        out: &mut Report,
    ) -> Result<ComparedTable, ExplanationError> {
        let review = if collect_rows {
            TableReview::InputRows
        } else {
            TableReview::Keys
        };
        let table = self.replay_table(rule.lookup(), review)?;
        if let Some(keys) = &table.keys {
            self.write_lookup_scope(rule, label, keys, out)?;
            for key in &keys.outside {
                writeln!(
                    out,
                    "  输出键 {key:?} 不在 {:?} 中，该保证未查此键。",
                    rule.input
                )?;
            }
            if !keys.outside.is_empty() {
                writeln!(out, "  单凭这条按输入查找的保证，无法判断这些键是否允许。")?;
            }
        }
        Ok(table)
    }

    fn write_lookup_scope(
        &self,
        rule: &claims::Difference<'_>,
        label: &str,
        keys: &OutputKeys,
        out: &mut Report,
    ) -> fmt::Result {
        writeln!(
            out,
            "{label}输出 {:?} 共 {} 行，键来自输入 {:?}。保证按 {:?} 的 {} 行查找（目标 {}）。",
            rule.output, keys.output_rows, keys.source, rule.input, keys.input_rows, self.target
        )
    }

    fn difference_failure(&self) -> bool {
        let RowDiagnosis::Explained(row) = &self.replay.diagnosis else {
            return false;
        };
        matches!(
            (&row.issue, row.path),
            (
                RowIssue::ValueMismatch { .. },
                ["expression", "body", "then", "some"]
            ) | (RowIssue::MissingRow, ["expression", "body", "then", "none"])
                | (
                    RowIssue::UnexpectedRow,
                    ["expression", "body", "else", "some"]
                )
        )
    }
}

// 同一输入的同一 forall_rows 按原输入顺序求值。缺行的一侧没有执行等式，
// 只能用实际命中一侧的比较值判断该行是否满足保证，不能给另一侧补值。
fn write_partial_difference(
    old: &[ComparedRow],
    new: &[ComparedRow],
    rule: claims::Difference<'_>,
    out: &mut Report,
) -> Result<(), ExplanationError> {
    if old.len() != new.len() || old.is_empty() {
        return Err(ExplanationError::Binding("comparison rows"));
    }
    writeln!(
        out,
        "按同一输入重放两侧保证，逐键核对输出 {:?} 的必需行（then/none 和 then/some）及禁止出现的行（else/none 和 else/some）。",
        rule.output
    )?;
    let (key_field, field) = (rule.key, rule.result);
    for (a, b) in old.iter().zip(new) {
        if a.key != b.key {
            return Err(ExplanationError::Binding("comparison row key"));
        }
        let key = &a.key;
        let (required_before, required_after) = match (&a.check, &b.check) {
            (RowCheck::Required(x), RowCheck::Required(y)) => (x, y),
            (RowCheck::Forbidden { present: x }, RowCheck::Forbidden { present: y }) => {
                match (x, y) {
                    (true, false) => writeln!(
                        out,
                        "  部分修正 · {key_field:?} = {key:?} 本应省略，原程序却列出该行，候选不再列出该键。"
                    )?,
                    (true, true) => writeln!(
                        out,
                        "  仍有多余行 · {key_field:?} = {key:?} 不应列出，两侧均列出该行。"
                    )?,
                    (false, true) => writeln!(
                        out,
                        "  新增多余行 · {key_field:?} = {key:?} 不应列出，候选却列出该行。"
                    )?,
                    (false, false) => {}
                }
                continue;
            }
            _ => return Err(ExplanationError::Binding("comparison row branch")),
        };
        let (x, y) = match (required_before, required_after) {
            (Some(x), Some(y)) => (x, y),
            (None, None) => {
                writeln!(out, "  仍缺行 · {key_field:?} = {key:?} 两侧均未列出。")?;
                continue;
            }
            (Some(x), None) => {
                writeln!(
                    out,
                    "  新增缺行 · {key_field:?} = {key:?} 原始有行，{field:?} 应为 {}，原始为 {}，候选未列出该行。",
                    x.expected.as_str(),
                    x.actual.as_str()
                )?;
                continue;
            }
            (None, Some(y)) => {
                let (expected, actual) = (y.expected.as_str(), y.actual.as_str());
                if actual == expected {
                    writeln!(
                        out,
                        "  部分修正 · {key_field:?} = {key:?} 原先缺行，候选已列出该行，{field:?} 为 {actual}，符合原减法等式。"
                    )?;
                } else {
                    writeln!(
                        out,
                        "  仅恢复行 · {key_field:?} = {key:?} 原先缺行，候选已列出该行，但 {field:?} 应为 {expected}，候选为 {actual}。该键仍违反保证。"
                    )?;
                }
                continue;
            }
        };
        if x.expected != y.expected {
            return Err(ExplanationError::Binding("comparison expected value"));
        }
        let (expected, original, candidate) =
            (x.expected.as_str(), x.actual.as_str(), y.actual.as_str());
        match (original == expected, candidate == expected) {
            (false, true) => writeln!(
                out,
                "  部分修正 · {key_field:?} = {key:?} 的 {field:?} 从 {original} 恢复为 {candidate}。"
            )?,
            (was_correct, false) => {
                let status = if was_correct {
                    "新增错误"
                } else {
                    "仍算错"
                };
                writeln!(
                    out,
                    "  {status} · {key_field:?} = {key:?} 的 {field:?} 应为 {expected}，原始为 {original}，候选为 {candidate}。"
                )?;
            }
            (true, true) => {}
        }
    }
    Ok(())
}

// 一侧满足同一全称保证时，该侧所有要求保留的键均符合等式，禁止的键均未出现。
// 重放违反侧的全部输入行，避免先出现的缺行或金额错误遮住后面的多余行。
fn write_difference_finding(
    rows: &[ComparedRow],
    rule: claims::Difference<'_>,
    repaired_rows: Option<&[ComparedRow]>,
    out: &mut Report,
) -> Result<(), ExplanationError> {
    let (key_field, field) = (rule.key, rule.result);
    let repaired = repaired_rows.is_some();
    for (index, row) in rows.iter().enumerate() {
        let key = &row.key;
        match &row.check {
            RowCheck::Forbidden { present: false } => {}
            RowCheck::Forbidden { present: true } => {
                if repaired {
                    writeln!(
                        out,
                        "  {key_field:?} = {key:?} 本应省略，原程序却列出该行，候选不再列出该键（else/some → else/none）。"
                    )?;
                } else {
                    writeln!(
                        out,
                        "  新增多余行 · {key_field:?} = {key:?} 不应列出，候选却列出该行（else/some）。"
                    )?;
                }
            }
            RowCheck::Required(None) => {
                if let Some(candidate) = repaired_rows {
                    // 原始缺行没有金额。只读同一输入顺序、同键且实际命中等式的候选行。
                    let Some(restored) = candidate.get(index).filter(|r| r.key == *key) else {
                        return Err(ExplanationError::Binding("restored row key"));
                    };
                    let RowCheck::Required(Some(value)) = &restored.check else {
                        return Err(ExplanationError::Binding("restored row"));
                    };
                    if value.actual != value.expected {
                        return Err(ExplanationError::Binding("restored row value"));
                    }
                    writeln!(
                        out,
                        "  {key_field:?} = {key:?} 的行已恢复，且输出值符合原减法等式，{field:?} 为 {}。",
                        value.actual.as_str()
                    )?;
                } else {
                    writeln!(out, "  新增缺行 · {key_field:?} = {key:?} 候选未列出该行。")?;
                }
            }
            RowCheck::Required(Some(c)) if c.actual != c.expected => {
                let (actual, expected) = (c.actual.as_str(), c.expected.as_str());
                if repaired {
                    writeln!(
                        out,
                        "  {key_field:?} = {key:?} 的 {field:?} 从 {actual} 恢复为 {expected}。"
                    )?;
                } else {
                    writeln!(
                        out,
                        "  新增错误 · {key_field:?} = {key:?} 的 {field:?} 应为 {expected}，候选为 {actual}。"
                    )?;
                }
            }
            RowCheck::Required(Some(_)) => {}
        }
    }
    Ok(())
}

fn presence_finding(
    before: &Guarantee<'_>,
    after: &Guarantee<'_>,
    delta: &Changes,
    requirement: Option<&FieldPreservationRequirement<'_>>,
) -> Option<&'static str> {
    if delta.types || delta.interfaces {
        return None;
    }
    let rule = claims::presence(before.definition)?;
    let changed = claims::presence(after.definition)?;
    let (old, new) = (before.replay, after.replay);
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
    if delta.implementation_only()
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

const UNDETERMINED: &str = "归因未确定 · 没有可单独归因的区分见证，仅列差异与观察。";

fn write_finding(
    before: &Guarantee<'_>,
    after: &Guarantee<'_>,
    delta: &Changes,
    requirement: Option<&FieldPreservationRequirement<'_>>,
    out: &mut Report,
) -> Result<(), ExplanationError> {
    use ReplayOutcome::{TargetNotViolated, TargetViolated};
    if delta.implementation_only() {
        let outcomes = (
            before.replay.observation.outcome(),
            after.replay.observation.outcome(),
        );
        match outcomes {
            (TargetViolated, TargetViolated) => writeln!(out, "候选仍违反该保证。")?,
            (TargetNotViolated, TargetViolated) => {
                writeln!(out, "原程序未违反该保证，候选新增违反。")?
            }
            _ => {}
        }
        if let Some(lookup) = before.output_lookup() {
            return output_keys::write_change(before, after, lookup, out);
        }
        if let Some(rule) = claims::difference(before.definition) {
            let old = before.review_table(&rule, "原始", before.difference_failure(), out)?;
            let restoring = outcomes == (TargetViolated, TargetNotViolated)
                && old
                    .rows
                    .iter()
                    .any(|r| matches!(r.check, RowCheck::Required(None)));
            let new =
                after.review_table(&rule, "候选", restoring || after.difference_failure(), out)?;
            match outcomes {
                (TargetNotViolated, TargetNotViolated) => {
                    let covered = [&old, &new].iter().all(|t| {
                        t.keys
                            .as_ref()
                            .is_some_and(|k| k.input_rows > 0 && k.outside.is_empty())
                    });
                    if covered {
                        writeln!(
                            out,
                            "归因未确定 · 两侧均未违反该保证。该输入原本未触发保证所检查的错误，不能据此认定修正。"
                        )?;
                    } else {
                        writeln!(out, "归因未确定 · 两侧均未违反该保证，无法据此认定修正。")?;
                    }
                    return Ok(());
                }
                (TargetViolated, TargetNotViolated) if before.difference_failure() => {
                    if new.keys.as_ref().is_some_and(|k| !k.outside.is_empty()) {
                        writeln!(
                            out,
                            "候选已不再违反原保证，但仍有该保证未查的输出键，整体修正未确定。"
                        )?;
                    } else {
                        writeln!(out, "实现修正 · 按同一输入和保证，候选未违反该保证。")?;
                    }
                    return write_difference_finding(&old.rows, rule, Some(&new.rows), out);
                }
                (TargetNotViolated, TargetViolated) if after.difference_failure() => {
                    return write_difference_finding(&new.rows, rule, None, out);
                }
                (TargetViolated, TargetViolated)
                    if before.difference_failure() && after.difference_failure() =>
                {
                    return write_partial_difference(&old.rows, &new.rows, rule, out);
                }
                (TargetViolated, TargetViolated) => {
                    // 只有一侧实际查过输出。不能把另一侧的程序故障当作缺行或旧净额。
                    let observed = match (before.replay.reason, after.replay.reason) {
                        (Some("program-fault"), Some("false")) => Some(("原始", "候选", &new.rows)),
                        (Some("false"), Some("program-fault")) => Some(("候选", "原始", &old.rows)),
                        _ => None,
                    };
                    if let Some((failed, evaluated, rows)) = observed
                        && !rows.is_empty()
                    {
                        writeln!(
                            out,
                            "{failed}程序求值失败，保证未执行逐行查找。{evaluated}保证求值为假，仅列{evaluated}的实际查找。"
                        )?;
                        inputs::write_rows(None, rows, &rule, out)?;
                    }
                }
                _ => {}
            }
        }
    }
    let conclusion = presence_finding(before, after, delta, requirement).unwrap_or(UNDETERMINED);
    writeln!(out, "{conclusion}")?;
    Ok(())
}

impl Guarantee<'_> {
    fn write_observation(&self, label: &str, out: &mut Report) -> fmt::Result {
        let obs = &self.replay.observation;
        write!(
            out,
            "  {label}目标 {}，观察 {}，{}",
            self.target,
            obs.artifact_digest(),
            preview::observation_description(obs.outcome())
        )?;
        if let Some(reason) = self.replay.reason {
            write!(out, "，{}", describe_reason(reason))?;
        }
        writeln!(out)?;
        if let RowDiagnosis::Explained(row) = &self.replay.diagnosis {
            writeln!(out, "  {label}诊断 · {row}")?;
        }
        Ok(())
    }
}

impl VerificationPreview<'_> {
    pub(super) fn write_output_keys(
        &self,
        ir: &Value,
        out: &mut Report,
    ) -> Result<(), ExplanationError> {
        for g in guarantees(self, ir)?.values() {
            if let Some(rule) = claims::difference(g.definition) {
                g.review_table(&rule, "本次", false, out)?;
            } else if let Some(lookup) = g.output_lookup() {
                g.review_output_lookup(lookup, "本次", out)?;
            }
        }
        Ok(())
    }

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
        self.compare(
            candidate,
            Some(Requirement::Field(requirement)),
            max_output_bytes,
        )
    }

    /// 对照独立给出的输出键要求。候选须有方向、接口和主键均匹配的逐输出行保证。
    pub fn explain_change_with_output_key_requirement(
        &self,
        candidate: &VerificationPreview<'_>,
        requirement: &OutputKeyRequirement<'_>,
        max_output_bytes: usize,
    ) -> Result<String, ExplanationError> {
        self.compare(
            candidate,
            Some(Requirement::OutputKey(requirement)),
            max_output_bytes,
        )
    }

    fn compare(
        &self,
        candidate: &VerificationPreview<'_>,
        requirement: Option<Requirement<'_>>,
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
        let left = guarantees(self, &original)?;
        let right = guarantees(candidate, &changed)?;
        let before = left.values().next().filter(|_| left.len() == 1);
        let after = right.values().next().filter(|_| right.len() == 1);
        let rule = after.and_then(|g| claims::presence(g.definition));
        // 仅对原有单键存在要求保留精简报告。其他目标有违反时必须展开。
        let detailed = rule.is_none()
            || before
                .and_then(|g| claims::presence(g.definition))
                .is_none()
            || sides.iter().any(|(_, p)| {
                p.pending_targets().any(|(o, t)| {
                    o.kind() != ObligationKind::ContractGuarantee
                        && t.replay.observation.outcome() == ReplayOutcome::TargetViolated
                })
            });
        let mut faults = [Vec::new(), Vec::new()];
        for ((label, p), local) in sides.into_iter().zip(&mut faults) {
            p.write_comparison_header(label, &mut out)?;
            p.write_observations(&mut out, detailed)?;
            *local = p.write_range_faults(&mut out)?;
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
        let (field, key) = match requirement {
            Some(Requirement::Field(req)) => {
                req.bind(
                    candidate.document().components().analysis().graph(),
                    rule,
                    &mut out,
                )?;
                (Some(req), None)
            }
            Some(Requirement::OutputKey(req)) => {
                req.bind(&right, &mut out)?;
                (None, Some(req))
            }
            None => (None, None),
        };
        let explained = delta.implementation_only()
            && faults.iter().any(|side| !side.is_empty())
            && arithmetic::write_change(
                (&original, &left, &faults[0]),
                (&changed, &right, &faults[1]),
                &mut out,
            )?;
        if !explained {
            if let (Some(before), Some(after)) = (before, after) {
                write_finding(before, after, &delta, field, &mut out)?;
            } else if left.len() > 1 && delta.implementation_only() {
                for (id, before) in left {
                    let after = right
                        .get(id)
                        .ok_or(ExplanationError::Binding("comparison guarantee"))?;
                    writeln!(out, "\n保证对照 {id}")?;
                    before.write_observation("原始", &mut out)?;
                    after.write_observation("候选", &mut out)?;
                    write_finding(&before, after, &delta, None, &mut out)?;
                }
            } else if !output_keys::write_contract_change(&left, &right, &delta, key, &mut out)? {
                writeln!(out, "{UNDETERMINED}")?;
            }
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

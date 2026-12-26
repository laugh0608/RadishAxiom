//! 本机审阅文本。标签与义务定位直接对照规范 IR，观察与修正报告使用不可变预览。
mod change;
mod claims;
mod direct;
#[cfg(test)]
mod feedback;
mod labels;
mod location;
mod pair;
mod preconditions;
mod simulation;
use super::*;
use crate::{
    declarations::Label,
    evidence_review::ReviewError,
    json::{self, Value},
    replay::{REPLAY_PROFILE, RowDiagnosis, RowIssue, array, get, string, text},
};
pub use change::{FieldPreservationRequirement, OutputKeyRequirement};
pub use direct::explain_direct_replay;
pub use labels::{
    InputLabelRequirement, InputLabelReview, inspect_input_labels, review_input_labels,
};
pub use location::explain_obligation_context;
pub use pair::explain_pair_replay;
use std::fmt::Write;

#[derive(Debug)]
pub enum ExplanationError {
    OutputLimit,
    Json(json::JsonError),
    Replay {
        obligation: String,
        source: crate::replay::ReplayError,
    },
    Reduction {
        obligation: String,
        source: crate::replay::ReductionError,
    },
    DualWorld(DualWorldPreviewError),
    Review(ReviewError),
    Binding(&'static str),
    InputLabelRequirement {
        number: usize,
        reason: &'static str,
    },
}

impl fmt::Display for ExplanationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "verification explanation: {self:?}")
    }
}
impl std::error::Error for ExplanationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(e) => Some(e),
            Self::Replay { source, .. } => Some(source),
            Self::Reduction { source, .. } => Some(source),
            Self::DualWorld(e) => Some(e),
            Self::Review(e) => Some(e),
            _ => None,
        }
    }
}

struct Report {
    body: String,
    limit: usize,
}
impl Write for Report {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if s.len() > self.limit - self.body.len() {
            return Err(fmt::Error);
        }
        self.body.push_str(s);
        Ok(())
    }
}
impl From<fmt::Error> for ExplanationError {
    fn from(_: fmt::Error) -> Self {
        Self::OutputLimit
    }
}

fn requirement(kind: ObligationKind) -> &'static str {
    match kind {
        ObligationKind::IrStructure => "严格读取规范 IR v0.2。",
        ObligationKind::EffectEmpty => "按 core-empty-effects-v0.1 推导程序效果为空。",
        ObligationKind::FieldOrigin => "按 core-field-origin-v0.1 推导输出字段的来源与标签。",
        ObligationKind::NumericRange => {
            "仅检查可达且操作数成功的实例，数学结果须在声明范围内。保证中的实例还要求全图成功。"
        }
        ObligationKind::Totality => "该节点必须产生结果，依赖失败和自身容量失败都计入。",
        ObligationKind::KeyCardinality => {
            "来源及局部求值成功时，容量检查前的候选行须主键唯一且不超容量。"
        }
        ObligationKind::RowCoverage => {
            "来源及局部求值成功时，按实际筛选或映射得到的键与容量检查前的候选行须双向恰好匹配一次。"
        }
        ObligationKind::ContractGuarantee => "全图成功，且指定业务保证求值成功并为真。",
        ObligationKind::GroupConservation => "按分组节点的直接来源核对各组聚合与全局守恒。",
        ObligationKind::Noninterference => {
            "比较公开等价输入下的行存在性、公开值与故障，需要两个世界。"
        }
    }
}

pub(super) fn describe_reason(reason: &str) -> &str {
    match reason {
        "false" => "公式求值成功，结果为假（false）",
        "fault" => "前提求值失败（fault）",
        "formula-fault" => "公式求值失败（formula-fault）",
        "program-fault" => "程序求值失败（program-fault）",
        "duplicate-key" => "主键重复（duplicate-key）",
        other => other,
    }
}

fn public_fields(document: &CanonicalDocument) -> bool {
    document
        .components()
        .analysis()
        .graph()
        .types()
        .record_types()
        .iter()
        .all(|r| {
            r.definition()
                .fields
                .iter()
                .all(|f| f.label == Label::Public)
        })
}

impl VerificationPreview<'_> {
    fn same_program(&self, other: &VerificationPreview<'_>) -> bool {
        self.document().canonical_bytes() == other.document().canonical_bytes()
            && self.obligations() == other.obligations()
    }

    fn input_report(&self, title: &str, limit: usize) -> Result<Report, ExplanationError> {
        let mut out = Report {
            body: String::new(),
            limit,
        };
        writeln!(
            out,
            "{title} · IR {}，原件 {}，P2 {}，重放规则 {REPLAY_PROFILE}，生成器声明 {}",
            self.document().document_id(),
            self.obligations().ir_artifact(),
            self.obligations().artifact_digest(),
            self.generator.source_digest(),
        )?;
        Ok(out)
    }

    /// 只展示本次直接输入。输出预算以 UTF-8 字节计，任何失败均不返回部分报告。
    pub fn explain(&self, max_output_bytes: usize) -> Result<String, ExplanationError> {
        Ok(self.local_report(max_output_bytes)?.body)
    }

    pub(super) fn public_fields(&self) -> bool {
        public_fields(self.document())
    }

    fn local_report(&self, limit: usize) -> Result<Report, ExplanationError> {
        let mut out = Report {
            body: String::new(),
            limit,
        };
        let set = self.obligations();
        writeln!(
            out,
            "本机预览 · IR v0.2 {}，原件 {}，P2 v0.2 {}",
            set.ir_document_digest(),
            set.ir_artifact(),
            set.artifact_digest()
        )?;
        writeln!(
            out,
            "直接输入 {}，重放规则 {REPLAY_PROFILE}，生成器源码声明 {}",
            self.world_digest(),
            self.generator.source_digest()
        )?;
        let public = self.public_fields();
        if public {
            let ir = json::parse(self.document().canonical_bytes(), self.ir_limits)
                .map_err(ExplanationError::Json)?;
            claims::write(&ir, &mut out, "候选")?;
            self.write_output_keys(&ir, &mut out)?;
            if self.pending_targets().next().is_some() {
                self.write_preconditions(&ir, &[], &mut out)?;
            }
        } else {
            writeln!(out, "含非公开字段，省略表达式、字段与行详情。")?;
        }
        self.write_targets_and_coverage(&mut out, public)?;
        Ok(out)
    }

    fn write_target_requirement(
        &self,
        target: &Obligation,
        public: bool,
        out: &mut Report,
    ) -> Result<(), ExplanationError> {
        let def = json::parse(target.canonical_definition(), self.ir_limits)
            .map_err(ExplanationError::Json)?;
        let subject = get(&def, "subject");
        write!(
            out,
            "\n目标要求 {} · {}",
            target.kind().expectation(),
            text(subject, "kind")
        )?;
        match text(subject, "kind") {
            "field" if public => write!(
                out,
                " {:?}.{:?}",
                text(subject, "interface"),
                text(subject, "name")
            )?,
            "node" | "contract" => write!(out, " {}", text(subject, "id"))?,
            "node-path" | "contract-path" => {
                write!(out, " {}", text(subject, "id"))?;
                for p in array(get(subject, "path")) {
                    write!(out, "/{}", string(p))?;
                }
            }
            _ => {}
        }
        writeln!(out, "  {}", requirement(target.kind()))?;
        Ok(())
    }

    fn write_targets_and_coverage(
        &self,
        out: &mut Report,
        public: bool,
    ) -> Result<(), ExplanationError> {
        let total = self.steps().len();
        let observations = self.pending_targets().count();
        writeln!(
            out,
            "{total} 项义务，{} 项结构材料，{observations} 项具体观察，{observations} 项缺少实际后端结果",
            total - observations
        )?;
        if observations == 0 {
            writeln!(out, "仅有结构材料，未执行具体输入重放。")?;
        } else {
            writeln!(
                out,
                "仅在输入合法且前提成立时检查转换目标。本次未违反不能推出所有输入都满足。"
            )?;
        }
        for (target, step) in self.steps() {
            self.write_target_requirement(target, public, out)?;
            self.write_step(out, target, step)?;
            if let PreviewStep::Solve(pending) = step {
                writeln!(
                    out,
                    "  观察 {}",
                    pending.replay.observation.artifact_digest()
                )?;
                if public && let Some(reason) = pending.replay.reason {
                    writeln!(out, "  观察依据 · {}", describe_reason(reason))?;
                }
                if let RowDiagnosis::Explained(row) = &pending.replay.diagnosis {
                    match row.issue {
                        RowIssue::MissingRow | RowIssue::UnexpectedRow
                            if row.reference.is_some() =>
                        {
                            writeln!(out, "  该保证按引用字段查输出，须按被引用键核对结果。")?;
                        }
                        RowIssue::MissingInputKey => writeln!(
                            out,
                            "  该输出键在指定输入中不存在。row-coverage 检查实际筛选与映射，不能代替查回指定输入的保证。"
                        )?,
                        RowIssue::UnexpectedRow => writeln!(
                            out,
                            "  该键多出的行违反上述业务保证。row-coverage 只核对实际选择和键映射，结果见对应目标。"
                        )?,
                        RowIssue::MissingRow => {
                            write!(out, "  该键缺行违反上述业务保证。")?;
                            if let Some(filter) = &pending.replay.excluded_by_filter {
                                writeln!(
                                    out,
                                    "本次节点 {filter} 的 predicate 未选中该行，因此该键不在筛选的 row-coverage 要求内。"
                                )?;
                            } else {
                                writeln!(
                                    out,
                                    "row-coverage 只比较实际选择与键映射，须另查该目标的观察。"
                                )?;
                            }
                        }
                        RowIssue::ValueMismatch { .. }
                        | RowIssue::FieldMismatch { .. }
                        | RowIssue::LookupEnumMismatch { .. }
                        | RowIssue::MissingReferenceRow { .. }
                        | RowIssue::MissingGroupRow { .. }
                        | RowIssue::AggregateMismatch { .. } => {}
                    }
                }
                if let Some(r) = pending.request {
                    writeln!(
                        out,
                        "  待执行 {}，查询 {} {}，工具声明 {} {}，验收记录 {}",
                        crate::solver::COMPACT_PROFILE,
                        r.query().binding().encoding_profile(),
                        r.query().artifact_digest(),
                        r.tool().platform(),
                        r.tool().payload_digest(),
                        r.tool().acceptance_record_digest()
                    )?;
                } else {
                    writeln!(out, "  未附请求。")?;
                }
            }
        }
        self.write_missing_coverage(out)
    }

    fn write_missing_coverage(&self, out: &mut Report) -> Result<(), ExplanationError> {
        let observations = self.pending_targets().count();
        let proofs = self
            .steps()
            .filter(|(t, _)| t.kind().expectation() == "prove")
            .count();
        writeln!(
            out,
            "\n实际程序结论、消费策略判定及独立 Checker 判定均缺失。未提供本次实际 Evidence 和同摘要回执。"
        )?;
        writeln!(
            out,
            "具体输入独立复核 0/{observations}（上述逐项观察，仅本机直接重放）。"
        )?;
        writeln!(
            out,
            "依赖 backend-attestation 的声明 0/{proofs}（上述 prove 目标，未提供实际后端声明）。"
        )?;
        writeln!(
            out,
            "独立规则或证书验证 0/{proofs}（同一 prove 集，缺同摘要复核，结构推导不自行计入）。零分母表示不适用。"
        )?;
        Ok(())
    }
}

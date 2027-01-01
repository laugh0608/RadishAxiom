//! 从规范 IR 审阅输入标签、准备整份验证计划或本机预览。不执行外部工具，不产生 Evidence。
mod batch;
mod dual_world;
mod explanation;
mod preview;
pub use batch::{
    OfflineBatchCandidate, OfflineBatchError, OfflineBatchHandoffItem, OfflineBatchLimits,
    OfflineBatchSummary, OfflineBatchSummaryLimits, OfflineVerificationBatch, build_offline_batch,
    build_offline_batch_summary, check_offline_batch, check_offline_batch_handoff,
    check_offline_batch_summary,
};
pub use dual_world::{
    DualWorldPreviewError, DualWorldPreviewLimits, DualWorldStep, DualWorldVerificationPreview,
    NoninterferenceCheck, SingleWorldDualCheck, preview_dual_world_verification,
};
pub use explanation::{
    ExplanationError, FieldPreservationRequirement, InputLabelRequirement, InputLabelReview,
    OutputKeyRequirement, explain_direct_replay, explain_obligation_context, explain_pair_replay,
    inspect_input_labels, review_input_labels,
};
#[cfg(test)]
pub(crate) mod tests;
pub use crate::replay::original_guarantees::ComparisonPreview;
pub(crate) use preview::preview_with;
pub use preview::{
    PendingTarget, PreviewError, PreviewLimits, PreviewStep, VerificationPreview,
    preview_verification,
};

use crate::{
    document::{CanonicalDocument, DocumentError, check_canonical_document},
    effects::{EffectDerivation, EffectError, EffectLimits, EffectProfile, derive_empty_effects},
    obligations::{
        GenerationError, Obligation, ObligationKind, ObligationLimits, ObligationProfile,
        ObligationSet, generate_obligations,
    },
    origins::{OriginDerivation, OriginError, OriginLimits, OriginProfile, derive_field_origin},
    query::{CompactQueryLimits, GeneratorIdentity, QueryError, QueryProfile, encode_query},
    solver::{
        BoundRequest, SlotSolverProfile, SolverBudgets, SolverError, SolverLimits, SolverProfile,
        SolverRequest, SolverRequestInput, SolverToolIdentity, plan_slot_solver_request,
        plan_solver_request,
    },
};
use std::fmt;

#[derive(Clone, Copy, Debug)]
pub struct VerificationLimits {
    /// P1 严格读取和 P2 重读规范 IR 共用这里的 JSON 限制。
    pub obligations: ObligationLimits,
    pub effects: EffectLimits,
    pub origins: OriginLimits,
    pub solver: SolverLimits,
    pub compact: CompactQueryLimits,
    /// 累计 IR、P2、推导和每份请求的正文、查询、符号、布局。不是进程内存限额。
    pub max_total_artifact_bytes: usize,
}

/// 按 P2 顺序交接的外部原件。目标名、请求正文和单独传输的 stdin 都待核对。
#[derive(Clone, Copy)]
pub struct RequestArtifacts<'a> {
    pub obligation_id: &'a str,
    pub request_bytes: &'a [u8],
    pub query_bytes: &'a [u8],
}

/// 0.3 交接还必须逐件核对外来符号和布局原件。
#[derive(Clone, Copy)]
pub struct SlotRequestArtifacts<'a> {
    pub request: RequestArtifacts<'a>,
    pub symbol_bytes: &'a [u8],
    pub layout_bytes: &'a [u8],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PlanError {
    Ir(DocumentError),
    Obligations(GenerationError),
    Effect {
        obligation: String,
        source: EffectError,
    },
    Origin {
        obligation: String,
        source: OriginError,
    },
    Query {
        obligation: String,
        source: QueryError,
    },
    Request {
        obligation: String,
        source: SolverError,
    },
    ArtifactLimit {
        obligation: Option<String>,
    },
    RequestCount {
        expected: usize,
        actual: usize,
    },
    RequestMismatch {
        index: usize,
        obligation: String,
    },
    TargetMismatch {
        index: usize,
        obligation: String,
    },
    QueryMismatch {
        index: usize,
        obligation: String,
        expected_bytes: usize,
        actual_bytes: usize,
    },
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "verification plan: {self:?}")
    }
}
impl std::error::Error for PlanError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Ir(e) => Some(e),
            Self::Obligations(e) => Some(e),
            Self::Effect { source, .. } => Some(source),
            Self::Origin { source, .. } => Some(source),
            Self::Query { source, .. } => Some(source),
            Self::Request { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Solve 标识需要后端的目标。计划提供请求，预览提供具体观察和仍缺的结果。
pub enum VerificationStep<B = Box<SolverRequest>> {
    /// 结构材料就是本计划严格重建的文档，不重复存储。
    IrStructure,
    EmptyEffects(EffectDerivation),
    FieldOrigin(OriginDerivation),
    Solve(B),
}

pub type VerificationPlan = BoundPlan<SolverProfile>;

/// 仅供核对本次 P4-A 计划，不能交给接受旧请求的预览和批次入口。
///
/// ```compile_fail,E0308
/// use radishaxiom_ir::query::GeneratorIdentity;
/// use radishaxiom_ir::verification::{SlotVerificationPlan, PreviewLimits, preview_verification};
/// fn reject(p: &SlotVerificationPlan, g: &GeneratorIdentity, limits: PreviewLimits) {
///     let _ = preview_verification(b"", b"", g, Some(p), limits);
/// }
/// ```
pub type SlotVerificationPlan = BoundPlan<SlotSolverProfile>;

/// 步骤与不可变的 P2 全集逐项对应，不接收外部目标清单或部分成功缓存。
pub struct BoundPlan<P> {
    document: CanonicalDocument,
    obligations: ObligationSet,
    steps: Vec<VerificationStep<Box<BoundRequest<P>>>>,
    total_artifact_bytes: usize,
}

impl<P: Copy> BoundPlan<P> {
    pub fn document(&self) -> &CanonicalDocument {
        &self.document
    }
    pub fn obligations(&self) -> &ObligationSet {
        &self.obligations
    }
    pub fn steps(
        &self,
    ) -> impl ExactSizeIterator<Item = (&Obligation, &VerificationStep<Box<BoundRequest<P>>>)> {
        self.obligations.obligations().iter().zip(&self.steps)
    }
    pub fn requests(&self) -> impl Iterator<Item = &BoundRequest<P>> {
        self.steps.iter().filter_map(|step| match step {
            VerificationStep::Solve(request) => Some(request.as_ref()),
            _ => None,
        })
    }
    pub fn total_artifact_bytes(&self) -> usize {
        self.total_artifact_bytes
    }

    fn check_artifacts<'a>(
        &self,
        batch: impl ExactSizeIterator<Item = RequestArtifacts<'a>> + Clone,
    ) -> Result<(), PlanError> {
        self.check_request_bodies(batch.clone().map(|item| item.request_bytes))?;
        for (index, (request, item)) in self.requests().zip(batch).enumerate() {
            let obligation = request.query().binding().obligation();
            if item.obligation_id != obligation {
                return Err(PlanError::TargetMismatch {
                    index,
                    obligation: obligation.to_owned(),
                });
            }
            if item.query_bytes != request.stdin_bytes() {
                return Err(PlanError::QueryMismatch {
                    index,
                    obligation: obligation.to_owned(),
                    expected_bytes: request.stdin_bytes().len(),
                    actual_bytes: item.query_bytes.len(),
                });
            }
        }
        Ok(())
    }

    fn check_request_bodies<'a>(
        &self,
        requests: impl ExactSizeIterator<Item = &'a [u8]>,
    ) -> Result<(), PlanError> {
        let expected = self.requests().count();
        if requests.len() != expected {
            return Err(PlanError::RequestCount {
                expected,
                actual: requests.len(),
            });
        }
        for (index, (request, bytes)) in self.requests().zip(requests).enumerate() {
            if request.canonical_bytes() != bytes {
                return Err(PlanError::RequestMismatch {
                    index,
                    obligation: request.query().binding().obligation().to_owned(),
                });
            }
        }
        Ok(())
    }
}

impl VerificationPlan {
    /// 按 P2 目标顺序逐字节核对交接的请求正文，不从外来字节恢复可用请求。
    pub fn check_requests(&self, requests: &[&[u8]]) -> Result<(), PlanError> {
        self.check_request_bodies(requests.iter().copied())
    }

    /// 即使不同候选的查询字节相同，也必须分别匹配本计划的请求正文和目标。
    pub fn check_request_artifacts(&self, batch: &[RequestArtifacts<'_>]) -> Result<(), PlanError> {
        self.check_artifacts(batch.iter().copied())
    }
}

impl SlotVerificationPlan {
    /// 先复核整批正文，再核对各项目标和 stdin。最后按同一顺序检查两个附属原件。
    pub fn check_request_artifacts(
        &self,
        batch: &[SlotRequestArtifacts<'_>],
    ) -> Result<(), PlanError> {
        self.check_artifacts(batch.iter().map(|item| item.request))?;
        for (request, item) in self.requests().zip(batch) {
            request
                .check_symbols_and_layout(item.symbol_bytes, item.layout_bytes)
                .map_err(|source| PlanError::Request {
                    obligation: request.query().binding().obligation().to_owned(),
                    source,
                })?;
        }
        Ok(())
    }
}

/// 仅选用 IR / 义务 v0.2、紧凑查询 v0.5 和 P4-A v0.2。身份由调用方显式声明。
/// 任一目标准备失败时整批返回错误，不跳过不支持的目标，也不退回旧查询。
pub fn plan_compact_verification(
    ir: &[u8],
    generator: &GeneratorIdentity,
    tool: &SolverToolIdentity,
    limits: VerificationLimits,
) -> Result<VerificationPlan, PlanError> {
    build_plan(
        ir,
        generator,
        tool,
        limits,
        QueryProfile::MapFilterV0_5,
        |input, budgets| plan_solver_request(SolverProfile::Cvc5Query0_3ModelV0_1, input, budgets),
    )
}

/// 显式选择 map/filter v0.6 全集及请求 0.3。所有目标共用同一配对，无失败回退。
pub fn plan_slot_verification(
    ir: &[u8],
    generator: &GeneratorIdentity,
    tool: &SolverToolIdentity,
    limits: VerificationLimits,
) -> Result<SlotVerificationPlan, PlanError> {
    build_plan(
        ir,
        generator,
        tool,
        limits,
        QueryProfile::MapFilterV0_6,
        |input, budgets| {
            plan_slot_solver_request(SlotSolverProfile::Cvc5Query0_4ModelV0_1, input, budgets)
        },
    )
}

fn build_plan<P: Copy>(
    ir: &[u8],
    generator: &GeneratorIdentity,
    tool: &SolverToolIdentity,
    limits: VerificationLimits,
    query_profile: QueryProfile,
    prepare: impl Fn(SolverRequestInput<'_>, SolverBudgets) -> Result<BoundRequest<P>, SolverError>,
) -> Result<BoundPlan<P>, PlanError> {
    let mut remaining = limits.max_total_artifact_bytes;
    let (document, obligations) = read_targets(ir, limits.obligations, &mut remaining)?;
    let mut steps = Vec::with_capacity(obligations.obligations().len());
    for target in obligations.obligations() {
        let id = target.id();
        let step = if let Some(step) = structural_step(
            &document,
            &obligations,
            target,
            generator,
            limits.effects,
            limits.origins,
            &mut remaining,
        )? {
            step
        } else {
            // 支持集合只由选定的查询 profile 决定，保留其 UnsupportedKind 等错误。
            let query = encode_query(
                query_profile,
                &document,
                &obligations,
                id,
                generator,
                limits.solver.query.with_compact(limits.compact),
            )
            .map_err(|source| PlanError::Query {
                obligation: id.to_owned(),
                source,
            })?;
            charge(&mut remaining, query.bytes(), Some(id))?;
            let request = prepare(
                SolverRequestInput {
                    document: &document,
                    obligations: &obligations,
                    obligation_id: id,
                    query_profile,
                    query: &query,
                    generator,
                    tool,
                },
                limits.solver.with_compact(limits.compact),
            )
            .map_err(|source| PlanError::Request {
                obligation: id.to_owned(),
                source,
            })?;
            // P4-A 已严格重建查询，stdin 即上面已计入的同一份字节。
            for bytes in [
                request.canonical_bytes(),
                request.symbol_bytes(),
                request.layout_bytes(),
            ] {
                charge(&mut remaining, bytes, Some(id))?;
            }
            VerificationStep::Solve(Box::new(request))
        };
        steps.push(step);
    }
    Ok(BoundPlan {
        document,
        obligations,
        steps,
        total_artifact_bytes: limits.max_total_artifact_bytes - remaining,
    })
}

fn read_targets(
    ir: &[u8],
    limits: ObligationLimits,
    remaining: &mut usize,
) -> Result<(CanonicalDocument, ObligationSet), PlanError> {
    charge(remaining, ir, None)?;
    let document = check_canonical_document(ir, limits.ir_json).map_err(PlanError::Ir)?;
    let obligations = generate_obligations(&document, ObligationProfile::VerificationV0_2, limits)
        .map_err(PlanError::Obligations)?;
    charge(remaining, obligations.canonical_bytes(), None)?;

    Ok((document, obligations))
}

// 计划和预览采用完全相同的结构分类、推导与计费。其他义务交给各自的后端或重放入口。
fn structural_step<B>(
    document: &CanonicalDocument,
    obligations: &ObligationSet,
    target: &Obligation,
    generator: &GeneratorIdentity,
    effects: EffectLimits,
    origins: OriginLimits,
    remaining: &mut usize,
) -> Result<Option<VerificationStep<B>>, PlanError> {
    let id = target.id();
    let step = match target.kind() {
        ObligationKind::IrStructure => VerificationStep::IrStructure,
        ObligationKind::EffectEmpty => {
            let record = derive_empty_effects(
                EffectProfile::CoreV0_1,
                document,
                obligations,
                id,
                generator,
                effects,
            )
            .map_err(|source| PlanError::Effect {
                obligation: id.to_owned(),
                source,
            })?;
            charge(remaining, record.canonical_bytes(), Some(id))?;
            VerificationStep::EmptyEffects(record)
        }
        ObligationKind::FieldOrigin => {
            let record = derive_field_origin(
                OriginProfile::CoreFieldOriginV0_1,
                document,
                obligations,
                id,
                generator,
                origins,
            )
            .map_err(|source| PlanError::Origin {
                obligation: id.to_owned(),
                source,
            })?;
            charge(remaining, record.canonical_bytes(), Some(id))?;
            VerificationStep::FieldOrigin(record)
        }
        _ => return Ok(None),
    };
    Ok(Some(step))
}

fn charge(remaining: &mut usize, bytes: &[u8], obligation: Option<&str>) -> Result<(), PlanError> {
    *remaining = remaining
        .checked_sub(bytes.len())
        .ok_or_else(|| PlanError::ArtifactLimit {
            obligation: obligation.map(str::to_owned),
        })?;
    Ok(())
}

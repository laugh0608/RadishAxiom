//! 按 P2 顺序查看结构材料和给定输入上的观察。预览不创建请求，不填 Evidence 状态。
use super::*;
use crate::{
    obligations::raw_digest,
    replay::{
        DiagnosedReplay, ReplayError, ReplayInput, ReplayLimits, ReplayOutcome, ReplayProfile,
        ReplayWorldInput, RowDiagnosis, diagnose_target,
    },
};

#[derive(Clone, Copy, Debug)]
pub struct PreviewLimits {
    pub obligations: ObligationLimits,
    pub effects: EffectLimits,
    pub origins: OriginLimits,
    /// 每项直接重放各用一份，包含可选的逐行诊断。
    pub replay: ReplayLimits,
    /// IR、P2、world 各一次，加各项结构推导和规范观察。已有计划只借用。
    pub max_total_artifact_bytes: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PreviewError {
    Preparation(PlanError),
    WorldLimit {
        actual: usize,
        limit: usize,
    },
    PlanBindingMismatch,
    StepCount {
        expected: usize,
        actual: usize,
    },
    StepMismatch {
        index: usize,
        obligation: String,
    },
    Replay {
        obligation: String,
        source: ReplayError,
    },
}

impl From<PlanError> for PreviewError {
    fn from(e: PlanError) -> Self {
        Self::Preparation(e)
    }
}
impl fmt::Display for PreviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "verification preview: {self:?}")
    }
}
impl std::error::Error for PreviewError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Preparation(e) => Some(e),
            Self::Replay { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// 本机观察和可选的待执行请求都不提供实际后端结果。
pub struct PendingTarget<'a> {
    pub replay: DiagnosedReplay,
    pub request: Option<&'a SolverRequest>,
}

pub type PreviewStep<'a> = VerificationStep<Box<PendingTarget<'a>>>;

pub struct VerificationPreview<'a> {
    document: CanonicalDocument,
    obligations: ObligationSet,
    world: &'a [u8],
    world_digest: String,
    pub(super) generator: GeneratorIdentity,
    pub(super) ir_limits: crate::json::JsonLimits,
    pub(super) replay_limits: ReplayLimits,
    steps: Vec<PreviewStep<'a>>,
    total_artifact_bytes: usize,
}

impl<'a> VerificationPreview<'a> {
    /// 在同一输入和生成器下预览候选。None 沿用普通预览。
    /// 显式提供材料上限时，用一份独立的 replay 预算核对全部原保证。
    pub fn preview_comparison<'b>(
        &'b self,
        candidate_ir: &[u8],
        limits: PreviewLimits,
        original_material_bytes: Option<usize>,
    ) -> Result<ComparisonPreview<'b>, PreviewError> {
        ComparisonPreview::new(
            self,
            candidate_ir,
            &self.generator,
            limits,
            original_material_bytes,
        )
    }

    pub fn document(&self) -> &CanonicalDocument {
        &self.document
    }
    pub fn obligations(&self) -> &ObligationSet {
        &self.obligations
    }
    pub fn world_bytes(&self) -> &[u8] {
        self.world
    }
    pub fn world_digest(&self) -> &str {
        &self.world_digest
    }
    pub fn total_artifact_bytes(&self) -> usize {
        self.total_artifact_bytes
    }
    pub fn steps(&self) -> impl ExactSizeIterator<Item = (&Obligation, &PreviewStep<'a>)> {
        self.obligations.obligations().iter().zip(&self.steps)
    }
    pub fn step(&self, id: &str) -> Option<(&Obligation, &PreviewStep<'a>)> {
        let targets = self.obligations.obligations();
        let index = targets.binary_search_by(|o| o.id().cmp(id)).ok()?;
        Some((&targets[index], &self.steps[index]))
    }
    pub fn pending_targets(&self) -> impl Iterator<Item = (&Obligation, &PendingTarget<'a>)> {
        self.steps().filter_map(|(target, step)| match step {
            PreviewStep::Solve(pending) => Some((target, pending.as_ref())),
            _ => None,
        })
    }
}

fn same_structure(local: &PreviewStep<'_>, planned: &VerificationStep) -> bool {
    match (local, planned) {
        // 两份规范 IR 已在进入逐项核对前比较。
        (PreviewStep::IrStructure, VerificationStep::IrStructure) => true,
        (PreviewStep::EmptyEffects(a), VerificationStep::EmptyEffects(b)) => {
            a.canonical_bytes() == b.canonical_bytes()
        }
        (PreviewStep::FieldOrigin(a), VerificationStep::FieldOrigin(b)) => {
            a.canonical_bytes() == b.canonical_bytes()
        }
        _ => false,
    }
}

/// 直接使用规范 IR 和输入。可附加同一候选的不可变计划，逐项核对后借用其请求。
/// 整批失败时保留错误阶段和适用的目标 ID，不返回部分预览。
pub fn preview_verification<'a>(
    ir: &[u8],
    world: &'a [u8],
    generator: &GeneratorIdentity,
    plan: Option<&'a VerificationPlan>,
    limits: PreviewLimits,
) -> Result<VerificationPreview<'a>, PreviewError> {
    preview_with(ir, world, generator, plan, limits, diagnose_target)
}

// 两条路径共用计划核对、逐目标顺序和整批计费。可为本次调用传入复核任务。
pub(crate) fn preview_with<'a>(
    ir: &[u8],
    world: &'a [u8],
    generator: &GeneratorIdentity,
    plan: Option<&'a VerificationPlan>,
    limits: PreviewLimits,
    mut diagnose: impl FnMut(
        ReplayProfile,
        ReplayInput<'_>,
        ReplayLimits,
    ) -> Result<DiagnosedReplay, ReplayError>,
) -> Result<VerificationPreview<'a>, PreviewError> {
    let mut remaining = limits.max_total_artifact_bytes;
    let (document, obligations) = read_targets(ir, limits.obligations, &mut remaining)?;
    let targets = obligations.obligations();
    if let Some(plan) = plan {
        if plan.document().canonical_bytes() != ir
            || plan.obligations().canonical_bytes() != obligations.canonical_bytes()
        {
            return Err(PreviewError::PlanBindingMismatch);
        }
        // steps() 使用 zip，须先核对实际材料数量，防止多出的末项被截断。
        if plan.steps.len() != targets.len() {
            return Err(PreviewError::StepCount {
                expected: targets.len(),
                actual: plan.steps.len(),
            });
        }
    }
    if world.len() > limits.replay.world_bytes {
        return Err(PreviewError::WorldLimit {
            actual: world.len(),
            limit: limits.replay.world_bytes,
        });
    }
    charge(&mut remaining, world, None)?;
    let mut steps = Vec::with_capacity(targets.len());
    for (index, target) in targets.iter().enumerate() {
        let id = target.id();
        let planned = plan.map(|p| &p.steps[index]);
        let mismatch = || PreviewError::StepMismatch {
            index,
            obligation: id.to_owned(),
        };
        if let Some(step) = structural_step(
            &document,
            &obligations,
            target,
            generator,
            limits.effects,
            limits.origins,
            &mut remaining,
        )? {
            if planned.is_some_and(|p| !same_structure(&step, p)) {
                return Err(mismatch());
            }
            steps.push(step);
            continue;
        }
        let request = match planned {
            None => None,
            Some(VerificationStep::Solve(request)) => {
                let binding = request.query().binding();
                if request.profile() != SolverProfile::Cvc5Query0_3ModelV0_1
                    || binding.encoding_profile() != QueryProfile::MapFilterV0_5.as_str()
                    || binding.generator() != generator
                    || !binding.matches_target(&document, &obligations, id)
                {
                    return Err(mismatch());
                }
                Some(request.as_ref())
            }
            Some(_) => return Err(mismatch()),
        };
        let replay = diagnose(
            ReplayProfile::MapFilterV0_1,
            ReplayInput {
                document: &document,
                obligations: &obligations,
                obligation_id: id,
                generator,
                world: ReplayWorldInput::Provided(world),
            },
            limits.replay,
        )
        .map_err(|source| PreviewError::Replay {
            obligation: id.to_owned(),
            source,
        })?;
        charge(
            &mut remaining,
            replay.observation.canonical_bytes(),
            Some(id),
        )?;
        steps.push(PreviewStep::Solve(Box::new(PendingTarget {
            replay,
            request,
        })));
    }
    Ok(VerificationPreview {
        document,
        obligations,
        world,
        world_digest: raw_digest(world),
        generator: generator.clone(),
        ir_limits: limits.obligations.ir_json,
        replay_limits: limits.replay,
        steps,
        total_artifact_bytes: limits.max_total_artifact_bytes - remaining,
    })
}

impl fmt::Display for VerificationPreview<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pending = self.pending_targets().count();
        let count = self.steps.len();
        writeln!(
            f,
            "IR {}，输入 {}",
            self.document.document_id(),
            self.world_digest
        )?;
        writeln!(
            f,
            "{count} 项义务，{} 项结构材料，{pending} 项缺少实际后端结果",
            count - pending
        )?;
        if pending == 0 {
            writeln!(f, "仅有结构材料，未执行具体输入重放")?;
        }
        for (target, step) in self.steps() {
            self.write_step(f, target, step)?;
        }
        Ok(())
    }
}

pub(super) fn observation_description(outcome: ReplayOutcome) -> &'static str {
    match outcome {
        ReplayOutcome::InputRejected => "输入被拒绝",
        ReplayOutcome::PreRejected => "输入未通过前置条件检查",
        ReplayOutcome::TargetNotViolated => "本次输入未违反目标",
        ReplayOutcome::TargetViolated => "本次输入违反目标",
    }
}

impl VerificationPreview<'_> {
    pub(super) fn write_step(
        &self,
        f: &mut impl fmt::Write,
        target: &Obligation,
        step: &PreviewStep<'_>,
    ) -> fmt::Result {
        write!(f, "{} {}  ", target.id(), target.kind().as_str())?;
        match step {
            PreviewStep::IrStructure => writeln!(f, "规范 IR {}", self.obligations.ir_artifact())?,
            PreviewStep::EmptyEffects(record) => {
                writeln!(f, "空效果推导 {}", record.artifact_digest())?
            }
            PreviewStep::FieldOrigin(record) => {
                writeln!(f, "字段来源推导 {}", record.artifact_digest())?
            }
            PreviewStep::Solve(pending) => {
                let replay = &pending.replay;
                let outcome = observation_description(replay.observation.outcome());
                write!(f, "{outcome}，缺少实际后端结果")?;
                if let Some(request) = pending.request {
                    write!(f, "，已有请求 {}", request.artifact_digest())?;
                }
                writeln!(f)?;
                match &replay.diagnosis {
                    RowDiagnosis::Explained(row) => writeln!(f, "{row}")?,
                    RowDiagnosis::Unavailable => writeln!(f, "保证为假，无法定位到具体行")?,
                    RowDiagnosis::NotApplicable => {}
                }
            }
        }
        Ok(())
    }
}

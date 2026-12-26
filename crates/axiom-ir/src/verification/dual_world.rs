//! 双世界与混合目标本机验证预览：统一承接 P1/P2/P3-E/P3-F、单世界 P4-B（可选叠加
//! query v0.5 / P4-A v0.2 请求）与 ADR 0037 双世界 `noninterference` 重放。
//! 保持原有单世界 `plan_compact_verification` / `preview_verification` / `build_offline_batch`
//! 失败关闭边界完全不变；本预览不执行 solver，不填充 Evidence 五态，不宣称普遍非干扰。
use super::*;
use crate::{
    obligations::raw_digest,
    replay::{
        DiagnosedReplay, NoninterferenceReplayInput, NoninterferenceReplayObservation,
        NoninterferenceReplayOutcome, NoninterferenceReplayProfile, ReplayError, ReplayInput,
        ReplayLimits, ReplayProfile, ReplayWorldInput, diagnose_target, replay_noninterference,
    },
};

#[derive(Clone, Copy, Debug)]
pub struct DualWorldPreviewLimits {
    pub obligations: ObligationLimits,
    pub effects: EffectLimits,
    pub origins: OriginLimits,
    /// 每次单世界或双世界重放各用一份。
    pub replay: ReplayLimits,
    /// 仅在调用方传入 `Some(tool)` 请求单世界 query v0.5 / P4-A v0.2 计划时生效。
    pub solver: SolverLimits,
    pub compact: CompactQueryLimits,
    /// 累计 IR、P2、左右输入世界、全部结构推导、全部重放观察及可选的单世界请求制品字节。
    pub max_total_artifact_bytes: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DualWorldPreviewError {
    Preparation(PlanError),
    WorldLimit {
        side: &'static str,
        actual: usize,
        limit: usize,
    },
    Replay {
        obligation: String,
        side: &'static str,
        source: ReplayError,
    },
    NoninterferenceReplay {
        obligation: String,
        source: ReplayError,
    },
}

impl From<PlanError> for DualWorldPreviewError {
    fn from(e: PlanError) -> Self {
        Self::Preparation(e)
    }
}

impl fmt::Display for DualWorldPreviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "dual-world verification preview: {self:?}")
    }
}

impl std::error::Error for DualWorldPreviewError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Preparation(e) => Some(e),
            Self::Replay { source, .. } | Self::NoninterferenceReplay { source, .. } => {
                Some(source)
            }
            Self::WorldLimit { .. } => None,
        }
    }
}

/// 单世界动态目标在左右两世界上的本机重放与可选的 query v0.5 / P4-A v0.2 请求。
pub struct SingleWorldDualCheck {
    pub left_replay: DiagnosedReplay,
    pub right_replay: DiagnosedReplay,
    pub request: Option<SolverRequest>,
}

/// 双世界非干扰目标的有限输入对重放结果；当前无双世界 P3 SMT 请求。
pub struct NoninterferenceCheck {
    pub replay: NoninterferenceReplayObservation,
}

/// 按 P2 义务全集顺序逐项对应，绝不静默跳过不支持目标或伪造占位请求。
pub enum DualWorldStep {
    IrStructure,
    EmptyEffects(EffectDerivation),
    FieldOrigin(OriginDerivation),
    SingleWorld(Box<SingleWorldDualCheck>),
    Noninterference(Box<NoninterferenceCheck>),
}

pub struct DualWorldVerificationPreview<'a> {
    document: CanonicalDocument,
    obligations: ObligationSet,
    world_left: &'a [u8],
    world_right: &'a [u8],
    left_world_digest: String,
    right_world_digest: String,
    steps: Vec<DualWorldStep>,
    total_artifact_bytes: usize,
}

impl<'a> DualWorldVerificationPreview<'a> {
    pub fn document(&self) -> &CanonicalDocument {
        &self.document
    }
    pub fn obligations(&self) -> &ObligationSet {
        &self.obligations
    }
    pub fn world_left(&self) -> &[u8] {
        self.world_left
    }
    pub fn world_right(&self) -> &[u8] {
        self.world_right
    }
    pub fn left_world_digest(&self) -> &str {
        &self.left_world_digest
    }
    pub fn right_world_digest(&self) -> &str {
        &self.right_world_digest
    }
    pub fn total_artifact_bytes(&self) -> usize {
        self.total_artifact_bytes
    }
    pub fn steps(&self) -> impl ExactSizeIterator<Item = (&Obligation, &DualWorldStep)> {
        self.obligations.obligations().iter().zip(&self.steps)
    }
    pub fn step(&self, id: &str) -> Option<(&Obligation, &DualWorldStep)> {
        let targets = self.obligations.obligations();
        let index = targets.binary_search_by(|o| o.id().cmp(id)).ok()?;
        Some((&targets[index], &self.steps[index]))
    }
    pub fn single_world_requests(&self) -> impl Iterator<Item = &SolverRequest> {
        self.steps.iter().filter_map(|step| match step {
            DualWorldStep::SingleWorld(check) => check.request.as_ref(),
            _ => None,
        })
    }
    pub fn noninterference_checks(
        &self,
    ) -> impl Iterator<Item = (&Obligation, &NoninterferenceCheck)> {
        self.steps().filter_map(|(target, step)| match step {
            DualWorldStep::Noninterference(check) => Some((target, check.as_ref())),
            _ => None,
        })
    }
}

/// 对规范 IR 与一对输入世界执行覆盖全部 P2 义务的失败关闭本机预览。
/// 当传入 `tool: Some(tool)` 时，会为所有单世界动态义务按 `QueryProfile::MapFilterV0_5` 与
/// `SolverProfile::Cvc5Query0_3ModelV0_1` 生成精确请求，而将 `noninterference` 义务显式保留为
/// 仅双世界重放（无 P3 双世界 SMT 请求）；遇到未支持节点或预算耗尽时整批失败。
pub fn preview_dual_world_verification<'a>(
    ir: &[u8],
    world_left: &'a [u8],
    world_right: &'a [u8],
    replay_profile: ReplayProfile,
    generator: &GeneratorIdentity,
    tool: Option<&SolverToolIdentity>,
    limits: DualWorldPreviewLimits,
) -> Result<DualWorldVerificationPreview<'a>, DualWorldPreviewError> {
    let mut remaining = limits.max_total_artifact_bytes;
    let (document, obligations) = read_targets(ir, limits.obligations, &mut remaining)?;
    if world_left.len() > limits.replay.world_bytes {
        return Err(DualWorldPreviewError::WorldLimit {
            side: "left",
            actual: world_left.len(),
            limit: limits.replay.world_bytes,
        });
    }
    if world_right.len() > limits.replay.world_bytes {
        return Err(DualWorldPreviewError::WorldLimit {
            side: "right",
            actual: world_right.len(),
            limit: limits.replay.world_bytes,
        });
    }
    charge(&mut remaining, world_left, None)?;
    charge(&mut remaining, world_right, None)?;

    let targets = obligations.obligations();
    let mut steps = Vec::with_capacity(targets.len());
    for target in targets {
        let id = target.id();
        if let Some(step) = structural_step::<()>(
            &document,
            &obligations,
            target,
            generator,
            limits.effects,
            limits.origins,
            &mut remaining,
        )? {
            let mapped = match step {
                VerificationStep::IrStructure => DualWorldStep::IrStructure,
                VerificationStep::EmptyEffects(d) => DualWorldStep::EmptyEffects(d),
                VerificationStep::FieldOrigin(d) => DualWorldStep::FieldOrigin(d),
                VerificationStep::Solve(()) => unreachable!("structural step never Solve"),
            };
            steps.push(mapped);
            continue;
        }

        if target.kind() == ObligationKind::Noninterference {
            let replay = replay_noninterference(
                NoninterferenceReplayProfile::PairV0_1,
                NoninterferenceReplayInput {
                    document: &document,
                    obligations: &obligations,
                    obligation_id: id,
                    generator,
                    world_left,
                    world_right,
                },
                limits.replay,
            )
            .map_err(|source| DualWorldPreviewError::NoninterferenceReplay {
                obligation: id.to_owned(),
                source,
            })?;
            charge(&mut remaining, replay.canonical_bytes(), Some(id))?;
            steps.push(DualWorldStep::Noninterference(Box::new(
                NoninterferenceCheck { replay },
            )));
            continue;
        }

        let (left_replay, right_replay) = replay_sides(
            replay_profile,
            ReplayInput {
                document: &document,
                obligations: &obligations,
                obligation_id: id,
                generator,
                world: ReplayWorldInput::Provided(world_left),
            },
            world_right,
            limits.replay,
            &mut remaining,
        )?;

        let request = if let Some(tool) = tool {
            let query_profile = QueryProfile::MapFilterV0_5;
            let query = encode_query(
                query_profile,
                &document,
                &obligations,
                id,
                generator,
                limits.solver.query.with_compact(limits.compact),
            )
            .map_err(|source| {
                DualWorldPreviewError::Preparation(PlanError::Query {
                    obligation: id.to_owned(),
                    source,
                })
            })?;
            charge(&mut remaining, query.bytes(), Some(id))?;
            let request = plan_solver_request(
                SolverProfile::Cvc5Query0_3ModelV0_1,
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
            .map_err(|source| {
                DualWorldPreviewError::Preparation(PlanError::Request {
                    obligation: id.to_owned(),
                    source,
                })
            })?;
            for bytes in [
                request.canonical_bytes(),
                request.symbol_bytes(),
                request.layout_bytes(),
            ] {
                charge(&mut remaining, bytes, Some(id))?;
            }
            Some(request)
        } else {
            None
        };

        steps.push(DualWorldStep::SingleWorld(Box::new(SingleWorldDualCheck {
            left_replay,
            right_replay,
            request,
        })));
    }

    Ok(DualWorldVerificationPreview {
        document,
        obligations,
        world_left,
        world_right,
        left_world_digest: raw_digest(world_left),
        right_world_digest: raw_digest(world_right),
        steps,
        total_artifact_bytes: limits.max_total_artifact_bytes - remaining,
    })
}

// 整份预览和指定非干扰目标的本机说明使用相同的左右顺序、单侧预算与累计计费。
pub(super) fn replay_sides(
    profile: ReplayProfile,
    left: ReplayInput<'_>,
    world_right: &[u8],
    limits: ReplayLimits,
    remaining: &mut usize,
) -> Result<(DiagnosedReplay, DiagnosedReplay), DualWorldPreviewError> {
    let id = left.obligation_id;
    let mut run = |side, input| {
        let replay = diagnose_target(profile, input, limits).map_err(|source| {
            DualWorldPreviewError::Replay {
                obligation: id.to_owned(),
                side,
                source,
            }
        })?;
        charge(remaining, replay.observation.canonical_bytes(), Some(id))?;
        Ok::<_, DualWorldPreviewError>(replay)
    };
    let right = ReplayInput {
        world: ReplayWorldInput::Provided(world_right),
        ..left
    };
    Ok((run("left", left)?, run("right", right)?))
}

impl fmt::Display for DualWorldVerificationPreview<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut structural = 0usize;
        let mut single_world = 0usize;
        let mut requests = 0usize;
        let mut noninterference = 0usize;
        for (_, step) in self.steps() {
            match step {
                DualWorldStep::IrStructure
                | DualWorldStep::EmptyEffects(_)
                | DualWorldStep::FieldOrigin(_) => structural += 1,
                DualWorldStep::SingleWorld(c) => {
                    single_world += 1;
                    if c.request.is_some() {
                        requests += 1;
                    }
                }
                DualWorldStep::Noninterference(_) => noninterference += 1,
            }
        }
        writeln!(
            f,
            "IR {}，左输入 {}，右输入 {}",
            self.document.document_id(),
            self.left_world_digest,
            self.right_world_digest
        )?;
        writeln!(
            f,
            "{} 项义务：{structural} 项结构材料，{single_world} 项单世界动态目标（已准备 {requests} 份 query v0.5 请求，缺少实际后端结果），{noninterference} 项双世界 noninterference 目标（仅有限输入对重放，缺少双世界 P3 SMT 编码与实际后端结果）",
            self.steps.len()
        )?;
        for (target, step) in self.steps() {
            match step {
                DualWorldStep::IrStructure => {
                    writeln!(f, "- [ir-structure] {}（规范文档已重建）", target.id())?
                }
                DualWorldStep::EmptyEffects(d) => writeln!(
                    f,
                    "- [effect-empty] {}（结构推导 {}）",
                    target.id(),
                    d.artifact_digest()
                )?,
                DualWorldStep::FieldOrigin(d) => writeln!(
                    f,
                    "- [field-origin] {}（结构推导 {}）",
                    target.id(),
                    d.artifact_digest()
                )?,
                DualWorldStep::SingleWorld(c) => writeln!(
                    f,
                    "- [{}] {}（左 {:?} / 右 {:?}，query v0.5 请求：{}）",
                    target.kind().as_str(),
                    target.id(),
                    c.left_replay.observation.outcome(),
                    c.right_replay.observation.outcome(),
                    c.request.as_ref().map_or("未规划", |r| r.artifact_digest())
                )?,
                DualWorldStep::Noninterference(c) => {
                    let status = match c.replay.outcome() {
                        NoninterferenceReplayOutcome::TargetViolated => "双世界违例",
                        NoninterferenceReplayOutcome::TargetNotViolated => {
                            "当前输入对未违例（非普遍证明）"
                        }
                        NoninterferenceReplayOutcome::PairNotPublicEquivalent => {
                            "输入对不满足公开等价"
                        }
                        NoninterferenceReplayOutcome::InputRejected => "输入拒绝",
                        NoninterferenceReplayOutcome::PreRejected => "前提拒绝",
                    };
                    writeln!(
                        f,
                        "- [noninterference] {}（{status}，观察 {}，无 P3 双世界请求）",
                        target.id(),
                        c.replay.artifact_digest()
                    )?;
                }
            }
        }
        Ok(())
    }
}

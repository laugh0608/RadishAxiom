//! 仅对可定位到具体行的保证违例做一次确定性删行。保留原件，不声明最小性。
use super::{
    Budget, DiagnosedReplay, Json, NoninterferenceReplayInput, NoninterferenceReplayObservation,
    NoninterferenceReplayOutcome, NoninterferenceReplayProfile, ReplayError, ReplayInput,
    ReplayLimits, ReplayProfile, ReplayResource as R, ReplayStage, ReplayWorldInput, RowDiagnosis,
    diagnose_target, replay_noninterference,
};
use std::fmt;

#[derive(Clone, Copy, Debug)]
pub struct ReductionLimits {
    /// 原重放、每次候选重放各用一份。解析与构造全部候选合用另一份。
    pub replay: ReplayLimits,
    /// 仅计删行尝试，包含未保留的候选。
    pub max_attempts: usize,
    /// 所有删行候选的规范 world 字节之和。
    pub max_candidate_bytes: usize,
}

pub struct WitnessReduction<'a> {
    pub original_input: ReplayInput<'a>,
    pub original: DiagnosedReplay,
    /// 原诊断不适用、无法定位或没有可删行时为 None。
    pub reduced: Option<ReducedWitness>,
    pub attempts: usize,
    pub candidate_bytes: usize,
}

pub struct ReducedWitness {
    pub world: Vec<u8>,
    pub replay: DiagnosedReplay,
    pub removed_rows: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReductionError {
    Original(ReplayError),
    Preparation(ReplayError),
    AttemptLimit { completed: usize },
    CandidateBytesLimit { attempt: usize },
    Candidate { attempt: usize, source: ReplayError },
}

impl fmt::Display for ReductionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "witness reduction: {self:?}")
    }
}
impl std::error::Error for ReductionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Original(e) | Self::Preparation(e) | Self::Candidate { source: e, .. } => Some(e),
            Self::AttemptLimit { .. } | Self::CandidateBytesLimit { .. } => None,
        }
    }
}

impl WitnessReduction<'_> {
    fn encode_candidate(
        &mut self,
        world: &Json,
        root: usize,
        b: &mut Budget,
        max_bytes: usize,
    ) -> Result<Vec<u8>, ReductionError> {
        let prepare = ReductionError::Preparation;
        let tape = world.tape(root, b).map_err(prepare)?;
        // 长度预检与写入各遍历一次，分配正文前先核对累计字节。
        b.charge(R::EvaluationSteps, tape.len()).map_err(prepare)?;
        let length = world.tape_length(&tape).map_err(prepare)?;
        self.candidate_bytes = self
            .candidate_bytes
            .checked_add(length)
            .filter(|&n| n <= max_bytes)
            .ok_or(ReductionError::CandidateBytesLimit {
                attempt: self.attempts,
            })?;
        b.charge(R::EvaluationSteps, tape.len()).map_err(prepare)?;
        Ok(world.encode_tape(&tape, length))
    }
}

/// 按原 world 的接口序和主键序各尝试一次。只有完整逐行诊断相同才保留删除。
/// 所有候选均为直接输入，不能借用原模型的来源。任何超限或重放错误均无部分结果。
pub fn reduce_witness(
    profile: ReplayProfile,
    input: ReplayInput<'_>,
    limits: ReductionLimits,
) -> Result<WitnessReduction<'_>, ReductionError> {
    let original =
        diagnose_target(profile, input, limits.replay).map_err(ReductionError::Original)?;
    let mut result = WitnessReduction {
        original_input: input,
        original,
        reduced: None,
        attempts: 0,
        candidate_bytes: 0,
    };
    if !matches!(result.original.diagnosis, RowDiagnosis::Explained(_)) {
        return Ok(result);
    }

    // 先由原入口严格核对来源和整个 world，之后只编辑私有平坦索引中的 rows。
    let bytes = match input.world {
        ReplayWorldInput::Provided(bytes) => bytes,
        ReplayWorldInput::ModelCandidate { candidate, .. } => candidate.world_bytes(),
    };
    let mut b = Budget::new(limits.replay);
    b.stage = ReplayStage::Reduction;
    let prepare = ReductionError::Preparation;
    b.observe(R::WorldBytes, bytes.len()).map_err(prepare)?;
    let (mut world, root) = Json::parse(bytes, &mut b).map_err(prepare)?;
    for i in 0..world.array(root).map_err(prepare)?.len() {
        b.step().map_err(prepare)?;
        let table = world.array(root).map_err(prepare)?[i];
        let rows = world.get(table, "rows").map_err(prepare)?;
        let count = world.array(rows).map_err(prepare)?.len();
        b.charge(R::Rows, count).map_err(prepare)?;
        let mut index = 0;
        for _ in 0..count {
            if result.attempts == limits.max_attempts {
                return Err(ReductionError::AttemptLimit {
                    completed: result.attempts,
                });
            }
            result.attempts += 1;
            let attempt = result.attempts;
            let ids = world.array_mut(rows).map_err(prepare)?;
            b.charge(R::EvaluationSteps, ids.len() - index)
                .map_err(prepare)?;
            let removed = ids.remove(index);
            let candidate =
                result.encode_candidate(&world, root, &mut b, limits.max_candidate_bytes)?;
            let replay = diagnose_target(
                profile,
                ReplayInput {
                    world: ReplayWorldInput::Provided(&candidate),
                    ..input
                },
                limits.replay,
            )
            .map_err(|source| ReductionError::Candidate { attempt, source })?;

            // 与最初的失败比较，不能逐步漂移到另一订单、分支、金额或求值故障。
            if replay.diagnosis == result.original.diagnosis {
                let removed_rows = result.reduced.as_ref().map_or(1, |w| w.removed_rows + 1);
                result.reduced = Some(ReducedWitness {
                    world: candidate,
                    replay,
                    removed_rows,
                });
            } else {
                let ids = world.array_mut(rows).map_err(prepare)?;
                b.charge(R::EvaluationSteps, ids.len() - index)
                    .map_err(prepare)?;
                ids.insert(index, removed);
                index += 1;
            }
        }
    }
    Ok(result)
}

pub struct NoninterferenceWitnessReduction<'a> {
    pub original_input: NoninterferenceReplayInput<'a>,
    pub original: NoninterferenceReplayObservation,
    /// 原结果不是 TargetViolated 或没有可删行对时为 None。
    pub reduced: Option<ReducedNoninterferenceWitness>,
    pub attempts: usize,
    pub candidate_bytes: usize,
}

pub struct ReducedNoninterferenceWitness {
    pub world_left: Vec<u8>,
    pub world_right: Vec<u8>,
    pub observation: NoninterferenceReplayObservation,
    pub removed_row_pairs: usize,
}

impl NoninterferenceWitnessReduction<'_> {
    fn encode_candidate(
        &mut self,
        world: &Json,
        root: usize,
        b: &mut Budget,
        max_bytes: usize,
    ) -> Result<Vec<u8>, ReductionError> {
        let prepare = ReductionError::Preparation;
        let tape = world.tape(root, b).map_err(prepare)?;
        b.charge(R::EvaluationSteps, tape.len()).map_err(prepare)?;
        let length = world.tape_length(&tape).map_err(prepare)?;
        self.candidate_bytes = self
            .candidate_bytes
            .checked_add(length)
            .filter(|&n| n <= max_bytes)
            .ok_or(ReductionError::CandidateBytesLimit {
                attempt: self.attempts,
            })?;
        b.charge(R::EvaluationSteps, tape.len()).map_err(prepare)?;
        Ok(world.encode_tape(&tape, length))
    }
}

/// 针对双世界 `noninterference` 违例，按接口序和规范主键序同步尝试删除左右对应行对。
/// 仅当删行后的重放严格保持同一规范 `result_bytes()`（同违例原因、定位与脱敏形态）时保留删除。
/// 保留原件，不声明最小性，不回显任何敏感原文；超限或错误均无部分结果。
pub fn reduce_noninterference_witness(
    profile: NoninterferenceReplayProfile,
    input: NoninterferenceReplayInput<'_>,
    limits: ReductionLimits,
) -> Result<NoninterferenceWitnessReduction<'_>, ReductionError> {
    let original =
        replay_noninterference(profile, input, limits.replay).map_err(ReductionError::Original)?;
    let mut result = NoninterferenceWitnessReduction {
        original_input: input,
        original,
        reduced: None,
        attempts: 0,
        candidate_bytes: 0,
    };
    if result.original.outcome() != NoninterferenceReplayOutcome::TargetViolated {
        return Ok(result);
    }

    let mut b = Budget::new(limits.replay);
    b.stage = ReplayStage::Reduction;
    let prepare = ReductionError::Preparation;
    b.charge(R::WorldBytes, input.world_left.len())
        .map_err(prepare)?;
    b.charge(R::WorldBytes, input.world_right.len())
        .map_err(prepare)?;
    let (mut left_world, left_root) = Json::parse(input.world_left, &mut b).map_err(prepare)?;
    let (mut right_world, right_root) = Json::parse(input.world_right, &mut b).map_err(prepare)?;
    let table_count = left_world.array(left_root).map_err(prepare)?.len();
    if right_world.array(right_root).map_err(prepare)?.len() != table_count {
        return Err(prepare(ReplayError::Internal("pair table count")));
    }

    for i in 0..table_count {
        b.step().map_err(prepare)?;
        let left_table = left_world.array(left_root).map_err(prepare)?[i];
        let right_table = right_world.array(right_root).map_err(prepare)?[i];
        let left_rows = left_world.get(left_table, "rows").map_err(prepare)?;
        let right_rows = right_world.get(right_table, "rows").map_err(prepare)?;
        let count = left_world.array(left_rows).map_err(prepare)?.len();
        if right_world.array(right_rows).map_err(prepare)?.len() != count {
            return Err(prepare(ReplayError::Internal("pair row count")));
        }
        b.charge(
            R::Rows,
            count
                .checked_mul(2)
                .ok_or_else(|| prepare(b.error(R::Rows)))?,
        )
        .map_err(prepare)?;
        let mut index = 0;
        for _ in 0..count {
            if result.attempts == limits.max_attempts {
                return Err(ReductionError::AttemptLimit {
                    completed: result.attempts,
                });
            }
            result.attempts += 1;
            let attempt = result.attempts;

            let left_ids = left_world.array_mut(left_rows).map_err(prepare)?;
            b.charge(R::EvaluationSteps, left_ids.len() - index)
                .map_err(prepare)?;
            let removed_left = left_ids.remove(index);

            let right_ids = right_world.array_mut(right_rows).map_err(prepare)?;
            b.charge(R::EvaluationSteps, right_ids.len() - index)
                .map_err(prepare)?;
            let removed_right = right_ids.remove(index);

            let cand_left = result.encode_candidate(
                &left_world,
                left_root,
                &mut b,
                limits.max_candidate_bytes,
            )?;
            let cand_right = result.encode_candidate(
                &right_world,
                right_root,
                &mut b,
                limits.max_candidate_bytes,
            )?;

            let obs = replay_noninterference(
                profile,
                NoninterferenceReplayInput {
                    world_left: &cand_left,
                    world_right: &cand_right,
                    ..input
                },
                limits.replay,
            )
            .map_err(|source| ReductionError::Candidate { attempt, source })?;

            if obs.outcome() == NoninterferenceReplayOutcome::TargetViolated
                && obs.result_bytes() == result.original.result_bytes()
            {
                let removed_row_pairs = result
                    .reduced
                    .as_ref()
                    .map_or(1, |w| w.removed_row_pairs + 1);
                result.reduced = Some(ReducedNoninterferenceWitness {
                    world_left: cand_left,
                    world_right: cand_right,
                    observation: obs,
                    removed_row_pairs,
                });
            } else {
                let left_ids = left_world.array_mut(left_rows).map_err(prepare)?;
                b.charge(R::EvaluationSteps, left_ids.len() - index)
                    .map_err(prepare)?;
                left_ids.insert(index, removed_left);

                let right_ids = right_world.array_mut(right_rows).map_err(prepare)?;
                b.charge(R::EvaluationSteps, right_ids.len() - index)
                    .map_err(prepare)?;
                right_ids.insert(index, removed_right);
                index += 1;
            }
        }
    }
    Ok(result)
}

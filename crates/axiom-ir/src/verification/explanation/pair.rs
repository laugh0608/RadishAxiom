//! 按指定非干扰目标审阅一对直接输入。终端只拿到固定分类、方向、计数和摘要。
use super::*;
use crate::{
    obligations::raw_digest,
    replay::{
        NoninterferenceReplayInput, NoninterferenceReplayObservation,
        NoninterferenceReplayOutcome as Outcome, NoninterferenceReplayProfile, PairSummary,
        ReductionLimits, ReplayInput, ReplayOutcome, ReplayProfile, ReplayWorldInput,
        check_noninterference_replay, reduce_noninterference_witness, replay_noninterference,
    },
};

/// 先执行所选双世界目标。仅对公开等价的合格输入另列各单世界目标在左右两侧的观察。
/// 不生成单世界请求，不执行其他双世界目标，不把结构义务计作具体观察。
pub fn explain_pair_replay(
    profile: NoninterferenceReplayProfile,
    input: NoninterferenceReplayInput<'_>,
    limits: ReductionLimits,
    reduce: bool,
    max_total_artifact_bytes: usize,
    max_output_bytes: usize,
) -> Result<String, ExplanationError> {
    let id = input.obligation_id;
    if !input
        .obligations
        .obligations()
        .iter()
        .any(|item| item.id() == id)
    {
        return Err(ExplanationError::Binding(
            "目标不属于本候选，请使用清单中的完整义务 ID",
        ));
    }
    let mut remaining = max_total_artifact_bytes;
    let account = |remaining: &mut usize, bytes: &[u8]| {
        charge(remaining, bytes, Some(id)).map_err(|e| ExplanationError::DualWorld(e.into()))
    };
    for bytes in [
        input.document.canonical_bytes(),
        input.obligations.canonical_bytes(),
        input.world_left,
        input.world_right,
    ] {
        account(&mut remaining, bytes)?;
    }
    let fail = |source| ExplanationError::Replay {
        obligation: id.to_owned(),
        source,
    };
    let (original, reduction) = if reduce {
        let pass = reduce_noninterference_witness(profile, input, limits).map_err(|source| {
            ExplanationError::Reduction {
                obligation: id.to_owned(),
                source,
            }
        })?;
        (
            pass.original,
            Some((pass.reduced, pass.attempts, pass.candidate_bytes)),
        )
    } else {
        (
            replay_noninterference(profile, input, limits.replay).map_err(fail)?,
            None,
        )
    };
    account(&mut remaining, original.canonical_bytes())?;
    let mut out = Report {
        body: String::new(),
        limit: max_output_bytes,
    };
    writeln!(
        out,
        "P4-B {} · 生成器声明 {}",
        profile.as_str(),
        input.generator.source_digest()
    )?;
    writeln!(out, "左输入摘要  {}", raw_digest(input.world_left))?;
    writeln!(out, "右输入摘要  {}", raw_digest(input.world_right))?;
    writeln!(out, "双世界观察摘要  {}", original.artifact_digest())?;
    writeln!(
        out,
        "仅限本次输入对。未执行求解器，缺少双世界查询和实际后端结果，未做独立复核。"
    )?;
    describe_pair(&mut out, &original)?;
    if let Some((reduced, attempts, candidate_bytes)) = reduction {
        if let Some(smaller) = reduced {
            let reduced_input = NoninterferenceReplayInput {
                world_left: &smaller.world_left,
                world_right: &smaller.world_right,
                ..input
            };
            for bytes in [
                reduced_input.world_left,
                reduced_input.world_right,
                smaller.observation.canonical_bytes(),
            ] {
                account(&mut remaining, bytes)?;
            }
            let checked = check_noninterference_replay(
                smaller.observation.canonical_bytes(),
                profile,
                reduced_input,
                limits.replay,
            )
            .map_err(fail)?;
            if checked.outcome() != Outcome::TargetViolated
                || checked.result_bytes() != original.result_bytes()
            {
                return Err(ExplanationError::Binding("缩减后双世界违例与原观察不一致"));
            }
            writeln!(
                out,
                "同步删除 {} 对行，同一目标复核一致。未判定全局最小。",
                smaller.removed_row_pairs
            )?;
            writeln!(
                out,
                "缩减左输入摘要  {}",
                raw_digest(reduced_input.world_left)
            )?;
            writeln!(
                out,
                "缩减右输入摘要  {}",
                raw_digest(reduced_input.world_right)
            )?;
            writeln!(out, "缩减双世界观察摘要  {}", checked.artifact_digest())?;
        } else if original.outcome() == Outcome::TargetViolated {
            writeln!(out, "本轮无可删行对，保留原输入对。")?;
        } else {
            writeln!(out, "缩减不适用，未取得双世界违例。")?;
        }
        writeln!(
            out,
            "同步删行尝试 {attempts} 次，左右候选共 {candidate_bytes} 字节。"
        )?;
    }
    if matches!(
        original.outcome(),
        Outcome::TargetViolated | Outcome::TargetNotViolated
    ) {
        write_single_worlds(&mut out, input, limits, &mut remaining)?;
    } else {
        writeln!(out, "未进入输出对照，未运行单世界目标。")?;
    }
    Ok(out.body)
}

fn describe_pair(out: &mut Report, observation: &NoninterferenceReplayObservation) -> fmt::Result {
    let kind = match observation.outcome() {
        Outcome::InputRejected => "input-rejected",
        Outcome::PreRejected => "pre-rejected",
        Outcome::PairNotPublicEquivalent => "pair-not-public-equivalent",
        Outcome::TargetViolated => "target-violated",
        Outcome::TargetNotViolated => "target-not-violated",
    };
    writeln!(out, "双世界结论  {kind}")?;
    match observation.summary {
        PairSummary::Rejected { side, reason } => {
            writeln!(out, "拒绝侧  {side}\n原因  {reason}")?;
            writeln!(out, "输入或前提未通过，尚未检查公开等价性。")
        }
        PairSummary::NotEquivalent { reason } => {
            writeln!(
                out,
                "原因  {reason}\n输入对不满足公开等价条件，无法判断非干扰。"
            )
        }
        PairSummary::Termination { left_ok, right_ok } => {
            writeln!(
                out,
                "原因  termination-mismatch\n公开等价，只有一侧求值成功。left_ok={left_ok} right_ok={right_ok}"
            )
        }
        PairSummary::Presence {
            left_present,
            right_present,
        } => {
            writeln!(
                out,
                "原因  row-presence-mismatch\n公开等价，输出行只在一侧出现。left_present={left_present} right_present={right_present}"
            )
        }
        PairSummary::Value { values_redacted } => {
            writeln!(
                out,
                "原因  field-value-mismatch\n公开等价，同键输出字段值不同。观察原件 values_redacted={values_redacted}，此处省略取值。"
            )
        }
        PairSummary::Compared {
            program_ok,
            changed_locations,
        } => {
            writeln!(
                out,
                "公开等价，敏感输入变化 {changed_locations} 处。program_ok={program_ok}"
            )?;
            if program_ok {
                writeln!(
                    out,
                    "本对受保护输出一致，未展示非干扰违例，不能推及其他输入。"
                )
            } else {
                writeln!(out, "两侧均求值失败，终止情况相同，没有可比较的成功输出。")
            }
        }
    }
}

fn write_single_worlds(
    out: &mut Report,
    pair: NoninterferenceReplayInput<'_>,
    limits: ReductionLimits,
    remaining: &mut usize,
) -> Result<(), ExplanationError> {
    let profile = ReplayProfile::MapFilterJoinGroupV0_3;
    writeln!(
        out,
        "原输入的左右单世界观察 · {} · 与非干扰分别判断",
        profile.as_str()
    )?;
    for item in pair.obligations.obligations() {
        match item.kind() {
            ObligationKind::IrStructure
            | ObligationKind::EffectEmpty
            | ObligationKind::FieldOrigin
            | ObligationKind::Noninterference => continue,
            ObligationKind::NumericRange
            | ObligationKind::Totality
            | ObligationKind::KeyCardinality
            | ObligationKind::RowCoverage
            | ObligationKind::GroupConservation
            | ObligationKind::ContractGuarantee => {}
        }
        let (left, right) = dual_world::replay_sides(
            profile,
            ReplayInput {
                document: pair.document,
                obligations: pair.obligations,
                obligation_id: item.id(),
                generator: pair.generator,
                world: ReplayWorldInput::Provided(pair.world_left),
            },
            pair.world_right,
            limits.replay,
            remaining,
        )
        .map_err(ExplanationError::DualWorld)?;
        let status = |outcome| match outcome {
            ReplayOutcome::InputRejected => "input-rejected",
            ReplayOutcome::PreRejected => "pre-rejected",
            ReplayOutcome::TargetViolated => "target-violated",
            ReplayOutcome::TargetNotViolated => "target-not-violated",
        };
        writeln!(
            out,
            "单世界 {} {}  左 {}  右 {}",
            item.kind().as_str(),
            item.id(),
            status(left.observation.outcome()),
            status(right.observation.outcome())
        )?;
        for (side, result) in [("左", left), ("右", right)] {
            if let Some(reason) = result.reason {
                writeln!(out, "  {side}侧依据 · {}", describe_reason(reason))?;
            }
        }
    }
    Ok(())
}

//! 单世界、单目标的本机说明。只消费 P4-B 的观察与诊断，不从候选名或期望文件推测结果。
use super::*;
use crate::{
    obligations::raw_digest,
    replay::{
        DiagnosedReplay, ReductionLimits, ReplayInput, ReplayOutcome, ReplayProfile,
        ReplayWorldInput, check_target_replay, diagnose_target, reduce_witness,
    },
};

/// 限直接输入。可选缩减在所有轮次共用删行和候选字节预算，保留原输入及其诊断。
/// 本机文本不充当规范观察原件、求解器结果或 Evidence。
pub fn explain_direct_replay(
    profile: ReplayProfile,
    input: ReplayInput<'_>,
    limits: ReductionLimits,
    reduce: bool,
    max_output_bytes: usize,
) -> Result<String, ExplanationError> {
    let ReplayWorldInput::Provided(world) = input.world else {
        return Err(ExplanationError::Binding("需要直接输入世界"));
    };
    let target = input
        .obligations
        .obligations()
        .iter()
        .find(|o| o.id() == input.obligation_id)
        .ok_or(ExplanationError::Binding(
            "目标不属于本候选，请使用清单中的完整义务 ID",
        ))?;
    let fail = |source| ExplanationError::Replay {
        obligation: target.id().to_owned(),
        source,
    };
    let mut out = Report {
        body: String::new(),
        limit: max_output_bytes,
    };
    let public = public_fields(input.document);
    writeln!(
        out,
        "P4-B {} · 生成器声明 {}",
        profile.as_str(),
        input.generator.source_digest()
    )?;
    writeln!(
        out,
        "只检查指定目标在本次输入上的表现。未执行求解器，未做独立复核。"
    )?;
    if target.kind() == ObligationKind::GroupConservation {
        writeln!(
            out,
            "{} 原始输入上的业务保证须另选目标重放。",
            requirement(target.kind())
        )?;
    }
    if !reduce || !public {
        let replay = diagnose_target(profile, input, limits.replay).map_err(fail)?;
        original(&mut out, world, &replay, public.then_some(input.document))?;
        if reduce {
            writeln!(out, "缩减不适用，含非公开字段。")?;
        }
        return Ok(out.body);
    }

    let mut remaining = limits;
    let mut pass = |bytes: &[u8]| {
        let result = reduce_witness(
            profile,
            ReplayInput {
                world: ReplayWorldInput::Provided(bytes),
                ..input
            },
            remaining,
        )
        .map_err(|source| ExplanationError::Reduction {
            obligation: target.id().to_owned(),
            source,
        })?;
        remaining.max_attempts -= result.attempts;
        remaining.max_candidate_bytes -= result.candidate_bytes;
        Ok::<_, ExplanationError>((result.original, result.reduced))
    };
    let (first, mut next) = pass(world)?;
    original(&mut out, world, &first, Some(input.document))?;
    if !matches!(first.diagnosis, RowDiagnosis::Explained(_)) {
        writeln!(out, "缩减不适用，需要可以逐行解释的保证违例。")?;
        return Ok(out.body);
    }
    let mut rounds = 0;
    let mut removed = 0;
    // 每个成功轮次至少删除一行。后续轮次仍以最初的完整诊断为准。
    while let Some(reduced) = next {
        if reduced.replay.diagnosis != first.diagnosis {
            return Err(ExplanationError::Binding("缩减诊断与原目标不一致"));
        }
        rounds += 1;
        removed += reduced.removed_rows;
        writeln!(
            out,
            "缩减第 {rounds} 轮，删除 {} 行。",
            reduced.removed_rows
        )?;
        let (again, further) = pass(&reduced.world)?;
        if again.diagnosis != first.diagnosis {
            return Err(ExplanationError::Binding("复核诊断与原目标不一致"));
        }
        if further.is_none() {
            let checked = check_target_replay(
                reduced.replay.observation.canonical_bytes(),
                profile,
                ReplayInput {
                    world: ReplayWorldInput::Provided(&reduced.world),
                    ..input
                },
                limits.replay,
            )
            .map_err(fail)?;
            writeln!(
                out,
                "同一目标复核一致，合计删除 {removed} 行。缩减结果不声明全局最小。"
            )?;
            writeln!(out, "缩减输入摘要  {}", raw_digest(&reduced.world))?;
            json_line(&mut out, "缩减输入", &reduced.world)?;
            writeln!(out, "缩减观察摘要  {}", checked.artifact_digest())?;
            json_line(&mut out, "缩减观察", checked.result_bytes())?;
        }
        next = further;
    }
    if rounds == 0 {
        writeln!(out, "本次扫描无可删行，保留原输入。")?;
    }
    writeln!(
        out,
        "删行尝试 {} 次，候选共 {} 字节。",
        limits.max_attempts - remaining.max_attempts,
        limits.max_candidate_bytes - remaining.max_candidate_bytes
    )?;
    Ok(out.body)
}

fn original(
    out: &mut Report,
    world: &[u8],
    replay: &DiagnosedReplay,
    public_document: Option<&CanonicalDocument>,
) -> Result<(), ExplanationError> {
    let observation = &replay.observation;
    writeln!(
        out,
        "{}",
        preview::observation_description(observation.outcome())
    )?;
    // 固定原因不含业务取值。即使隐藏行详情，也须区分关系未就绪与实际检查过的目标。
    if matches!(
        observation.outcome(),
        ReplayOutcome::InputRejected | ReplayOutcome::PreRejected
    ) {
        preconditions::write_rejection(public_document, replay, out)?;
    } else if let Some(reason) = replay.reason {
        writeln!(out, "观察依据 · {}", describe_reason(reason))?;
    }
    if public_document.is_none() {
        writeln!(out, "含非公开字段，省略输入、观察及逐行详情。")?;
        return Ok(());
    }
    if let Some(matches) = replay.join_matches {
        writeln!(
            out,
            "连接要求每行恰好匹配 1 行，首个出错的左行匹配了 {matches} 行。"
        )?;
    }
    if let Some(count) = replay.range_instances {
        writeln!(out, "实际检查的范围实例数 {count}")?;
    }
    match &replay.diagnosis {
        RowDiagnosis::Explained(row) => writeln!(out, "逐行诊断 · {row}")?,
        RowDiagnosis::Unavailable => writeln!(out, "本次保证为假，尚无可靠的逐行解释。")?,
        RowDiagnosis::NotApplicable => {}
    }
    writeln!(out, "原始输入摘要  {}", raw_digest(world))?;
    writeln!(out, "原始观察摘要  {}", observation.artifact_digest())?;
    json_line(out, "原始观察", observation.result_bytes())
}

// 保持一行 JSON，避免世界中的控制符、换行分隔符或双向控制字符改变终端显示。
// 摘要始终对应原件，重新使用展示内容前须核对规范字节。
fn json_line(out: &mut Report, label: &str, bytes: &[u8]) -> Result<(), ExplanationError> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| ExplanationError::Binding("观察或世界编码"))?;
    write!(out, "{label}  ")?;
    let mut start = 0;
    for (i, ch) in text.char_indices() {
        if ch.is_control()
            || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        {
            write!(out, "{}\\u{:04x}", &text[start..i], u32::from(ch))?;
            start = i + ch.len_utf8();
        }
    }
    writeln!(out, "{}", &text[start..])?;
    Ok(())
}

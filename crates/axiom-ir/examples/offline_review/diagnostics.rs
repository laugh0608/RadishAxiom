//! 保留阶段、目标和规范位置。未知成员名可能来自任意输入，不在终端回显它。
use radishaxiom_ir::{
    declarations::{DeclarationError, DeclarationErrorKind},
    document::DocumentError,
    obligations::GenerationError,
    replay::{ReductionError, ReplayError},
    verification::{DualWorldPreviewError, ExplanationError, PlanError, PreviewError},
};
use std::error::Error;

pub fn document(error: DocumentError) -> String {
    if let DocumentError::NonCanonical { offset } = error {
        return format!("P1 非规范 IR，首个差异字节 {offset}");
    }
    let mut cause = error.source();
    while let Some(e) = cause {
        if let Some(DeclarationError::Structure {
            kind: DeclarationErrorKind::UnknownMember,
            path,
        }) = e.downcast_ref()
        {
            let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
            return format!("P1 未知成员，所在对象 {parent:?}");
        }
        cause = e.source();
    }
    format!("P1 {error}")
}

pub fn obligations(error: GenerationError) -> String {
    match error {
        GenerationError::UnsupportedIrVersion(v) => format!("P2 不支持 IR v{}", v.as_str()),
        GenerationError::ResourceLimit {
            resource,
            obligation_index,
        } => {
            format!("P2 预算超限 {resource:?}，义务下标 {obligation_index}")
        }
        _ => error.to_string(),
    }
}

fn replay(obligation: &str, source: ReplayError) -> String {
    let message = match source {
        ReplayError::UnsupportedFeature { .. }
        | ReplayError::UnsupportedKind(_)
        | ReplayError::NotProve(_)
        | ReplayError::UnsupportedProfile
        | ReplayError::UnsupportedIrVersion(_) => "不支持",
        ReplayError::ResourceLimit { .. } => "预算超限",
        ReplayError::NonCanonicalWorld { .. } => "非规范输入世界",
        ReplayError::WorldFormat { .. } | ReplayError::Json(_) => "解析失败",
        _ => "重放失败",
    };
    format!("P4-B {message}，目标 {obligation}，{source}")
}

pub fn preview(error: PreviewError) -> String {
    match error {
        PreviewError::Preparation(PlanError::Ir(e)) => document(e),
        PreviewError::Preparation(PlanError::Obligations(e)) => obligations(e),
        PreviewError::Replay { obligation, source } => replay(&obligation, source),
        PreviewError::Preparation(PlanError::ArtifactLimit { .. })
        | PreviewError::WorldLimit { .. } => format!("预览预算超限，{error}"),
        _ => format!("预览失败，{error}"),
    }
}

pub fn explanation(error: ExplanationError) -> String {
    match error {
        ExplanationError::OutputLimit => "报告预算超限".into(),
        ExplanationError::Binding(reason) => format!("绑定失败，{reason}"),
        ExplanationError::InputLabelRequirement { number, reason } => {
            format!("输入字段要求 {number} 无效，{reason}")
        }
        ExplanationError::Replay { obligation, source } => replay(&obligation, source),
        ExplanationError::DualWorld(error) => match error {
            DualWorldPreviewError::Replay {
                obligation,
                side,
                source,
            } => {
                format!("单世界 {side}，{}", replay(&obligation, source))
            }
            DualWorldPreviewError::Preparation(PlanError::ArtifactLimit { .. }) => {
                format!("双世界累计材料预算超限，{error}")
            }
            _ => format!("双世界预览失败，{error}"),
        },
        ExplanationError::Reduction { obligation, source } => match source {
            ReductionError::Original(e) => replay(&obligation, e),
            ReductionError::Preparation(e) => format!("缩减准备失败，{}", replay(&obligation, e)),
            ReductionError::Candidate { attempt, source } => {
                format!("缩减尝试 {attempt}，{}", replay(&obligation, source))
            }
            ReductionError::AttemptLimit { .. } | ReductionError::CandidateBytesLimit { .. } => {
                format!("P4-B 缩减预算超限，目标 {obligation}，{source}")
            }
        },
        _ => format!("解释失败，{error}"),
    }
}

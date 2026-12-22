//! P1–P4-B 的单候选离线清单与多候选批次交接汇总。
//!
//! 清单和批次汇总只绑定本机生成的规范材料、请求和直接重放观察。它们不包含后端结果、
//! Evidence 状态或执行许可。支持集合由调用方已经创建的 `VerificationPlan`
//! 决定，因此不会为未支持的 join、group 或双世界目标制造占位请求。

use super::{
    PlanError, PreviewStep, RequestArtifacts, VerificationPlan, VerificationPreview,
    VerificationStep,
};
use crate::{
    json::{self, Value},
    obligations::raw_digest,
    replay::ReplayOutcome,
};
use std::{collections::BTreeSet, fmt};

const FORMAT: &str = "axiom-offline-verification-batch";
const VERSION: &str = "0.1";
const SUMMARY_FORMAT: &str = "axiom-offline-verification-batch-summary";
const SUMMARY_VERSION: &str = "0.1";
const BACKEND_RESULT: &str = "missing";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OfflineBatchLimits {
    pub max_entries: usize,
    pub max_output_bytes: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OfflineBatchSummaryLimits {
    pub max_candidates: usize,
    pub candidate: OfflineBatchLimits,
    pub max_output_bytes: usize,
}

#[derive(Clone, Copy)]
pub struct OfflineBatchCandidate<'a> {
    pub plan: &'a VerificationPlan,
    pub preview: &'a VerificationPreview<'a>,
}

/// 单候选的外部离线交接原件：绑定计划、本机预览、已导出的清单与整批请求原件。
#[derive(Clone, Copy)]
pub struct OfflineBatchHandoffItem<'a> {
    pub plan: &'a VerificationPlan,
    pub preview: &'a VerificationPreview<'a>,
    pub manifest_bytes: &'a [u8],
    pub requests: &'a [RequestArtifacts<'a>],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OfflineBatchError {
    PlanPreviewBinding,
    StepCount {
        expected: usize,
        actual: usize,
    },
    StepMismatch {
        index: usize,
        obligation: String,
    },
    MissingAttachedRequest {
        obligation: String,
    },
    ResourceLimit {
        actual: usize,
        limit: usize,
    },
    ManifestMismatch {
        offset: usize,
        expected: Option<u8>,
        actual: Option<u8>,
    },
    EmptyBatch,
    DuplicateCandidate {
        index: usize,
        document_id: String,
        ir_artifact: String,
        world_artifact: String,
    },
    CandidateFailed {
        index: usize,
        source: Box<OfflineBatchError>,
    },
    RequestArtifacts {
        index: usize,
        source: PlanError,
    },
    SummaryMismatch {
        offset: usize,
        expected: Option<u8>,
        actual: Option<u8>,
    },
}

impl fmt::Display for OfflineBatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "offline verification batch: {self:?}")
    }
}

impl std::error::Error for OfflineBatchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CandidateFailed { source, .. } => Some(source.as_ref()),
            Self::RequestArtifacts { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OfflineVerificationBatch {
    bytes: Vec<u8>,
    digest: String,
}

impl OfflineVerificationBatch {
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn artifact_digest(&self) -> &str {
        &self.digest
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OfflineBatchSummary {
    bytes: Vec<u8>,
    digest: String,
}

impl OfflineBatchSummary {
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn artifact_digest(&self) -> &str {
        &self.digest
    }
}

/// 从已绑定计划和预览构造一份单候选离线交接清单。
///
/// `backend_result` 固定为 `missing`，避免把本机直接重放观察误写成后端结果。
pub fn build_offline_batch(
    plan: &VerificationPlan,
    preview: &VerificationPreview<'_>,
    limits: OfflineBatchLimits,
) -> Result<OfflineVerificationBatch, OfflineBatchError> {
    let value = manifest_value(plan, preview, limits)?;
    let bytes = bounded_encode(&value, limits.max_output_bytes)?;
    let digest = raw_digest(&bytes);
    Ok(OfflineVerificationBatch { bytes, digest })
}

/// 从同一计划和预览重建清单并逐字节核对，不修复外来清单。
pub fn check_offline_batch(
    bytes: &[u8],
    plan: &VerificationPlan,
    preview: &VerificationPreview<'_>,
    limits: OfflineBatchLimits,
) -> Result<(), OfflineBatchError> {
    if bytes.len() > limits.max_output_bytes {
        return Err(OfflineBatchError::ResourceLimit {
            actual: bytes.len(),
            limit: limits.max_output_bytes,
        });
    }
    let expected = build_offline_batch(plan, preview, limits)?;
    if let Some((offset, expected, actual)) = first_diff(bytes, &expected.bytes) {
        return Err(OfflineBatchError::ManifestMismatch {
            offset,
            expected,
            actual,
        });
    }
    Ok(())
}

/// 从一组已绑定计划和预览构造多候选批次级离线汇总。
///
/// 汇总按输入顺序绑定每个候选的单候选清单摘要、结构材料数、待求解请求数、
/// 本机四类重放计数和缺失后端计数；全部 `backend_result` 固定为 `missing`。
pub fn build_offline_batch_summary(
    candidates: &[OfflineBatchCandidate<'_>],
    limits: OfflineBatchSummaryLimits,
) -> Result<OfflineBatchSummary, OfflineBatchError> {
    validate_batch_count(candidates.len(), limits.max_candidates)?;
    let mut records = Vec::with_capacity(candidates.len());
    for (index, candidate) in candidates.iter().enumerate() {
        let record =
            build_candidate_record(candidate.plan, candidate.preview, None, limits.candidate)
                .map_err(|source| OfflineBatchError::CandidateFailed {
                    index,
                    source: Box::new(source),
                })?;
        records.push(record);
    }
    encode_summary(records, limits.max_output_bytes)
}

/// 从同一组候选重建批次汇总并逐字节核对，拒绝缺漏、重复、重排或字节变异。
pub fn check_offline_batch_summary(
    bytes: &[u8],
    candidates: &[OfflineBatchCandidate<'_>],
    limits: OfflineBatchSummaryLimits,
) -> Result<(), OfflineBatchError> {
    if bytes.len() > limits.max_output_bytes {
        return Err(OfflineBatchError::ResourceLimit {
            actual: bytes.len(),
            limit: limits.max_output_bytes,
        });
    }
    let expected = build_offline_batch_summary(candidates, limits)?;
    if let Some((offset, expected, actual)) = first_diff(bytes, &expected.bytes) {
        return Err(OfflineBatchError::SummaryMismatch {
            offset,
            expected,
            actual,
        });
    }
    Ok(())
}

/// 逐候选核对外部交接的请求/查询原件、单候选离线清单，再逐字节核对批次汇总。
///
/// 任一候选的请求原件、查询字节、单候选清单、去重键或汇总字节不符即中止整批，
/// 不修复外来字节，也不产生后端结果或执行许可。
pub fn check_offline_batch_handoff(
    summary_bytes: &[u8],
    items: &[OfflineBatchHandoffItem<'_>],
    limits: OfflineBatchSummaryLimits,
) -> Result<(), OfflineBatchError> {
    if summary_bytes.len() > limits.max_output_bytes {
        return Err(OfflineBatchError::ResourceLimit {
            actual: summary_bytes.len(),
            limit: limits.max_output_bytes,
        });
    }
    validate_batch_count(items.len(), limits.max_candidates)?;
    let mut records = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        item.plan
            .check_request_artifacts(item.requests)
            .map_err(|source| OfflineBatchError::RequestArtifacts { index, source })?;
        let record = build_candidate_record(
            item.plan,
            item.preview,
            Some(item.manifest_bytes),
            limits.candidate,
        )
        .map_err(|source| OfflineBatchError::CandidateFailed {
            index,
            source: Box::new(source),
        })?;
        records.push(record);
    }
    let expected = encode_summary(records, limits.max_output_bytes)?;
    if let Some((offset, expected, actual)) = first_diff(summary_bytes, &expected.bytes) {
        return Err(OfflineBatchError::SummaryMismatch {
            offset,
            expected,
            actual,
        });
    }
    Ok(())
}

struct CandidateRecord {
    document_id: String,
    generator: String,
    ir_artifact: String,
    obligation_set_artifact: String,
    world_artifact: String,
    query_profile: String,
    solver_profile: String,
    manifest_artifact: String,
    obligation_count: usize,
    structural_artifact_count: usize,
    solver_request_count: usize,
    local_input_rejected_count: usize,
    local_pre_rejected_count: usize,
    local_target_not_violated_count: usize,
    local_target_violated_count: usize,
}

fn validate_batch_count(actual: usize, limit: usize) -> Result<(), OfflineBatchError> {
    if actual == 0 {
        return Err(OfflineBatchError::EmptyBatch);
    }
    if actual > limit {
        return Err(OfflineBatchError::ResourceLimit { actual, limit });
    }
    Ok(())
}

fn first_diff(actual: &[u8], expected: &[u8]) -> Option<(usize, Option<u8>, Option<u8>)> {
    if actual == expected {
        return None;
    }
    let offset = actual
        .iter()
        .zip(expected)
        .position(|(a, b)| a != b)
        .unwrap_or(actual.len().min(expected.len()));
    Some((
        offset,
        expected.get(offset).copied(),
        actual.get(offset).copied(),
    ))
}

fn build_candidate_record(
    plan: &VerificationPlan,
    preview: &VerificationPreview<'_>,
    manifest_bytes: Option<&[u8]>,
    limits: OfflineBatchLimits,
) -> Result<CandidateRecord, OfflineBatchError> {
    if let Some(bytes) = manifest_bytes
        && bytes.len() > limits.max_output_bytes
    {
        return Err(OfflineBatchError::ResourceLimit {
            actual: bytes.len(),
            limit: limits.max_output_bytes,
        });
    }
    let manifest = build_offline_batch(plan, preview, limits)?;
    if let Some(bytes) = manifest_bytes
        && let Some((offset, expected, actual)) = first_diff(bytes, &manifest.bytes)
    {
        return Err(OfflineBatchError::ManifestMismatch {
            offset,
            expected,
            actual,
        });
    }

    let mut structural_artifact_count = 0usize;
    let mut solver_request_count = 0usize;
    let mut local_input_rejected_count = 0usize;
    let mut local_pre_rejected_count = 0usize;
    let mut local_target_not_violated_count = 0usize;
    let mut local_target_violated_count = 0usize;
    for (_, step) in preview.steps() {
        match step {
            PreviewStep::IrStructure
            | PreviewStep::EmptyEffects(_)
            | PreviewStep::FieldOrigin(_) => {
                structural_artifact_count += 1;
            }
            PreviewStep::Solve(pending) => {
                solver_request_count += 1;
                match pending.replay.observation.outcome() {
                    ReplayOutcome::InputRejected => local_input_rejected_count += 1,
                    ReplayOutcome::PreRejected => local_pre_rejected_count += 1,
                    ReplayOutcome::TargetNotViolated => local_target_not_violated_count += 1,
                    ReplayOutcome::TargetViolated => local_target_violated_count += 1,
                }
            }
        }
    }

    let request = plan.requests().next();
    let query_profile = request
        .map(|item| item.query().binding().encoding_profile())
        .unwrap_or("")
        .to_owned();
    let solver_profile = request
        .map(|item| item.profile().as_str())
        .unwrap_or("")
        .to_owned();

    Ok(CandidateRecord {
        document_id: preview.document().document_id().to_owned(),
        generator: preview.generator.source_digest().to_owned(),
        ir_artifact: raw_digest(preview.document().canonical_bytes()),
        obligation_set_artifact: preview.obligations().artifact_digest().to_owned(),
        world_artifact: preview.world_digest().to_owned(),
        query_profile,
        solver_profile,
        manifest_artifact: manifest.digest,
        obligation_count: preview.steps().len(),
        structural_artifact_count,
        solver_request_count,
        local_input_rejected_count,
        local_pre_rejected_count,
        local_target_not_violated_count,
        local_target_violated_count,
    })
}

fn checked_add_count(acc: &mut usize, delta: usize, limit: usize) -> Result<(), OfflineBatchError> {
    *acc = acc
        .checked_add(delta)
        .ok_or(OfflineBatchError::ResourceLimit {
            actual: usize::MAX,
            limit,
        })?;
    Ok(())
}

fn encode_summary(
    records: Vec<CandidateRecord>,
    max_output_bytes: usize,
) -> Result<OfflineBatchSummary, OfflineBatchError> {
    let mut seen = BTreeSet::new();
    let mut candidate_values = Vec::with_capacity(records.len());
    let mut total_obligations = 0usize;
    let mut total_structural_artifacts = 0usize;
    let mut total_solver_requests = 0usize;
    let mut total_local_input_rejected = 0usize;
    let mut total_local_pre_rejected = 0usize;
    let mut total_local_target_not_violated = 0usize;
    let mut total_local_target_violated = 0usize;

    for (index, record) in records.into_iter().enumerate() {
        let key = (record.ir_artifact.clone(), record.world_artifact.clone());
        if !seen.insert(key) {
            return Err(OfflineBatchError::DuplicateCandidate {
                index,
                document_id: record.document_id,
                ir_artifact: record.ir_artifact,
                world_artifact: record.world_artifact,
            });
        }
        checked_add_count(
            &mut total_obligations,
            record.obligation_count,
            max_output_bytes,
        )?;
        checked_add_count(
            &mut total_structural_artifacts,
            record.structural_artifact_count,
            max_output_bytes,
        )?;
        checked_add_count(
            &mut total_solver_requests,
            record.solver_request_count,
            max_output_bytes,
        )?;
        checked_add_count(
            &mut total_local_input_rejected,
            record.local_input_rejected_count,
            max_output_bytes,
        )?;
        checked_add_count(
            &mut total_local_pre_rejected,
            record.local_pre_rejected_count,
            max_output_bytes,
        )?;
        checked_add_count(
            &mut total_local_target_not_violated,
            record.local_target_not_violated_count,
            max_output_bytes,
        )?;
        checked_add_count(
            &mut total_local_target_violated,
            record.local_target_violated_count,
            max_output_bytes,
        )?;

        candidate_values.push(object(vec![
            ("backend_result", string(BACKEND_RESULT)),
            ("document_id", string(&record.document_id)),
            ("generator", string(&record.generator)),
            ("ir_artifact", string(&record.ir_artifact)),
            (
                "local_input_rejected_count",
                count(record.local_input_rejected_count),
            ),
            (
                "local_observation_count",
                count(record.solver_request_count),
            ),
            (
                "local_pre_rejected_count",
                count(record.local_pre_rejected_count),
            ),
            (
                "local_target_not_violated_count",
                count(record.local_target_not_violated_count),
            ),
            (
                "local_target_violated_count",
                count(record.local_target_violated_count),
            ),
            ("manifest_artifact", string(&record.manifest_artifact)),
            (
                "missing_backend_result_count",
                count(record.solver_request_count),
            ),
            ("obligation_count", count(record.obligation_count)),
            (
                "obligation_set_artifact",
                string(&record.obligation_set_artifact),
            ),
            ("query_profile", string(&record.query_profile)),
            ("solver_profile", string(&record.solver_profile)),
            ("solver_request_count", count(record.solver_request_count)),
            (
                "structural_artifact_count",
                count(record.structural_artifact_count),
            ),
            ("world_artifact", string(&record.world_artifact)),
        ]));
    }

    let value = object(vec![
        ("backend_result", string(BACKEND_RESULT)),
        ("candidate_count", count(candidate_values.len())),
        ("candidates", Value::Array(candidate_values)),
        ("format", string(SUMMARY_FORMAT)),
        (
            "total_local_input_rejected",
            count(total_local_input_rejected),
        ),
        ("total_local_observations", count(total_solver_requests)),
        ("total_local_pre_rejected", count(total_local_pre_rejected)),
        (
            "total_local_target_not_violated",
            count(total_local_target_not_violated),
        ),
        (
            "total_local_target_violated",
            count(total_local_target_violated),
        ),
        (
            "total_missing_backend_results",
            count(total_solver_requests),
        ),
        ("total_obligations", count(total_obligations)),
        ("total_solver_requests", count(total_solver_requests)),
        (
            "total_structural_artifacts",
            count(total_structural_artifacts),
        ),
        ("version", string(SUMMARY_VERSION)),
    ]);
    let bytes = bounded_encode(&value, max_output_bytes)?;
    let digest = raw_digest(&bytes);
    Ok(OfflineBatchSummary { bytes, digest })
}

fn manifest_value(
    plan: &VerificationPlan,
    preview: &VerificationPreview<'_>,
    limits: OfflineBatchLimits,
) -> Result<Value, OfflineBatchError> {
    if plan.document().canonical_bytes() != preview.document().canonical_bytes()
        || plan.obligations().canonical_bytes() != preview.obligations().canonical_bytes()
    {
        return Err(OfflineBatchError::PlanPreviewBinding);
    }
    let expected = plan.steps().len();
    let actual = preview.steps().len();
    if expected != actual {
        return Err(OfflineBatchError::StepCount { expected, actual });
    }
    if expected > limits.max_entries {
        return Err(OfflineBatchError::ResourceLimit {
            actual: expected,
            limit: limits.max_entries,
        });
    }

    let mut entries = Vec::with_capacity(expected);
    for (index, ((target, planned), (_, local))) in plan.steps().zip(preview.steps()).enumerate() {
        let entry = match (planned, local) {
            (VerificationStep::IrStructure, PreviewStep::IrStructure) => entry(
                target,
                &raw_digest(plan.document().canonical_bytes()),
                None,
                None,
                None,
                preview.world_digest(),
            ),
            (VerificationStep::EmptyEffects(expected), PreviewStep::EmptyEffects(actual))
                if expected.canonical_bytes() == actual.canonical_bytes() =>
            {
                entry(
                    target,
                    expected.artifact_digest(),
                    None,
                    None,
                    None,
                    preview.world_digest(),
                )
            }
            (VerificationStep::FieldOrigin(expected), PreviewStep::FieldOrigin(actual))
                if expected.canonical_bytes() == actual.canonical_bytes() =>
            {
                entry(
                    target,
                    expected.artifact_digest(),
                    None,
                    None,
                    None,
                    preview.world_digest(),
                )
            }
            (VerificationStep::Solve(expected), PreviewStep::Solve(actual)) => {
                let Some(request) = actual.request else {
                    return Err(OfflineBatchError::MissingAttachedRequest {
                        obligation: target.id().to_owned(),
                    });
                };
                if expected.canonical_bytes() != request.canonical_bytes()
                    || expected.query().binding().obligation() != target.id()
                    || actual.replay.observation.artifact_digest().is_empty()
                {
                    return Err(OfflineBatchError::StepMismatch {
                        index,
                        obligation: target.id().to_owned(),
                    });
                }
                entry(
                    target,
                    "",
                    Some(request.artifact_digest()),
                    Some(request.query().artifact_digest()),
                    Some(actual.replay.observation.artifact_digest()),
                    preview.world_digest(),
                )
            }
            _ => {
                return Err(OfflineBatchError::StepMismatch {
                    index,
                    obligation: target.id().to_owned(),
                });
            }
        };
        entries.push(entry);
    }

    let request = plan.requests().next();
    let query_profile = request
        .map(|item| item.query().binding().encoding_profile())
        .unwrap_or("");
    let solver_profile = request.map(|item| item.profile().as_str()).unwrap_or("");
    Ok(object(vec![
        ("artifacts", Value::Array(entries)),
        ("document_id", string(preview.document().document_id())),
        ("format", string(FORMAT)),
        ("generator", string(preview.generator.source_digest())),
        (
            "ir_artifact",
            string(&raw_digest(preview.document().canonical_bytes())),
        ),
        (
            "obligation_set_artifact",
            string(preview.obligations().artifact_digest()),
        ),
        ("query_profile", string(query_profile)),
        ("solver_profile", string(solver_profile)),
        ("version", string(VERSION)),
        ("world_artifact", string(preview.world_digest())),
    ]))
}

fn entry(
    target: &crate::obligations::Obligation,
    structure_artifact: &str,
    request_artifact: Option<&str>,
    query_artifact: Option<&str>,
    observation_artifact: Option<&str>,
    world_artifact: &str,
) -> Value {
    object(vec![
        ("backend_result", string(BACKEND_RESULT)),
        (
            "definition_artifact",
            string(&raw_digest(target.canonical_definition())),
        ),
        ("expectation", string(target.kind().expectation())),
        ("kind", string(target.kind().as_str())),
        (
            "local_observation_artifact",
            string(observation_artifact.unwrap_or("")),
        ),
        ("obligation", string(target.id())),
        ("query_artifact", string(query_artifact.unwrap_or(""))),
        ("request_artifact", string(request_artifact.unwrap_or(""))),
        ("structure_artifact", string(structure_artifact)),
        ("world_artifact", string(world_artifact)),
    ])
}

fn string(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn count(value: usize) -> Value {
    Value::String(value.to_string())
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let mut members: Vec<_> = fields
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value, 0))
        .collect();
    members.sort_by(|(a, _, _), (b, _, _)| a.encode_utf16().cmp(b.encode_utf16()));
    Value::Object(members)
}

fn bounded_encode(value: &Value, limit: usize) -> Result<Vec<u8>, OfflineBatchError> {
    let mut size = Some(0usize);
    json::emit(value, &mut |bytes| {
        size = size.and_then(|current| current.checked_add(bytes.len()))
    });
    let size = size.ok_or(OfflineBatchError::ResourceLimit {
        actual: usize::MAX,
        limit,
    })?;
    if size > limit {
        return Err(OfflineBatchError::ResourceLimit {
            actual: size,
            limit,
        });
    }
    let mut output = Vec::with_capacity(size);
    json::encode(value, &mut output);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        obligations::raw_digest,
        replay::tests::{generator as replay_generator, hand, limits as replay_limits},
        solver::tests::verification::{plan_limits, prepare},
    };

    const CANDIDATES: [&str; 3] = [
        "ax-b01-correct",
        "ax-b01-wrong-add",
        "ax-b01-wrong-drop-zero",
    ];

    fn preview_limits() -> super::super::PreviewLimits {
        let limits = plan_limits();
        super::super::PreviewLimits {
            obligations: limits.obligations,
            effects: limits.effects,
            origins: limits.origins,
            replay: replay_limits(),
            max_total_artifact_bytes: limits.max_total_artifact_bytes,
        }
    }

    fn batch(name: &str) -> OfflineVerificationBatch {
        let (document, _, world) = hand(name);
        let generator = replay_generator();
        let plan = prepare(document.canonical_bytes());
        let preview = super::super::preview_verification(
            document.canonical_bytes(),
            Box::leak(world.into_boxed_slice()),
            &generator,
            Some(&plan),
            preview_limits(),
        )
        .unwrap();
        build_offline_batch(
            &plan,
            &preview,
            OfflineBatchLimits {
                max_entries: 64,
                max_output_bytes: 256_000,
            },
        )
        .unwrap()
    }

    #[test]
    fn three_supported_candidates_export_bound_offline_batches() {
        for name in CANDIDATES {
            let manifest = batch(name);
            let (document, _, world) = hand(name);
            let generator = replay_generator();
            let plan = prepare(document.canonical_bytes());
            let preview = super::super::preview_verification(
                document.canonical_bytes(),
                Box::leak(world.into_boxed_slice()),
                &generator,
                Some(&plan),
                preview_limits(),
            )
            .unwrap();
            check_offline_batch(
                manifest.canonical_bytes(),
                &plan,
                &preview,
                OfflineBatchLimits {
                    max_entries: 64,
                    max_output_bytes: 256_000,
                },
            )
            .unwrap();
            assert_eq!(
                manifest.artifact_digest(),
                raw_digest(manifest.canonical_bytes())
            );
            assert!(
                std::str::from_utf8(manifest.canonical_bytes())
                    .unwrap()
                    .contains("\"backend_result\":\"missing\"")
            );
        }
    }

    #[test]
    fn offline_batch_rejects_cross_binding_and_mutated_materials() {
        let original = batch("ax-b01-correct");
        let (document, _, world) = hand("ax-b01-correct");
        let generator = replay_generator();
        let plan = prepare(document.canonical_bytes());
        let preview = super::super::preview_verification(
            document.canonical_bytes(),
            Box::leak(world.into_boxed_slice()),
            &generator,
            Some(&plan),
            preview_limits(),
        )
        .unwrap();
        let (other_document, _, other_world) = hand("ax-b01-wrong-add");
        let other_generator = replay_generator();
        let other_plan = prepare(other_document.canonical_bytes());
        let other_preview = super::super::preview_verification(
            other_document.canonical_bytes(),
            Box::leak(other_world.into_boxed_slice()),
            &other_generator,
            Some(&other_plan),
            preview_limits(),
        )
        .unwrap();
        let limits = OfflineBatchLimits {
            max_entries: 64,
            max_output_bytes: 256_000,
        };
        assert!(matches!(
            check_offline_batch(
                original.canonical_bytes(),
                &other_plan,
                &other_preview,
                limits
            ),
            Err(OfflineBatchError::ManifestMismatch { .. })
        ));

        let direct_preview = super::super::preview_verification(
            preview.document().canonical_bytes(),
            preview.world_bytes(),
            &generator,
            None,
            preview_limits(),
        )
        .unwrap();
        assert!(matches!(
            build_offline_batch(&plan, &direct_preview, limits),
            Err(OfflineBatchError::MissingAttachedRequest { .. })
        ));

        let mut cases = Vec::new();
        let mut appended = original.canonical_bytes().to_vec();
        appended.push(b' ');
        cases.push(appended);
        cases.push(original.canonical_bytes()[..original.canonical_bytes().len() - 1].to_vec());
        let mut byte_flip = original.canonical_bytes().to_vec();
        let position = byte_flip
            .windows(b"missing".len())
            .position(|part| part == b"missing")
            .unwrap();
        byte_flip[position] = b'M';
        cases.push(byte_flip);
        for bytes in cases {
            assert!(matches!(
                check_offline_batch(&bytes, &plan, &preview, limits),
                Err(OfflineBatchError::ManifestMismatch { .. })
            ));
        }
    }
}

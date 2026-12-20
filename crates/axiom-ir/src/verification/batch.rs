//! P1–P4-B 的单候选离线交接清单。
//!
//! 清单只绑定本机生成的规范材料、请求和直接重放观察。它不包含后端结果、
//! Evidence 状态或执行许可。支持集合由调用方已经创建的 `VerificationPlan`
//! 决定，因此不会为未支持的 join、group 或双世界目标制造占位请求。

use super::{PreviewStep, VerificationPlan, VerificationPreview, VerificationStep};
use crate::{
    json::{self, Value},
    obligations::raw_digest,
};
use std::fmt;

const FORMAT: &str = "axiom-offline-verification-batch";
const VERSION: &str = "0.1";
const BACKEND_RESULT: &str = "missing";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OfflineBatchLimits {
    pub max_entries: usize,
    pub max_output_bytes: usize,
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
}

impl fmt::Display for OfflineBatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "offline verification batch: {self:?}")
    }
}

impl std::error::Error for OfflineBatchError {}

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
    let offset = bytes
        .iter()
        .zip(&expected.bytes)
        .position(|(actual, expected)| actual != expected)
        .unwrap_or(bytes.len().min(expected.bytes.len()));
    if bytes != expected.bytes {
        return Err(OfflineBatchError::ManifestMismatch {
            offset,
            expected: expected.bytes.get(offset).copied(),
            actual: bytes.get(offset).copied(),
        });
    }
    Ok(())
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

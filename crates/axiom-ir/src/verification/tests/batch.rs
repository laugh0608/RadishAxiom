use super::*;
use crate::{
    json::{self, JsonLimits, Value},
    obligations::raw_digest,
    replay::tests::{generator, hand},
    solver::tests::verification::{prepare, try_prepare},
};
use std::path::PathBuf;

fn summary_limits() -> OfflineBatchSummaryLimits {
    OfflineBatchSummaryLimits {
        max_candidates: 8,
        candidate: OfflineBatchLimits {
            max_entries: 64,
            max_output_bytes: 256_000,
        },
        max_output_bytes: 256_000,
    }
}

fn requests(plan: &VerificationPlan) -> Vec<RequestArtifacts<'_>> {
    plan.requests()
        .map(|request| RequestArtifacts {
            obligation_id: request.query().binding().obligation(),
            request_bytes: request.canonical_bytes(),
            query_bytes: request.stdin_bytes(),
        })
        .collect()
}

fn field<'a>(value: &'a Value, name: &str) -> &'a Value {
    let Value::Object(members) = value else {
        panic!("expected JSON object");
    };
    members
        .iter()
        .find(|(key, _, _)| key == name)
        .map(|(_, value, _)| value)
        .unwrap_or_else(|| panic!("missing field {name}"))
}

fn as_str(value: &Value) -> &str {
    let Value::String(text) = value else {
        panic!("expected JSON string");
    };
    text.as_str()
}

fn as_array(value: &Value) -> &[Value] {
    let Value::Array(items) = value else {
        panic!("expected JSON array");
    };
    items
}

fn parse_json(bytes: &[u8]) -> Value {
    json::parse(
        bytes,
        JsonLimits {
            max_input_bytes: 512_000,
            max_values: 20_000,
            max_nesting: 64,
        },
    )
    .unwrap()
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn ax_b01_three_candidate_batch_summary_and_handoff_round_trip() {
    let generator_id = generator();
    let batch_limits = summary_limits();
    let loaded: Vec<_> = AX_B01
        .iter()
        .map(|name| {
            let (document, _, world) = hand(name);
            let plan = prepare(document.canonical_bytes());
            (document, world, plan)
        })
        .collect();
    let previews: Vec<_> = loaded
        .iter()
        .map(|(document, world, plan)| {
            preview_verification(
                document.canonical_bytes(),
                world,
                &generator_id,
                Some(plan),
                limits(),
            )
            .unwrap()
        })
        .collect();
    let manifests: Vec<_> = loaded
        .iter()
        .zip(&previews)
        .map(|((_, _, plan), preview)| {
            build_offline_batch(plan, preview, batch_limits.candidate).unwrap()
        })
        .collect();
    let candidates: Vec<_> = loaded
        .iter()
        .zip(&previews)
        .map(|((_, _, plan), preview)| OfflineBatchCandidate { plan, preview })
        .collect();

    let summary = build_offline_batch_summary(&candidates, batch_limits).unwrap();
    assert_eq!(
        summary.artifact_digest(),
        raw_digest(summary.canonical_bytes())
    );
    check_offline_batch_summary(summary.canonical_bytes(), &candidates, batch_limits).unwrap();

    let request_sets: Vec<_> = loaded.iter().map(|(_, _, plan)| requests(plan)).collect();
    let handoff_items: Vec<_> = loaded
        .iter()
        .zip(&previews)
        .zip(&manifests)
        .zip(&request_sets)
        .map(
            |((((_, _, plan), preview), manifest), reqs)| OfflineBatchHandoffItem {
                plan,
                preview,
                manifest_bytes: manifest.canonical_bytes(),
                requests: reqs,
            },
        )
        .collect();
    check_offline_batch_handoff(summary.canonical_bytes(), &handoff_items, batch_limits).unwrap();

    let parsed = parse_json(summary.canonical_bytes());
    assert_eq!(
        as_str(field(&parsed, "format")),
        "axiom-offline-verification-batch-summary"
    );
    assert_eq!(as_str(field(&parsed, "version")), "0.1");
    assert_eq!(as_str(field(&parsed, "backend_result")), "missing");
    assert_eq!(as_str(field(&parsed, "candidate_count")), "3");
    assert_eq!(as_str(field(&parsed, "total_obligations")), "39");
    assert_eq!(as_str(field(&parsed, "total_structural_artifacts")), "12");
    assert_eq!(as_str(field(&parsed, "total_solver_requests")), "27");
    assert_eq!(
        as_str(field(&parsed, "total_missing_backend_results")),
        "27"
    );
    assert_eq!(as_str(field(&parsed, "total_local_observations")), "27");
    assert_eq!(
        as_str(field(&parsed, "total_local_target_not_violated")),
        "25"
    );
    assert_eq!(as_str(field(&parsed, "total_local_target_violated")), "2");
    assert_eq!(as_str(field(&parsed, "total_local_input_rejected")), "0");
    assert_eq!(as_str(field(&parsed, "total_local_pre_rejected")), "0");

    let entries = as_array(field(&parsed, "candidates"));
    assert_eq!(entries.len(), 3);
    for (index, (expected_not_violated, expected_violated)) in
        [("9", "0"), ("8", "1"), ("8", "1")].into_iter().enumerate()
    {
        let entry = &entries[index];
        assert_eq!(as_str(field(entry, "backend_result")), "missing");
        assert_eq!(
            as_str(field(entry, "document_id")),
            loaded[index].0.document_id()
        );
        assert_eq!(
            as_str(field(entry, "manifest_artifact")),
            manifests[index].artifact_digest()
        );
        assert_eq!(as_str(field(entry, "obligation_count")), "13");
        assert_eq!(as_str(field(entry, "structural_artifact_count")), "4");
        assert_eq!(as_str(field(entry, "solver_request_count")), "9");
        assert_eq!(as_str(field(entry, "missing_backend_result_count")), "9");
        assert_eq!(as_str(field(entry, "local_observation_count")), "9");
        assert_eq!(
            as_str(field(entry, "local_target_not_violated_count")),
            expected_not_violated
        );
        assert_eq!(
            as_str(field(entry, "local_target_violated_count")),
            expected_violated
        );
        assert_eq!(as_str(field(entry, "local_input_rejected_count")), "0");
        assert_eq!(as_str(field(entry, "local_pre_rejected_count")), "0");
    }
}

#[test]
fn batch_summary_counts_input_rejected_and_pre_rejected_without_upgrading_backend_result() {
    let generator_id = generator();
    let batch_limits = summary_limits();
    let (document, _, world) = hand("ax-b01-correct");
    let plan = prepare(document.canonical_bytes());
    let world_text = std::str::from_utf8(&world).unwrap();
    let duplicate_world = world_text
        .replacen(r#""value":"b""#, r#""value":"a""#, 1)
        .into_bytes();
    let pre_rejected_world = world_text
        .replacen(r#""value":"5""#, r#""value":"25""#, 1)
        .into_bytes();
    assert_ne!(duplicate_world, pre_rejected_world);

    let input_rejected_preview = preview_verification(
        document.canonical_bytes(),
        &duplicate_world,
        &generator_id,
        Some(&plan),
        limits(),
    )
    .unwrap();
    let pre_rejected_preview = preview_verification(
        document.canonical_bytes(),
        &pre_rejected_world,
        &generator_id,
        Some(&plan),
        limits(),
    )
    .unwrap();

    let candidates = [
        OfflineBatchCandidate {
            plan: &plan,
            preview: &input_rejected_preview,
        },
        OfflineBatchCandidate {
            plan: &plan,
            preview: &pre_rejected_preview,
        },
    ];
    let summary = build_offline_batch_summary(&candidates, batch_limits).unwrap();
    let parsed = parse_json(summary.canonical_bytes());
    assert_eq!(as_str(field(&parsed, "backend_result")), "missing");
    assert_eq!(as_str(field(&parsed, "candidate_count")), "2");
    assert_eq!(as_str(field(&parsed, "total_obligations")), "26");
    assert_eq!(as_str(field(&parsed, "total_structural_artifacts")), "8");
    assert_eq!(as_str(field(&parsed, "total_solver_requests")), "18");
    assert_eq!(
        as_str(field(&parsed, "total_missing_backend_results")),
        "18"
    );
    assert_eq!(as_str(field(&parsed, "total_local_observations")), "18");
    assert_eq!(as_str(field(&parsed, "total_local_input_rejected")), "9");
    assert_eq!(as_str(field(&parsed, "total_local_pre_rejected")), "9");
    assert_eq!(
        as_str(field(&parsed, "total_local_target_not_violated")),
        "0"
    );
    assert_eq!(as_str(field(&parsed, "total_local_target_violated")), "0");

    let reqs = requests(&plan);
    let m0 = build_offline_batch(&plan, &input_rejected_preview, batch_limits.candidate).unwrap();
    let m1 = build_offline_batch(&plan, &pre_rejected_preview, batch_limits.candidate).unwrap();
    let items = [
        OfflineBatchHandoffItem {
            plan: &plan,
            preview: &input_rejected_preview,
            manifest_bytes: m0.canonical_bytes(),
            requests: &reqs,
        },
        OfflineBatchHandoffItem {
            plan: &plan,
            preview: &pre_rejected_preview,
            manifest_bytes: m1.canonical_bytes(),
            requests: &reqs,
        },
    ];
    check_offline_batch_handoff(summary.canonical_bytes(), &items, batch_limits).unwrap();
}

#[test]
fn batch_summary_and_handoff_reject_empty_duplicates_reorder_limits_and_tampering() {
    let generator_id = generator();
    let batch_limits = summary_limits();
    assert_eq!(
        build_offline_batch_summary(&[], batch_limits),
        Err(OfflineBatchError::EmptyBatch)
    );
    assert_eq!(
        check_offline_batch_summary(b"{}", &[], batch_limits),
        Err(OfflineBatchError::EmptyBatch)
    );
    assert_eq!(
        check_offline_batch_handoff(b"{}", &[], batch_limits),
        Err(OfflineBatchError::EmptyBatch)
    );

    let loaded: Vec<_> = AX_B01
        .iter()
        .map(|name| {
            let (document, _, world) = hand(name);
            let plan = prepare(document.canonical_bytes());
            (document, world, plan)
        })
        .collect();
    let previews: Vec<_> = loaded
        .iter()
        .map(|(document, world, plan)| {
            preview_verification(
                document.canonical_bytes(),
                world,
                &generator_id,
                Some(plan),
                limits(),
            )
            .unwrap()
        })
        .collect();
    let manifests: Vec<_> = loaded
        .iter()
        .zip(&previews)
        .map(|((_, _, plan), preview)| {
            build_offline_batch(plan, preview, batch_limits.candidate).unwrap()
        })
        .collect();
    let candidates: Vec<_> = loaded
        .iter()
        .zip(&previews)
        .map(|((_, _, plan), preview)| OfflineBatchCandidate { plan, preview })
        .collect();
    let summary = build_offline_batch_summary(&candidates, batch_limits).unwrap();

    // Candidate count limit.
    let small_count = OfflineBatchSummaryLimits {
        max_candidates: 2,
        ..batch_limits
    };
    assert_eq!(
        build_offline_batch_summary(&candidates, small_count),
        Err(OfflineBatchError::ResourceLimit {
            actual: 3,
            limit: 2,
        })
    );

    // Output byte limit on build and check.
    let tight_bytes = OfflineBatchSummaryLimits {
        max_output_bytes: summary.canonical_bytes().len() - 1,
        ..batch_limits
    };
    assert_eq!(
        build_offline_batch_summary(&candidates, tight_bytes),
        Err(OfflineBatchError::ResourceLimit {
            actual: summary.canonical_bytes().len(),
            limit: summary.canonical_bytes().len() - 1,
        })
    );
    assert_eq!(
        check_offline_batch_summary(summary.canonical_bytes(), &candidates, tight_bytes),
        Err(OfflineBatchError::ResourceLimit {
            actual: summary.canonical_bytes().len(),
            limit: summary.canonical_bytes().len() - 1,
        })
    );

    // Inner candidate entry limit preserves candidate index.
    let tight_entries = OfflineBatchSummaryLimits {
        candidate: OfflineBatchLimits {
            max_entries: 12,
            ..batch_limits.candidate
        },
        ..batch_limits
    };
    assert!(matches!(
        build_offline_batch_summary(&candidates, tight_entries),
        Err(OfflineBatchError::CandidateFailed { index: 0, source })
            if *source == OfflineBatchError::ResourceLimit { actual: 13, limit: 12 }
    ));

    // Duplicate (ir_artifact, world_artifact) rejected.
    let duplicate = [candidates[0], candidates[0]];
    assert!(matches!(
        build_offline_batch_summary(&duplicate, batch_limits),
        Err(OfflineBatchError::DuplicateCandidate { index: 1, .. })
    ));

    // Reordered or missing candidate rejected.
    let reordered = [candidates[1], candidates[0], candidates[2]];
    assert!(matches!(
        check_offline_batch_summary(summary.canonical_bytes(), &reordered, batch_limits),
        Err(OfflineBatchError::SummaryMismatch { .. })
    ));
    assert!(matches!(
        check_offline_batch_summary(summary.canonical_bytes(), &candidates[..2], batch_limits),
        Err(OfflineBatchError::SummaryMismatch { .. })
    ));

    // Summary byte mutations rejected.
    let mut appended = summary.canonical_bytes().to_vec();
    appended.push(b' ');
    let truncated = summary.canonical_bytes()[..summary.canonical_bytes().len() - 1].to_vec();
    let mut flipped = summary.canonical_bytes().to_vec();
    let missing_pos = flipped
        .windows(b"missing".len())
        .position(|part| part == b"missing")
        .unwrap();
    flipped[missing_pos] = b'M';
    for mutated in [appended, truncated, flipped] {
        assert!(matches!(
            check_offline_batch_summary(&mutated, &candidates, batch_limits),
            Err(OfflineBatchError::SummaryMismatch { .. })
        ));
    }

    // Direct preview without attached requests rejected inside summary.
    let unattached = preview_verification(
        loaded[0].0.canonical_bytes(),
        &loaded[0].1,
        &generator_id,
        None,
        limits(),
    )
    .unwrap();
    assert!(matches!(
        build_offline_batch_summary(
            &[OfflineBatchCandidate {
                plan: &loaded[0].2,
                preview: &unattached,
            }],
            batch_limits,
        ),
        Err(OfflineBatchError::CandidateFailed { index: 0, source })
            if matches!(*source, OfflineBatchError::MissingAttachedRequest { .. })
    ));

    // Handoff rejects swapped candidate manifest and tampered request/query artifacts.
    let request_sets: Vec<_> = loaded.iter().map(|(_, _, plan)| requests(plan)).collect();
    let make_items = || -> Vec<_> {
        loaded
            .iter()
            .zip(&previews)
            .zip(&manifests)
            .zip(&request_sets)
            .map(
                |((((_, _, plan), preview), manifest), reqs)| OfflineBatchHandoffItem {
                    plan,
                    preview,
                    manifest_bytes: manifest.canonical_bytes(),
                    requests: reqs,
                },
            )
            .collect()
    };

    let mut swapped_manifest = make_items();
    swapped_manifest[1].manifest_bytes = manifests[0].canonical_bytes();
    assert!(matches!(
        check_offline_batch_handoff(summary.canonical_bytes(), &swapped_manifest, batch_limits),
        Err(OfflineBatchError::CandidateFailed { index: 1, source })
            if matches!(*source, OfflineBatchError::ManifestMismatch { .. })
    ));

    let mut corrupt_query = request_sets[2][0].query_bytes.to_vec();
    corrupt_query[0] ^= 1;
    let mut bad_requests = request_sets[2].clone();
    bad_requests[0].query_bytes = &corrupt_query;
    let mut tampered_query = make_items();
    tampered_query[2].requests = &bad_requests;
    assert!(matches!(
        check_offline_batch_handoff(summary.canonical_bytes(), &tampered_query, batch_limits),
        Err(OfflineBatchError::RequestArtifacts {
            index: 2,
            source: PlanError::QueryMismatch { index: 0, .. },
        })
    ));

    let mut short_requests = make_items();
    short_requests[0].requests = &request_sets[0][..8];
    assert!(matches!(
        check_offline_batch_handoff(summary.canonical_bytes(), &short_requests, batch_limits),
        Err(OfflineBatchError::RequestArtifacts {
            index: 0,
            source: PlanError::RequestCount {
                expected: 9,
                actual: 8,
            },
        })
    ));
}

#[test]
fn unsupported_benchmarks_remain_rejected_before_batch_summary() {
    let base = repo_root().join("crates/axiom-ir/tests/fixtures/v0.2/migrated");
    for name in [
        "ax-b02-correct.jcs",
        "ax-b03-correct.jcs",
        "ax-b04-correct.jcs",
    ] {
        let ir = std::fs::read(base.join(name)).unwrap();
        assert!(
            matches!(try_prepare(&ir), Err(PlanError::Query { .. })),
            "{name} should stay rejected until its query/replay support is ratified"
        );
    }
}

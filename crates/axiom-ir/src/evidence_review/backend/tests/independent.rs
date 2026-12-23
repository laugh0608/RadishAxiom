use super::*;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn false_pre_bundle() -> Bundle {
    let mut document = strict(
        &std::fs::read(root().join(MINIMAL)).unwrap(),
        json_limits(),
        "IR",
    )
    .unwrap();
    let pre = strict(
        &std::fs::read(root().join("contracts/map-filter-query-v0.1/inputs/pre-false.jcs"))
            .unwrap(),
        json_limits(),
        "IR",
    )
    .unwrap();
    *field_mut(&mut document, "contracts") = copied(get(&pre, "contracts"));
    // CARGO_TARGET_DIR 可以在源码树外，干净副本中没有仓根 target 目录。
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "radishaxiom-evidence-pre-false-{}-{stamp}.jcs",
        std::process::id()
    ));
    std::fs::File::create_new(&path)
        .unwrap()
        .write_all(&encode(&document))
        .unwrap();
    let bundle = Bundle::new(path.to_str().unwrap());
    std::fs::remove_file(path).unwrap();
    bundle
}

#[test]
fn five_target_kinds_and_counterexample_attribution_match_independent_finite_semantics() {
    for (name, path) in [
        ("correct", CORRECT),
        ("wrong-add", WRONG),
        (
            "wrong-drop-zero",
            "crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b01-wrong-drop-zero.jcs",
        ),
        (
            "pre-false",
            "contracts/map-filter-query-v0.1/inputs/pre-false.jcs",
        ),
    ] {
        let mut bundle = if name == "pre-false" {
            false_pre_bundle()
        } else {
            Bundle::new(path)
        };
        bundle.add_all(Run::Sat);
        bundle.finish();
        let readback = bundle.verify().unwrap();
        assert_eq!(
            readback.document_digest,
            content_id(DOCUMENT, &encode(&bundle.document))
        );
        // Rewrap the very same Evidence with the separately selected new batch.
        // Neither the old fixture nor its fixed fingerprints are rewritten.
        let mut new_batch = copied(&bundle.batch);
        *field_mut(&mut new_batch, "version") = value_string("0.2");
        *field_mut(&mut new_batch, "contract") = value_string(&raw_digest(STRUCTURED_CONTRACT));
        let new_batch = encode(&new_batch);
        let exchange_pins = json::parse(include_bytes!(
            "../../../../../../docs/evidence/evidence-v0.2-machine-contract/independent-check-v0.2/packet-fingerprints.json"
        ), json_limits()).unwrap();
        assert_eq!(
            raw_digest(&new_batch),
            string(get(get(&exchange_pins, name), "batch_raw"), "batch pin").unwrap()
        );
        let new_readback = readback_v02_with_backend_v02(
            &encode(&bundle.document),
            |pin| bundle.blobs.get(pin).map(Vec::as_slice),
            review_limits(),
            BackendReviewContext {
                batch: &new_batch,
                expected_batch_digest: &raw_digest(&new_batch),
                consumer_policy: ProofPolicy::AttestationAllowed,
                allowed_trust_categories: ALLOWED,
                solver_limits: solver_limits(),
                replay_limits: replay_limits(),
            },
        )
        .unwrap();
        assert_eq!(readback.artifact_digest, new_readback.artifact_digest);
        assert_eq!(readback.document_digest, new_readback.document_digest);
        assert_eq!(
            readback.backend.as_ref().unwrap().remaining_trust,
            new_readback.backend.as_ref().unwrap().remaining_trust
        );
        check_packet(
            name,
            &bundle,
            "docs/evidence/evidence-v0.2-machine-contract/check_backend_readback.py",
            &[],
        );
    }
}

#[test]
fn ax_b01_result_command_checks_the_external_batch_pin_and_missing_artifacts() {
    let mut bundle = Bundle::structured(CORRECT);
    bundle.add_all(Run::Unsat);
    bundle.finish();
    check_packet(
        "attestation",
        &bundle,
        "scripts/test-evidence-exchange-result.py",
        &["--backend-packet"],
    );
}

fn check_packet(name: &str, bundle: &Bundle, script: &str, args: &[&str]) {
    let blobs = Value::Object(
        bundle
            .blobs
            .iter()
            .map(|(pin, raw)| {
                let hex: String = raw.iter().map(|byte| format!("{byte:02x}")).collect();
                (pin.clone(), value_string(&hex), 0)
            })
            .collect(),
    );
    let packet = value_object([
        ("name", value_string(name)),
        ("document", copied(&bundle.document)),
        ("batch", copied(&bundle.batch)),
        ("blobs", blobs),
    ]);
    let mut child = Command::new("python3")
        .args(["-I", "-B"])
        .arg(root().join(script))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&encode(&packet))
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{name}: {script}: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    eprint!("{}", String::from_utf8_lossy(&output.stdout));
}

#[test]
fn explanation_keeps_simulation_policy_identity_and_local_observations_separate() {
    use crate::{
        replay::{
            array,
            tests::{generator, hand},
        },
        verification::{
            ExplanationError, VerificationPreview, preview_verification, tests::limits,
        },
    };
    let (correct, _, w) = hand("ax-b01-correct");
    let (wrong, _, _) = hand("ax-b01-wrong-add");
    let g = generator();
    let local = preview_verification(correct.canonical_bytes(), &w, &g, None, limits()).unwrap();
    let other = preview_verification(wrong.canonical_bytes(), &w, &g, None, limits()).unwrap();
    for (path, run, preview, foreign) in [
        (CORRECT, Run::Unsat, &local, &other),
        (WRONG, Run::Sat, &other, &local),
    ] {
        let mut bundle = Bundle::structured(path);
        bundle.add_all(run);
        bundle.finish();
        let batch = encode(&bundle.batch);
        let bytes = encode(&bundle.document);
        let pin = raw_digest(&bytes);
        let batch_pin = raw_digest(&batch);
        let context = BackendReviewContext {
            batch: &batch,
            expected_batch_digest: &batch_pin,
            consumer_policy: ProofPolicy::AttestationAllowed,
            allowed_trust_categories: ALLOWED,
            solver_limits: solver_limits(),
            replay_limits: replay_limits(),
        };
        let explain = |p: &VerificationPreview<'_>, expected: &str, policy, limit| {
            p.explain_with_simulation(
                limit,
                expected,
                &bytes,
                |id| bundle.blobs.get(id).map(Vec::as_slice),
                review_limits(),
                BackendReviewContext {
                    consumer_policy: policy,
                    ..context
                },
            )
        };
        let allowed = ProofPolicy::AttestationAllowed;
        let report = explain(preview, &pin, allowed, 256_000).unwrap();
        assert!(report.starts_with(&preview.explain(64_000).unwrap()));
        for expected in [&pin, &batch_pin, &content_id(DOCUMENT, &bytes)] {
            assert!(report.contains(expected));
        }
        assert!(report.contains("合成材料 · simulation"));
        assert!(report.contains("未附同摘要独立 Checker 回执"));
        assert!(report.contains("独立规则或证书验证 0/12"));
        if path == CORRECT {
            assert!(
                report.contains(
                    "合成程序结论 satisfied，消费策略 AttestationAllowed 得到 TrustAllowed"
                )
            );
            assert!(report.contains("依赖 backend-attestation 的声明 9/12"));
            assert_eq!(report.matches("依据 kernel-replay").count(), 3);
            let strict = explain(preview, &pin, ProofPolicy::CertificateRequired, 256_000).unwrap();
            assert!(
                strict.contains(
                    "合成程序结论 satisfied，消费策略 CertificateRequired 得到 Incomplete"
                )
            );
            assert!(matches!(
                explain(preview, &pin, allowed, report.len() - 1),
                Err(ExplanationError::OutputLimit)
            ));
            assert!(matches!(
                preview.explain_with_simulation(
                    256_000,
                    &pin,
                    &bytes,
                    |_| None,
                    review_limits(),
                    context
                ),
                Err(ExplanationError::Review(ReviewError::MissingArtifact(_)))
            ));
        } else {
            assert!(report.contains("合成程序结论 violated"));
            assert!(report.contains("与直接输入不同，禁止替换"));
            assert!(report.contains("合成包内具体输入或反例独立复核 0/9"));
            assert_eq!(report.matches("unknown，原因").count(), 8);
            assert_eq!(report.matches("contract-guarantee failed").count(), 1);
            let world = array(get(&bundle.document, "executions"))
                .iter()
                .map(|row| get(row, "definition"))
                .flat_map(|run| array(get(run, "inputs")))
                .find(|item| matches!(get(item,"role"),Value::String(s) if s=="world"))
                .unwrap();
            let digest = string(get(world, "artifact"), "world").unwrap();
            let same_world = preview_verification(
                wrong.canonical_bytes(),
                &bundle.blobs[digest],
                &g,
                None,
                limits(),
            )
            .unwrap();
            let same = explain(&same_world, &pin, allowed, 256_000).unwrap();
            assert!(same.contains("与直接输入同摘要，来源仍为合成批次"));
            assert!(same.contains("具体输入独立复核 0/9"));
        }
        assert!(matches!(
            explain(foreign, &pin, allowed, 256_000),
            Err(ExplanationError::Binding("candidate IR / P2"))
        ));
        assert!(matches!(
            preview.explain_with_simulation(
                256_000,
                &batch_pin,
                &bytes,
                |_| panic!("wrong Evidence must not resolve artifacts"),
                review_limits(),
                context
            ),
            Err(ExplanationError::Binding("Evidence raw digest"))
        ));
    }
}

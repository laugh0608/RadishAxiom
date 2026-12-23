use super::*;
use std::io::Write;
use std::process::{Command, Stdio};

// Change only the bytes reported as sent. The complete query remains an input
// of the same solve, and the first recorded failure stays the deadline.
fn deadline_case(case: &str) -> Bundle {
    let mut bundle = Bundle::structured(CORRECT);
    assert_eq!(bundle.targets.len(), 9);
    for (index, target) in bundle.targets.clone().iter().enumerate() {
        let run = if index == 0 { Run::Timeout } else { Run::Unsat };
        bundle.attempt(target, run);
    }
    bundle.finish();
    let Value::Array(history) = get(&bundle.batch, "executions") else {
        panic!("missing history")
    };
    assert_eq!(history.len(), 9);
    let capture_pin = string(get(&history[0], "provenance"), "capture").unwrap();
    let capture = strict(&bundle.blobs[capture_pin], json_limits(), "capture").unwrap();
    assert_eq!(
        string(get(get(&capture, "terminal"), "code"), "code").unwrap(),
        "deadline"
    );
    let pin = string(get(&capture, "observation"), "observation")
        .unwrap()
        .to_owned();
    let mut obs = strict(&bundle.blobs[&pin], json_limits(), "observation").unwrap();
    let stdin = field_mut(&mut obs, "stdin");
    assert_eq!(kind(stdin).unwrap(), "complete");
    let query = string(get(stdin, "artifact"), "query").unwrap();
    const PREFIX_LEN: usize = 32;
    assert!(bundle.blobs[query].len() > PREFIX_LEN);
    let mut sent = bundle.blobs[query][..PREFIX_LEN].to_vec();
    let tag = match case {
        "stdin-complete" => return bundle,
        "stdin-prefix" => "prefix",
        "stdin-wrong-prefix" => {
            sent[PREFIX_LEN - 1] ^= 1;
            "prefix"
        }
        "stdin-false-complete" => "complete",
        _ => panic!("unexpected case"),
    };
    let stream = bundle.add(&sent, "raw-stream", "0.1");
    *field_mut(stdin, "kind") = value_string(tag);
    *field_mut(stdin, "artifact") = value_string(&stream);
    bundle.blobs.insert(pin, encode(&obs));
    rekey(&mut bundle);
    bundle
}

#[test]
fn ax_b01_deadline_checks_stdin_before_accepting_timeout() {
    let pins = json::parse(
        include_bytes!("../fixtures/stdin-fingerprints.json"),
        json_limits(),
    )
    .unwrap();
    for (case, error) in [
        ("stdin-complete", None),
        ("stdin-prefix", None),
        ("stdin-wrong-prefix", Some("actual stdin")),
        ("stdin-false-complete", Some("stdin completeness")),
    ] {
        let bundle = deadline_case(case);
        let evidence = encode(&bundle.document);
        let batch = encode(&bundle.batch);
        let expected = get(&pins, case);
        let batch_pin = string(get(expected, "batch_raw"), "batch").unwrap();
        let evidence_pin = string(get(expected, "evidence_raw"), "evidence").unwrap();
        assert_eq!(raw_digest(&batch), batch_pin);
        assert_eq!(raw_digest(&evidence), evidence_pin);
        let result = readback_v02_with_backend_v02(
            &evidence,
            |pin| bundle.blobs.get(pin).map(Vec::as_slice),
            review_limits(),
            BackendReviewContext {
                batch: &batch,
                expected_batch_digest: batch_pin,
                consumer_policy: ProofPolicy::AttestationAllowed,
                allowed_trust_categories: ALLOWED,
                solver_limits: solver_limits(),
                replay_limits: replay_limits(),
            },
        );
        if let Some(reason) = error {
            let Err(ReviewError::Invalid { at, reason: actual }) = result else {
                panic!("{case}: {result:?}")
            };
            assert_eq!((at, actual), ("backend source", reason), "{case}");
        } else {
            let readback = result.unwrap();
            assert_eq!(readback.artifact_digest, evidence_pin);
            assert_eq!(readback.backend.unwrap().batch_digest, batch_pin);
            let Value::Array(rows) = get(&bundle.document, "obligations") else {
                panic!("missing obligations")
            };
            let row = rows
                .iter()
                .find(|row| string(get(row, "id"), "id").unwrap() == bundle.targets[0])
                .unwrap();
            let result = get(row, "result");
            assert_eq!(kind(result).unwrap(), "unknown");
            assert_eq!(string(get(result, "reason"), "reason").unwrap(), "timeout");
            assert_eq!(
                kind(get(&bundle.document, "conclusion")).unwrap(),
                "inconclusive"
            );
        }
        if std::env::var_os("AXIOM_STDIN_REVIEW_EXPORT").is_some() {
            export(case, &bundle);
        }
    }
}

// Keep this diagnostic outside the source-pinned v0.2 exchange generator.
fn export(case: &str, bundle: &Bundle) {
    let blobs = bundle
        .blobs
        .iter()
        .map(|(pin, raw)| {
            let hex: String = raw.iter().map(|byte| format!("{byte:02x}")).collect();
            (pin.clone(), value_string(&hex), 0)
        })
        .collect();
    let packet = value_object([
        ("document", copied(&bundle.document)),
        ("batch", copied(&bundle.batch)),
        ("blobs", Value::Object(blobs)),
    ]);
    let mut child = Command::new("python3")
        .args(["-I", "-B"])
        .arg(root().join("scripts/check-evidence-stdin-exchange.py"))
        .arg(case)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let written = child.stdin.take().unwrap().write_all(&encode(&packet));
    let status = child.wait().unwrap();
    written.unwrap();
    assert!(status.success(), "{case}: {status}");
}

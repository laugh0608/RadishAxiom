use super::*;
use std::io::Write;
use std::process::{Command, Stdio};

// Change only the bytes reported as sent. The complete query remains an input
// of the same solve, and the first recorded failure stays the deadline.
fn deadline_case(case: &str) -> (Bundle, String, String) {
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
    let query_pin = query.to_owned();
    const PREFIX_LEN: usize = 32;
    assert!(bundle.blobs[query].len() > PREFIX_LEN);
    let mut sent = bundle.blobs[query][..PREFIX_LEN].to_vec();
    let prefix_pin = raw_digest(&sent);
    match case {
        "stdin-complete" => return (bundle, prefix_pin, query_pin),
        "stdin-started-absent" => *stdin = value_object([("kind", value_string("absent"))]),
        "stdin-full-prefix" => *field_mut(stdin, "kind") = value_string("prefix"),
        _ => {
            let mut format = "raw-stream";
            let mut tag = "prefix";
            match case {
                "stdin-prefix" => {}
                "stdin-wrong-prefix" => sent[PREFIX_LEN - 1] ^= 1,
                "stdin-false-complete" => tag = "complete",
                "stdin-empty-prefix" => sent.clear(),
                "stdin-wrong-format" => format = "captured-source",
                _ => panic!("unexpected case"),
            }
            let stream = bundle.add(&sent, format, "0.1");
            *field_mut(stdin, "kind") = value_string(tag);
            *field_mut(stdin, "artifact") = value_string(&stream);
        }
    }
    bundle.blobs.insert(pin, encode(&obs));
    rekey(&mut bundle);
    (bundle, prefix_pin, query_pin)
}

#[test]
fn ax_b01_deadline_checks_stdin_before_accepting_timeout() {
    let pins = json::parse(
        include_bytes!("../fixtures/stdin-fingerprints.json"),
        json_limits(),
    )
    .unwrap();
    let boundary = json::parse(
        include_bytes!("../fixtures/stdin-boundary-fingerprints.json"),
        json_limits(),
    )
    .unwrap();
    for (index, case, error) in [
        (&pins, "stdin-complete", None),
        (&pins, "stdin-prefix", None),
        (
            &pins,
            "stdin-wrong-prefix",
            Some(("backend source", "actual stdin")),
        ),
        (
            &pins,
            "stdin-false-complete",
            Some(("backend source", "stdin completeness")),
        ),
        (&boundary, "stdin-empty-prefix", None),
        (&boundary, "stdin-full-prefix", None),
        (
            &boundary,
            "stdin-started-absent",
            Some(("backend source", "started without stdin")),
        ),
        (
            &boundary,
            "stdin-wrong-format",
            Some(("artifact", "format or version")),
        ),
    ] {
        let (mut bundle, prefix_pin, query_pin) = deadline_case(case);
        let evidence = encode(&bundle.document);
        let batch = encode(&bundle.batch);
        let expected = get(index, case);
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
        if let Some(expected) = error {
            let Err(ReviewError::Invalid { at, reason }) = result else {
                panic!("{case}: {result:?}")
            };
            assert_eq!((at, reason), expected, "{case}");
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
        if matches!(
            case,
            "stdin-prefix" | "stdin-wrong-format" | "stdin-false-complete"
        ) {
            for omitted in [prefix_pin, query_pin] {
                let raw = bundle.blobs.remove(&omitted).unwrap();
                match (error, bundle.verify()) {
                    (None, Err(ReviewError::MissingArtifact(pin))) => assert_eq!(pin, omitted),
                    (Some(expected), Err(ReviewError::Invalid { at, reason })) => {
                        assert_eq!((at, reason), expected)
                    }
                    (_, result) => panic!("{case} without {omitted}: {result:?}"),
                }
                bundle.blobs.insert(omitted, raw);
            }
        }
    }
}

#[test]
fn eof_is_required_for_a_completed_response_and_only_v02_requires_a_stream_after_start() {
    for contract in [BackendContract::Legacy, BackendContract::StructuredV02] {
        let mut bundle = Bundle::with_contract(MINIMAL, contract);
        bundle.add_all(Run::Timeout);
        bundle.finish();
        mutate_artifact(&mut bundle, "axiom-evidence-capture-observation", |obs| {
            *field_mut(obs, "stdin") = value_object([("kind", value_string("absent"))]);
        });
        match contract {
            BackendContract::Legacy => {
                bundle.verify().unwrap();
            }
            BackendContract::StructuredV02 => assert!(matches!(
                bundle.verify(),
                Err(ReviewError::Invalid {
                    at: "backend source",
                    reason: "started without stdin"
                })
            )),
        }
    }
    let mut bundle = Bundle::structured(MINIMAL);
    bundle.add_all(Run::Unsat);
    bundle.finish();
    mutate_artifact(&mut bundle, "axiom-evidence-capture-observation", |obs| {
        *field_mut(field_mut(obs, "stdin"), "kind") = value_string("prefix");
    });
    assert!(matches!(
        bundle.verify(),
        Err(ReviewError::Invalid {
            at: "backend source",
            reason: "completed with stdin prefix"
        })
    ));
}

#[test]
fn missing_query_keeps_its_descriptor_and_request_binding() {
    let mut bundle = Bundle::structured(MINIMAL);
    bundle.add_all(Run::Timeout);
    bundle.finish();
    let query = array_mut(field_mut(&mut bundle.document, "artifacts"))
        .iter()
        .find(|row| {
            string(get(row, "format"), "format").unwrap() == "axiom-smtlib2-qf-uflia-query0.3"
        })
        .unwrap();
    let pin = string(get(query, "content_digest"), "query")
        .unwrap()
        .to_owned();
    let bytes = bundle.blobs.remove(&pin).unwrap();
    assert!(matches!(bundle.verify(), Err(ReviewError::MissingArtifact(id)) if id == pin));
    for (key, value, expected) in [
        (
            "byte_length",
            (bytes.len() + 1).to_string(),
            "query binding",
        ),
        ("format_version", "0.1".to_owned(), "query descriptor"),
    ] {
        let query = array_mut(field_mut(&mut bundle.document, "artifacts"))
            .iter_mut()
            .find(|row| string(get(row, "content_digest"), "query").unwrap() == pin)
            .unwrap();
        *field_mut(query, key) = value_string(&value);
        assert!(
            matches!(bundle.verify(), Err(ReviewError::Invalid { at: "backend source", reason }) if reason == expected)
        );
    }
}

#[test]
fn missing_bytes_cannot_hide_a_later_identity_mismatch() {
    let mut bundle = Bundle::structured(MINIMAL);
    bundle.add_all(Run::Timeout);
    bundle.finish();
    let first = bundle.blobs.keys().next().unwrap().clone();
    let last = bundle.blobs.keys().next_back().unwrap().clone();
    bundle.blobs.remove(&first).unwrap();
    bundle.blobs.get_mut(&last).unwrap().push(0);
    assert!(matches!(bundle.verify(), Err(ReviewError::ArtifactIdentity(id)) if id == last));
}

// Keep this diagnostic outside the source-pinned v0.2 exchange generator.
pub(super) fn export(case: &str, bundle: &Bundle) {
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

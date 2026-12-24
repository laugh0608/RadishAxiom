use super::*;

const TRANSFER: usize = 1 << 20;
const SOLVER: usize = 4 << 20;

const CASES: &[&str] = &[
    "stdout-response-short",
    "stdout-response-leading-zero",
    "stdout-response-stderr",
    "stdout-response-pin",
    "stdout-response-valid",
    "stdout-primary",
    "stdout-complete",
    "stdout-secondary",
    "stdout-underreported",
    "stdout-false-event",
    "stdout-deadline",
];

fn response_pin(bundle: &Bundle) -> String {
    let Value::Array(history) = get(&bundle.batch, "executions") else {
        panic!()
    };
    let id = text_field(&history[0], "execution");
    let Value::Array(rows) = get(&bundle.document, "executions") else {
        panic!()
    };
    let row = rows.iter().find(|row| text_field(row, "id") == id).unwrap();
    let Value::Array(outputs) = get(get(row, "definition"), "outputs") else {
        panic!()
    };
    assert_eq!(outputs.len(), 1);
    assert_eq!(text_field(&outputs[0], "role"), "response");
    text_field(&outputs[0], "artifact").to_owned()
}

fn packet(case: &str) -> Bundle {
    let first = match case {
        "stdout-primary" | "stdout-complete" => Run::StdoutLimit,
        name if name.starts_with("stdout-response-") => Run::Unsat,
        _ => Run::Timeout,
    };
    let mut bundle = Bundle::structured(CORRECT);
    assert_eq!(bundle.targets.len(), 9);
    for (i, target) in bundle.targets.clone().iter().enumerate() {
        bundle.attempt(target, if i == 0 { first } else { Run::Unsat });
    }
    bundle.finish();
    let (pin, mut capture) = first_capture(&bundle);
    if matches!(first, Run::Unsat) {
        let response = response_pin(&bundle);
        let mut value = strict(&bundle.blobs[&response], json_limits(), "response").unwrap();
        let stdout = field_mut(&mut value, "stdout");
        assert_eq!(text_field(stdout, "byte_length"), "6");
        match case {
            "stdout-response-short" => *field_mut(stdout, "byte_length") = value_string("5"),
            "stdout-response-leading-zero" => {
                *field_mut(stdout, "byte_length") = value_string("06")
            }
            "stdout-response-stderr" => {
                *field_mut(field_mut(&mut value, "stderr"), "byte_length") = value_string("1")
            }
            "stdout-response-pin" => {
                let other = bundle.add(b"other\n", "raw-stream", "0.1");
                *field_mut(stdout, "raw_digest") = value_string(&other);
            }
            "stdout-response-valid" => return bundle,
            _ => panic!("unexpected case"),
        }
        bundle.blobs.insert(response, encode(&value));
    } else {
        let observation = text_field(&capture, "observation").to_owned();
        let mut obs = strict(&bundle.blobs[&observation], json_limits(), "observation").unwrap();
        let stream = text_field(get(&capture, "stdout"), "artifact").to_owned();
        bundle.blobs.insert(stream, vec![b'x'; TRANSFER]);
        for value in [&mut capture, &mut obs] {
            *field_mut(field_mut(value, "stdout"), "kind") =
                value_string(if case == "stdout-complete" {
                    "complete"
                } else {
                    "prefix"
                });
        }
        let count = match case {
            "stdout-primary" | "stdout-complete" | "stdout-secondary" => SOLVER + 1,
            "stdout-underreported" => TRANSFER - 1,
            "stdout-deadline" | "stdout-false-event" => TRANSFER,
            _ => panic!("unexpected case"),
        };
        *field_mut(&mut obs, "stdout_observed") = value_string(&count.to_string());
        if matches!(case, "stdout-secondary" | "stdout-false-event") {
            array_mut(field_mut(&mut obs, "failures")).push(value_object([
                ("at_ms", value_string("6001")),
                ("code", value_string("stdout-limit")),
            ]));
        }
        bundle.blobs.insert(observation, encode(&obs));
        bundle.blobs.insert(pin, encode(&capture));
    }
    rekey(&mut bundle);
    bundle
}

// A response is a direct execution output. An observation is reachable
// only through the matching capture. Withholding one does not hide the other.
#[test]
fn visible_stdout_conflicts_within_exchange_limits() {
    let pins = json::parse(
        include_bytes!("../fixtures/stdout-fingerprints.json"),
        json_limits(),
    )
    .unwrap();
    for &case in CASES {
        let bundle = packet(case);
        let expected = get(&pins, case);
        let evidence = encode(&bundle.document);
        let batch = encode(&bundle.batch);
        let batch_pin = text_field(expected, "batch_raw");
        assert_eq!(raw_digest(&evidence), text_field(expected, "evidence_raw"));
        assert_eq!(raw_digest(&batch), batch_pin);
        if std::env::var_os("AXIOM_STDOUT_REVIEW_EXPORT").is_some() {
            export(case, &bundle);
        }
        let (capture_pin, capture) = first_capture(&bundle);
        let raw = text_field(get(&capture, "stdout"), "artifact");
        let observation = text_field(&capture, "observation");
        let completed = case.starts_with("stdout-response-");
        let response = completed.then(|| response_pin(&bundle));
        let mut omissions = vec![
            vec![],
            vec![raw],
            vec![observation],
            vec![capture_pin.as_str()],
            vec![raw, observation],
        ];
        if let Some(pin) = response.as_deref() {
            omissions.extend([vec![pin], vec![raw, pin]]);
        }
        let mut limits = review_limits();
        limits.max_artifact_bytes = TRANSFER;
        limits.max_total_artifact_bytes = 8 * TRANSFER;
        for missing in omissions {
            let result = readback_v02_with_backend_v02(
                &evidence,
                |pin| {
                    if missing.contains(&pin) {
                        None
                    } else {
                        bundle.blobs.get(pin).map(Vec::as_slice)
                    }
                },
                limits,
                BackendReviewContext {
                    batch: &batch,
                    expected_batch_digest: batch_pin,
                    consumer_policy: ProofPolicy::AttestationAllowed,
                    allowed_trust_categories: ALLOWED,
                    solver_limits: solver_limits(),
                    replay_limits: replay_limits(),
                },
            );
            let have_capture = !missing.contains(&capture_pin.as_str());
            let conflict = match case {
                "stdout-response-valid" | "stdout-deadline" => None,
                _ if response
                    .as_deref()
                    .is_some_and(|pin| missing.contains(&pin)) =>
                {
                    None
                }
                _ if completed && missing.is_empty() => Some(("backend", "response rebuild")),
                "stdout-response-pin" => {
                    have_capture.then_some(("backend source", "response stream binding"))
                }
                _ if completed => Some(("backend source", "response stream descriptor")),
                _ if !have_capture => None,
                "stdout-primary" | "stdout-complete" => {
                    Some(("backend source", "stream declaration"))
                }
                _ if missing.contains(&observation) => None,
                "stdout-secondary" | "stdout-underreported" => {
                    Some(("backend source", "stream length"))
                }
                "stdout-false-event" => Some(("backend source", "resource or start facts")),
                _ => panic!("unexpected case"),
            };
            match (result, conflict, missing.iter().min()) {
                (Err(ReviewError::Invalid { at, reason }), Some(expected), _) => {
                    assert_eq!((at, reason), expected, "{case} {missing:?}")
                }
                (Err(ReviewError::MissingArtifact(pin)), None, Some(id)) => assert_eq!(pin, *id),
                (Ok(review), None, None) => {
                    assert_eq!(review.backend.unwrap().scope, "simulation");
                    assert_eq!(
                        kind(get(&bundle.document, "conclusion")).unwrap(),
                        if completed {
                            "satisfied"
                        } else {
                            "inconclusive"
                        }
                    );
                    if !completed {
                        assert_eq!(
                            text_field(&bundle.results[&bundle.targets[0]], "reason"),
                            "timeout"
                        );
                    }
                }
                other => panic!("{case}, missing={missing:?}: {other:?}"),
            }
        }
    }
}

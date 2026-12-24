use super::*;

fn text_field<'a>(value: &'a Value, name: &str) -> &'a str {
    string(get(value, name), name).unwrap()
}

fn first_capture(bundle: &Bundle) -> (String, Value) {
    let Value::Array(rows) = get(&bundle.batch, "executions") else {
        panic!()
    };
    let pin = text_field(&rows[0], "provenance");
    (
        pin.to_owned(),
        strict(&bundle.blobs[pin], json_limits(), "capture").unwrap(),
    )
}

// Rebind every dependent digest before withholding any file. Only the
// first of nine solves claims a stderr interruption.
fn stderr_case(case: &str) -> Bundle {
    let mut bundle = Bundle::structured(CORRECT);
    assert_eq!(bundle.targets.len(), 9);
    for (index, target) in bundle.targets.clone().iter().enumerate() {
        bundle.attempt(
            target,
            if index == 0 {
                Run::StderrLimit
            } else {
                Run::Unsat
            },
        );
    }
    bundle.finish();
    let (capture_pin, mut capture) = first_capture(&bundle);
    let pin = text_field(&capture, "observation").to_owned();
    let mut obs = strict(&bundle.blobs[&pin], json_limits(), "observation").unwrap();
    let stream = text_field(get(&capture, "stderr"), "artifact").to_owned();
    assert_eq!(bundle.blobs[&stream], vec![b'x'; 65536]);
    match case {
        "stderr-limit" => return bundle,
        "stderr-short" => {
            bundle.blobs.get_mut(&stream).unwrap().pop().unwrap();
        }
        "stderr-complete" => {
            for value in [&mut capture, &mut obs] {
                *field_mut(field_mut(value, "stderr"), "kind") = value_string("complete");
            }
        }
        "stderr-at-limit" => *field_mut(&mut obs, "stderr_observed") = value_string("65536"),
        "stderr-extra" => *field_mut(&mut obs, "stderr_observed") = value_string("65538"),
        "stderr-wrong-invocation" => {
            let Value::Array(rows) = get(&bundle.batch, "executions") else {
                panic!()
            };
            *field_mut(&mut obs, "invocation") = copied(get(&rows[1], "invocation"));
        }
        "stderr-late-deadline" | "stderr-reversed" | "stderr-wrong-first" => {
            *field_mut(&mut obs, "elapsed_ms") = value_string("6001");
            let events = array_mut(field_mut(&mut obs, "failures"));
            if case != "stderr-late-deadline" {
                *field_mut(&mut events[0], "at_ms") = value_string("6000");
            }
            events.push(value_object([
                ("at_ms", value_string("6000")),
                ("code", value_string("deadline")),
            ]));
            if case == "stderr-wrong-first" {
                events.reverse();
            }
        }
        _ => panic!("unknown case"),
    }
    bundle.blobs.insert(pin, encode(&obs));
    bundle.blobs.insert(capture_pin, encode(&capture));
    rekey(&mut bundle);
    bundle
}

#[test]
fn visible_output_conflicts_take_precedence_over_missing_bytes() {
    let pins = json::parse(
        include_bytes!("../fixtures/stderr-fingerprints.json"),
        json_limits(),
    )
    .unwrap();
    for case in [
        "stderr-short",
        "stderr-complete",
        "stderr-limit",
        "stderr-extra",
        "stderr-at-limit",
        "stderr-wrong-invocation",
        "stderr-late-deadline",
        "stderr-reversed",
        "stderr-wrong-first",
    ] {
        let bundle = stderr_case(case);
        let expected = get(&pins, case);
        let evidence = encode(&bundle.document);
        let batch = encode(&bundle.batch);
        let batch_pin = text_field(expected, "batch_raw");
        assert_eq!(raw_digest(&evidence), text_field(expected, "evidence_raw"));
        assert_eq!(raw_digest(&batch), batch_pin);
        if std::env::var_os("AXIOM_STDERR_REVIEW_EXPORT").is_some() {
            stdin::export(case, &bundle);
        }
        let (capture_pin, capture) = first_capture(&bundle);
        let observation = text_field(&capture, "observation");
        let obs = strict(&bundle.blobs[observation], json_limits(), "observation").unwrap();
        let stderr = text_field(get(&capture, "stderr"), "artifact");
        let query = text_field(get(&obs, "stdin"), "artifact");
        let source = text_field(&obs, "source");
        for omitted in [
            &[][..],
            &[stderr],
            &[observation],
            &[query],
            &[source],
            &[stderr, observation],
            &[capture_pin.as_str()],
        ] {
            let result = readback_v02_with_backend_v02(
                &evidence,
                |pin| {
                    if omitted.contains(&pin) {
                        None
                    } else {
                        bundle.blobs.get(pin).map(Vec::as_slice)
                    }
                },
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
            let conflict = match case {
                _ if omitted.contains(&capture_pin.as_str()) => None,
                "stderr-short" | "stderr-complete" => {
                    Some(("backend source", "stream declaration"))
                }
                _ if omitted.contains(&observation) => None,
                "stderr-at-limit" => Some(("backend source", "resource or start facts")),
                "stderr-wrong-invocation" => {
                    Some(("backend source", "observation binding or unscheduled"))
                }
                "stderr-reversed" => Some(("failure ordering", "order or duplicate")),
                "stderr-wrong-first" => Some(("backend", "execution terminal")),
                "stderr-limit" | "stderr-extra" | "stderr-late-deadline" => None,
                _ => panic!("unknown case"),
            };
            match (result, conflict, omitted.iter().min()) {
                (Err(ReviewError::Invalid { at, reason }), Some(expected), _) => {
                    assert_eq!((at, reason), expected, "{case}, omitted={omitted:?}")
                }
                (Err(ReviewError::MissingArtifact(pin)), None, Some(id)) => assert_eq!(pin, *id),
                (Ok(review), None, None) => {
                    assert_eq!(review.backend.unwrap().scope, "simulation");
                    let result = &bundle.results[&bundle.targets[0]];
                    assert_eq!(kind(result).unwrap(), "unknown");
                    assert_eq!(text_field(result, "reason"), "resource-exhausted");
                    assert_eq!(
                        kind(get(&bundle.document, "conclusion")).unwrap(),
                        "inconclusive"
                    );
                }
                other => panic!("{case}, omitted={omitted:?}: {other:?}"),
            }
        }
    }
}

#[test]
fn missing_observation_cannot_hide_a_false_stream_or_completed_response() {
    for (run, tag) in [(Run::StderrLimit, "absent"), (Run::Unsat, "prefix")] {
        let mut bundle = Bundle::structured(MINIMAL);
        bundle.add_all(run);
        bundle.finish();
        let (pin, mut capture) = first_capture(&bundle);
        let observation = text_field(&capture, "observation").to_owned();
        let stream = field_mut(&mut capture, "stderr");
        if tag == "absent" {
            *stream = value_object([("kind", value_string(tag))]);
        } else {
            *field_mut(stream, "kind") = value_string(tag);
        }
        bundle.blobs.insert(pin, encode(&capture));
        rekey(&mut bundle);
        bundle.blobs.remove(&observation).unwrap();
        assert!(matches!(
            bundle.verify(),
            Err(ReviewError::Invalid {
                at: "backend source",
                reason: "stream declaration",
            })
        ));
    }
}

#[test]
fn missing_query_does_not_hide_mistyped_output_or_source() {
    for role in ["stderr", "source"] {
        let mut bundle = Bundle::structured(MINIMAL);
        bundle.add_all(Run::StderrLimit);
        bundle.finish();
        let (_, capture) = first_capture(&bundle);
        let pin = text_field(&capture, "observation");
        let obs = strict(&bundle.blobs[pin], json_limits(), "observation").unwrap();
        let query = text_field(get(&obs, "stdin"), "artifact");
        let stream = text_field(get(&obs, "stderr"), "artifact");
        let source = text_field(&obs, "source");
        let (bad, other) = if role == "stderr" {
            (stream, "captured-source")
        } else {
            (source, "raw-stream")
        };
        let row = array_mut(field_mut(&mut bundle.document, "artifacts"))
            .iter_mut()
            .find(|row| text_field(row, "content_digest") == bad)
            .unwrap();
        *field_mut(row, "format") = value_string(other);
        bundle.blobs.remove(query).unwrap();
        bundle.blobs.remove(bad).unwrap();
        assert!(matches!(
            bundle.verify(),
            Err(ReviewError::Invalid {
                at: "artifact",
                reason: "format or version",
            })
        ));
    }
}

use super::*;

const TRANSFER: usize = 1 << 20;
const CASES: &[&str] = &[
    "owner-shared",
    "owner-peer",
    "owner-dual",
    "owner-dual-over",
    "owner-observation",
    "owner-policy",
    "owner-response",
];

// Two attempts of exactly the same target and request. Only invocation,
// execution and the evidence of the actual capture distinguish them.
fn retries(run: Run) -> Bundle {
    let mut b = Bundle::structured(CORRECT);
    assert_eq!(b.targets.len(), 9);
    let target = b.targets[0].clone();
    b.attempt(&target, run);
    let first = text_field(&b.history[0], "execution").to_owned();
    b.attempt(&target, run);
    let second = text_field(&b.history[1], "execution").to_owned();
    *field_mut(b.results.get_mut(&target).unwrap(), "attempts") = test_strings(vec![first, second]);
    for other in &b.targets.clone()[1..] {
        b.attempt(other, Run::Unsat);
    }
    b.finish();
    let rows = history(&b);
    assert_eq!(rows.len(), 10);
    assert_eq!(
        text_field(&rows[0], "request"),
        text_field(&rows[1], "request")
    );
    for key in ["execution", "invocation", "provenance"] {
        assert_ne!(text_field(&rows[0], key), text_field(&rows[1], key));
    }
    b
}

fn history(b: &Bundle) -> &[Value] {
    let Value::Array(rows) = get(&b.batch, "executions") else {
        panic!()
    };
    rows
}

fn run_mut(b: &mut Bundle, index: usize) -> &mut Value {
    let id = text_field(&history(b)[index], "execution").to_owned();
    let run = array_mut(field_mut(&mut b.document, "executions"))
        .iter_mut()
        .find(|r| text_field(r, "id") == id)
        .unwrap();
    field_mut(run, "definition")
}

fn discard(b: &mut Bundle, pin: &str) {
    b.blobs.remove(pin).unwrap();
    array_mut(field_mut(&mut b.document, "artifacts"))
        .retain(|r| text_field(r, "content_digest") != pin);
}

fn finish_mutation(b: &mut Bundle) {
    rekey(b);
    // A changed execution ID can also change the canonical order of attempts.
    let row = array_mut(field_mut(&mut b.document, "obligations"))
        .iter_mut()
        .find(|r| text_field(r, "id") == b.targets[0])
        .unwrap();
    array_mut(field_mut(field_mut(row, "result"), "attempts"))
        .sort_by(|a, b| string(a, "id").unwrap().cmp(string(b, "id").unwrap()));
}

fn packet(case: &str) -> Bundle {
    let mut b = retries(Run::Timeout);
    let n = match case {
        "owner-dual" => 65536,
        "owner-dual-over" => 65537,
        _ => TRANSFER,
    };
    let (_, first) = first_capture(&b);
    let raw = text_field(get(&first, "stdout"), "artifact");
    b.blobs.insert(raw.to_owned(), vec![b'x'; n]);
    for i in 0..2 {
        let (pin, mut cap) = capture_at(&b, i);
        let observation = text_field(&cap, "observation").to_owned();
        let mut obs = strict(&b.blobs[&observation], json_limits(), "observation").unwrap();
        assert_eq!(text_field(get(&cap, "stdout"), "artifact"), raw);
        for value in [&mut cap, &mut obs] {
            *field_mut(field_mut(value, "stdout"), "kind") = value_string("prefix");
        }
        *field_mut(&mut obs, "stdout_observed") = value_string(&n.to_string());
        if i == 1 {
            match case {
                "owner-shared" => {}
                "owner-peer" => {
                    // The retry capture borrows the first stream, while its
                    // own observation still identifies different bytes.
                    let other = b.add(&vec![b'y'; n], "raw-stream", "0.1");
                    *field_mut(field_mut(&mut obs, "stdout"), "artifact") = value_string(&other);
                }
                "owner-dual" | "owner-dual-over" => {
                    for value in [&mut cap, &mut obs] {
                        *field_mut(value, "stderr") = copied(get(value, "stdout"));
                    }
                    *field_mut(&mut obs, "stderr_observed") = value_string(&n.to_string());
                }
                "owner-policy" => {
                    *field_mut(field_mut(&mut cap, "launch"), "policy") = value_string(raw)
                }
                "owner-observation" => {
                    *field_mut(&mut cap, "observation") = copied(get(&first, "observation"));
                    discard(&mut b, text_field(&obs, "source"));
                    discard(&mut b, &observation);
                }
                "owner-response" => {
                    let outputs = copied(get(run_mut(&mut b, 2), "outputs"));
                    *field_mut(run_mut(&mut b, 1), "outputs") = outputs;
                }
                _ => panic!("unknown case"),
            }
        }
        if i == 0 || case != "owner-observation" {
            b.blobs.insert(observation, encode(&obs));
        }
        b.blobs.insert(pin, encode(&cap));
    }
    finish_mutation(&mut b);
    b
}

#[test]
fn missing_capture_cannot_belong_to_two_invocations() {
    let mut b = retries(Run::Timeout);
    let (first_pin, _) = first_capture(&b);
    let (second_pin, second) = capture_at(&b, 1);
    let observed = text_field(&second, "observation");
    let obs = strict(&b.blobs[observed], json_limits(), "observation").unwrap();
    discard(&mut b, text_field(&obs, "source"));
    discard(&mut b, observed);
    discard(&mut b, &second_pin);
    *field_mut(run_mut(&mut b, 1), "provenance") = value_string(&first_pin);
    *field_mut(
        &mut array_mut(field_mut(&mut b.batch, "executions"))[1],
        "provenance",
    ) = value_string(&first_pin);
    finish_mutation(&mut b);
    b.blobs.remove(&first_pin).unwrap();
    let result = b.verify();
    assert!(
        matches!(
            result,
            Err(ReviewError::Invalid {
                at: "backend source",
                reason: "reused capture"
            })
        ),
        "{result:?}"
    );
}

fn exchange_limits() -> ReviewLimits {
    let mut limits = review_limits();
    limits.max_artifact_bytes = TRANSFER;
    limits.max_total_artifact_bytes = 8 * TRANSFER;
    limits
}

fn review_with<'a>(
    b: &'a Bundle,
    batch_pin: &str,
    limits: ReviewLimits,
    resolve: impl FnMut(&str) -> Option<&'a [u8]>,
) -> Result<Readback> {
    readback_v02_with_backend_v02(
        &encode(&b.document),
        resolve,
        limits,
        BackendReviewContext {
            batch: &encode(&b.batch),
            expected_batch_digest: batch_pin,
            consumer_policy: ProofPolicy::AttestationAllowed,
            allowed_trust_categories: ALLOWED,
            solver_limits: solver_limits(),
            replay_limits: replay_limits(),
        },
    )
}

#[test]
fn retry_stdout_ownership_within_exchange_limits() {
    let pins = json::parse(
        include_bytes!("../fixtures/owner-fingerprints.json"),
        json_limits(),
    )
    .unwrap();
    for &case in CASES {
        let b = packet(case);
        let expected = get(&pins, case);
        let batch_pin = text_field(expected, "batch_raw");
        assert_eq!(raw_digest(&encode(&b.batch)), batch_pin);
        assert_eq!(
            raw_digest(&encode(&b.document)),
            text_field(expected, "evidence_raw")
        );
        if std::env::var_os("AXIOM_OWNER_REVIEW_EXPORT").is_some() {
            export(case, &b);
        }
        let prior = text_field(&history(&b)[0], "provenance");
        let (retry, capture) = capture_at(&b, 1);
        let raw = text_field(get(&capture, "stdout"), "artifact");
        let obs = text_field(&capture, "observation");
        for missing in [
            &[][..],
            &[raw],
            &[obs],
            &[retry.as_str()],
            &[prior],
            &[raw, obs],
            &[prior, obs],
        ] {
            let result = review_with(&b, batch_pin, exchange_limits(), |pin| {
                if missing.contains(&pin) {
                    None
                } else {
                    b.blobs.get(pin).map(Vec::as_slice)
                }
            });
            let conflict = match case {
                "owner-response" => Some(("execution", "interrupted output")),
                _ if missing.contains(&retry.as_str()) => None,
                "owner-shared" | "owner-dual" => None,
                "owner-dual-over" => Some(("backend source", "stream declaration")),
                "owner-policy" => Some(("artifact", "format or version")),
                // With both captures we can already disprove shared ownership.
                "owner-observation" if !missing.is_empty() && !missing.contains(&prior) => {
                    Some(("backend source", "reused observation"))
                }
                _ if missing.contains(&obs) => None,
                "owner-peer" | "owner-observation" => {
                    Some(("backend source", "observation binding or unscheduled"))
                }
                _ => panic!("unexpected case"),
            };
            match (result, conflict, missing.iter().min()) {
                (Err(ReviewError::Invalid { at, reason }), Some(expected), _) => {
                    assert_eq!((at, reason), expected, "{case} {missing:?}");
                }
                (Err(ReviewError::MissingArtifact(pin)), None, Some(id)) => assert_eq!(pin, *id),
                (Ok(review), None, None) => {
                    assert_eq!(review.backend.unwrap().scope, "simulation");
                    assert_eq!(
                        kind(get(&b.document, "conclusion")).unwrap(),
                        "inconclusive"
                    );
                    assert_eq!(text_field(&b.results[&b.targets[0]], "reason"), "timeout");
                }
                other => panic!("{case}, missing={missing:?}: {other:?}"),
            }
        }
    }
}

#[test]
fn structured_inventory_precedes_every_resolution() {
    let mut b = packet("owner-shared");
    let batch = raw_digest(&encode(&b.batch));
    let Value::Array(rows) = get(&b.document, "artifacts") else {
        panic!()
    };
    let pins: Vec<_> = rows
        .iter()
        .map(|r| text_field(r, "content_digest").to_owned())
        .collect();
    let total: usize = pins.iter().map(|pin| b.blobs[pin].len()).sum();
    assert!(!b.blobs[pins.last().unwrap()].is_empty());
    let mut limits = exchange_limits();
    limits.max_total_artifact_bytes = total;
    // Each independent review resolves each descriptor once, in inventory
    // order, even when two captures share the same stdout.
    for _ in 0..2 {
        let mut reads = Vec::new();
        review_with(&b, &batch, limits, |pin| {
            reads.push(pin.to_owned());
            b.blobs.get(pin).map(Vec::as_slice)
        })
        .unwrap();
        assert_eq!(reads, pins);
    }

    limits.max_total_artifact_bytes -= 1;
    let mut reads = 0;
    let result = review_with(&b, &batch, limits, |_| {
        reads += 1;
        None
    });
    assert!(matches!(result, Err(ReviewError::Limit("artifact bytes"))));
    assert_eq!(reads, 0);

    for (last, mut limits, expected) in [
        (TRANSFER + 1, exchange_limits(), "artifact bytes"),
        (usize::MAX, review_limits(), "artifact total"),
    ] {
        if last == usize::MAX {
            limits.max_artifact_bytes = last;
            limits.max_total_artifact_bytes = last;
        }
        let rows = array_mut(field_mut(&mut b.document, "artifacts"));
        *field_mut(rows.last_mut().unwrap(), "byte_length") = value_string(&last.to_string());
        let result = review_with(&b, &batch, limits, |_| panic!("premature resolution"));
        assert!(matches!(result, Err(ReviewError::Limit(actual)) if actual == expected));
    }
}

// Use the existing local fixture budget to inspect a real-sized synthetic
// prefix. The exchange budget must still stop before resolving that stream.
#[test]
fn full_stdout_prefix_is_charged_once_but_bound_per_attempt() {
    let mut b = retries(Run::StdoutLimit);
    let (prior, first) = first_capture(&b);
    let (retry, mut second) = capture_at(&b, 1);
    let raw = text_field(get(&first, "stdout"), "artifact");
    assert_eq!(raw, text_field(get(&second, "stdout"), "artifact"));
    assert_eq!(b.blobs[raw].len(), 4 * TRANSFER);
    assert_ne!(
        text_field(&first, "observation"),
        text_field(&second, "observation")
    );
    let batch = raw_digest(&encode(&b.batch));
    let mut reads = 0;
    let review = review_with(&b, &batch, review_limits(), |pin| {
        reads += usize::from(pin == raw);
        b.blobs.get(pin).map(Vec::as_slice)
    })
    .unwrap();
    assert_eq!(reads, 1);
    assert_eq!(review.backend.unwrap().scope, "simulation");
    assert_eq!(
        text_field(&b.results[&b.targets[0]], "reason"),
        "resource-exhausted"
    );
    assert!(matches!(
        review_with(&b, &batch, exchange_limits(), |pin| {
            assert_ne!(pin, raw);
            b.blobs.get(pin).map(Vec::as_slice)
        }),
        Err(ReviewError::Limit("artifact bytes"))
    ));
    for withheld in [prior.as_str(), retry.as_str(), raw] {
        let result = review_with(&b, &batch, review_limits(), |pin| {
            if pin == withheld {
                None
            } else {
                b.blobs.get(pin).map(Vec::as_slice)
            }
        });
        assert!(matches!(result, Err(ReviewError::MissingArtifact(id)) if id == withheld));
    }
    // Even without the large file, a retained prefix cannot double as
    // stderr on the retry. A prior legal use gives no exemption.
    *field_mut(&mut second, "stderr") = copied(get(&second, "stdout"));
    b.blobs.insert(retry, encode(&second));
    finish_mutation(&mut b);
    b.blobs.remove(raw).unwrap();
    b.blobs.remove(text_field(&second, "observation")).unwrap();
    assert!(matches!(
        b.verify(),
        Err(ReviewError::Invalid {
            at: "backend source",
            reason: "stream declaration"
        })
    ));
}

#[test]
fn shared_full_prefix_does_not_make_observations_interchangeable() {
    let mut b = retries(Run::StdoutLimit);
    let (_, mut first) = first_capture(&b);
    let (_, mut second) = capture_at(&b, 1);
    let raw = text_field(get(&first, "stdout"), "artifact").to_owned();
    std::mem::swap(
        field_mut(&mut first, "observation"),
        field_mut(&mut second, "observation"),
    );
    for (row, capture) in [(0, first), (1, second)] {
        let pin = text_field(&history(&b)[row], "provenance").to_owned();
        b.blobs.insert(pin, encode(&capture));
    }
    finish_mutation(&mut b);
    b.blobs.remove(&raw).unwrap();
    assert!(matches!(
        b.verify(),
        Err(ReviewError::Invalid {
            at: "backend source",
            reason: "observation binding or unscheduled"
        })
    ));
}

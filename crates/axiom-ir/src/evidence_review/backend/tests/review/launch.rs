use super::*;

const CASES: &[&str] = &[
    "launch-valid",
    "launch-archive",
    "launch-acceptance",
    "launch-cli",
    "launch-deadline-cli",
];

fn packet(case: &str) -> Bundle {
    let mut b = Bundle::structured(CORRECT);
    assert_eq!(b.targets.len(), 9);
    for (i, target) in b.targets.clone().iter().enumerate() {
        let run = if i == 0 && case == "launch-deadline-cli" {
            Run::Timeout
        } else {
            Run::Unsat
        };
        b.attempt(target, run);
    }
    b.finish();
    let (pin, mut capture) = first_capture(&b);
    let launch = field_mut(&mut capture, "launch");
    match case {
        "launch-valid" => return b,
        "launch-cli" | "launch-deadline-cli" => {
            *field_mut(launch, "cli") = copied(get(launch, "supervisor"));
        }
        "launch-archive" | "launch-acceptance" => {
            let role = case.strip_prefix("launch-").unwrap();
            let mut raw = b.blobs[text_field(launch, role)].clone();
            raw[0] ^= 1;
            let other = b.add(&raw, &format!("tool-{role}"), "0.1");
            *field_mut(launch, role) = value_string(&other);
        }
        _ => panic!("unexpected case"),
    }
    b.blobs.insert(pin, encode(&capture));
    rekey(&mut b);
    b
}

#[test]
fn launch_identity_requires_only_the_visible_endpoints() {
    let pins = json::parse(
        include_bytes!("../fixtures/launch-fingerprints.json"),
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
        if std::env::var_os("AXIOM_LAUNCH_REVIEW_EXPORT").is_some() {
            export(case, &b);
        }
        let (first, cap) = first_capture(&b);
        let (other, good) = capture_at(&b, 1);
        let launch = get(&cap, "launch");
        let request = text_field(&cap, "request");
        let cli = text_field(get(&good, "launch"), "cli");
        let cli_conflict = case.ends_with("-cli");
        for missing in [
            &[][..],
            &[first.as_str()],
            &[other.as_str()],
            &[request],
            &[text_field(&cap, "observation")],
            &[text_field(launch, "archive")],
            &[text_field(launch, "acceptance")],
            &[cli],
            &[text_field(launch, "supervisor")],
            &[cli, request],
            &[first.as_str(), request],
        ] {
            let result = review_with(&b, batch_pin, exchange_limits(), |pin| {
                if missing.contains(&pin) {
                    None
                } else {
                    b.blobs.get(pin).map(Vec::as_slice)
                }
            });
            let conflict = case != "launch-valid"
                && !missing.contains(&first.as_str())
                && (cli_conflict || !missing.contains(&request));
            match (result, conflict, missing.iter().min()) {
                (
                    Err(ReviewError::Invalid {
                        at: "backend source",
                        reason: "launch identity",
                    }),
                    true,
                    _,
                ) => (),
                (Err(ReviewError::MissingArtifact(pin)), false, Some(id)) if pin == *id => (),
                (Ok(review), false, None) => {
                    assert_eq!(review.backend.unwrap().scope, "simulation")
                }
                other => panic!("{case} missing={missing:?}: {other:?}"),
            }
        }
    }
}

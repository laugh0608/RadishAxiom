use super::*;
use radishaxiom_solver_diagnostic_host::transport::{
    CONTROL_DIAGNOSTIC_LIMIT, StreamKind,
    bootstrap::{DeclaredTerminal, ReceiveError, SimulatedBootstrapReceiver},
};

const PREFIX: usize = BOOTSTRAP_HEADER_BYTES + BOOTSTRAP_BINDING_BYTES;
const DIAGNOSTIC: &[u8] = b"AXB failure operation=output-limit errno=none\n";

fn receiver() -> SimulatedBootstrapReceiver {
    let BootstrapMessage::Ready(ready) = &sample_messages()[0] else {
        panic!()
    };
    SimulatedBootstrapReceiver::new(binding(), ready.clone())
}

fn encode(messages: &[BootstrapMessage]) -> Vec<u8> {
    encode_all(messages, Direction::SupervisorToMac)
}

#[test]
fn each_tail_cut_separates_complete_frames_fragment_and_diagnostic() {
    use BootstrapMessage::*;
    let mut messages = sample_messages()[..3].to_vec();
    messages.push(StderrEof);
    let complete = encode(&messages);
    messages.push(StdoutChunk(vec![0, 255]));
    let joined = encode(&messages);
    let last = &joined[complete.len()..];
    assert_eq!(last.len(), PREFIX + 2);
    for cut in 0..=last.len() {
        for stride in [1, 113, joined.len()] {
            let mut rx = receiver();
            for part in joined[..complete.len() + cut].chunks(stride) {
                rx.push(part).unwrap();
            }
            let result = rx.finish(Some(DIAGNOSTIC));
            let short = cut != 0 && cut != last.len();
            let error = if short {
                WireError::Truncated
            } else {
                WireError::ControlEof
            };
            assert_eq!(result.error, Some(ReceiveError::Wire(error)));
            assert_eq!(result.terminal, None);
            assert_eq!(result.child_exit, None);
            assert_eq!(result.fragment, if short { &last[..cut] } else { &[][..] });
            assert_eq!(
                result.accepted_wire_bytes + result.fragment.len(),
                complete.len() + cut
            );
            let stdout = result.streams.stream(StreamKind::Stdout);
            let stderr = result.streams.stream(StreamKind::Stderr);
            let mut expected = vec![0, 255, 1, 0, 0, 0, 0, 0];
            if cut == last.len() {
                expected.extend([0, 255]);
            }
            assert_eq!(stdout.bytes(), expected);
            assert_eq!(stdout.observed_bytes(), expected.len() as u64);
            assert!(!stdout.complete() && !stdout.exceeded());
            assert_eq!(stderr.bytes(), [255, 0, 128]);
            assert!(stderr.complete());
            let diagnostic = result.diagnostic.unwrap();
            assert_eq!(diagnostic.bytes, DIAGNOSTIC);
            assert!(!diagnostic.exceeded);
        }
    }
}

#[test]
fn receiving_n_does_not_establish_an_n_plus_one_read_on_either_pipe() {
    for kind in [StreamKind::Stdout, StreamKind::Stderr] {
        let n = kind.limit();
        let raw = (0..n).map(|i| (i % 251) as u8).collect::<Vec<_>>();
        let mut tx = BootstrapEncoder::new(Direction::SupervisorToMac);
        let ready = tx.encode(&frame(sample_messages()[0].clone())).unwrap();
        let mut chunk = |bytes: &[u8]| {
            tx.encode(&frame(match kind {
                StreamKind::Stdout => BootstrapMessage::StdoutChunk(bytes.to_vec()),
                StreamKind::Stderr => BootstrapMessage::StderrChunk(bytes.to_vec()),
            }))
            .unwrap()
        };
        let mut wire = ready;
        for piece in raw[..n - 2].chunks(BOOTSTRAP_CHUNK_LIMIT) {
            wire.extend(chunk(piece));
        }
        let last = chunk(&raw[n - 2..]);
        for cut in [0, 1, PREFIX, PREFIX + 1, last.len()] {
            let mut rx = receiver();
            rx.push(&wire).unwrap();
            rx.push(&last[..cut]).unwrap();
            let report = rx.finish(Some(DIAGNOSTIC));
            let captured = report.streams.stream(kind);
            let retained = if cut == last.len() { n } else { n - 2 };
            assert_eq!(captured.bytes(), &raw[..retained]);
            assert_eq!(captured.observed_bytes(), retained as u64);
            assert!(!captured.exceeded() && !captured.complete());
            assert_eq!(report.terminal, None);
            assert_eq!(
                report.error,
                Some(ReceiveError::Wire(if cut > 0 && cut < last.len() {
                    WireError::Truncated
                } else {
                    WireError::ControlEof
                }))
            );
        }
        let mut rx = receiver();
        rx.push(&wire).unwrap();
        rx.push(&last).unwrap();
        // A declaration of more wire data is not an observed pipe byte.
        let mut extra = last.clone();
        let seq = u64::from_be_bytes(last[12..20].try_into().unwrap());
        extra[12..20].copy_from_slice(&(seq + 1).to_be_bytes());
        let label = if kind == StreamKind::Stdout {
            "stdout"
        } else {
            "stderr"
        };
        let error = ReceiveError::Wire(WireError::Limit(label));
        assert_eq!(rx.push(&extra), Err(error.clone()));
        let result = rx.finish(None);
        assert_eq!(result.error, Some(error));
        assert_eq!(result.fragment, &extra[..BOOTSTRAP_HEADER_BYTES]);
        assert_eq!(result.streams.stream(kind).bytes(), raw);
        assert!(!result.streams.stream(kind).exceeded());
    }
}

#[test]
fn bad_binding_or_sequence_cannot_erase_or_extend_the_first_stream() {
    let messages = sample_messages();
    let good = encode(&messages[..2]);
    let wire = encode(&messages);
    for (offset, error, inspected) in (0..5)
        .map(|field| {
            (
                BOOTSTRAP_HEADER_BYTES + field * 32,
                WireError::Binding,
                PREFIX,
            )
        })
        .chain([(
            19,
            WireError::Sequence {
                expected: 2,
                actual: 3,
            },
            BOOTSTRAP_HEADER_BYTES,
        )])
    {
        let mut bad = wire.clone();
        bad[good.len() + offset] ^= 1;
        for split in [0, good.len() + 1, good.len() + inspected - 1] {
            let mut rx = receiver();
            rx.push(&bad[..split]).unwrap();
            let first = ReceiveError::Wire(error.clone());
            assert_eq!(rx.push(&bad[split..]), Err(first.clone()));
            assert_eq!(rx.push(&wire[good.len()..]), Err(first.clone()));
            let report = rx.finish(None);
            assert_eq!(report.error, Some(first));
            assert_eq!(report.fragment, &bad[good.len()..good.len() + inspected]);
            assert_eq!(report.accepted_wire_bytes, good.len());
            assert_eq!(
                report.streams.stream(StreamKind::Stdout).bytes(),
                [0, 255, 1, 0, 0, 0, 0, 0]
            );
            assert!(report.streams.stream(StreamKind::Stderr).bytes().is_empty());
            assert!(report.diagnostic.is_none());
            assert_eq!(report.terminal, None);
        }
    }
}

#[test]
fn body_rejection_keeps_exact_frame_and_earlier_exit_without_accepting_final() {
    let messages = sample_messages();
    let before = encode(&messages[..6]);
    let mut wire = encode(&messages);
    *wire.last_mut().unwrap() = 0;
    let mut rx = receiver();
    rx.push(&wire[..wire.len() - 1]).unwrap();
    let error = ReceiveError::Wire(WireError::NonCanonical);
    assert_eq!(rx.push(&[0, 1, 2]), Err(error.clone()));
    assert_eq!(rx.push(&[1]), Err(error.clone()));
    let report = rx.finish(None);
    assert_eq!(report.error, Some(error));
    assert_eq!(report.fragment, &wire[before.len()..]);
    assert_eq!(report.accepted_wire_bytes, before.len());
    assert_eq!(report.child_exit, Some(ChildExit::Exited(0)));
    assert!(report.streams.stream(StreamKind::Stdout).complete());
    assert!(report.streams.stream(StreamKind::Stderr).complete());
    assert_eq!(report.terminal, None);
}

#[test]
fn largest_incomplete_frame_is_retained_once_and_never_treated_as_body() {
    let mut messages = sample_messages()[..1].to_vec();
    let ready_len = encode(&messages).len();
    messages.push(BootstrapMessage::StdoutChunk(vec![
        0xff;
        BOOTSTRAP_CHUNK_LIMIT
    ]));
    let mut wire = encode(&messages);
    wire.pop().unwrap();
    let mut rx = receiver();
    for byte in &wire {
        rx.push(std::slice::from_ref(byte)).unwrap();
    }
    let result = rx.finish(None);
    assert_eq!(result.error, Some(ReceiveError::Wire(WireError::Truncated)));
    assert_eq!(
        result.fragment.len(),
        BOOTSTRAP_HEADER_BYTES + BOOTSTRAP_PAYLOAD_LIMIT - 1
    );
    assert_eq!(result.fragment, &wire[ready_len..]);
    assert_eq!(
        result.streams.stream(StreamKind::Stdout).observed_bytes(),
        0
    );
}

#[test]
fn failure_declaration_and_subsequent_wire_error_are_distinct_facts() {
    let reason = FailureReason::OutputLimit;
    let mut messages = sample_messages()[..3].to_vec();
    messages.push(BootstrapMessage::Failure(reason));
    let wire = encode(&messages);
    for extra in [false, true] {
        let mut rx = receiver();
        rx.push(&wire).unwrap();
        if extra {
            assert_eq!(
                rx.push(b"RAXB"),
                Err(ReceiveError::Wire(WireError::AfterTerminal))
            );
        }
        let report = rx.finish(Some(&[]));
        assert_eq!(
            report.error,
            extra.then_some(ReceiveError::Wire(WireError::AfterTerminal))
        );
        assert_eq!(report.terminal, Some(DeclaredTerminal::Failure(reason)));
        assert_eq!(report.accepted_wire_bytes, wire.len());
        assert_eq!(report.fragment, if extra { &b"R"[..] } else { &[][..] });
        assert!(report.diagnostic.unwrap().bytes.is_empty());
        for kind in [StreamKind::Stdout, StreamKind::Stderr] {
            let captured = report.streams.stream(kind);
            assert!(!captured.exceeded() && !captured.complete());
        }
    }
}

#[test]
fn check_ready_and_final_preconditions_before_accepting_frames() {
    let mut messages = sample_messages();
    for missing in [0, 3, 4, 5] {
        let mut bad = messages.clone();
        bad.remove(missing);
        let mut rx = receiver();
        assert_eq!(rx.push(&encode(&bad)), Err(ReceiveError::Order));
        let report = rx.finish(None);
        assert_eq!(report.error, Some(ReceiveError::Order));
        assert_eq!(report.terminal, None);
        if missing == 0 {
            assert!(report.ready.is_none());
            assert!(report.streams.stream(StreamKind::Stdout).bytes().is_empty());
        }
    }
    let BootstrapMessage::Ready(ready) = &mut messages[0] else {
        panic!()
    };
    ready.configuration_digest[0] ^= 1;
    let mut rx = receiver();
    assert_eq!(
        rx.push(&encode(&messages)),
        Err(ReceiveError::ReadyMismatch)
    );
    assert_eq!(rx.finish(None).fragment, encode(&messages[..1]));
}

#[test]
fn missing_exit_and_oversized_diagnostics_do_not_forge_solver_output() {
    let bytes = vec![0xff; CONTROL_DIAGNOSTIC_LIMIT + 1];
    for n in [CONTROL_DIAGNOSTIC_LIMIT, CONTROL_DIAGNOSTIC_LIMIT + 1] {
        let mut rx = receiver();
        rx.push(&encode(&sample_messages()[..5])).unwrap();
        let report = rx.finish(Some(&bytes[..n]));
        assert_eq!(report.child_exit, None);
        assert_eq!(
            report.error,
            Some(ReceiveError::Wire(WireError::ControlEof))
        );
        assert_eq!(
            report.streams.stream(StreamKind::Stderr).bytes(),
            [255, 0, 128]
        );
        let diagnostic = report.diagnostic.unwrap();
        assert_eq!(diagnostic.bytes, &bytes[..CONTROL_DIAGNOSTIC_LIMIT]);
        assert_eq!(diagnostic.exceeded, n > CONTROL_DIAGNOSTIC_LIMIT);
    }
}

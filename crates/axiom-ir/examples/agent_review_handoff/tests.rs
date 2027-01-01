//! 私有子进程的实际读写和独立对照，仅在测试构建中启用。
use super::*;
use radishaxiom_ir::{
    json::{JsonLimits, canonicalize_json},
    surface::compile,
};
use std::io::Cursor;

const W02: &[u8] = include_bytes!("../../tests/fixtures/agent-review/second.json");
const TALLY_SOURCE: &str = include_str!("../rax/review/tally.rax");
const SELECT_SOURCE: &str = include_str!("../rax/review/select.rax");
const SUMMARY: &str = r#"{"summary":[{"bucket":"J","calls":"4","normal":"3"},{"bucket":"K","calls":"4","normal":"2"}]}"#;
const BOUND: &str = r#"{"summary":[{"bucket":"J","calls":"4","first":"1","minimum":"2","normal":"3"},{"bucket":"K","calls":"4","first":"1","minimum":"2","normal":"2"}]}"#;
const REVIEW: &str = r#"{"review":[{"bucket":"J","protected_count":"1","revisit":"2"},{"bucket":"K","protected_count":"2","revisit":"1"}]}"#;
const CALL: &str = "00112233445566778899aabbccddeeff";

fn canonical(bytes: &[u8]) -> Vec<u8> {
    canonicalize_json(
        bytes,
        JsonLimits {
            max_input_bytes: MAX,
            max_values: MAX,
            max_nesting: 8,
        },
    )
    .unwrap()
}

fn packet(data: &str) -> Vec<u8> {
    let mut result = (data.len() as u32).to_be_bytes().to_vec();
    result.extend_from_slice(data.as_bytes());
    result
}

fn opening() -> Vec<u8> {
    let rows = std::str::from_utf8(W02).unwrap().trim_end();
    packet(&format!(
        concat!(
            r#"{{"call":"{}","context":"{}","generator":"{}","limits":"{}","previous":"start","#,
            r#""rows":{},"rows_digest":"{}","source":"{}","step":"Open","version":"0.1"}}"#
        ),
        CALL,
        digest(b"W02"),
        generator().source_digest(),
        limits(LIMITS),
        rows,
        digest(rows.as_bytes()),
        digest(TALLY_SOURCE.as_bytes())
    ))
}

#[test]
fn stage_stream_caps_include_headers_and_continue_across_packets() {
    let mut data = packet("test");
    data.extend(packet(&"x".repeat(MAX - 12)));
    data.extend(packet(""));
    let mut stream = Cursor::new(data);
    let mut pipe = Pipe::new(&mut stream, Vec::new());
    assert_eq!(pipe.receive().unwrap().len(), 8);
    assert_eq!(pipe.receive().unwrap().len(), MAX - 8);
    assert!(pipe.receive().is_none());
    assert_eq!(stream.position(), MAX as u64);
    let mut data = packet("test");
    data.extend(packet(&"x".repeat(MAX - 11)));
    let mut stream = Cursor::new(data);
    let mut pipe = Pipe::new(&mut stream, Vec::new());
    assert!(pipe.receive().is_some());
    assert!(pipe.receive().is_none());
    assert_eq!(stream.position(), 12); // 第二帧多一字节，读完头即停，正文未读。
    let mut pipe = Pipe::new(Cursor::new(u32::MAX.to_be_bytes()), Vec::new());
    assert!(pipe.receive().is_none());
}

#[test]
fn output_overflow_never_writes_a_partial_header() {
    fn emit(n: usize) -> (usize, usize, bool) {
        let mut bytes = Vec::new();
        let mut pipe = Pipe::new(io::empty(), &mut bytes);
        pipe.send("Bound", vec![], Some(b"{}")).unwrap();
        let known = pipe.previous.clone();
        let mut first = Vec::new();
        let mut single = Pipe::new(io::empty(), &mut first);
        single.send("Bound", vec![], Some(b"{}")).unwrap();
        assert_eq!(known, digest(&first));
        let added = vec![b'x'; n];
        let complete = pipe.send("Result", vec![], Some(&added)).is_some();
        (first.len(), bytes.len(), complete)
    }
    let (first, overhead, true) = emit(0) else {
        panic!("无法测量消息头")
    };
    assert_eq!(emit(MAX - overhead), (first, MAX, true));
    assert_eq!(emit(MAX - overhead + 1), (first, first, false));
}

#[test]
fn rejects_noncanonical_or_illegal_open_before_reading_a_file() {
    let frame = opening();
    let body = std::str::from_utf8(&frame[4..]).unwrap();
    let changed = [
        body.replace(r#""call":"#, r#""call":"duplicate","call":"#),
        body.replace("0.1", "0.2"),
        body.replace("start", "previous"),
        body.replacen("E01", "E00", 1),
        body.replacen("E02", "E01", 1),
        body.replacen("E01", "E101", 1),
        body.replacen(r#""J""#, r#""\u004a""#, 1),
        body.replacen(r#""J""#, r#""J010""#, 1),
        body.replacen(r#""ordinary":"1""#, r#""ordinary":"01""#, 1),
        body.replacen(r#""ordinary":"1""#, r#""ordinary":"2""#, 1),
        body.replacen(r#""ordinary":"1""#, r#""ordinary":true"#, 1),
        body.replacen(",", ", ", 1),
        format!("{body}\n"),
    ];
    for text in changed {
        assert_ne!(text, body);
        let mut output = vec![];
        assert_eq!(
            run(
                Pipe::new(Cursor::new(packet(&text)), &mut output),
                |_| panic!("未校验的 Open 不可读取程序")
            ),
            2
        );
        assert!(output.is_empty());
    }
}

#[derive(Clone, Copy)]
enum Reply {
    Correct,
    WrongCall,
    WrongPurpose,
    MissingGo,
    ShortGo,
    BadPrevious,
    ExtraAfterGo,
}

type Inbox = RefCell<Cursor<Vec<u8>>>;
struct Fragments<'a>(&'a Inbox);
impl Read for Fragments<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(1);
        self.0.borrow_mut().read(&mut buf[..n])
    }
}

// 仅在整帧写完并 flush 后才生成对端下一帧，保证往返不会因短写越序。
struct Peer<'a> {
    inbox: &'a Inbox,
    fault: Reply,
    buffer: Vec<u8>,
    received: Vec<String>,
}
impl Write for Peer<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let len = buf.len().min(3);
        self.buffer.extend_from_slice(&buf[..len]);
        Ok(len)
    }
    fn flush(&mut self) -> io::Result<()> {
        let mut incoming = self.inbox.borrow_mut();
        assert_eq!(incoming.position() as usize, incoming.get_ref().len());
        let frame = std::mem::take(&mut self.buffer);
        assert_eq!(
            u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
            frame.len() - 4
        );
        assert_eq!(canonical(&frame[4..]), &frame[4..]);
        let text = std::str::from_utf8(&frame[4..]).unwrap();
        assert!(text.contains(&format!(r#""previous":"{}""#, digest(incoming.get_ref()))));
        self.received.push(text.into());
        let association = digest(b"W02");
        let previous = digest(&frame);
        let data = match self.received.len() {
            1 => {
                assert!(text.contains(r#""step":"Summary""#));
                let call = if matches!(self.fault, Reply::WrongCall) {
                    "00112233445566778899aabbccddee00"
                } else {
                    CALL
                };
                packet(&format!(
                    concat!(
                        r#"{{"call":"{}","context":"{}","previous":"{}","#,
                        r#""source":"{}","step":"Prepare","version":"0.1"}}"#
                    ),
                    call,
                    association,
                    previous,
                    digest(SELECT_SOURCE.as_bytes())
                ))
            }
            2 => {
                assert!(text.contains(r#""step":"Bound""#));
                let purpose = if matches!(self.fault, Reply::WrongPurpose) {
                    "diagnose"
                } else {
                    "deliver"
                };
                let prior = if matches!(self.fault, Reply::BadPrevious) {
                    &association
                } else {
                    &previous
                };
                let mut go = packet(&format!(
                    concat!(
                        r#"{{"call":"{}","context":"{}","previous":"{}","#,
                        r#""purpose":"{}","step":"Go","version":"0.1"}}"#
                    ),
                    CALL, association, prior, purpose
                ));
                match self.fault {
                    Reply::ExtraAfterGo => go.push(0),
                    Reply::MissingGo => go.clear(),
                    Reply::ShortGo => go.truncate(go.len() - 1),
                    _ => (),
                };
                go
            }
            3 => {
                assert!(matches!(self.fault, Reply::Correct));
                assert!(text.contains(r#""step":"Result""#));
                vec![]
            }
            _ => panic!("终帧后仍有输出"),
        };
        *incoming = Cursor::new(data);
        Ok(())
    }
}

fn exchange(fault: Reply) -> (u8, Vec<&'static str>, Vec<String>) {
    let inbox = RefCell::new(Cursor::new(opening()));
    let mut host = Peer {
        inbox: &inbox,
        fault,
        buffer: vec![],
        received: vec![],
    };
    let mut reads = vec![];
    let code = run(Pipe::new(Fragments(&inbox), &mut host), |stage| {
        reads.push(stage.name);
        let text = match stage.name {
            "tally" => TALLY_SOURCE,
            "select" => SELECT_SOURCE,
            _ => panic!("未登记的程序"),
        };
        Ok(text.as_bytes().to_vec())
    });
    assert!(host.buffer.is_empty());
    (code, reads, host.received)
}

#[test]
fn wrong_prepare_does_not_read_select_and_go_requires_eof() {
    let (code, reads, replies) = exchange(Reply::WrongCall);
    assert_eq!(code, 2);
    assert_eq!(reads, ["tally"]);
    assert_eq!(replies.len(), 1);
    for fault in [
        Reply::WrongPurpose,
        Reply::MissingGo,
        Reply::ShortGo,
        Reply::BadPrevious,
        Reply::ExtraAfterGo,
    ] {
        let (code, reads, replies) = exchange(fault);
        assert_eq!(code, 2);
        assert_eq!(reads, ["tally", "select"]);
        assert_eq!(replies.len(), 2);
    }
}

#[test]
fn fragmented_w02_records_match_same_generator_previews_and_original_results() {
    let (code, reads, replies) = exchange(Reply::Correct);
    assert_eq!(code, 0);
    assert_eq!(reads, ["tally", "select"]);
    assert_eq!(replies.len(), 3);
    let identity = generator();
    let old =
        radishaxiom_ir::query::GeneratorIdentity::new(&digest(include_bytes!("../rax/main.rs")))
            .unwrap();
    let input = W02.strip_suffix(b"\n").unwrap();
    // 测试内另开两次预览和一次相同请求，不能为上面的实收调用供表。
    let check = |out: Output<'_>, source: &str, rows: &[u8], expected: &str, index: usize| {
        let compiled = compile(source).unwrap();
        let world = compiled.input_world(rows).unwrap();
        assert_eq!(out.rows, expected.as_bytes());
        assert_eq!(out.meta.world, world);
        let same = compiled
            .preview(&world, &identity, LIMITS)
            .unwrap()
            .0
            .observation;
        let prior = compiled
            .preview(&world, &old, LIMITS)
            .unwrap()
            .0
            .observation;
        assert_eq!(same.canonical_bytes(), out.observation.canonical_bytes());
        assert_eq!(same.usage(), out.observation.usage());
        assert_eq!(prior.usage(), same.usage());
        assert_eq!(prior.result_bytes(), same.result_bytes());
        assert_ne!(prior.artifact_digest(), same.artifact_digest());
        let frame = &replies[index];
        assert!(frame.contains(&format!(
            r#""rows":{expected},"rows_digest":"{}""#,
            digest(expected.as_bytes())
        )));
        assert!(frame.contains(&format!(r#""world":"{}""#, digest(&world))));
        assert!(frame.contains(&format!(
            r#""record":{}"#,
            record(
                same.outcome(),
                same.artifact_digest(),
                same.usage(),
                out.usage
            )
        )));
    };
    pair(
        TALLY.program(TALLY_SOURCE),
        input,
        &identity,
        |out| {
            check(out, TALLY_SOURCE, input, SUMMARY, 0);
            Some((SELECT.program(SELECT_SOURCE), POLICY))
        },
        |bound| {
            assert_eq!(bound.rows, BOUND.as_bytes());
            assert!(replies[1].contains(&format!(
                r#""rows":{BOUND},"rows_digest":"{}""#,
                digest(bound.rows)
            )));
            assert!(replies[1].contains(&format!(r#""first_total":{}"#, usage(bound.usage))));
            true
        },
        |out| {
            check(out, SELECT_SOURCE, BOUND.as_bytes(), REVIEW, 2);
            Some(())
        },
    )
    .unwrap();
}

//! 仅使用公开合成事件。Python 进程回归逐字核对投影与来源，Rust 路径不运行 Python。
use super::*;
use crate::{
    declarations::ValueType,
    json::{self, Value},
    replay::{
        ReplayOutcome, ReplayUsage,
        handoff::{Cell, Row},
        tests::preview_conflict::runs,
    },
};
use handoff::{
    Error,
    FromField::{Constant, Same},
    Mapping, Request, Shape,
};
use lower::{object, text};
use std::collections::BTreeMap;
mod cases;
mod comparison;
mod core;
mod costs;
mod diagnosis;
mod pipeline;
mod rendering;
mod resources;

const TALLY: &str = include_str!("../../../examples/rax/review/tally.rax");
const SELECT: &str = include_str!("../../../examples/rax/review/select.rax");
const FIRST: &[u8] = include_bytes!("../../../tests/fixtures/agent-review/first.json");
const SECOND: &[u8] = include_bytes!("../../../tests/fixtures/agent-review/second.json");
const JK: &[u8] = br#"{"summary":[{"bucket":"J","calls":"4","first":"1","minimum":"2","normal":"3"},{"bucket":"K","calls":"4","first":"1","minimum":"2","normal":"2"}]}"#;
const TALLY_ID: &str = "sha256:ae38adc2c2c9c73535f6f75e970bdd6dfcfbd3313d2ebbaf65cb71df083d7283";
const SELECT_ID: &str = "sha256:94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c";

// 与 rax 示例同一份生成器声明、同一组限额。不能改写入口原件来适配新路径。
fn generator() -> GeneratorIdentity {
    GeneratorIdentity::new(&raw_digest(include_bytes!("../../../examples/rax/main.rs"))).unwrap()
}
pub(in crate::surface) const LIMITS: ReplayLimits = ReplayLimits {
    ir_json: JSON,
    world_bytes: 1 << 20,
    world_nodes: 100_000,
    world_depth: 128,
    type_items: 100_000,
    rows: 10_000,
    value_cells: 1_000_000,
    evaluation_steps: 1_000_000,
    comparisons: 1_000_000,
    integer_digits: 1_000,
    digit_work: 10_000_000,
    text_bytes: 4 << 20,
    path_bytes: 4 << 20,
    output_bytes: 2 << 20,
};

#[test]
fn original_w02_observations() {
    for (src, rows, target, expected) in [
        (
            TALLY,
            SECOND,
            TALLY_ID,
            "bucket=\"J\"  calls=4  normal=3\nbucket=\"K\"  calls=4  normal=2\n",
        ),
        (
            SELECT,
            JK,
            SELECT_ID,
            "bucket=\"J\"  protected_count=1  revisit=2\nbucket=\"K\"  protected_count=2  revisit=1\n",
        ),
    ] {
        let program = compile(src).unwrap();
        let world = program.input_world(rows).unwrap();
        assert_eq!(program.guarantee().unwrap().id(), target);
        let (replay, text) = program.preview(&world, &generator(), LIMITS).unwrap();
        let obs = &replay.observation;
        assert_eq!(obs.outcome(), ReplayOutcome::TargetNotViolated);
        assert_eq!(text, expected);
        let (digest, cells, steps, bytes) = if target == TALLY_ID {
            (
                "sha256:9734c8028ac81d43e2c779526bffc451d4fb4bfec51ec327d869eedc6aa8a970",
                13735,
                2515,
                1771,
            )
        } else {
            (
                "sha256:c2c71dbf8867762ffb44bb9efc07b06b82251759f83ae5ee6adb3a23edec6500",
                5617,
                1372,
                1755,
            )
        };
        let u = obs.usage();
        assert_eq!(obs.artifact_digest(), digest);
        assert_eq!(
            (u.value_cells, u.evaluation_steps, u.output_bytes),
            (cells, steps, bytes)
        );
        let g = generator();
        let request = Request {
            program: &program,
            source: src,
            target,
            world: &world,
            generator: &g,
            port: if target == TALLY_ID {
                "summary"
            } else {
                "review"
            },
            limits: LIMITS,
        };
        let delivered = request.run().unwrap();
        assert_eq!(
            delivered.observation().canonical_bytes(),
            obs.canonical_bytes()
        );
        assert_eq!(delivered.observation().usage(), u);
    }
}

// 逐事件手写依据独立于两张表。投影与已通过来源核对的 Python 实收输入逐字对照。
struct Event {
    id: String,
    bucket: String,
    ordinary: bool,
}

fn events(ledger: &str) -> Vec<Event> {
    ledger
        .split_whitespace()
        .enumerate()
        .map(|(i, item)| Event {
            id: format!("E{:02}", i + 1),
            bucket: item.trim_end_matches('!').into(),
            ordinary: !item.ends_with('!'),
        })
        .collect()
}

fn project(events: &[Event]) -> Vec<u8> {
    let mut order: Vec<_> = events.iter().collect();
    order.sort_by_key(|e| &e.id);
    encode_events(order)
}

fn encode_events<'a>(order: impl IntoIterator<Item = &'a Event>) -> Vec<u8> {
    let rows = order
        .into_iter()
        .map(|e| {
            object([
                ("bucket", text(&e.bucket)),
                ("eid", text(&e.id)),
                ("ordinary", text(if e.ordinary { "1" } else { "0" })),
            ])
        })
        .collect();
    let mut bytes = vec![];
    json::encode(&object([("events", Value::Array(rows))]), &mut bytes);
    bytes
}

type Counts = BTreeMap<String, (usize, usize)>;
type Check<T> = Result<T, Error>;
const POLICY: Mapping = &[
    ("bucket", Same("bucket")),
    ("calls", Same("calls")),
    ("first", Constant("1")),
    ("minimum", Constant("2")),
    ("normal", Same("normal")),
];

fn schema(shape: &Shape<'_>, names: &[&str]) -> Check<()> {
    if shape.table.primary_key != ["bucket"]
        || shape.table.capacity.as_str() != "100"
        || shape.fields.len() != names.len()
    {
        return Err(Error::Binding);
    }
    for field in shape.fields {
        if !names.contains(&field.name.as_str()) {
            return Err(Error::Binding);
        }
        match (field.name.as_str(), &field.value_type) {
            ("bucket", ValueType::Text) => {}
            (name, ValueType::Int { lower, upper })
                if name != "bucket" && lower.as_str() == "0" && upper.as_str() == "100" => {}
            _ => return Err(Error::Binding),
        }
    }
    Ok(())
}

fn checked(rows: &[Row], columns: [&str; 2], expected: &Counts) -> Check<Counts> {
    let mut actual = Counts::new();
    if rows.len() != expected.len() {
        return Err(Error::Binding);
    }
    for (row, key) in rows.iter().zip(expected.keys()) {
        let Some(Cell::Text(bucket)) = row.get("bucket") else {
            return Err(Error::Binding);
        };
        if row.len() != 3 || bucket != key {
            return Err(Error::Binding);
        }
        let count = |field: &str| match row.get(field) {
            Some(Cell::Int(n)) => n.as_str().parse::<usize>().map_err(|_| Error::Binding),
            _ => Err(Error::Binding),
        };
        actual.insert(bucket.clone(), (count(columns[0])?, count(columns[1])?));
    }
    if &actual != expected {
        return Err(Error::Binding);
    }
    Ok(actual)
}

struct Tables {
    summary: Counts,
    candidates: Counts,
    sent: Vec<u8>,
    usage: [ReplayUsage; 2],
}

// 清单与已核对的投影分别进入。独立计数只否决差异，不用它生成第二段输入。
fn review(
    events: &[Event],
    received: &[u8],
    policy: Mapping<'_>,
    limits: ReplayLimits,
) -> Result<Tables, (&'static str, Error)> {
    if events.len() > 100 || received.len() > 65536 || project(events) != received {
        return Err(("events", Error::Binding));
    }
    let mut totals = Counts::new();
    for e in events {
        let row = totals.entry(e.bucket.clone()).or_default();
        row.0 += 1;
        row.1 += usize::from(e.ordinary);
    }
    let tally = compile(TALLY).unwrap();
    let select = compile(SELECT).unwrap();
    let generator = generator();
    let world = tally
        .input_world(received)
        .map_err(|_| ("events", Error::Binding))?;
    let first = Request {
        program: &tally,
        source: TALLY,
        target: TALLY_ID,
        world: &world,
        generator: &generator,
        port: "summary",
        limits,
    };
    let mut output = first.run().map_err(|e| ("tally", e))?;
    let (summary, sent) = (|| {
        schema(output.shape(), &["bucket", "calls", "normal"])?;
        let summary = checked(output.rows(&first)?, ["calls", "normal"], &totals)?;
        if summary.values().map(|v| v.0).sum::<usize>() != events.len()
            || summary.values().map(|v| v.1).sum::<usize>()
                != events.iter().filter(|e| e.ordinary).count()
            || policy.len() != POLICY.len()
            || !POLICY.iter().all(|binding| policy.contains(binding))
        {
            return Err(Error::Binding);
        }
        let sent = output.bind(&first, &select, "summary", policy)?;
        schema(
            sent.shape(),
            &["bucket", "calls", "normal", "first", "minimum"],
        )?;
        // 再查实际发送的完整行，包含可能同值的计数与两项固定参数。
        let mut expected = vec![];
        let rows = totals
            .iter()
            .map(|(key, (n, o))| {
                object([
                    ("bucket", text(key)),
                    ("calls", text(&n.to_string())),
                    ("first", text("1")),
                    ("minimum", text("2")),
                    ("normal", text(&o.to_string())),
                ])
            })
            .collect();
        json::encode(&object([("summary", Value::Array(rows))]), &mut expected);
        if sent.bytes().len() > 65536 || sent.bytes() != expected {
            return Err(Error::Binding);
        }
        Ok((summary, sent))
    })()
    .map_err(|e| ("bind", e))?;
    let world = sent.world(&select).map_err(|e| ("bind", e))?;
    let second = Request {
        program: &select,
        source: SELECT,
        target: SELECT_ID,
        world: &world,
        generator: &generator,
        port: "review",
        limits,
    };
    let result = second.run().map_err(|e| ("select", e))?;
    schema(result.shape(), &["bucket", "revisit", "protected_count"]).map_err(|e| ("review", e))?;
    let expected = totals
        .into_iter()
        .filter(|(_, (_, o))| *o >= 2)
        .map(|(k, (n, o))| (k, (o - 1, n - o)))
        .collect();
    let candidates = result
        .rows(&second)
        .and_then(|rows| checked(rows, ["revisit", "protected_count"], &expected))
        .map_err(|e| ("review", e))?;
    Ok(Tables {
        summary,
        candidates,
        sent: sent.bytes().to_vec(),
        usage: [output.usage().clone(), result.usage().clone()],
    })
}

fn recorded(events: &[Event], input: &[u8]) -> Tables {
    let before = runs();
    let tables = review(events, input, POLICY, LIMITS).unwrap();
    assert_eq!(runs() - before, 2);
    tables
}

#[test]
fn windows_and_required_events() {
    let w01 = events("A B A B B! C C! A D E F G!");
    let w02 = events("J J! J J K! K K K!");
    let w03 = &w02[4..];
    let first = FIRST.strip_suffix(b"\n").unwrap();
    let second = SECOND.strip_suffix(b"\n").unwrap();
    let a = recorded(&w01, first);
    let b = recorded(&w02, second);
    let again = recorded(&w01, first);
    let k = recorded(w03, &project(w03));
    assert_eq!(a.sent, again.sent);
    assert_eq!(a.summary, again.summary);
    assert_eq!(a.candidates, again.candidates);
    assert_eq!(
        a.candidates,
        Counts::from([("A".into(), (2, 0)), ("B".into(), (1, 1))])
    );
    assert_eq!(b.sent, JK);
    assert_eq!(
        b.summary,
        Counts::from([("J".into(), (4, 3)), ("K".into(), (4, 2))])
    );
    assert_eq!(
        b.candidates,
        Counts::from([("J".into(), (2, 1)), ("K".into(), (1, 2))])
    );
    assert_eq!(k.candidates, Counts::from([("K".into(), (1, 2))]));
    let required = |e: &[Event]| {
        e.iter()
            .filter(|e| !e.ordinary)
            .map(|e| e.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(required(&w01), ["E05", "E07", "E12"]);
    assert_eq!(required(&w02), ["E02", "E05", "E08"]);
    assert_eq!(required(w03), ["E05", "E08"]);
    assert_eq!(b.usage[0].output_bytes, 1956);
    assert_eq!(b.usage[1].output_bytes, 1817);
    println!("W02 含交接 {:?}", b.usage);
}

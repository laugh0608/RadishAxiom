//! 按唯一允许的三个请求布局读取。只匹配无转义的固定键和受限 ASCII 值。
//! 不接受通用 JSON 的等价拼法，行输入原样借给重放器。
use super::{
    binding::{SELECT, TALLY, record},
    wire::{Fields, Pipe, object, quote},
};
use radishaxiom_ir::{
    replay::{ReplayError, ReplayOutcome, ReplayResource, ReplayStage},
    surface::composition::{Error, Failure, Step},
};

struct Cursor<'a>(&'a str);
impl<'a> Cursor<'a> {
    fn new(frame: &'a [u8]) -> Option<Self> {
        Some(Self(std::str::from_utf8(frame.get(4..)?).ok()?))
    }

    fn exact(&mut self, expected: &str) -> Option<()> {
        self.0 = self.0.strip_prefix(expected)?;
        Some(())
    }

    fn value(&mut self, prefix: &str) -> Option<&'a str> {
        self.exact(prefix)?;
        let (value, rest) = self.0.split_once('"')?;
        self.0 = rest;
        Some(value)
    }

    fn hash(&mut self, prefix: &str) -> Option<&'a str> {
        let value = self.value(prefix)?;
        hex(value.strip_prefix("sha256:")?, 64).then_some(value)
    }

    fn events(&mut self) -> Option<&'a [u8]> {
        self.exact(r#","rows":"#)?;
        let rows = self.0;
        self.exact(r#"{"events":["#)?;
        let mut prior = "";
        let mut count = 0;
        while !self.0.starts_with("]}") {
            if count == 100 {
                return None;
            }
            if count != 0 {
                self.exact(",")?;
            }
            let bucket = self.value(r#"{"bucket":""#)?.as_bytes();
            if !(1..=3).contains(&bucket.len())
                || !bucket[0].is_ascii_uppercase()
                || !bucket[1..].iter().all(u8::is_ascii_digit)
            {
                return None;
            }
            let eid = self.value(r#","eid":""#)?;
            let digits = eid.strip_prefix('E')?;
            if eid <= prior
                || (digits != "100"
                    && (digits.len() != 2
                        || digits == "00"
                        || !digits.bytes().all(|b| b.is_ascii_digit())))
            {
                return None;
            }
            prior = eid;
            if !matches!(self.value(r#","ordinary":""#)?, "0" | "1") {
                return None;
            }
            self.exact("}")?;
            count += 1;
        }
        self.exact("]}")?;
        Some(&rows.as_bytes()[..rows.len() - self.0.len()])
    }
}

fn hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

pub struct Open<'a> {
    pub call: &'a str,
    pub context: &'a str,
    pub generator: &'a str,
    pub limits: &'a str,
    pub rows: &'a [u8],
    pub rows_digest: &'a str,
    pub source: &'a str,
}

pub fn open(frame: &[u8]) -> Option<Open<'_>> {
    let mut c = Cursor::new(frame)?;
    let call = c.value(r#"{"call":""#)?;
    if !hex(call, 32) {
        return None;
    }
    let context = c.hash(r#","context":""#)?;
    let generator = c.hash(r#","generator":""#)?;
    let limits = c.hash(r#","limits":""#)?;
    c.exact(r#","previous":"start""#)?;
    let rows = c.events()?;
    let rows_digest = c.hash(r#","rows_digest":""#)?;
    let source = c.hash(r#","source":""#)?;
    (c.0 == r#","step":"Open","version":"0.1"}"#).then_some(Open {
        call,
        context,
        generator,
        limits,
        rows,
        rows_digest,
        source,
    })
}

fn continuation<'a, R, W>(pipe: &Pipe<R, W>, frame: &'a [u8]) -> Option<Cursor<'a>> {
    let mut c = Cursor::new(frame)?;
    if c.value(r#"{"call":""#)? != pipe.call
        || c.value(r#","context":""#)? != pipe.context
        || c.value(r#","previous":""#)? != pipe.previous
    {
        return None;
    }
    Some(c)
}

pub fn prepare<'a, R, W>(pipe: &Pipe<R, W>, frame: &'a [u8]) -> Option<&'a str> {
    let mut c = continuation(pipe, frame)?;
    let source = c.hash(r#","source":""#)?;
    (c.0 == r#","step":"Prepare","version":"0.1"}"#).then_some(source)
}

pub fn go<R, W>(pipe: &Pipe<R, W>, frame: &[u8], purpose: &str) -> Option<()> {
    let mut c = continuation(pipe, frame)?;
    (c.value(r#","purpose":""#)? == purpose && c.0 == r#","step":"Go","version":"0.1"}"#)
        .then_some(())
}

pub enum Stop {
    // 无法关联、输入损坏或流错误，不发送终帧。
    Abort,
    Reply(Fields<'static>, u8),
}

pub type Result<T> = std::result::Result<T, Stop>;
pub fn reject(at: &'static str, reason: &'static str, detail: &'static str) -> Stop {
    problem(at, reason, detail, "{}".into(), "{}".into())
}

fn problem(at: &str, reason: &str, detail: &str, resource: String, trace: String) -> Stop {
    Stop::Reply(
        vec![
            ("at", quote(at)),
            ("reason", quote(reason)),
            ("detail", quote(detail)),
            ("resource", resource),
            ("trace", trace),
        ],
        if reason == "violated" { 1 } else { 2 },
    )
}

fn dimension(resource: ReplayResource) -> &'static str {
    use ReplayResource::*;
    match resource {
        WorldBytes => "world_bytes",
        WorldNodes => "world_nodes",
        WorldDepth => "world_depth",
        TypeItems => "type_items",
        Rows => "rows",
        ValueCells => "value_cells",
        EvaluationSteps => "evaluation_steps",
        Comparisons => "comparisons",
        IntegerDigits => "integer_digits",
        DigitWork => "digit_work",
        TextBytes => "text_bytes",
        PathBytes => "path_bytes",
        OutputBytes => "output_bytes",
    }
}

pub fn failed(failure: Failure, first_digest: &str, second: Option<&str>) -> Stop {
    let (at, stage, rows_digest) = match failure.step {
        Step::First => ("tally", TALLY, first_digest),
        Step::Prepare => ("prepare", SELECT, ""),
        Step::Bind => ("bind", SELECT, ""),
        Step::Second => match second {
            Some(hash) => ("select", SELECT, hash),
            None => return Stop::Abort,
        },
        Step::Approve | Step::Finish => return Stop::Abort,
    };
    let mut trace = vec![];
    let mut reason = None;
    if let Some(t) = failure.trace {
        trace.push(("binding", stage.failed(&t, rows_digest)));
        if let Some(r) = t.record {
            reason = r.reason;
            trace.push((
                "record",
                record(r.outcome, &r.observation, &r.usage, &r.total),
            ));
        }
    }
    let mut resource = "{}".to_string();
    let (kind, detail) = match failure.error {
        Error::Compile => ("source", "compile"),
        Error::Input => ("binding", "rows"),
        Error::Binding if trace.len() == 2 => ("binding", "target"),
        Error::Binding if failure.step == Step::Bind => ("binding", "schema"),
        Error::Binding => ("binding", "identity"),
        Error::RowLimit => ("limit", "rows"),
        Error::Outcome(ReplayOutcome::TargetViolated) => match reason {
            Some(detail @ ("false" | "program-fault")) => ("violated", detail),
            _ => return Stop::Abort,
        },
        Error::Outcome(ReplayOutcome::InputRejected) => ("replay", "input"),
        Error::Outcome(ReplayOutcome::PreRejected) => ("replay", "pre"),
        Error::Outcome(ReplayOutcome::TargetNotViolated) | Error::Rejected => return Stop::Abort,
        Error::Replay(ReplayError::ResourceLimit { stage, resource: r }) => {
            let name = match stage {
                ReplayStage::Binding => "Binding",
                ReplayStage::World => "World",
                ReplayStage::Input => "Input",
                ReplayStage::Pre => "Pre",
                ReplayStage::Evaluation => "Evaluation",
                ReplayStage::Output => "Output",
                ReplayStage::Diagnosis => "Diagnosis",
                ReplayStage::Reduction => return Stop::Abort,
            };
            resource = object(vec![
                ("dimension", quote(dimension(r))),
                ("stage", quote(name)),
            ]);
            ("limit", "replay")
        }
        Error::Replay(ReplayError::NonCanonicalWorld { .. }) => ("replay", "noncanonical"),
        Error::Replay(_) => ("replay", "internal"),
    };
    problem(at, kind, detail, resource, object(trace))
}

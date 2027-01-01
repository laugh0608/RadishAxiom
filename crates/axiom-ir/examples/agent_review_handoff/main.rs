//! 每个公开合成窗口一个进程。只接受固定工作目录的两份程序和私有管道 0.1。
#![forbid(unsafe_code)]
mod binding;
mod protocol;
#[cfg(test)]
mod tests;
mod wire;

use binding::{LIMITS, POLICY, SELECT, Stage, TALLY, limits, mapping, purpose, record, usage};
use protocol::{Result, Stop, reject};
use radishaxiom_ir::surface::composition::{Output, pair};
use std::{
    cell::{Cell, OnceCell, RefCell},
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    process::ExitCode,
};
use wire::{MAX, Pipe, digest, generator};

fn source_file(stage: Stage) -> std::result::Result<Vec<u8>, &'static str> {
    let path = format!("{}.rax", stage.name);
    if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return Err("read");
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Darwin fcntl.h 的 O_NOFOLLOW 和 O_NONBLOCK。限本阶段 macOS 宿主。
        options.custom_flags(0x0100 | 0x0004);
    }
    let file = options.open(path).map_err(|_| "read")?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err("read");
    }
    let mut raw = Vec::new();
    file.take((MAX + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(|_| "read")?;
    Ok(raw)
}

type Source = std::result::Result<Vec<u8>, &'static str>;

fn checked(raw: Source, expected: &str, at: &'static str) -> Result<String> {
    let raw = raw.map_err(|detail| reject(at, "source", detail))?;
    if raw.len() > MAX {
        return Err(reject(at, "source", "size"));
    }
    if digest(&raw) != expected {
        return Err(reject(at, "binding", "identity"));
    }
    String::from_utf8(raw).map_err(|_| reject(at, "source", "encoding"))
}

fn report<R: Read, W: Write>(
    pipe: &mut Pipe<R, W>,
    step: &str,
    binding: String,
    out: Output<'_>,
) -> Result<()> {
    let obs = out.observation;
    let data = record(obs.outcome(), obs.artifact_digest(), obs.usage(), out.usage);
    pipe.send(
        step,
        vec![("binding", binding), ("record", data)],
        Some(out.rows),
    )
    .ok_or(Stop::Abort)
}

fn collect<T>(outcome: Result<T>, failure: &Cell<Option<Stop>>) -> Option<T> {
    match outcome {
        Ok(value) => Some(value),
        Err(error) => {
            failure.set(Some(error));
            None
        }
    }
}

fn execute<R: Read, W: Write>(
    pipe: &mut Pipe<R, W>,
    mut read: impl FnMut(Stage) -> Source,
) -> Result<()> {
    let start = pipe.receive().ok_or(Stop::Abort)?;
    let open = protocol::open(&start).ok_or(Stop::Abort)?;
    pipe.call = open.call.into();
    pipe.context = open.context.into();
    pipe.previous = digest(&start);
    let identity = generator();
    if identity.source_digest() != open.generator || limits(LIMITS) != open.limits {
        return Err(reject("open", "binding", "identity"));
    }
    if digest(open.rows) != open.rows_digest {
        return Err(reject("open", "binding", "rows"));
    }
    let tally = checked(read(TALLY), open.source, "open")?;
    let receiver = OnceCell::new();
    let bound = OnceCell::new();
    let channel = RefCell::new(pipe);
    let failure = Cell::new(None);

    // 三次回调串行借用同一管道。错帧或读写失败在回调内保留首错，外层不重试。
    let mut prepare = |out: Output<'_>| {
        let mut pipe = channel.borrow_mut();
        let binding = TALLY.live(out.meta, open.rows_digest).ok_or(Stop::Abort)?;
        report(&mut pipe, "Summary", binding, out)?;
        pipe.second_stage();
        let packet = pipe.receive().ok_or(Stop::Abort)?;
        let source = protocol::prepare(&pipe, &packet).ok_or(Stop::Abort)?;
        pipe.previous = digest(&packet);
        // 只有同次 Prepare 才允许读取接收程序，编译实例及世界由 pair 持有。
        let text = checked(read(SELECT), source, "prepare")?;
        Ok((SELECT.program(receiver.get_or_init(|| text)), POLICY))
    };

    let approve = |input: radishaxiom_ir::surface::composition::Bound<'_>| {
        let mut pipe = channel.borrow_mut();
        let map = mapping(input.mapping).ok_or_else(|| reject("bind", "binding", "mapping"))?;
        let rows_digest = digest(input.rows);
        let binding = SELECT
            .live(input.meta, &rows_digest)
            .ok_or_else(|| reject("bind", "binding", "schema"))?;
        pipe.send(
            "Bound",
            vec![
                ("binding", binding.clone()),
                ("mapping", map),
                ("first_total", usage(input.usage)),
            ],
            Some(input.rows),
        )
        .ok_or(Stop::Abort)?;
        let packet = pipe.receive().ok_or(Stop::Abort)?;
        protocol::go(&pipe, &packet, purpose(input.meta.diagnostic_only)).ok_or(Stop::Abort)?;
        if !pipe.eof() {
            return Err(Stop::Abort);
        }
        pipe.previous = digest(&packet);
        bound.set((rows_digest, binding)).map_err(|_| Stop::Abort)
    };

    let finish = |out: Output<'_>| {
        let (rows_digest, approved) = bound.get().ok_or(Stop::Abort)?;
        let actual = SELECT.live(out.meta, rows_digest).ok_or(Stop::Abort)?;
        if &actual != approved {
            return Err(Stop::Abort);
        }
        report(&mut channel.borrow_mut(), "Result", actual, out)
    };

    let result = pair(
        TALLY.program(&tally),
        open.rows,
        &identity,
        |out| collect(prepare(out), &failure),
        |input| collect(approve(input), &failure).is_some(),
        |out| collect(finish(out), &failure),
    );
    if let Some(problem) = failure.take() {
        return Err(problem);
    }
    result.map_err(|error| {
        protocol::failed(
            error,
            open.rows_digest,
            bound.get().map(|(hash, _)| hash.as_str()),
        )
    })
}

fn run<R: Read, W: Write>(mut pipe: Pipe<R, W>, read: impl FnMut(Stage) -> Source) -> u8 {
    match execute(&mut pipe, read) {
        Ok(()) => 0,
        Err(Stop::Reply(fields, code)) => {
            if pipe.send("Error", fields, None).is_some() {
                code
            } else {
                2
            }
        }
        Err(Stop::Abort) => 2,
    }
}

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some() {
        return ExitCode::from(2);
    }
    ExitCode::from(run(
        Pipe::new(io::stdin().lock(), io::stdout().lock()),
        source_file,
    ))
}

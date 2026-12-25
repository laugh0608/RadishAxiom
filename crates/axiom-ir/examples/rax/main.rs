//! 本地合成源码原型。无生产命令、宿主代码生成、后端调用或 Evidence 输出。
#![forbid(unsafe_code)]
use radishaxiom_ir::{
    query::GeneratorIdentity,
    replay::{ReplayLimits, ReplayOutcome, RowDiagnosis, RowIssue},
    surface::{self, Compiled},
};
use std::{
    env,
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
    process::ExitCode,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HELP: &str = "仓内 .rax 原型 · 仅使用公开合成输入
  rax check SOURCE [--target ID]   查看完整义务或按完整 ID 定位源码
  rax ir SOURCE                    输出规范 IR v0.2 原件
  rax obligations SOURCE           输出完整 P2 原件
  rax run SOURCE WORLD             在给定输入上重放保证
不执行求解器，不生成 Evidence，不给出全域证明。";
const FILE: usize = 1 << 20;
const LIMITS: ReplayLimits = ReplayLimits {
    ir_json: radishaxiom_ir::json::JsonLimits {
        max_input_bytes: FILE,
        max_values: 100_000,
        max_nesting: 128,
    },
    world_bytes: FILE,
    world_nodes: 100_000,
    world_depth: 128,
    type_items: 100_000,
    rows: 10_000,
    value_cells: 1_000_000,
    evaluation_steps: 1_000_000,
    comparisons: 1_000_000,
    integer_digits: 1_000,
    digit_work: 10_000_000,
    text_bytes: 4 * FILE,
    path_bytes: 4 * FILE,
    output_bytes: 2 * FILE,
};

fn read(path: &OsString, limit: usize) -> Result<Vec<u8>> {
    if !std::fs::metadata(path)?.is_file() {
        return Err("需要普通文件".into());
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(format!("文件超过 {limit} 字节").into());
    }
    Ok(bytes)
}

fn inventory(compiled: &Compiled, src: &str, id: Option<&str>) -> Result<String> {
    use std::fmt::Write;
    let ir = compiled.document().document_id();
    let set = compiled.obligations();
    if let Some(id) = id {
        compiled.locate(src, ir, id)?;
    }
    let mut report = format!(
        "源码 {}\nIR {ir}\nP2 {}\n义务数量 {} · 仅生成，未求解\n",
        compiled.source_digest(),
        set.artifact_digest(),
        set.obligations().len()
    );
    for o in set.obligations() {
        if id.is_some_and(|wanted| wanted != o.id()) {
            continue;
        }
        let loc = compiled.locate(src, ir, o.id())?;
        writeln!(
            report,
            "{} {} {}:{}",
            o.kind().as_str(),
            o.id(),
            loc.line,
            loc.column
        )?;
        if id.is_some() {
            writeln!(report, "  {:?}", &src[loc.bytes])?;
        }
    }
    Ok(report)
}

fn run(compiled: &Compiled, src: &str, world: &[u8]) -> Result<ExitCode> {
    let target = compiled.guarantee()?;
    let loc = compiled.locate(src, compiled.document().document_id(), target.id())?;
    let digest = radishaxiom_digest::digest_hex(include_bytes!("main.rs"));
    let generator = GeneratorIdentity::new(&format!("sha256:{digest}"))?;
    let (replay, output) = compiled.preview(world, &generator, LIMITS)?;
    let (status, code) = match replay.observation.outcome() {
        ReplayOutcome::InputRejected => ("输入拒绝，未检查保证", 2),
        ReplayOutcome::PreRejected => ("前提拒绝，未检查保证", 2),
        ReplayOutcome::TargetViolated => ("本次输入违反保证", 1),
        ReplayOutcome::TargetNotViolated => ("本次输入未违反保证", 0),
    };
    eprintln!("离线重放 · {status} · 仅限给定输入，未求解");
    match replay.observation.outcome() {
        ReplayOutcome::PreRejected => {
            let pre = compiled.precondition_location(src)?;
            eprintln!("前提 {}:{}", pre.line, pre.column);
        }
        ReplayOutcome::InputRejected => {}
        _ => eprintln!("保证 {}:{}  {}", loc.line, loc.column, target.id()),
    }
    if let Some(reason) = replay.reason {
        eprintln!("原因 {reason}");
    }
    if let RowDiagnosis::Explained(row) = &replay.diagnosis {
        match &row.issue {
            RowIssue::MissingRow => eprintln!("键 {:?} 缺行", row.key),
            RowIssue::ValueMismatch {
                field,
                expected,
                actual,
                ..
            } => eprintln!(
                "键 {:?} 的 {} 应为 {}，实际为 {}",
                row.key,
                field,
                expected.as_str(),
                actual.as_str()
            ),
            _ => eprintln!("键 {:?} 的行与保证不符", row.key),
        }
    }
    if let Some(loc) = compiled.implementation_location(src, &replay)? {
        eprintln!(
            "相关实现 {}:{}  {:?}",
            loc.line, loc.column, &src[loc.bytes]
        );
    }
    if code == 0 {
        let mut out = io::stdout().lock();
        out.write_all(output.as_bytes())?;
        out.flush()?;
    }
    Ok(ExitCode::from(code))
}

fn dispatch(args: &[OsString]) -> Result<ExitCode> {
    if let [flag] = args
        && flag == "--help"
    {
        println!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    }
    let [op, path, rest @ ..] = args else {
        return Err(HELP.into());
    };
    let raw = read(path, surface::SOURCE_LIMIT)?;
    let src = std::str::from_utf8(&raw)?;
    let compiled = surface::compile(src)?;
    let mut out = io::stdout();
    match (op.to_str(), rest) {
        (Some("ir"), []) => out.write_all(compiled.document().canonical_bytes())?,
        (Some("obligations"), []) => out.write_all(compiled.obligations().canonical_bytes())?,
        (Some("check"), []) => out.write_all(inventory(&compiled, src, None)?.as_bytes())?,
        (Some("check"), [flag, id]) if flag == "--target" => {
            let target = id.to_str().ok_or("义务 ID 需要 UTF-8")?;
            out.write_all(inventory(&compiled, src, Some(target))?.as_bytes())?;
        }
        (Some("run"), [world]) => return run(&compiled, src, &read(world, FILE)?),
        _ => return Err(HELP.into()),
    }
    out.flush()?;
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match dispatch(&env::args_os().skip(1).collect::<Vec<_>>()) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("rax 原型 · {err}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use radishaxiom_ir::replay::{
        ReplayError, ReplayInput, ReplayProfile, ReplayResource, ReplayStage, ReplayWorldInput,
        replay_target,
    };
    const HELLO: &str = include_str!("hello.rax");
    const WORLD: &[u8] = include_bytes!("hello.world.jcs");

    fn generator() -> GeneratorIdentity {
        GeneratorIdentity::new(&format!(
            "sha256:{}",
            radishaxiom_digest::digest_hex(include_bytes!("main.rs"))
        ))
        .unwrap()
    }

    #[test]
    fn text_view_preserves_the_target_observation_and_respects_the_output_limit() {
        let c = surface::compile(HELLO).unwrap();
        assert_eq!(c.obligations().obligations().len(), 8);
        let g = generator();
        let base = replay_target(
            ReplayProfile::MapFilterV0_1,
            ReplayInput {
                document: c.document(),
                obligations: c.obligations(),
                obligation_id: c.guarantee().unwrap().id(),
                generator: &g,
                world: ReplayWorldInput::Provided(WORLD),
            },
            LIMITS,
        )
        .unwrap();
        let (r, s) = c.preview(WORLD, &g, LIMITS).unwrap();
        assert_eq!(s, "Hello World\n");
        assert_eq!(base.canonical_bytes(), r.observation.canonical_bytes());
        assert_eq!(base.usage(), r.observation.usage());
        assert_eq!(base.usage().output_bytes + s.len(), r.usage.output_bytes);
        let mut exact = LIMITS;
        // 限额的十进制表示也进入观察字节。先按实际位数重算一次。
        exact.output_bytes = r.usage.output_bytes;
        exact.output_bytes = c.preview(WORLD, &g, exact).unwrap().0.usage.output_bytes;
        assert_eq!(
            c.preview(WORLD, &g, exact).unwrap().0.usage.output_bytes,
            exact.output_bytes
        );
        assert_eq!(c.preview(WORLD, &g, exact).unwrap().1, s);
        exact.output_bytes -= 1;
        assert!(matches!(
            c.preview(WORLD, &g, exact),
            Err(ReplayError::ResourceLimit {
                stage: ReplayStage::Diagnosis,
                resource: ReplayResource::OutputBytes
            })
        ));
    }

    #[test]
    fn failed_or_empty_replay_never_invents_a_greeting() {
        let program = HELLO.replace("message: \"Hello World\"", "message: \"different\"");
        let (fail, s) = surface::compile(&program)
            .unwrap()
            .preview(WORLD, &generator(), LIMITS)
            .unwrap();
        assert_eq!(fail.observation.outcome(), ReplayOutcome::TargetViolated);
        assert!(s.is_empty());
        let raw = std::str::from_utf8(WORLD).unwrap();
        let start = raw.find("\"rows\":[").unwrap() + 8;
        let end = raw.find("],\"table_type\"").unwrap();
        let empty = format!("{}{}", &raw[..start], &raw[end..]);
        let (pass, s) = surface::compile(HELLO)
            .unwrap()
            .preview(empty.as_bytes(), &generator(), LIMITS)
            .unwrap();
        assert_eq!(pass.observation.outcome(), ReplayOutcome::TargetNotViolated);
        assert!(s.is_empty());
    }

    #[test]
    fn control_characters_are_escaped_in_the_display() {
        let src = HELLO.replace("Hello World", r"first\nsecond\u001b");
        let (_, s) = surface::compile(&src)
            .unwrap()
            .preview(WORLD, &generator(), LIMITS)
            .unwrap();
        assert_eq!(s.lines().count(), 1);
        assert!(!s.contains('\x1b'));
        assert!(s.contains(r"first\nsecond"));
    }
}

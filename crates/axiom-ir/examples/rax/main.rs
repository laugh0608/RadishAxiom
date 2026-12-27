//! 本地合成源码原型。无生产命令、宿主代码生成、后端调用或 Evidence 输出。
#![forbid(unsafe_code)]
mod diagnostic;
mod scalar;
mod scalar_output;
use diagnostic::excerpt;
use radishaxiom_ir::{
    query::GeneratorIdentity,
    replay::{ReferenceState, ReplayLimits, ReplayOutcome, RowIssue},
    surface::{self, Compiled, PreconditionDiagnostic},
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
  rax check SOURCE                 查看入口的检查目标和位置
  rax check SOURCE --target ID     按完整表义务 ID 定位源码
  rax compare OLD NEW              对照两个纯文本程序，重查原保证
  rax view SOURCE                  从纯函数表示生成可读源码并回译核对
  rax ir SOURCE                    输出表转换的规范 IR v0.2 原件
  rax obligations SOURCE           输出表转换的完整 P2 原件
  rax run SOURCE                   无参运行纯文本 main，核对返回值保证
  rax run SOURCE [--show-conflict] WORLD        在规范世界文件上重放保证
  rax run SOURCE [--show-conflict] --rows FILE  从 JSON 行构造输入，传 - 从标准输入读取
  --show-conflict  仅表转换可用，默认关闭。在原诊断后追加本次输入的规范冲突（若有）
  仓库根目录执行 ./scripts/rax demo hello-main 运行纯文本问候，./scripts/rax demo hello 运行表问候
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
    read_bounded(File::open(path)?, limit)
}

fn read_bounded(input: impl Read, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    input.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(format!("输入超过 {limit} 字节").into());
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

fn related(label: &str, src: &str, loc: surface::Location) {
    let expr = &src[loc.bytes.clone()];
    if expr.len() <= 104 && !expr.contains("//") && !expr.contains(['"', '\n', '\r']) {
        eprintln!("{label} {}:{}  {expr:?}", loc.line, loc.column);
    } else {
        eprintln!("{label} {}:{}", loc.line, loc.column);
    }
    eprintln!("{}", excerpt(src, &loc.bytes));
}

fn rejected(src: &str, detail: PreconditionDiagnostic<'_>) {
    match detail {
        PreconditionDiagnostic::Direct(failure) => {
            related("失败条件", src, failure.condition);
            eprintln!(
                "键 {} · 左值 {} · 右值 {}",
                failure.key, failure.left, failure.right
            );
        }
        PreconditionDiagnostic::Missing { lookup, key, query } => {
            related("前提查找", src, lookup);
            eprintln!("关联记录缺失 · 行键 {key} · 查找键 {query}");
        }
        PreconditionDiagnostic::Unexpected { lookup, key, query } => {
            related("前提查找", src, lookup);
            eprintln!("不应命中却命中 · 行键 {key} · 查找键 {query}");
        }
        PreconditionDiagnostic::Mismatch {
            lookup,
            query,
            failure,
        } => {
            related("前提查找", src, lookup);
            eprintln!("命中后条件不成立 · 行键 {} · 查找键 {query}", failure.key);
            related("失败条件", src, failure.condition);
            eprintln!("左值 {} · 右值 {}", failure.left, failure.right);
        }
    }
}

fn run(compiled: &Compiled, src: &str, world: &[u8], show_conflict: bool) -> Result<ExitCode> {
    let digest = radishaxiom_digest::digest_hex(include_bytes!("main.rs"));
    let generator = GeneratorIdentity::new(&format!("sha256:{digest}"))?;
    let terminal = compiled.preview_for_terminal(world, &generator, LIMITS, show_conflict)?;
    let replay = terminal.replay();
    let (status, code) = match replay.observation.outcome() {
        ReplayOutcome::InputRejected => ("输入拒绝，未检查保证", 2),
        ReplayOutcome::PreRejected => ("前提拒绝，未检查保证 · 未执行转换", 2),
        ReplayOutcome::TargetViolated => ("本次输入违反保证", 1),
        ReplayOutcome::TargetNotViolated => ("本次输入未违反保证", 0),
    };
    eprintln!("离线重放 · {status} · 仅限给定输入，未求解");
    match replay.observation.outcome() {
        ReplayOutcome::PreRejected => {
            let pre = compiled.precondition_location(src)?;
            eprintln!(
                "前提 {}:{}\n{}",
                pre.line,
                pre.column,
                excerpt(src, &pre.bytes)
            );
            if let Some(detail) = compiled.precondition_diagnostic(src, replay)? {
                rejected(src, detail);
            }
        }
        ReplayOutcome::InputRejected => {}
        _ => {
            let target = compiled.guarantee()?;
            let loc = compiled.locate(src, compiled.document().document_id(), target.id())?;
            eprintln!("保证 {}:{}  {}", loc.line, loc.column, target.id());
            if code == 1 {
                eprintln!("{}", excerpt(src, &loc.bytes));
            }
        }
    }
    if let Some(reason) = replay.reason {
        let hint = match reason {
            "duplicate-key" => " · 输入表的主键重复",
            "enum-member" => " · 请核对枚举成员的拼写",
            "range" => " · 整数超出声明范围",
            "capacity" => " · 表的行数超过容量",
            "false" if code == 1 => " · 保证表达式的值为假",
            "false" => " · 前提表达式的值为假",
            "fault" => " · 前提求值失败",
            "program-fault" => " · 转换求值失败",
            _ => "",
        };
        eprintln!("原因 {reason}{hint}");
    }
    if code == 2 {
        return Ok(ExitCode::from(code));
    }
    if let Some(n) = surface::join_match_count(replay) {
        eprintln!("连接要求每行恰好匹配 1 行，本次匹配 {n} 行");
        related("连接条件", src, compiled.join_condition(src)?);
    }
    let locations = compiled.failure_locations(src, replay)?;
    let output_lookup = locations.lookup.is_some();
    if let Some(loc) = locations.lookup {
        related("保证查找", src, loc);
    }
    if let Some(row) = locations.row {
        if let Some(reference) = &row.reference {
            eprint!(
                "行键 {:?} · 查询字段 {} · 查找键 {:?} · ",
                row.key, reference.field, reference.key
            );
            if let ReferenceState::Hit { key } = &reference.state {
                eprint!("命中行 {key:?}");
            }
        }
        match &row.issue {
            RowIssue::MissingRow => match row.reference.as_ref().map(|r| &r.state) {
                Some(ReferenceState::Missing) => eprintln!("被引用行不存在"),
                Some(ReferenceState::Filtered { .. }) => eprintln!("被引用行已被筛掉"),
                _ => eprintln!("键 {:?} 缺行", row.key),
            },
            RowIssue::UnexpectedRow if row.reference.is_some() => eprintln!("，不应命中却命中"),
            RowIssue::UnexpectedRow if output_lookup => {
                eprintln!("键 {:?} 不应命中却命中", row.key);
            }
            RowIssue::ValueMismatch {
                field,
                expected,
                actual,
                operands: [(x, a), (y, b)],
            } => {
                if row.reference.is_none() {
                    eprint!("键 {:?}", row.key);
                }
                eprintln!(
                    " 的 {field} 应为 {}，实际为 {}",
                    expected.as_str(),
                    actual.as_str()
                );
                if let Some((left, right)) = locations.values {
                    eprintln!("操作数 {x}={} · {y}={}", a.as_str(), b.as_str());
                    eprintln!("左值 {left} · 右值 {right}");
                }
            }
            RowIssue::LookupEnumMismatch {
                output_field,
                expected,
                actual,
                ..
            } => {
                eprintln!(
                    "键 {:?} 的 {} 应为 {:?}，实际为 {:?}",
                    row.key, output_field, expected, actual
                );
            }
            RowIssue::MissingGroupRow {
                group_field,
                group_key,
            } => {
                eprintln!("按输入字段 {group_field}={group_key:?} 查找时，输出缺行");
            }
            RowIssue::AggregateMismatch {
                group_field,
                group_key,
                output_field,
                expected,
                actual,
                ..
            } => {
                eprintln!(
                    "分组 {group_field}={group_key:?} 的 {output_field} 应为 {}，实际为 {}",
                    expected.as_str(),
                    actual.as_str()
                );
            }
            _ => eprintln!("{row}"),
        }
    }
    if let Some(loc) = locations.equality {
        related("失败等式", src, loc);
    }
    if let Some(loc) = locations.implementation {
        related("相关实现", src, loc);
    }
    if let Some(loc) = locations.prepared {
        related("分组前映射", src, loc);
    }
    if let Some((title, body)) = terminal.conflict_hint() {
        let mut err = io::stderr().lock();
        err.write_all(title.as_bytes())?;
        err.write_all(body.as_bytes())?;
        err.flush()?;
    }
    if code == 0 {
        let mut out = io::stdout().lock();
        out.write_all(terminal.output().as_bytes())?;
        out.flush()?;
    }
    Ok(ExitCode::from(code))
}

fn load_source(path: &OsString) -> Result<(String, surface::Entry)> {
    let source = String::from_utf8(read(path, surface::SOURCE_LIMIT)?)?;
    let entry = surface::compile_entry(&source).map_err(|err| -> Box<dyn std::error::Error> {
        if let Some(d) = err.downcast_ref::<surface::Diagnostic>() {
            format!("{d}\n{}", excerpt(&source, &d.bytes)).into()
        } else {
            err
        }
    })?;
    Ok((source, entry))
}

// 仅当后面还有输入时识别一次前缀。单独的同名 WORLD 和 --rows 后的 FILE 都是路径。
fn table_options<'a>(op: &OsString, args: &'a [OsString]) -> (bool, &'a [OsString]) {
    match args {
        [flag, input @ ..] if op == "run" && flag == "--show-conflict" && !input.is_empty() => {
            (true, input)
        }
        _ => (false, args),
    }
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
    if op == "compare" {
        let [new] = rest else {
            return Err("用法 ./scripts/rax compare OLD NEW".into());
        };
        return scalar::compare(path, new);
    }
    let (source, entry) = load_source(path)?;
    let src = source.as_str();
    let compiled = match entry {
        surface::Entry::Transform(compiled) => compiled,
        surface::Entry::Text(text) => return scalar::dispatch(&text, src, op, rest),
    };
    let (show_conflict, rest) = table_options(op, rest);
    let mut out = io::stdout();
    match (op.to_str(), rest) {
        (Some("ir"), []) => out.write_all(compiled.document().canonical_bytes())?,
        (Some("obligations"), []) => out.write_all(compiled.obligations().canonical_bytes())?,
        (Some("check"), []) => out.write_all(inventory(&compiled, src, None)?.as_bytes())?,
        (Some("check"), [flag, id]) if flag == "--target" => {
            let target = id.to_str().ok_or("义务 ID 需要 UTF-8")?;
            out.write_all(inventory(&compiled, src, Some(target))?.as_bytes())?;
        }
        (Some("run"), [flag, file]) if flag == "--rows" => {
            let rows = if file == "-" {
                read_bounded(io::stdin().lock(), FILE)?
            } else {
                read(file, FILE)?
            };
            return run(&compiled, src, &compiled.input_world(&rows)?, show_conflict).map_err(
                |err| {
                    if matches!(
                        err.downcast_ref::<radishaxiom_ir::replay::ReplayError>(),
                        Some(radishaxiom_ir::replay::ReplayError::NonCanonicalWorld { .. })
                    ) {
                        format!("{err} · 请检查各输入表是否按主键升序排列").into()
                    } else {
                        err
                    }
                },
            );
        }
        (Some("run"), [world]) if world != "--rows" => {
            return run(&compiled, src, &read(world, FILE)?, show_conflict);
        }
        _ => return Err(HELP.into()),
    }
    out.flush()?;
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match dispatch(&env::args_os().skip(1).collect::<Vec<_>>()) {
        Ok(code) => code,
        Err(err) => {
            if writeln!(io::stderr().lock(), "rax 原型 · {err}").is_err() {
                return ExitCode::from(2);
            }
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
    fn conflict_option_does_not_consume_a_file_name() {
        let flag = "--show-conflict";
        for (op, args, enabled) in [
            ("run", vec![flag], false),
            ("run", vec!["--rows", flag], false),
            ("run", vec![flag, flag], true),
            ("run", vec![flag, "--rows", flag], true),
            ("run", vec![flag, "--rows", "-"], true),
            ("run", vec!["world", flag], false),
            ("check", vec![flag, "--target", "id"], false),
        ] {
            let args: Vec<_> = args.into_iter().map(OsString::from).collect();
            let (show, input) = table_options(&op.into(), &args);
            assert_eq!(show, enabled);
            assert_eq!(input, &args[usize::from(enabled)..]);
        }
    }

    #[test]
    fn relational_examples_match_frozen_artifacts_and_direct_replay() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let examples = root.join("examples/rax");
        for (bench, name, profile, variants) in [
            (
                "ax-b02",
                "tiers",
                ReplayProfile::MapFilterJoinV0_2,
                ["correct", "wrong-region-join", "wrong-constant-tier"],
            ),
            (
                "ax-b03",
                "usage",
                ReplayProfile::MapFilterJoinGroupV0_3,
                ["correct", "wrong-single-group", "wrong-unit-sum"],
            ),
        ] {
            let rows = std::fs::read(examples.join(format!("{name}.json"))).unwrap();
            for variant in variants {
                let correct = variant == "correct";
                let file = if correct {
                    format!("{name}.rax")
                } else {
                    format!("{name}-{variant}.rax")
                };
                let src = std::fs::read_to_string(examples.join(file)).unwrap();
                let c = surface::compile(&src).unwrap();
                let frozen = format!("{bench}-{variant}.jcs");
                for (dir, bytes) in [
                    (
                        "tests/fixtures/v0.2/migrated",
                        c.document().canonical_bytes(),
                    ),
                    (
                        "../../contracts/ir-derived-obligations-v0.2/sets",
                        c.obligations().canonical_bytes(),
                    ),
                ] {
                    let path = root.join(dir).join(&frozen);
                    assert!(std::fs::read(&path).unwrap() == bytes, "{}", path.display());
                }
                for target in c.obligations().obligations() {
                    let pos = c
                        .locate(&src, c.document().document_id(), target.id())
                        .unwrap();
                    assert!(!src[pos.bytes].is_empty());
                }
                let world = c.input_world(&rows).unwrap();
                let g = generator();
                let direct = replay_target(
                    profile,
                    ReplayInput {
                        document: c.document(),
                        obligations: c.obligations(),
                        obligation_id: c.guarantee().unwrap().id(),
                        generator: &g,
                        world: ReplayWorldInput::Provided(&world),
                    },
                    LIMITS,
                )
                .unwrap();
                let (preview, output) = c.preview(&world, &g, LIMITS).unwrap();
                assert_eq!(
                    direct.canonical_bytes(),
                    preview.observation.canonical_bytes()
                );
                let expected = if correct {
                    ReplayOutcome::TargetNotViolated
                } else {
                    ReplayOutcome::TargetViolated
                };
                assert_eq!(direct.outcome(), expected);
                assert_eq!(output.is_empty(), !correct);
            }
        }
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

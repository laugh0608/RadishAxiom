//! 无参入口的命令只接收源码。写出和诊断留在驱动里。
use super::{Result, excerpt, scalar_output};
use radishaxiom_ir::surface::{TextEntry, TextGoal, TextOutcome};
use std::{
    ffi::{OsStr, OsString},
    io::{self, Write},
    process::ExitCode,
};

pub(super) fn dispatch(
    entry: &TextEntry,
    source: &str,
    op: &OsStr,
    rest: &[OsString],
) -> Result<ExitCode> {
    match (op.to_str(), rest) {
        (Some("check"), []) => {
            let report = inventory(entry, source)?;
            let mut out = io::stdout().lock();
            out.write_all(report.as_bytes())?;
            out.flush()?;
            Ok(ExitCode::SUCCESS)
        }
        (Some("run"), []) => run(
            entry,
            source,
            &mut io::stdout().lock(),
            &mut io::stderr().lock(),
        ),
        (Some("run"), _) => Err("main 不接受世界文件、行输入或参数".into()),
        _ => Err("纯文本入口仅支持 check SOURCE 与 run SOURCE，没有表 IR、P2 或表目标 ID".into()),
    }
}

fn inventory(entry: &TextEntry, source: &str) -> Result<String> {
    use std::fmt::Write;
    let targets = entry.targets();
    let mut report = format!(
        "源码 {}\n无参纯文本 main · 义务数量 {} · 仅列出目标，未比较返回值，未求解\n",
        entry.source_digest(),
        targets.len()
    );
    for target in targets {
        let loc = entry.locate(source, target)?;
        let label = match target.goal() {
            TextGoal::Entry => "入口与绑定",
            TextGoal::EmptyEffects => "效果为空",
            TextGoal::UniqueReturn => "唯一返回与来源",
            TextGoal::Postcondition => "后置条件",
        };
        writeln!(report, "{label} {}:{}", loc.line, loc.column)?;
    }
    Ok(report)
}

fn run(
    entry: &TextEntry,
    source: &str,
    out: &mut impl Write,
    diagnostics: &mut impl Write,
) -> Result<ExitCode> {
    let code = match entry.evaluate(source)? {
        TextOutcome::Satisfied(value) => {
            scalar_output::deliver(out, value)?;
            writeln!(
                diagnostics,
                "纯文本 main · 本次返回值满足保证 · 已写出并刷新，未求解"
            )?;
            ExitCode::SUCCESS
        }
        TextOutcome::Violated {
            expected,
            returned,
            guarantee,
            body,
        } => {
            // 正文仍由用户在本地查阅。长度和首个分歧均以 Unicode 标量计。
            let common = expected
                .chars()
                .zip(returned.chars())
                .take_while(|(a, b)| a == b)
                .count();
            writeln!(
                diagnostics,
                "纯文本 main · 本次返回值违反保证 · 第 {} 个字符起不同，要求 {} 个，实际 {} 个，未求解",
                common + 1,
                expected.chars().count(),
                returned.chars().count()
            )?;
            for (label, loc) in [("保证", guarantee), ("相关实现", body)] {
                writeln!(
                    diagnostics,
                    "{label} {}:{}\n{}",
                    loc.line,
                    loc.column,
                    excerpt(source, &loc.bytes)
                )?;
            }
            ExitCode::from(1)
        }
    };
    diagnostics.flush()?;
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use radishaxiom_ir::surface::{Entry, compile_entry};

    const HELLO: &str = include_str!("hello-main.rax");

    fn text(source: &str) -> TextEntry {
        let Entry::Text(entry) = compile_entry(source).unwrap() else {
            panic!("expected a text entry");
        };
        entry
    }

    #[test]
    fn mismatch_never_writes_output_or_echoes_the_literal() {
        let src = HELLO.replace(r#"return "Hello World""#, r#"return "Hello \u001bMASKME""#);
        let mut out = Vec::new();
        let mut log = Vec::new();
        assert_eq!(
            run(&text(&src), &src, &mut out, &mut log).unwrap(),
            ExitCode::from(1)
        );
        assert!(out.is_empty());
        let status = String::from_utf8(log).unwrap();
        assert!(status.contains("第 7 个字符起不同"));
        assert!(status.contains("保证 5:1") && status.contains("相关实现 8:5"));
        assert!(!status.contains("MASKME") && !status.contains("Hello World"));
    }

    #[test]
    fn delivery_and_diagnostic_failures_do_not_return_success() {
        let entry = text(HELLO);
        let mut prefix = [0; 2];
        let mut diagnostics = Vec::new();
        let err = run(&entry, HELLO, &mut prefix.as_mut_slice(), &mut diagnostics).unwrap_err();
        assert_eq!(&prefix, b"He");
        assert!(err.to_string().contains("已确认写入 2/12 字节"));
        assert!(diagnostics.is_empty());

        let mut out = Vec::new();
        let mut broken: &mut [u8] = &mut [];
        assert!(run(&entry, HELLO, &mut out, &mut broken).is_err());
        assert_eq!(out, b"Hello World\n");
    }
}

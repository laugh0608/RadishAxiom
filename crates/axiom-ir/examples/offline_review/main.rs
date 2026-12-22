//! 仓内合成文件审阅。这里只负责参数、限额和展示，不读取预期结果或执行求解器。
#![forbid(unsafe_code)]

mod diagnostics;
mod inventory;
mod limits;
#[cfg(test)]
mod tests;

use radishaxiom_ir::{
    declarations::Label,
    document::{CanonicalDocument, check_canonical_document},
    obligations::{ObligationProfile, generate_obligations},
    query::GeneratorIdentity,
    verification::{
        InputLabelRequirement, explain_obligation_context, inspect_input_labels,
        preview_verification,
    },
    version::IrVersion,
};
use std::{
    env,
    ffi::{OsStr, OsString},
    fmt::{self, Write as _},
    fs::{self, File},
    io::{self, Read, Write as _},
    process::ExitCode,
};

const USAGE: &str = "用法
  offline_review inspect IR [--target ID]
  offline_review compare [--require-sensitive INPUT FIELD]... BEFORE AFTER WORLD
--target 使用本候选清单中的完整义务 ID。公开字段会展开表达式和字面量。
仅用本地合成文件。0 表示审阅完成，输入拒绝、前提未通过和目标违反均须看报告。
未声明外部要求的字段无法审查漏标。公开声明可能导致输出行值。";
const MAX_RULES: usize = 32;
const SCOPE: &str = "仓内离线审阅 · IR v0.2 · P2 VerificationV0_2 · 不生成 Evidence";

fn read_file(path: &OsStr, role: &str) -> Result<Vec<u8>, String> {
    let io_error = |e: io::Error| format!("{role} 文件读取失败，{:?}", e.kind());
    if !fs::metadata(path).map_err(io_error)?.is_file() {
        return Err(format!("{role} 需要普通文件"));
    }
    // 即使文件在读取期间增长，也只多读一个字节来区分恰好达到上限与超限。
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(io_error)?
        .take(limits::FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() > limits::FILE {
        return Err(format!("{role} 文件超限，最多 {} 字节", limits::FILE));
    }
    Ok(bytes)
}

fn checked(bytes: &[u8]) -> Result<CanonicalDocument, String> {
    let doc = check_canonical_document(bytes, limits::JSON).map_err(diagnostics::document)?;
    if doc.version() != IrVersion::V0_2 {
        return Err(format!("不支持 IR v{}", doc.version().as_str()));
    }
    Ok(doc)
}

#[derive(Default)]
struct Report(String);

impl fmt::Write for Report {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if s.len() > limits::REPORT - self.0.len() {
            return Err(fmt::Error);
        }
        self.0.push_str(s);
        Ok(())
    }
}

fn inspect(bytes: &[u8], target: Option<&str>) -> Result<String, String> {
    let doc = checked(bytes)?;
    let set = generate_obligations(&doc, ObligationProfile::VerificationV0_2, limits::P2)
        .map_err(diagnostics::obligations)?;
    let mut out = Report::default();
    inventory::render(&doc, &set, target, limits::JSON, &mut out)?;
    writeln!(out, "{SCOPE}").map_err(|_| "报告预算超限")?;
    if let Some(id) = target {
        let context =
            explain_obligation_context(&doc, &set, id, limits::JSON, limits::REPORT - out.0.len())
                .map_err(diagnostics::explanation)?;
        out.0.push_str(&context);
    }
    Ok(out.0)
}

fn generator() -> Result<GeneratorIdentity, String> {
    // 仅声明本示例入口源文件的原始字节摘要，不代表完整构建或认证。
    let digest = radishaxiom_digest::digest_hex(include_bytes!("main.rs"));
    GeneratorIdentity::new(&format!("sha256:{digest}")).map_err(|_| "生成器声明无效".into())
}

fn check_labels(bytes: &[u8], rules: &[InputLabelRequirement<'_>]) -> Result<usize, String> {
    let review = inspect_input_labels(&checked(bytes)?, rules, limits::REPORT)
        .map_err(diagnostics::explanation)?;
    if review.missed > 0 {
        return Err(format!("敏感字段漏标 {} 项，未读取输入世界", review.missed));
    }
    Ok(review.unknown)
}

fn compare(
    before: &[u8],
    after: &[u8],
    world_path: &OsStr,
    rules: &[InputLabelRequirement<'_>],
) -> Result<String, String> {
    let mut out = Report::default();
    writeln!(out, "{SCOPE}").map_err(|_| "报告预算超限")?;
    if rules.is_empty() {
        writeln!(out, "未提供外部字段要求，漏标未确定。").map_err(|_| "报告预算超限")?;
    } else {
        for (side, bytes) in [("原始", before), ("候选", after)] {
            let unknown = check_labels(bytes, rules).map_err(|e| format!("{side} {e}"))?;
            writeln!(
                out,
                "{side}输入标签 · 指定的 {} 项敏感声明一致，另有 {unknown} 项未确定。",
                rules.len()
            )
            .map_err(|_| "报告预算超限")?;
        }
    }
    let world = read_file(world_path, "输入世界")?;
    let generator = generator()?;
    let preview = |bytes| {
        preview_verification(bytes, &world, &generator, None, limits::PREVIEW)
            .map_err(diagnostics::preview)
    };
    let left = preview(before).map_err(|e| format!("原始 {e}"))?;
    let right = preview(after).map_err(|e| format!("候选 {e}"))?;
    writeln!(
        out,
        "未执行求解器 · 缺少实际结果的目标，原始 {} 项，候选 {} 项。",
        left.pending_targets().count(),
        right.pending_targets().count()
    )
    .map_err(|_| "报告预算超限")?;
    let change = left
        .explain_change(&right, limits::REPORT - out.0.len())
        .map_err(diagnostics::explanation)?;
    out.0.push_str(&change);
    Ok(out.0)
}

fn run(args: &[OsString]) -> Result<String, String> {
    match args {
        [cmd] if cmd == "--help" => Ok(format!(
            "{USAGE}\n{SCOPE} · P4-B MapFilterV0_1\n生成器声明为 main.rs 摘要 {}\n文件 {} 字节，报告 {} 字节，外部要求至多 {MAX_RULES} 项。每侧预算如下\n{:#?}\n",
            generator()?.source_digest(),
            limits::FILE,
            limits::REPORT,
            limits::PREVIEW
        )),
        [cmd, ir, options @ ..]
            if cmd == "inspect" && !ir.as_encoded_bytes().starts_with(b"--") =>
        {
            let target = match options {
                [] => None,
                [flag, id] if flag == "--target" => Some(id.to_str().ok_or("需要完整义务 ID")?),
                _ => return Err(USAGE.into()),
            };
            inspect(&read_file(ir, "IR")?, target)
        }
        [cmd, rest @ ..] if cmd == "compare" => {
            let mut rules = Vec::new();
            let mut rest = rest;
            while let [flag, input, field, tail @ ..] = rest {
                if flag != "--require-sensitive" {
                    break;
                }
                if rules.len() == MAX_RULES {
                    return Err(format!("外部字段要求超限，最多 {MAX_RULES} 项"));
                }
                rules.push(InputLabelRequirement {
                    input: input.to_str().ok_or("输入名应为 UTF-8")?,
                    field: field.to_str().ok_or("字段名应为 UTF-8")?,
                    expected: Label::Sensitive,
                });
                rest = tail;
            }
            let [before, after, world] = rest else {
                return Err(USAGE.into());
            };
            if rest
                .iter()
                .any(|arg| arg.as_encoded_bytes().starts_with(b"--"))
            {
                return Err(USAGE.into());
            }
            compare(
                &read_file(before, "原始 IR")?,
                &read_file(after, "候选 IR")?,
                world,
                &rules,
            )
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let result = run(&env::args_os().skip(1).collect::<Vec<_>>()).and_then(|report| {
        let mut stdout = io::stdout().lock();
        stdout
            .write_all(report.as_bytes())
            .and_then(|()| stdout.flush())
            .map_err(|e| format!("报告写入失败，{:?}", e.kind()))
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

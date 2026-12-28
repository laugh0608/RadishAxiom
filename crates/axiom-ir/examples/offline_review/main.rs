//! 仓内合成文件审阅。这里只负责参数、限额和展示，不读取预期结果或执行求解器。
#![forbid(unsafe_code)]

mod batch;
mod diagnostics;
mod inventory;
mod limits;
#[cfg(test)]
mod tests;

use radishaxiom_ir::{
    declarations::Label,
    document::{CanonicalDocument, check_canonical_document},
    obligations::{ObligationKind, ObligationProfile, ObligationSet, generate_obligations},
    query::GeneratorIdentity,
    replay::{
        NONINTERFERENCE_REPLAY_PROFILE, NoninterferenceReplayInput, NoninterferenceReplayProfile,
        REPLAY_PROFILE, REPLAY_PROFILE_V0_2, REPLAY_PROFILE_V0_3, ReplayInput, ReplayProfile,
        ReplayWorldInput,
    },
    verification::{
        InputLabelRequirement, explain_direct_replay, explain_obligation_context,
        explain_pair_replay, inspect_input_labels, preview_verification,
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
  offline_review compare [--check-original-guarantees] [--require-sensitive INPUT FIELD]... BEFORE AFTER WORLD
  offline_review replay [--require-sensitive INPUT FIELD]... IR WORLD --profile PROFILE --target ID [--reduce]
  offline_review replay [--require-sensitive INPUT FIELD]... IR LEFT RIGHT --profile PAIR_PROFILE --target ID [--reduce]
  offline_review batch [--require-sensitive INPUT FIELD]... WORLD IR [IR ...] [--manifest | --summary | --check SUMMARY MANIFEST ...]
--check-original-guarantees 仅用于 compare，默认关闭。用原保证核对同次预览的候选输出。
仅限本次公开输入，材料不全、前提拒绝或额外预算不足时保留原报告。没有附加段不表示通过。
--target 使用本候选清单中的完整义务 ID。公开字段会展开表达式和字面量。
--reduce 单世界缩减可解释的公开保证违例并显示缩减输入。双世界同步删行，只显示摘要与固定分类。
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

fn inventory(
    bytes: &[u8],
    target: Option<&str>,
) -> Result<(CanonicalDocument, ObligationSet, Report), String> {
    let doc = checked(bytes)?;
    let set = generate_obligations(&doc, ObligationProfile::VerificationV0_2, limits::P2)
        .map_err(diagnostics::obligations)?;
    if let Some(id) = target
        && !set.obligations().iter().any(|item| item.id() == id)
    {
        return Err("目标不属于本候选，请使用清单中的完整义务 ID".into());
    }
    let mut out = Report::default();
    inventory::render(&doc, &set, target, limits::JSON, &mut out)?;
    writeln!(out, "{SCOPE}").map_err(|_| "报告预算超限")?;
    Ok((doc, set, out))
}

fn inspect(bytes: &[u8], target: Option<&str>) -> Result<String, String> {
    let (doc, set, mut out) = inventory(bytes, target)?;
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

fn check_labels(
    doc: &CanonicalDocument,
    rules: &[InputLabelRequirement<'_>],
) -> Result<usize, String> {
    let review =
        inspect_input_labels(doc, rules, limits::REPORT).map_err(diagnostics::explanation)?;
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
    check_original: bool,
) -> Result<String, String> {
    let mut out = Report::default();
    writeln!(out, "{SCOPE}").map_err(|_| "报告预算超限")?;
    if rules.is_empty() {
        writeln!(out, "未提供外部字段要求，漏标未确定。").map_err(|_| "报告预算超限")?;
    } else {
        for (side, bytes) in [("原始", before), ("候选", after)] {
            let unknown = checked(bytes)
                .and_then(|doc| check_labels(&doc, rules))
                .map_err(|e| format!("{side} {e}"))?;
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
    let left = preview_verification(before, &world, &generator, None, limits::PREVIEW)
        .map_err(|e| format!("原始 {}", diagnostics::preview(e)))?;
    let comparison = left
        .preview_comparison(
            after,
            limits::PREVIEW,
            check_original.then_some(limits::ORIGINAL_MATERIAL),
        )
        .map_err(|e| format!("候选 {}", diagnostics::preview(e)))?;
    writeln!(
        out,
        "未执行求解器 · 缺少实际结果的目标，原始 {} 项，候选 {} 项。",
        left.pending_targets().count(),
        comparison.candidate().pending_targets().count()
    )
    .map_err(|_| "报告预算超限")?;
    let change = comparison
        .explain_change(limits::REPORT - out.0.len())
        .map_err(diagnostics::explanation)?;
    out.0.push_str(&change);
    Ok(out.0)
}

fn replay(args: &[OsString], rules: &[InputLabelRequirement<'_>]) -> Result<String, String> {
    let (args, reduce) = match args {
        [rest @ .., flag] if flag == "--reduce" => (rest, true),
        _ => (args, false),
    };
    let [files @ .., profile_flag, profile, target_flag, target] = args else {
        return Err(USAGE.into());
    };
    if profile_flag != "--profile"
        || target_flag != "--target"
        || files
            .iter()
            .any(|p| p.as_encoded_bytes().starts_with(b"--"))
    {
        return Err(USAGE.into());
    }
    let profile = profile.to_str().ok_or("重放版本应为 UTF-8")?;
    enum Worlds<'a> {
        Single(ReplayProfile, &'a OsStr),
        Pair(NoninterferenceReplayProfile, &'a OsStr, &'a OsStr),
    }
    let unsupported = "P4-B 不支持该版本与输入文件数量的组合，请查 --help";
    let (ir, worlds) = match files {
        [ir, world] => (
            ir,
            Worlds::Single(
                ReplayProfile::from_id(profile).map_err(|_| unsupported)?,
                world,
            ),
        ),
        [ir, left, right] => (
            ir,
            Worlds::Pair(
                NoninterferenceReplayProfile::from_id(profile).map_err(|_| unsupported)?,
                left,
                right,
            ),
        ),
        _ => return Err(USAGE.into()),
    };
    let id = target.to_str().ok_or("需要完整义务 ID")?;
    let (doc, set, mut out) = inventory(&read_file(ir, "IR")?, Some(id))?;
    if matches!(worlds, Worlds::Pair(..))
        && !set
            .obligations()
            .iter()
            .any(|item| item.id() == id && item.kind() == ObligationKind::Noninterference)
    {
        return Err(format!(
            "P4-B 双世界不支持目标 {id}，请选择 noninterference 义务"
        ));
    }
    let unknown = check_labels(&doc, rules)?;
    writeln!(
        out,
        "输入标签 · 已核对 {} 项外部要求，另有 {unknown} 项未确定。",
        rules.len()
    )
    .map_err(|_| "报告预算超限")?;
    let generator = generator()?;
    let remaining = limits::REPORT - out.0.len();
    let details = match worlds {
        Worlds::Single(profile, world) => explain_direct_replay(
            profile,
            ReplayInput {
                document: &doc,
                obligations: &set,
                obligation_id: id,
                generator: &generator,
                world: ReplayWorldInput::Provided(&read_file(world, "输入世界")?),
            },
            limits::REDUCTION,
            reduce,
            remaining,
        ),
        Worlds::Pair(profile, left, right) => explain_pair_replay(
            profile,
            NoninterferenceReplayInput {
                document: &doc,
                obligations: &set,
                obligation_id: id,
                generator: &generator,
                world_left: &read_file(left, "左输入世界")?,
                world_right: &read_file(right, "右输入世界")?,
            },
            limits::REDUCTION,
            reduce,
            limits::PREVIEW.max_total_artifact_bytes,
            remaining,
        ),
    }
    .map_err(diagnostics::explanation)?;
    out.0.push_str(&details);
    Ok(out.0)
}

fn run(args: &[OsString]) -> Result<String, String> {
    match args {
        [cmd] if cmd == "--help" => Ok(format!(
            "{USAGE}
{SCOPE} · compare 固定 P4-B MapFilterV0_1
单文件 WORLD 的 PROFILE 任选其一
  {REPLAY_PROFILE}
  {REPLAY_PROFILE_V0_2}
  {REPLAY_PROFILE_V0_3}
双文件 LEFT RIGHT 的 PAIR_PROFILE 为 {NONINTERFERENCE_REPLAY_PROFILE}
两侧共享双世界重放预算。公开等价通过后，原输入另按 {REPLAY_PROFILE_V0_3} 分列左右观察。
batch 只接 AX-B01 的一至三个不同原候选，共享一份输入，按参数顺序准备计划与预览。
工具身份为合成声明，未执行求解器，backend_result=missing。默认输出人读报告。
--manifest 仅单候选，--summary 按整批，二者只输出规范原件，无尾换行。
--check 逐字节核对汇总和每份清单，清单按 IR 顺序给出。
缩减共用 {} 次尝试、{} 字节候选，每次重放沿用下列 replay 预算。
生成器声明为 main.rs 摘要 {}
文件 {} 字节，报告 {} 字节，外部要求至多 {MAX_RULES} 项。每侧预算如下
{:#?}
原保证复核材料另限 {} 字节，全部原保证共用一份独立的 replay 预算，附加段限报告剩余空间。
每候选计划与整批清单预算
{:#?}
{:#?}\n",
            limits::REDUCTION.max_attempts,
            limits::REDUCTION.max_candidate_bytes,
            generator()?.source_digest(),
            limits::FILE,
            limits::REPORT,
            limits::PREVIEW,
            limits::ORIGINAL_MATERIAL,
            limits::PLAN,
            limits::BATCH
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
        [cmd, rest @ ..] if cmd == "compare" || cmd == "replay" || cmd == "batch" => {
            let mut rules = Vec::new();
            let mut rest = rest;
            let mut check_original = false;
            while let [flag, next @ ..] = rest {
                if cmd == "compare" && flag == "--check-original-guarantees" {
                    if check_original {
                        return Err(USAGE.into());
                    }
                    check_original = true;
                    rest = next;
                    continue;
                }
                if flag != "--require-sensitive" {
                    break;
                }
                let [input, field, tail @ ..] = next else {
                    return Err(USAGE.into());
                };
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
            if cmd == "batch" {
                return batch::run(rest, &rules);
            }
            if cmd == "replay" {
                return replay(rest, &rules);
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
                check_original,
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

//! 用既有计划、带请求的预览和批次组件处理同一世界。外来清单只按字节复核。
use super::{
    Report, SCOPE, USAGE, check_labels, checked, diagnostics, generator, limits, read_file,
};
use radishaxiom_ir::{
    replay::ReplayOutcome,
    solver::SolverToolIdentity,
    verification::{
        InputLabelRequirement, OfflineBatchCandidate, OfflineBatchError, build_offline_batch,
        build_offline_batch_summary, check_offline_batch, check_offline_batch_summary,
        plan_compact_verification, preview_verification,
    },
};
use std::{
    ffi::{OsStr, OsString},
    fmt::{self, Write},
};

// 计划器还支持其他 map/filter 程序。示例只按原件识别本批输入，不内置任何期望结果。
const ORDERS: [(&str, &[u8]); 3] = [
    (
        "correct",
        include_bytes!("../../tests/fixtures/v0.2/migrated/ax-b01-correct.jcs"),
    ),
    (
        "wrong-add",
        include_bytes!("../../tests/fixtures/v0.2/migrated/ax-b01-wrong-add.jcs"),
    ),
    (
        "wrong-drop-zero",
        include_bytes!("../../tests/fixtures/v0.2/migrated/ax-b01-wrong-drop-zero.jcs"),
    ),
];

enum Output<'a> {
    Report,
    Manifest,
    Summary,
    Check(&'a OsStr, &'a [OsString]),
}

fn parse(args: &[OsString]) -> Result<(&OsStr, &[OsString], Output<'_>), String> {
    let flag = |arg: &OsString| arg.as_encoded_bytes().starts_with(b"--");
    let (files, options) = args.split_at(args.iter().position(flag).unwrap_or(args.len()));
    let [world, paths @ ..] = files else {
        return Err(USAGE.into());
    };
    if paths.is_empty() || paths.len() > limits::BATCH.max_candidates {
        return Err(USAGE.into());
    }
    let output = match options {
        [] => Output::Report,
        [mode] if mode == "--manifest" && paths.len() == 1 => Output::Manifest,
        [mode] if mode == "--summary" => Output::Summary,
        [mode, summary, manifests @ ..]
            if mode == "--check"
                && !flag(summary)
                && manifests.len() == paths.len()
                && !manifests.iter().any(flag) =>
        {
            Output::Check(summary, manifests)
        }
        _ => return Err(USAGE.into()),
    };

    Ok((world, paths, output))
}

// 所有候选通过身份和外部字段要求检查后，才读世界或开始规划。
fn read_candidates(
    paths: &[OsString],
    rules: &[InputLabelRequirement<'_>],
) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let mut inputs = Vec::with_capacity(paths.len());
    for (i, path) in paths.iter().enumerate() {
        let bytes = read_file(path, &format!("候选 {} IR", i + 1))?;
        let doc = checked(&bytes).map_err(|e| format!("候选 {} {e}", i + 1))?;
        let Some((name, _)) = ORDERS.iter().find(|(_, raw)| *raw == bytes) else {
            return Err(format!(
                "候选 {} 不支持，仅限 AX-B01 三份规范 IR 原件",
                i + 1
            ));
        };
        if inputs.iter().any(|(prior, _)| prior == name) {
            return Err(format!("候选 {} 重复，本批共用同一输入世界", i + 1));
        }
        check_labels(&doc, rules).map_err(|e| format!("候选 {} {e}", i + 1))?;
        inputs.push((*name, bytes));
    }
    Ok(inputs)
}

pub(super) fn run(
    args: &[OsString],
    rules: &[InputLabelRequirement<'_>],
) -> Result<String, String> {
    let (world, paths, output) = parse(args)?;
    let inputs = read_candidates(paths, rules)?;
    let world = read_file(world, "输入世界")?;
    let generator = generator()?;
    // 与既有组件回归一样显式给出合成平台、载荷与接受记录摘要。没有可执行文件。
    let tool = SolverToolIdentity::new(
        "macos-arm64",
        &format!("sha256:{}", "b".repeat(64)),
        &format!("sha256:{}", "c".repeat(64)),
    )
    .map_err(|_| "合成求解器声明无效")?;
    let plans = inputs
        .iter()
        .map(|(name, ir)| {
            plan_compact_verification(ir, &generator, &tool, limits::PLAN)
                .map_err(|e| format!("{name} 验证计划失败，{e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let previews = inputs
        .iter()
        .zip(&plans)
        .map(|((name, ir), plan)| {
            preview_verification(ir, &world, &generator, Some(plan), limits::PREVIEW)
                .map_err(|e| format!("{name} {}", diagnostics::preview(e)))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let candidates: Vec<_> = plans
        .iter()
        .zip(&previews)
        .map(|(plan, preview)| OfflineBatchCandidate { plan, preview })
        .collect();

    if matches!(output, Output::Manifest) {
        let item = candidates[0];
        let manifest = build_offline_batch(item.plan, item.preview, limits::BATCH.candidate)
            .map_err(batch_error)?;
        return canonical_text(manifest.canonical_bytes());
    }
    if let Output::Check(summary, manifests) = output {
        for (i, (item, path)) in candidates.iter().zip(manifests).enumerate() {
            let bytes = read_file(path, &format!("候选 {} 离线清单", i + 1))?;
            check_offline_batch(&bytes, item.plan, item.preview, limits::BATCH.candidate)
                .map_err(|e| format!("候选 {} {}", i + 1, batch_error(e)))?;
        }
        check_offline_batch_summary(&read_file(summary, "批次汇总")?, &candidates, limits::BATCH)
            .map_err(batch_error)?;
    }
    let summary = build_offline_batch_summary(&candidates, limits::BATCH).map_err(batch_error)?;
    if matches!(output, Output::Summary) {
        return canonical_text(summary.canonical_bytes());
    }

    let mut out = Report::default();
    let full = |_| "报告预算超限";
    writeln!(out, "{SCOPE} · AX-B01 离线批次").map_err(full)?;
    writeln!(out, "合成工具身份，未执行求解器，backend_result=missing。").map_err(full)?;
    writeln!(out, "生成器声明  {}", generator.source_digest()).map_err(full)?;
    writeln!(out, "共同输入摘要  {}", previews[0].world_digest()).map_err(full)?;
    if rules.is_empty() {
        writeln!(out, "未提供外部字段要求，漏标未确定。").map_err(full)?;
    } else {
        writeln!(
            out,
            "每个候选已核对 {} 项外部字段要求，未指定字段的漏标未确定。",
            rules.len()
        )
        .map_err(full)?;
    }
    let mut total = Totals::default();
    for ((name, _), item) in inputs.iter().zip(candidates) {
        let manifest = build_offline_batch(item.plan, item.preview, limits::BATCH.candidate)
            .map_err(batch_error)?;
        total
            .append(&mut out, name, item, manifest.artifact_digest())
            .map_err(full)?;
    }
    writeln!(
        out,
        "\n合计 {} 项义务，{} 项结构材料，{} 份请求，仍缺 {} 项实际后端结果。",
        total.obligations,
        total.obligations - total.requests,
        total.requests,
        total.requests
    )
    .map_err(full)?;
    writeln!(
        out,
        "本机观察 · 未违反 {}，违反 {}，输入拒绝 {}，前提拒绝 {}。仅限本次输入。",
        total.held, total.violated, total.input_rejected, total.pre_rejected
    )
    .map_err(full)?;
    writeln!(out, "汇总摘要  {}", summary.artifact_digest()).map_err(full)?;
    if matches!(output, Output::Check(..)) {
        writeln!(out, "清单和汇总逐字节复核一致。").map_err(full)?;
    }
    Ok(out.0)
}

fn canonical_text(bytes: &[u8]) -> Result<String, String> {
    String::from_utf8(bytes.to_vec()).map_err(|_| "批次原件编码无效".into())
}

fn batch_error(error: OfflineBatchError) -> String {
    match error {
        // 外部文件只报告首个差异位置，不回显实际字节。
        OfflineBatchError::ManifestMismatch { offset, .. } => {
            format!("清单不匹配，字节偏移 {offset}")
        }
        OfflineBatchError::SummaryMismatch { offset, .. } => {
            format!("汇总不匹配，字节偏移 {offset}")
        }
        OfflineBatchError::CandidateFailed { index, source } => {
            format!("候选 {} {}", index + 1, batch_error(*source))
        }
        _ => format!("离线批次失败，{error}"),
    }
}

#[derive(Default)]
struct Totals {
    obligations: usize,
    requests: usize,
    held: usize,
    violated: usize,
    input_rejected: usize,
    pre_rejected: usize,
}

impl Totals {
    fn append(
        &mut self,
        out: &mut Report,
        name: &str,
        item: OfflineBatchCandidate<'_>,
        digest: &str,
    ) -> fmt::Result {
        let set = item.plan.obligations();
        let n = item.plan.steps().len();
        let requests = item.plan.requests().count();
        self.obligations += n;
        self.requests += requests;
        writeln!(
            out,
            "\n{name} · {n} 项义务，{} 项结构材料，{requests} 份请求",
            n - requests
        )?;
        writeln!(out, "IR 原件摘要  {}", set.ir_artifact())?;
        writeln!(out, "P2 原件摘要  {}", set.artifact_digest())?;
        writeln!(out, "清单摘要  {digest}")?;
        let mut held = 0;
        for (target, pending) in item.preview.pending_targets() {
            let status = match pending.replay.observation.outcome() {
                ReplayOutcome::TargetNotViolated => {
                    held += 1;
                    continue;
                }
                ReplayOutcome::TargetViolated => {
                    self.violated += 1;
                    "target-violated"
                }
                ReplayOutcome::InputRejected => {
                    self.input_rejected += 1;
                    "input-rejected"
                }
                ReplayOutcome::PreRejected => {
                    self.pre_rejected += 1;
                    "pre-rejected"
                }
            };
            writeln!(
                out,
                "  {status}  {}  {}",
                target.kind().as_str(),
                target.id()
            )?;
        }
        self.held += held;
        writeln!(out, "本次输入未违反的目标  {held} 项")
    }
}

//! 仅用于固定的合成审阅材料。预览负责所有判定，原件与说明都从预览重建。
//! 普通测试不保留审阅目录。显式导出与只读复核见 files。
use super::*;
use crate::verification::preview::observation_description;
use std::{collections::BTreeMap, fmt::Write};

mod files;
mod tests;

const INDEX: &str = "review.md";
const REPORT_BYTES: usize = 64_000;

#[derive(Default)]
struct Review {
    files: BTreeMap<String, Vec<u8>>,
}

impl Review {
    // 以原字节摘要命名。文档 ID 和义务 ID 只供定位，不能替代原件摘要。
    fn original(&mut self, digest: &str, bytes: &[u8]) -> String {
        assert_eq!(raw_digest(bytes), digest);
        let path = format!("{}.jcs", digest.strip_prefix("sha256:").unwrap());
        let existing = self
            .files
            .entry(path.clone())
            .or_insert_with(|| bytes.to_vec());
        assert_eq!(existing, bytes);
        path
    }

    fn case(&mut self, p: &VerificationPreview<'_>, name: &str, title: &str) -> String {
        assert!(p.public_fields(), "nonpublic preview");
        assert!(p.pending_targets().all(|(_, t)| t.request.is_none()));
        let set = p.obligations();
        let ir = self.original(set.ir_artifact(), p.document().canonical_bytes());
        let p2 = self.original(set.artifact_digest(), set.canonical_bytes());
        let world = self.original(p.world_digest(), p.world_bytes());
        let detail = p.explain(REPORT_BYTES).unwrap();
        let focus = observed(p);
        let result = observation_description(focus.observation.outcome());
        let mut page = format!("[返回总览]({INDEX})\n\n# {title}\n\n");
        if focus.observation.outcome() == ReplayOutcome::InputRejected {
            writeln!(page, "**{result}** · 未执行转换，未判定业务保证。\n").unwrap();
        } else {
            writeln!(page, "**业务保证 · {result}**\n").unwrap();
        }
        if let RowDiagnosis::Explained(row) = &focus.diagnosis {
            writeln!(page, "```text\n{row}\n```\n").unwrap();
        } else if let Some(reason) = focus.reason {
            writeln!(
                page,
                "观察原因 · {}。\n",
                crate::verification::explanation::describe_reason(reason)
            )
            .unwrap();
        }
        writeln!(page, "## 本次使用的原件\n").unwrap();
        for (role, digest, path) in [
            ("规范 IR", set.ir_artifact(), &ir),
            ("P2 义务全集", set.artifact_digest(), &p2),
            ("直接输入", p.world_digest(), &world),
        ] {
            assert!(detail.contains(digest));
            writeln!(page, "- [{role}]({path}) · `{digest}`").unwrap();
        }
        page.push_str("\n## 按 P2 顺序查阅\n\n义务 ID 和文件摘要各显示前 12 位。链接使用完整文件摘要，完整身份见下方解释。\n\n");
        page.push_str("| 序号 | 义务类型 | 义务 ID | 本机材料或观察 | 打开原件 |\n| --- | --- | --- | --- | --- |\n");
        for (i, (target, step)) in p.steps().enumerate() {
            let (kind, digest, bytes) = match step {
                PreviewStep::IrStructure => {
                    ("规范 IR", set.ir_artifact(), p.document().canonical_bytes())
                }
                PreviewStep::EmptyEffects(v) => {
                    ("空效果推导", v.artifact_digest(), v.canonical_bytes())
                }
                PreviewStep::FieldOrigin(v) => {
                    ("字段来源推导", v.artifact_digest(), v.canonical_bytes())
                }
                PreviewStep::Solve(t) => {
                    let obs = &t.replay.observation;
                    (
                        observation_description(obs.outcome()),
                        obs.artifact_digest(),
                        obs.canonical_bytes(),
                    )
                }
            };
            let path = self.original(digest, bytes);
            assert!(detail.contains(target.id()) && detail.contains(digest));
            let id = target.id().strip_prefix("sha256:").unwrap();
            writeln!(
                page,
                "| {} | `{}` | `{}` | {kind} | [`{}`]({path}) |",
                i + 1,
                target.kind().as_str(),
                &id[..12],
                &path[..12]
            )
            .unwrap();
        }
        writeln!(page, "\n## 完整本机解释\n\n```text\n{detail}```").unwrap();
        assert!(
            self.files
                .insert(name.to_owned(), page.into_bytes())
                .is_none()
        );
        self.original(
            focus.observation.artifact_digest(),
            focus.observation.canonical_bytes(),
        )
    }
}

fn stock_review() -> Review {
    let (_, _, world) = hand("stock-value-equality");
    let duplicate = selected(&world, &[0, 0]);
    let invalid = preview("value-equality", &duplicate);
    let mismatch = preview("value-equality", &world);
    let fixed = preview("value-fixed", &world);

    // 总览中的手算预期必须与当前整批结果相符。输入被拒时，所有目标均止于输入检查。
    assert_eq!(invalid.obligations(), mismatch.obligations());
    assert_ne!(invalid.world_bytes(), mismatch.world_bytes());
    assert_eq!(mismatch.world_bytes(), fixed.world_bytes());
    assert_ne!(mismatch.obligations(), fixed.obligations());
    assert_eq!(observed(&invalid).reason, Some("duplicate-key"));
    assert!(
        matches!(&observed(&mismatch).diagnosis, RowDiagnosis::Explained(row)
        if row.key_field == "sku" && row.key == "A" && row.path == ["expression", "body", "then", "some"]
        && matches!(&row.issue, RowIssue::FieldMismatch { input_field, output_field, expected, actual }
            if input_field == "stock" && output_field == "stock"
                && expected.as_str()=="7" && actual.as_str()=="0"))
    );
    let change = mismatch.explain_change(&fixed, REPORT_BYTES).unwrap();
    assert!(
        change.contains("前提未变") && change.contains("保证未变") && change.contains("实现修正")
    );
    let mut review = Review::default();
    let mut index = String::from(
        "# 在售商品的库存是否保留？\n\n公开合成案例 · 本机直接重放 · 无后端结果\n\n\
         对在售商品，要求输出表 `catalog` 按 `sku` 保留输入表 `items` 中的 `stock` 值。\n\n\
         先看输入是否有效。输入有效后，再沿业务保证的观察检查商品 A。\n\n\
         | 逐项报告 | 本次观察 | 直接依据 |\n| --- | --- | --- |\n",
    );
    use ReplayOutcome::{InputRejected, TargetNotViolated, TargetViolated};
    for (p, file, title, summary, guarantee_result) in [
        (
            &invalid,
            "input.md",
            "1 · 重复键",
            "两行的 `sku` 都为 A，输入被拒绝，未执行转换",
            InputRejected,
        ),
        (
            &mismatch,
            "mismatch.md",
            "2 · 库存被改写",
            "A 的键仍在，库存应为 7，实际为 0，违反业务保证",
            TargetViolated,
        ),
        (
            &fixed,
            "fixed.md",
            "3 · 修正映射",
            "同一合法输入，复制库存原值后，7 项观察均未见违反",
            TargetNotViolated,
        ),
    ] {
        assert_eq!(p.steps().len(), 12);
        assert_eq!(p.pending_targets().count(), 7);
        for (o, t) in p.pending_targets() {
            let expected = if guarantee_result == InputRejected
                || o.kind() == ObligationKind::ContractGuarantee
            {
                guarantee_result
            } else {
                TargetNotViolated
            };
            assert_eq!(t.replay.observation.outcome(), expected);
        }
        let focus = review.case(p, file, title);
        writeln!(
            index,
            "| [{title}]({file}) | {summary} | [保证目标的观察]({focus}) |"
        )
        .unwrap();
    }
    index.push_str(
        "\n## 如何核对\n\n\
         1. 前两份报告共用 IR 和 P2。打开两份直接输入，核对重复键为何使所有目标都止于输入检查。\n\
         2. 后两份报告共用直接输入。沿 `contract-guarantee` 查看 `expression/body/then/some`，再[对照修正前后的契约和映射](change.txt)。前提和保证保持不变。\n\
         3. 在逐项报告中按义务 ID 查 P2，再打开该行的结构材料或 P4-B 观察。文件名是原始字节的 SHA-256，文档 ID 和义务 ID 另列。\n\n\
         ## 结论范围\n\n\
         每份报告有 5 项结构材料和 7 项本机观察，仍缺 7 项实际后端结果。这里使用合成生成器声明，依赖本机实现和给定契约。未提供实际 Evidence、同摘要独立复核或证明。一次输入未违反不能推出所有输入都正确。\n"
    );
    review
        .files
        .insert("change.txt".into(), change.into_bytes());
    review.files.insert(INDEX.into(), index.into_bytes());
    review
}

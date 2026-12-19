//! 仅用于固定的合成审阅材料。预览负责所有判定，原件与说明都从预览重建。
//! 普通测试不保留审阅目录。显式导出与只读复核见 files。
use super::*;
use crate::verification::preview::observation_description;
use std::{collections::BTreeMap, fmt::Write};

mod files;
mod tests;

const INDEX: &str = "review.md";
const REPORT_BYTES: usize = 64_000;
const EXAMPLE: &str =
    "这里用一张虚构的商品表做例子。程序要列出在售商品，每件在售商品都必须出现，且保留原库存。";

#[derive(Default)]
struct Review {
    files: BTreeMap<String, Vec<u8>>,
}

// 只展示本组公开合成输入。依原件顺序逐行读取，不按键去重，也不从实现推算输出。
fn write_input_table(page: &mut String, bytes: &[u8]) {
    use crate::{
        json,
        replay::{array, get, text},
    };
    let limits = replay_limits();
    let world = json::parse(
        bytes,
        json::JsonLimits {
            max_input_bytes: limits.world_bytes,
            max_values: limits.world_nodes,
            max_nesting: limits.world_depth,
        },
    )
    .unwrap();
    let [items] = array(&world) else {
        panic!("expected one stock input")
    };
    assert_eq!(text(items, "interface"), "items");
    page.push_str("## 直接输入 · 商品清单\n\n| 行号 | 商品编号 `sku` | 销售状态 `status` | 输入库存 `stock` |\n| ---: | --- | --- | ---: |\n");
    for (i, row) in array(get(items, "rows")).iter().enumerate() {
        let [sku, status, stock] = array(get(row, "fields")) else {
            panic!("unexpected stock row")
        };
        assert_eq!(
            [sku, status, stock].map(|f| text(f, "name")),
            ["sku", "status", "stock"]
        );
        let key = text(get(sku, "value"), "value");
        let state = match text(get(status, "value"), "member") {
            "listed" => "在售",
            "withdrawn" => "已下架",
            _ => panic!("unknown stock status"),
        };
        let count = text(get(stock, "value"), "value");
        writeln!(page, "| {} | {key} | {state} | {count} |", i + 1).unwrap();
    }
    page.push('\n');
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
        let mut page = format!(
            "[返回总览]({INDEX})\n\n# {title}\n\nRadishAxiom 检查程序有没有遵守事先写下的规则。{EXAMPLE}\n\n"
        );
        let explanation = match focus.observation.outcome() {
            ReplayOutcome::InputRejected => {
                "商品编号必须唯一。同一编号出现了两次，程序还没开始生成商品清单就停了。"
            }
            ReplayOutcome::TargetViolated => {
                "商品仍在结果里，但库存数字变了。下面可以对照原值和程序给出的值。"
            }
            ReplayOutcome::TargetNotViolated => {
                "这份输入中的在售商品都保留了原库存。其他输入还需验证。"
            }
            ReplayOutcome::PreRejected => {
                panic!("unexpected precondition rejection in stock review")
            }
        };
        writeln!(page, "**{result}** · {explanation}\n").unwrap();
        write_input_table(&mut page, p.world_bytes());
        if let RowDiagnosis::Explained(row) = &focus.diagnosis {
            let RowIssue::FieldMismatch {
                input_field,
                output_field,
                expected,
                actual,
            } = &row.issue
            else {
                panic!("expected a stock field mismatch")
            };
            assert_eq!(
                (
                    row.key_field.as_str(),
                    input_field.as_str(),
                    output_field.as_str()
                ),
                ("sku", "stock", "stock")
            );
            writeln!(
                page,
                "**本机逐行诊断** · 商品 **{}** 的库存应为 **{}**，实际输出为 **{}**。\n",
                row.key,
                expected.as_str(),
                actual.as_str()
            )
            .unwrap();
            writeln!(
                page,
                "检查位置 `{}`。输入表只显示原值，输出值来自本次重放。\n",
                row.path.join("/")
            )
            .unwrap();
        } else if let Some(reason) = focus.reason {
            writeln!(
                page,
                "观察原因 · {}。\n",
                crate::verification::explanation::describe_reason(reason)
            )
            .unwrap();
        }
        writeln!(page, "## 本次使用的原件\n\n以下材料供开发者追溯检查过程。上面的商品清单已按行展开了输入文件。\n").unwrap();
        for (role, digest, path) in [
            ("规范 IR", set.ir_artifact(), &ir),
            ("P2 义务全集", set.artifact_digest(), &p2),
            ("直接输入原件（单行 JSON）", p.world_digest(), &world),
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
    let mut index = format!(
        "# RadishAxiom 如何发现程序改错了数据\n\n\
         我们正在开发一门给 AI 写程序用的语言，以及检查这些程序是否遵守规则的工具。核心检查工具和这份报告的生成器用 Rust 编写。另有一个用 Go 编写的独立检查器，本次没有运行。\n\n\
         ## 为什么用商品举例\n\n\
         {EXAMPLE}我们故意让示例程序把库存写成 0，看看检查工具能否发现数字被改错。这里没有使用或更改真实商品数据。\n\n\
         ## 检查发现了什么\n\n\
         左栏可打开逐行商品清单。只想了解结果，读中间一栏就够了。\n\n\
         | 案例 | 发生了什么 | 技术原件 |\n| --- | --- | --- |\n",
    );
    use ReplayOutcome::{InputRejected, TargetNotViolated, TargetViolated};
    for (p, file, title, summary, guarantee_result) in [
        (
            &invalid,
            "input.md",
            "1 · 商品编号重复",
            "两行的商品编号都是 A。工具在检查输入时发现重复，程序没有生成结果。",
            InputRejected,
        ),
        (
            &mismatch,
            "mismatch.md",
            "2 · 库存被改写",
            "商品 A 仍在清单里，但库存从 7 变成了 0。只查商品编号就会漏掉这个错误。",
            TargetViolated,
        ),
        (
            &fixed,
            "fixed.md",
            "3 · 保留原库存",
            "用相同的数据再试一次，修正后的程序保留了 A 的库存 7。这次没有发现差异。",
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
            "| [{title}]({file}) | {summary} | [观察文件]({focus}) |"
        )
        .unwrap();
    }
    index.push_str(
        "\n**改了什么？** 示例程序原来把每件商品的库存都写成 0，现在逐件复制输入表里的库存。检查规则没有变。\n\n\
         **能确定什么？** 检查工具发现了这个例子里的错误，修正后用同一张表检查，错误没有再出现。还不能据此断定程序对所有输入都正确。\n\n\
         ## 技术核对\n\n\
         前两案使用相同的程序和义务集。后两案使用相同的输入，可[对照修正前后的契约和映射](change.txt)。逐项报告列出规范 IR、P2 义务集及各项结构材料或 P4-B 观察。原件文件名使用原始字节的 SHA-256，文档 ID 和义务 ID 另列。\n\n\
         每份报告有 5 项结构材料和 7 项本机观察，仍缺 7 项实际后端结果。这里使用合成生成器声明，依赖本机实现和给定契约。未提供实际 Evidence、同摘要独立复核或证明。一次输入未违反不能推出所有输入都正确。\n"
    );
    review
        .files
        .insert("change.txt".into(), change.into_bytes());
    review.files.insert(INDEX.into(), index.into_bytes());
    review
}

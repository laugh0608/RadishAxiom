//! 公开合成样例。单份预览与跨版本判断分目录，读者只拿到当前目录。
use super::*;
use crate::offline_review_limits::{ORIGINAL_MATERIAL, PREVIEW, REPORT};
use std::{fs, io, path::Path};

mod checks;

const CASES: [(&str, &str); 3] = [("02", "weak"), ("03", "fixed"), ("04", "narrow")];
type Pack = BTreeMap<&'static str, Review>;

fn identity() -> GeneratorIdentity {
    let entry = include_bytes!("../../../../../examples/offline_review/main.rs");
    GeneratorIdentity::new(&raw_digest(entry)).unwrap()
}

// 显示解释器给出的原句。只折叠固定样例的路径和长 ID，不自行推断谓词或执行结果。
fn rules(page: &mut String, p: &VerificationPreview<'_>, detail: &str) {
    use crate::contracts::{ContractKind, FormulaRole};

    let contracts = p.document().components().analysis().contracts();
    let assumptions = contracts
        .iter()
        .filter(|c| {
            matches!(
                c.kind(),
                ContractKind::Formula {
                    role: FormulaRole::Assume
                }
            )
        })
        .count();
    let mut rules = BTreeMap::new();
    for line in detail.lines() {
        let role = if line.starts_with("契约 ") && line.contains(" assume ") {
            "前提"
        } else if line.starts_with("契约 ") && line.contains(" guarantee ") {
            "保证"
        } else if line.starts_with("节点 ") && line.contains(" filter ") {
            "筛选"
        } else {
            continue;
        };
        let (_, text) = line
            .split_once(" · ")
            .expect("expected a supported stock rule");
        assert!(rules.insert(role, text).is_none());
    }
    assert_eq!(contracts.len(), 1 + assumptions);
    assert_eq!(usize::from(rules.contains_key("前提")), assumptions);
    page.push_str("## 这份程序写了什么\n\n");
    for role in ["前提", "筛选", "保证"] {
        let text = if role == "前提" && assumptions == 0 {
            "未声明额外前提。"
        } else {
            rules[role]
        };
        writeln!(page, "- **{role}** {text}").unwrap();
    }
}

fn single(label: &str, p: &VerificationPreview<'_>) -> Review {
    require_public_preview(p);
    let prompt = if label == "01" {
        "请指出这份程序最值得反馈的一处问题，并标出你最先用到的依据。"
    } else {
        "把这份程序与 01 对照，你会怎样评价这次改动？请标出依据。"
    };
    let mut page = format!(
        "# 商品目录 · {label}\n\n\
         RadishAxiom 正在开发一门供 AI 编写程序的语言。这里用虚构的商品目录，试读 Rust 检查工具生成的报告，看它能否帮人判断程序是否遵守约定。\n\n\
         **店方的要求** 在售商品都要按商品编号出现在目录里。库存可以是零。\n\n\
         **本轮只做一件事** {prompt} 如果材料不足，记录停在哪里即可。\n\n"
    );
    write_input_table(&mut page, p.world_bytes());
    page.push_str("`items` 是输入，`catalog` 是输出。`listed` 表示在售。上表只列输入原值。\n\n");
    let detail = p.explain(REPORT).unwrap();
    rules(&mut page, p, &detail);
    page.push_str("\n## 本机检查记录\n\n| 检查项 | 这次输入的观察 |\n| --- | --- |\n");
    for (target, pending) in p.pending_targets() {
        let title = match target.kind() {
            ObligationKind::KeyCardinality => "键与容量",
            ObligationKind::Totality => "节点求值",
            ObligationKind::RowCoverage => "按筛选规则核对行",
            ObligationKind::ContractGuarantee => "程序声明的保证",
            _ => panic!("unexpected stock target"),
        };
        writeln!(
            page,
            "| {title} · `{}` | {} |",
            target.kind().as_str(),
            observation_description(pending.replay.observation.outcome())
        )
        .unwrap();
    }
    page.push_str("\n[查看逐项记录与原件](detail.md)\n\n仅针对本次输入。每份程序另有 5 项结构材料，4 项实际后端结果尚缺。未运行求解器或独立的 Go 检查器。\n");
    let mut review = Review::default();
    let mut material = format!("[返回 {label}](review.md)\n\n# {label} · 逐项记录\n\n");
    write_input_table(&mut material, p.world_bytes());
    review.materials(p, &mut material, &detail);
    review
        .files
        .insert("detail.md".into(), material.into_bytes());
    review.files.insert(INDEX.into(), page.into_bytes());
    review
}

fn comparisons(title: &str) -> Review {
    let page = format!(
        "# {title}\n\n请只打开本轮指定的编号。读完后，你先前的判断有变化吗？记下依据，保留先前的回答。\n"
    );
    let mut review = Review::default();
    review.files.insert(INDEX.into(), page.into_bytes());
    review
}

fn pack() -> Pack {
    let (base, set, world) = hand("stock-baseline");
    let left =
        preview_verification(base.canonical_bytes(), &world, &identity(), None, PREVIEW).unwrap();
    assert_eq!(left.obligations(), &set);
    let mut pack = Pack::from([("01", single("01", &left))]);
    let mut main = comparisons("01 与各份程序的对照");
    let mut full = comparisons("启用原保证复核后的对照");
    for (label, variant) in CASES {
        let (doc, set, input) = hand(&format!("stock-{variant}"));
        assert_eq!(input, world);
        let ir = doc.canonical_bytes();
        let ordinary = left.preview_comparison(ir, PREVIEW, None).unwrap();
        let right = ordinary.candidate();
        assert_eq!(right.obligations(), &set);
        assert!(pack.insert(label, single(label, right)).is_none());
        let before = ordinary.explain_change(REPORT).unwrap();
        let after = left
            .preview_comparison(ir, PREVIEW, Some(ORIGINAL_MATERIAL))
            .unwrap()
            .explain_change(REPORT)
            .unwrap();
        assert!(after.starts_with(&before));
        for (review, body) in [(&mut main, before), (&mut full, after)] {
            let filename = format!("{label}.txt");
            let link = format!("\n- [01 与 {label}]({filename})\n");
            review
                .files
                .get_mut(INDEX)
                .unwrap()
                .extend_from_slice(link.as_bytes());
            assert!(review.files.insert(filename, body.into_bytes()).is_none());
        }
    }
    pack.insert("05", main);
    pack.insert("06", full);
    pack
}

fn check(pack: &Pack, root: &Path) -> io::Result<()> {
    files::require_directory(root)?;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir()
            || !entry
                .file_name()
                .to_str()
                .is_some_and(|name| pack.contains_key(name))
        {
            return Err(io::Error::other("unexpected entry in stock first read"));
        }
    }
    for (name, review) in pack {
        review.check(&root.join(name))?;
    }
    Ok(())
}

fn export(pack: &Pack, root: &Path) -> io::Result<()> {
    fs::create_dir(root)?;
    for (name, review) in pack {
        review.export(&root.join(name))?;
    }
    check(pack, root)
}

#[test]
#[ignore = "explicit local export or read-only check of stock first read"]
fn stock_first_read() -> io::Result<()> {
    let command =
        std::env::var("RADISHAXIOM_STOCK_FIRST_READ").expect("expected export:NAME or check:NAME");
    let (action, name) = command
        .split_once(':')
        .expect("expected export:NAME or check:NAME");
    let root = files::directory(name)?;
    let pack = pack();
    checks::verify(&pack);
    match action {
        "export" => export(&pack, &root)?,
        "check" => check(&pack, &root)?,
        _ => return Err(io::Error::other("expected export or check")),
    }
    eprintln!(
        "{} files matched · {}",
        pack.values().map(|r| r.files.len()).sum::<usize>(),
        root.join("01/review.md").display()
    );
    Ok(())
}

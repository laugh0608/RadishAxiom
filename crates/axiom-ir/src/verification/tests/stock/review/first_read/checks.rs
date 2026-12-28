use super::*;
use crate::{
    json,
    replay::{get, text},
};
use std::collections::BTreeSet;

fn read<'a>(review: &'a Review, name: &str) -> &'a str {
    std::str::from_utf8(&review.files[name]).unwrap()
}

fn verify_single(review: &Review, variant: &str) -> (String, String) {
    let (doc, set, world) = hand(&format!("stock-{variant}"));
    let page = read(review, INDEX);
    let detail = read(review, "detail.md");
    for sheet in [page, detail] {
        assert_eq!(sheet.matches("| 1 | A | 在售 | 0 |").count(), 1);
    }
    assert_eq!(tests::links(page).collect::<Vec<_>>(), ["detail.md"]);
    for term in [
        "实现修正",
        "保证削弱",
        "前提收窄",
        "归因未确定",
        "用原保证复核",
        "stock-",
        "fixed",
        "weak",
        "narrow",
    ] {
        assert!(!review.files.keys().any(|k| k.contains(term)));
        assert!(!page.contains(term) && !detail.contains(term));
    }
    // 核对单张卡片实际呈现的三层条件，不能只核对技术原件。
    let stock = r#""stock" > 0"#;
    for (role, expected) in [
        ("前提", variant == "narrow"),
        ("筛选", variant != "fixed"),
        ("保证", variant == "weak"),
    ] {
        let line = page
            .lines()
            .find(|line| line.starts_with(&format!("- **{role}** ")))
            .unwrap();
        assert_eq!(line.contains(stock), expected, "{variant} {role}");
    }
    assert_eq!(
        page.matches("本次输入违反目标").count(),
        usize::from(variant == "baseline")
    );
    assert_eq!(
        page.matches("本次输入未违反目标").count(),
        match variant {
            "baseline" => 3,
            "narrow" => 0,
            _ => 4,
        }
    );
    assert_eq!(
        page.matches("输入未通过前置条件检查").count(),
        if variant == "narrow" { 4 } else { 0 }
    );
    assert_eq!(
        detail.contains("未执行转换，未检查保证"),
        variant == "narrow"
    );
    assert_eq!(
        detail.contains("expression/body/then/none"),
        variant == "baseline"
    );
    let refs: Vec<_> = tests::links(detail).collect();
    assert_eq!(set.obligations().len(), 9);
    assert_eq!(refs.len(), 4 + 9);
    assert_eq!(refs[0], INDEX);
    for (&name, bytes) in
        refs[1..4]
            .iter()
            .zip([doc.canonical_bytes(), set.canonical_bytes(), &world])
    {
        assert_eq!(review.files[name], bytes);
    }
    let mut observations = 0;
    for (&name, target) in refs[4..].iter().zip(set.obligations()) {
        let bytes = &review.files[name];
        if target.kind() == ObligationKind::IrStructure {
            assert_eq!(bytes, doc.canonical_bytes());
            continue;
        }
        let record = json::parse(bytes, PREVIEW.replay.ir_json).unwrap();
        let binding = get(&record, "binding");
        assert_eq!(text(binding, "obligation"), target.id());
        assert_eq!(text(binding, "generator"), identity().source_digest());
        assert_eq!(text(binding, "ir_artifact"), set.ir_artifact());
        assert_eq!(text(binding, "ir_document_digest"), doc.document_id());
        assert_eq!(
            text(binding, "obligation_set_artifact"),
            set.artifact_digest()
        );
        if text(&record, "format") == crate::replay::REPLAY_ARTIFACT {
            check_target_replay(
                bytes,
                ReplayProfile::MapFilterV0_1,
                ReplayInput {
                    document: &doc,
                    obligations: &set,
                    obligation_id: target.id(),
                    generator: &identity(),
                    world: ReplayWorldInput::Provided(&world),
                },
                PREVIEW.replay,
            )
            .unwrap();
            observations += 1;
        }
    }
    assert_eq!(observations, 4);
    let id = guarantee(&set);
    let i = set.obligations().iter().position(|t| t.id() == id).unwrap();
    (
        id.to_owned(),
        refs[4 + i].strip_suffix(".jcs").unwrap().to_owned(),
    )
}

pub(super) fn verify(pack: &Pack) {
    assert_eq!(
        pack.keys().copied().collect::<Vec<_>>(),
        ["01", "02", "03", "04", "05", "06"]
    );
    for review in pack.values() {
        let mut reachable = BTreeSet::from([INDEX]);
        for (name, bytes) in &review.files {
            if name.ends_with(".md") {
                reachable.extend(tests::links(read(review, name)));
            }
            if let Some(hex) = name.strip_suffix(".jcs") {
                assert_eq!(raw_digest(bytes), format!("sha256:{hex}"));
            }
        }
        assert_eq!(reachable, review.files.keys().map(String::as_str).collect());
    }
    let baseline = verify_single(&pack["01"], "baseline");
    for (label, variant) in CASES {
        let candidate = verify_single(&pack[label], variant);
        let name = format!("{label}.txt");
        let main = read(&pack["05"], &name);
        let extra = read(&pack["06"], &name).strip_prefix(main).unwrap();
        // 主报告应绑定到该编号的原件，即使两份程序自己的保证都未违反。
        for (card, (id, observation)) in [("01", &baseline), (label, &candidate)] {
            let detail = read(&pack[card], "detail.md");
            let refs: Vec<_> = tests::links(detail).collect();
            for path in &refs[1..4] {
                assert!(main.contains(path.strip_suffix(".jcs").unwrap()));
            }
            assert!(main.contains(id) && main.contains(observation));
            if !extra.is_empty() {
                assert!(extra.contains(id));
                if card == label {
                    assert!(extra.contains(observation));
                }
            }
        }
        let (decision, result) = match variant {
            "fixed" => ("实现修正", "满足这项原保证"),
            "weak" => ("保证削弱", "违反这项原保证"),
            "narrow" => ("前提收窄", ""),
            _ => unreachable!(),
        };
        assert!(main.contains(decision));
        assert_eq!(extra.is_empty(), variant == "narrow");
        if !extra.is_empty() {
            assert!(extra.contains(result));
            assert_eq!(extra.contains("缺少该键对应的行"), variant == "weak");
        }
    }
}

#[test]
fn only_the_requested_stage_is_visible_and_every_observation_replays() {
    verify(&pack());
}

#[test]
#[should_panic(expected = "nonpublic preview")]
fn never_print_input_rows_from_a_nonpublic_program() {
    let (_, _, world) = hand("stock-sensitive");
    single("01", &preview("sensitive", &world));
}

#[test]
fn first_read_rejects_swapped_cards_and_premature_answers() -> io::Result<()> {
    let tmp = crate::replay::tests::temp("first-read");
    let dir = tmp.join("pack");
    let pack = pack();
    export(&pack, &dir)?;
    assert_eq!(
        export(&pack, &dir).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    for (a, name, b, replacement) in [
        ("02", INDEX, "03", INDEX),
        ("01", "detail.md", "05", "02.txt"),
        ("05", "03.txt", "06", "03.txt"),
    ] {
        let path = dir.join(a).join(name);
        fs::write(&path, &pack[b].files[replacement])?;
        assert!(check(&pack, &dir).is_err());
        fs::write(path, &pack[a].files[name])?;
    }
    let extra = dir.join("answers");
    fs::create_dir(&extra)?;
    assert!(check(&pack, &dir).is_err());
    fs::remove_dir(extra)?;
    check(&pack, &dir)?;
    for (&stage, review) in &pack {
        let path = dir.join(stage);
        for name in review.files.keys() {
            fs::remove_file(path.join(name))?;
        }
        fs::remove_dir(path)?;
    }
    assert!(check(&pack, &dir).is_err());
    fs::remove_dir(dir)?;
    fs::remove_dir(tmp)
}

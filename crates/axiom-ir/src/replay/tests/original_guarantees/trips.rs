//! 沿用 scripts/test-reference-changes.py 的输入、手算表与源码变体。
use crate::{
    json,
    replay::tests::{array_mut, encoded, limits, member_mut},
};

pub(super) const CASES: [&str; 5] = ["ABC", "AB", "conflict", "shared", "missing"];

// 按 CASES 排列。首位是候选退出码，第二位是原保证通过、违反或前提排除。
pub(super) const MATRIX: [(&str, &str); 7] = [
    ("original", "1F 1F 1F 1F 1F"),
    ("partial", "1F 1F 1F 1F 1F"),
    ("repair", "0P 0P 1F 1F 1F"),
    ("misbound", "1F 0P 1F 1F 1F"),
    ("narrow", "2- 2- 2- 2- 2-"),
    ("weak", "0F 0F 0F 0F 1F"),
    ("only-gate", "0P 0P 1F 1F 1F"),
];

const REPAIR: &str = include_str!("../../../../tests/fixtures/trips/repair.rax");
const WARN: &str = "\n                and t.depart - t.lead == s.warn";

fn change(source: &str, old: &str, new: &str) -> String {
    assert_eq!(source.matches(old).count(), 1, "{old}");
    source.replace(old, new)
}

pub(super) fn source(name: &str) -> String {
    let partial = change(
        REPAIR,
        "warn: t.depart - t.lead",
        "warn: t.depart - t.buffer",
    );
    let original = change(
        &partial,
        "gate: t.depart - t.gap",
        "gate: t.depart - t.buffer",
    );
    let misbound = change(REPAIR, "warn: t.depart - t.lead", "warn: t.depart - t.gap");
    match name {
        "original" => original,
        "partial" => partial,
        "repair" => REPAIR.to_owned(),
        "misbound" => misbound,
        "narrow" => change(
            &original,
            "t.buffer <= t.depart",
            "t.buffer <= t.depart and t.id == t.service",
        ),
        "weak" => change(
            &original,
            &format!("s.gate == t.depart - t.gap{WARN}"),
            "true",
        ),
        "only-gate" => change(REPAIR, WARN, ""),
        // 在 ABC 上删除提醒等式后候选通过，C 仍应为 90 − 12 = 78，实际为 90 − 8 = 82。
        "deleted-warn" => change(&misbound, WARN, ""),
        _ => panic!("未知班次候选 {name}"),
    }
}

const ABC: &str = r#"{"trips":[
    {"id":"A","service":"B","depart":"70","gap":"5","lead":"5","buffer":"1"},
    {"id":"B","service":"B","depart":"70","gap":"5","lead":"5","buffer":"2"},
    {"id":"C","service":"C","depart":"90","gap":"8","lead":"12","buffer":"3"}]}"#;
const SHARED: &str = include_str!("../../../../tests/fixtures/trips/conflict.json");

pub(super) fn rows(name: &str) -> String {
    let input = match name {
        "ABC" | "AB" | "conflict" => ABC,
        "shared" | "missing" => SHARED,
        _ => panic!("未知班次输入 {name}"),
    };
    let mut table = json::parse(input.as_bytes(), limits().ir_json).unwrap();
    let rows = array_mut(member_mut(&mut table, "trips"));
    assert_eq!(rows.len(), 3);
    if matches!(name, "AB" | "conflict" | "missing") {
        rows.truncate(2);
    }
    if name == "conflict" {
        *member_mut(&mut rows[0], "depart") = json::Value::String("72".into());
    }
    String::from_utf8(encoded(&table)).unwrap()
}

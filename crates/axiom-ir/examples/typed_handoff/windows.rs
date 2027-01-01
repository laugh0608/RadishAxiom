//! 从手写原序构造独立预期。只比较实际返回，绝不用预期表充当下游输入。
use super::{GeneratorIdentity, LIMITS, Meta, Program, Record, Target, digest, shape};
use radishaxiom_ir::replay::ReplayProfile;
use radishaxiom_ir::surface::composition::{
    Error,
    FromField::{Constant, Rename, Same},
    Mapping, Step, pair,
};
use std::collections::BTreeMap;

const TALLY: &str = include_str!("../rax/review/tally.rax");
const SELECT: &str = include_str!("../rax/review/select.rax");
// 用原 rax check 分别核定原件和只改 calls 列名的副本。
const TALLY_ID: &str = "sha256:ae38adc2c2c9c73535f6f75e970bdd6dfcfbd3313d2ebbaf65cb71df083d7283";
const RENAMED_ID: &str = "sha256:46ba0a62be431d971297831db8e19d5863454d3baaab40a8944539258bb1b533";
const SELECT_ID: &str = "sha256:94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c";
const POLICY: Mapping<'_> = &[
    ("bucket", Same("bucket")),
    ("calls", Same("calls")),
    ("first", Constant("1")),
    ("minimum", Constant("2")),
    ("normal", Same("normal")),
];

fn events(ledger: &str, start: usize) -> (String, BTreeMap<&str, (u32, u32)>) {
    let mut counts = BTreeMap::new();
    let mut rows = vec![];
    for (i, item) in ledger.split_whitespace().enumerate() {
        let bucket = item.trim_end_matches('!');
        let ordinary = u32::from(!item.ends_with('!'));
        let entry = counts.entry(bucket).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += ordinary;
        let n = start + i;
        rows.push(format!(
            r#"{{"bucket":"{bucket}","eid":"E{n:02}","ordinary":"{ordinary}"}}"#
        ));
    }
    (format!(r#"{{"events":[{}]}}"#, rows.join(",")), counts)
}

fn columns(meta: &Meta<'_>, total: &str) {
    assert_eq!((meta.input, meta.output), ("events", "summary"));
    assert_eq!(meta.profile, ReplayProfile::MapFilterJoinGroupV0_3);
    shape(
        &meta.input_shape,
        "eid",
        &[("bucket", None), ("eid", None), ("ordinary", Some("1"))],
    );
    shape(
        &meta.output_shape,
        "bucket",
        &[
            ("bucket", None),
            (total, Some("100")),
            ("normal", Some("100")),
        ],
    );
}

fn select_columns(meta: &Meta<'_>) {
    assert_eq!((meta.input, meta.output), ("summary", "review"));
    assert_eq!(meta.profile, ReplayProfile::MapFilterV0_1);
    assert_eq!(meta.source_digest, digest(SELECT.as_bytes()));
    assert_eq!(meta.target, SELECT_ID);
    assert!(!meta.diagnostic_only);
    shape(
        &meta.input_shape,
        "bucket",
        &[
            ("bucket", None),
            ("calls", Some("100")),
            ("first", Some("100")),
            ("minimum", Some("100")),
            ("normal", Some("100")),
        ],
    );
    shape(
        &meta.output_shape,
        "bucket",
        &[
            ("bucket", None),
            ("protected_count", Some("100")),
            ("revisit", Some("100")),
        ],
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Case {
    Original,
    Renamed,
    Swap,
    Stale,
    WrongPolicy,
    WrongAlias,
}

fn check(generator: &GeneratorIdentity, name: &str, ledger: &str, case: Case) {
    use Case::*;
    let (input, counts) = events(ledger, if name == "W03" { 5 } else { 1 });
    let fixture = match name {
        "W01" => Some(include_str!("../../tests/fixtures/agent-review/first.json")),
        "W02" => Some(include_str!(
            "../../tests/fixtures/agent-review/second.json"
        )),
        _ => None,
    };
    if let Some(original) = fixture {
        assert_eq!(format!("{input}\n"), original);
    }
    let changed = matches!(case, Renamed | Stale | WrongAlias);
    let renamed = TALLY.replace("calls", "calls_total");
    let (source, target, total) = if changed {
        (renamed.as_str(), RENAMED_ID, "calls_total")
    } else {
        (TALLY, TALLY_ID, "calls")
    };
    let mut upstream = vec![];
    let mut bound = vec![];
    let mut candidates = vec![];
    for (k, (n, o)) in counts {
        upstream.push(format!(
            r#"{{"bucket":"{k}","{total}":"{n}","normal":"{o}"}}"#
        ));
        bound.push(format!(
            r#"{{"bucket":"{k}","calls":"{n}","first":"1","minimum":"2","normal":"{o}"}}"#
        ));
        if o >= 2 {
            candidates.push(format!(
                r#"{{"bucket":"{k}","protected_count":"{}","revisit":"{}"}}"#,
                n - o,
                o - 1
            ));
        }
    }
    let summary = format!(r#"{{"summary":[{}]}}"#, upstream.join(","));
    let expected = format!(r#"{{"summary":[{}]}}"#, bound.join(","));
    let review = format!(r#"{{"review":[{}]}}"#, candidates.join(","));
    let first = Program {
        source,
        input: "events",
        output: "summary",
        target: Target::Exact(target),
        limits: LIMITS,
    };
    let mut allowed = POLICY.to_vec();
    if changed {
        allowed[1].1 = Rename("calls_total");
    }
    let mut supplied = allowed.clone();
    match case {
        Swap => {
            supplied[1].1 = Same("normal");
            supplied[4].1 = Same("calls");
        }
        Stale => supplied[1].1 = Same("calls"),
        WrongPolicy => supplied[3].1 = Constant("3"),
        WrongAlias => {
            // 仅一个事件时两列均为 1。类型检查可过，只有实际来源能暴露错绑。
            supplied[1].1 = Constant("1");
            supplied[2].1 = Rename("calls_total");
        }
        _ => {}
    }
    supplied.reverse();
    let mut previous = None;
    let mut prepared = None;
    let mut finished = false;
    let result = pair(
        first,
        input.as_bytes(),
        generator,
        |out| {
            assert_eq!(out.meta.target, target);
            assert_eq!(out.meta.source_digest, digest(source.as_bytes()));
            columns(&out.meta, total);
            previous = Some(Record::read(out, summary.as_bytes(), generator));
            let second = Program {
                source: SELECT,
                input: "summary",
                output: "review",
                target: Target::Exact(SELECT_ID),
                limits: LIMITS,
            };
            Some((second, supplied.as_slice()))
        },
        |delivery| {
            let m = &delivery.meta;
            select_columns(m);
            prepared = Some((digest(m.world), delivery.usage.clone()));
            let exact = delivery.rows == expected.as_bytes();
            if case == WrongAlias {
                assert!(exact);
            }
            if case == WrongPolicy {
                assert!(!exact);
            }
            delivery.mapping == allowed && exact
        },
        |out| {
            finished = true;
            select_columns(&out.meta);
            let rows = out.rows.to_vec();
            Some((Record::read(out, review.as_bytes(), generator), rows))
        },
    );
    let mut prior = previous.expect("未核对第一段");
    if !matches!(case, Original | Renamed) {
        let failure = result.err().expect("错误接线未被拒绝");
        let veto = matches!(case, WrongPolicy | WrongAlias);
        assert!(!finished);
        assert_eq!(prepared.is_some(), veto);
        assert_eq!(failure.step, if veto { Step::Approve } else { Step::Bind });
        assert_eq!(
            failure.error,
            if veto {
                Error::Rejected
            } else {
                Error::Binding
            }
        );
        println!("{name} · {case:?} 已拒绝");
        return;
    }
    let (final_table, rows) = result.unwrap();
    let (world, usage) = prepared.unwrap();
    assert_eq!(world, final_table.world);
    assert!(usage.output_bytes > prior.usage.output_bytes);
    prior.usage = usage;
    let old_first = prior.audit(source, input.as_bytes(), generator, name);
    let old_second = final_table.audit(SELECT, expected.as_bytes(), generator, name);
    if name == "W02" {
        assert_eq!(
            old_first,
            "sha256:9734c8028ac81d43e2c779526bffc451d4fb4bfec51ec327d869eedc6aa8a970"
        );
        assert_eq!(
            old_second,
            "sha256:c2c71dbf8867762ffb44bb9efc07b06b82251759f83ae5ee6adb3a23edec6500"
        );
    }
    println!(
        "{name} · 独立核对通过 · {}",
        std::str::from_utf8(&rows).unwrap()
    );
}

pub(super) fn run(generator: &GeneratorIdentity) {
    use Case::*;
    let original = "A B A B B! C C! A D E F G!";
    for (name, ledger, case) in [
        ("W01", original, Original),
        ("W02", "J J! J J K! K K K!", Original),
        ("W01", original, Original),
        ("W03", "K! K K K!", Original),
        ("空窗口", "", Original),
        ("同值换列", "A A A", Swap),
        ("策略替换", "A A A", WrongPolicy),
        ("改名沿用旧绑定", original, Stale),
        ("同值错改", "A", WrongAlias),
        ("改名对照", original, Renamed),
    ] {
        check(generator, name, ledger, case);
    }
}

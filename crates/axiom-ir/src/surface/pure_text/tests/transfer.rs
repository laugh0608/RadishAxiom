//! 图书转运签。保留修复者的两份原件，在测试内读取已有绑定，不引入新的输入或报告格式。
use super::*;
use Term::{Literal, Slot};

const ORIGINAL: &str = include_str!("../../../../tests/fixtures/transfer/original.rax");
const REPAIRED: &str = include_str!("../../../../tests/fixtures/transfer/repaired.rax");

fn change(source: &str, before: &str, after: &str) -> String {
    assert_eq!(source.matches(before).count(), 1);
    source.replace(before, after)
}

fn delivery(args: &str) -> String {
    change(
        ORIGINAL,
        "let delivery = label(from_site, from_bin)",
        &format!("let delivery = label({args})"),
    )
}

#[test]
fn distinguish_bad_name_failed_return_and_changed_requirement() {
    let typo = delivery("to_site, to_bni");
    let err = compile_entry(&typo).unwrap_err();
    let diagnostic = err.downcast_ref::<Diagnostic>().unwrap();
    assert_eq!((diagnostic.line, diagnostic.column), (7, 35));
    assert_eq!(&typo[diagnostic.bytes.clone()], "to_bni");

    let old = text(ORIGINAL);
    let TextOutcome::Violated {
        expected,
        returned,
        guarantee,
        body,
    } = old.evaluate(ORIGINAL).unwrap()
    else {
        panic!("原件应违反保证");
    };
    assert_eq!(expected, "北馆/07 -> 南馆/07");
    assert_eq!(returned, "北馆/07 -> 北馆/07");
    assert_eq!((guarantee.line, guarantee.column), (12, 1));
    assert_eq!((body.line, body.column), (18, 5));

    // P 只改保证，在新保证下成功仍须拒收。
    let changed = change(ORIGINAL, "北馆/07 -> 南馆/07", "北馆/07 -> 北馆/07");
    let diff = old.compare(ORIGINAL, &text(&changed), &changed).unwrap();
    assert!(diff.guarantee_changed && !diff.implementation_changed);
    assert!(!diff.old_meets_old && !diff.new_meets_old && diff.new_meets_new);
}

#[test]
fn generated_argument_feedback() {
    let old = text(ORIGINAL);
    for (id, source, bin) in [
        ("X", delivery(r#"to_site, "07""#), "字面量（变化）"),
        ("Y", REPAIRED.to_owned(), "形参 to_bin（变化）"),
        ("Z", delivery("to_site, from_bin"), "形参 from_bin（未变）"),
    ] {
        let new = text(&source);
        let report = feedback::report(&old, ORIGINAL, &new, &source).unwrap();
        let expected = format!(
            concat!(
                "原源码 {}\n新源码 {}\n",
                "仅列直接实参有变化的调用及无法对应的位置，不追踪局部初值或判定修复。\n",
                "transfer → delivery → label  调用 7:20 → 7:20  定义 1:1 → 1:1\n",
                "  #1 site  形参 from_site → 形参 to_site（变化）\n",
                "  #2 bin  形参 from_bin → {}\n"
            ),
            old.source_digest(),
            new.source_digest(),
            bin
        );
        assert_eq!(report, expected);
        println!("{id}\n{report}");
    }
}

#[test]
fn same_verdict_and_call_target_but_different_arguments() {
    // 要求出自任务。限定这一行的两处实参改动，包含整个 main 在内的其余字节都不变。
    assert_eq!(REPAIRED, delivery("to_site, to_bin"));
    let old = text(ORIGINAL);
    let partial = delivery("to_site, from_bin");
    let fixed_bin = delivery(r#"to_site, "07""#);
    for (id, source, site, bin) in [
        ("原", ORIGINAL, Slot(0), Slot(1)),
        ("M", &partial, Slot(2), Slot(1)),
        ("N", REPAIRED, Slot(2), Slot(3)),
        ("Q", &fixed_bin, Slot(2), Literal("07".into())),
    ] {
        let entry = text(source);
        let diff = old.compare(ORIGINAL, &entry, source).unwrap();
        assert!(!diff.guarantee_changed && !diff.old_meets_old);
        assert_eq!(diff.implementation_changed, id != "原");
        assert_eq!(diff.new_meets_old, id != "原");
        assert_eq!(diff.new_meets_new, diff.new_meets_old);
        let calls = entry
            .targets()
            .into_iter()
            .filter(|t| matches!(t.goal(), TextGoal::Call(_)))
            .map(|t| {
                let loc = entry.locate(source, t).unwrap();
                let def = t.definition().unwrap();
                (loc.line, loc.column, def.line, def.column)
            })
            .collect::<Vec<_>>();
        assert_eq!(calls, [(6, 18, 1, 1), (7, 20, 1, 1), (18, 12, 5, 1)]);
        // 此固定任务中 transfer 的第 2 个局部为 delivery。直接核对内部引用，
        // 不用输出相等、符号拼写或投影反推实际绑定。
        let scope = &entry.names[1];
        assert_eq!(entry.names[0].name, "label");
        assert_eq!(scope.name, "transfer");
        assert_eq!(
            scope.slots,
            [
                "from_site",
                "from_bin",
                "to_site",
                "to_bin",
                "pickup",
                "delivery"
            ]
        );
        let local = &entry.candidate.functions[1].locals[1];
        assert_eq!(
            local,
            &[Term::Call {
                function: 0,
                args: vec![vec![site], vec![bin]]
            }]
        );
        println!("{id} {} {diff:?} delivery {local:?}", entry.source_digest());
    }
}

// 纯文本入口没有外部参数。只替换各自 main 的四项取值和独立写定的期望。
fn sample(source: &str, fields: [&str; 4], expected: &str) -> String {
    let mut sample = change(source, "北馆/07 -> 南馆/07", expected);
    for ((name, old), value) in [
        ("origin", "北馆"),
        ("origin_bin", "07"),
        ("destination", "南馆"),
        ("destination_bin", "07"),
    ]
    .into_iter()
    .zip(fields)
    {
        sample = change(
            &sample,
            &format!(r#"let {name} = "{old}""#),
            &format!(r#"let {name} = "{value}""#),
        );
    }
    sample
}

#[test]
fn replay_with_independent_sites_and_bins() {
    // 前四组在修复前写定。最后一组复现维护者提出的异格样例。
    let partial = delivery("to_site, from_bin");
    let fixed_bin = delivery(r#"to_site, "07""#);
    // 每行给出四个实参、独立保证和四个手算返回值，依次对应原件、M、N、Q。
    for (fields, expected, outputs) in [
        (
            ["北馆", "07", "南馆", "07"],
            "北馆/07 -> 南馆/07",
            [
                "北馆/07 -> 北馆/07",
                "北馆/07 -> 南馆/07",
                "北馆/07 -> 南馆/07",
                "北馆/07 -> 南馆/07",
            ],
        ),
        (
            ["北馆", "07", "南馆", "12"],
            "北馆/07 -> 南馆/12",
            [
                "北馆/07 -> 北馆/07",
                "北馆/07 -> 南馆/07",
                "北馆/07 -> 南馆/12",
                "北馆/07 -> 南馆/07",
            ],
        ),
        (
            ["西馆", "02", "西馆", "09"],
            "西馆/02 -> 西馆/09",
            [
                "西馆/02 -> 西馆/02",
                "西馆/02 -> 西馆/02",
                "西馆/02 -> 西馆/09",
                "西馆/02 -> 西馆/07",
            ],
        ),
        (
            ["东馆", "31", "东馆", "31"],
            "东馆/31 -> 东馆/31",
            [
                "东馆/31 -> 东馆/31",
                "东馆/31 -> 东馆/31",
                "东馆/31 -> 东馆/31",
                "东馆/31 -> 东馆/07",
            ],
        ),
        (
            ["北馆", "07", "南馆", "03"],
            "北馆/07 -> 南馆/03",
            [
                "北馆/07 -> 北馆/07",
                "北馆/07 -> 南馆/07",
                "北馆/07 -> 南馆/03",
                "北馆/07 -> 南馆/07",
            ],
        ),
    ] {
        for (src, output) in [ORIGINAL, &partial, REPAIRED, &fixed_bin]
            .into_iter()
            .zip(outputs)
        {
            let source = sample(src, fields, expected);
            let entry = text(&source);
            match entry.evaluate(&source).unwrap() {
                TextOutcome::Satisfied(value) => {
                    assert_eq!((value.as_str(), output), (expected, expected))
                }
                TextOutcome::Violated {
                    expected: goal,
                    returned,
                    ..
                } => {
                    assert_ne!(expected, output);
                    assert_eq!((goal, returned.as_str()), (expected, output));
                }
            }
        }
    }
}

// 补做反例。调用正确却丢弃接收标签，原样例仍会通过。
#[test]
fn matching_call_feedback_cannot_certify_the_return_path() {
    let bypass = change(REPAIRED, r#" + delivery"#, r#" + "南馆/07""#);
    let old = text(ORIGINAL);
    let good = text(REPAIRED);
    let bad = text(&bypass);
    let a = feedback::report(&old, ORIGINAL, &good, REPAIRED).unwrap();
    let b = feedback::report(&old, ORIGINAL, &bad, &bypass).unwrap();
    assert_ne!(good.source_digest(), bad.source_digest());
    assert!(a.lines().skip(2).eq(b.lines().skip(2)));
    let diff = good.compare(REPAIRED, &bad, &bypass).unwrap();
    assert!(diff.implementation_changed && diff.old_meets_old && diff.new_meets_old);
    let probe = sample(&bypass, ["北馆", "07", "南馆", "03"], "北馆/07 -> 南馆/03");
    assert!(matches!(
        text(&probe).evaluate(&probe),
        Ok(TextOutcome::Violated { .. })
    ));
}

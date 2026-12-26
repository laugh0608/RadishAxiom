use super::super::{TextGoal as Goal, tests::greet_candidate};
use super::*;
use crate::surface::{Entry, compile_entry};

const SOURCE: &str = include_str!("../../../../examples/rax/greet.rax");
// 独立写出机器原件，不从解析后的源码或投影生成。
pub(super) const GREET: &str = r#"{"functions":[
  {"role":"helper","params":["Text"],"result":"Text","effects":[],
   "locals":[[{"text":"Hello "}]],"return":[{"slot":"1"},{"slot":"0"}]},
  {"role":"main","params":[],"result":"Text","effects":[],"ensures":"Hello World",
   "locals":[[{"text":"World"}]],"return":[{"call":"0","args":[[{"slot":"0"}]]}]}
]}"#;

fn source(text: &str) -> TextEntry {
    let Entry::Text(entry) = compile_entry(text).unwrap() else {
        panic!("应当是纯文本程序")
    };
    entry
}

#[test]
fn independent_inputs_and_projection_match_the_handwritten_program() {
    let input = GREET.as_bytes();
    let machine = parse(input).unwrap();
    let original = source(SOURCE);
    let expected = greet_candidate();
    assert_eq!(machine.candidate, expected);
    assert_eq!(original.candidate, expected);
    assert_eq!(machine.digest, raw_digest(input));
    assert_eq!(
        machine.evaluate(input),
        Ok(Outcome::Satisfied("Hello World".into()))
    );
    let (view, projected) = machine.view(input).unwrap();
    assert_eq!(projected.candidate, expected);
    assert_eq!(projected.view(&view).unwrap(), view);
    assert_eq!(projected.source_digest(), raw_digest(view.as_bytes()));
    assert_ne!(projected.source_digest(), machine.digest);
    assert!(view.contains("fn f0(p0: Text) -> Text effects []"));
    assert!(view.contains("return v1 + p0"));
    assert!(view.contains("return f0(v0)"));
    assert!(original.locate(SOURCE, projected.targets()[0]).is_err());
    let diff = Original::Source(&original, SOURCE)
        .compare(Original::Machine(&machine, input))
        .unwrap();
    assert!(!diff.implementation_changed && !diff.guarantee_changed);
    assert!(diff.old_meets_old && diff.new_meets_old && diff.new_meets_new);

    let targets = machine
        .targets()
        .map(|t| {
            let site = machine.locate(input, t).unwrap();
            (site.goal, site.path.as_str(), site.definition.as_deref())
        })
        .collect::<Vec<_>>();
    assert_eq!(
        targets,
        [
            (Goal::Helper, "/functions/0", None),
            (Goal::EmptyEffects, "/functions/0/effects", None),
            (Goal::Binding, "/functions/0/locals/0", None),
            (Goal::HelperReturn, "/functions/0/return", None),
            (Goal::Concat, "/functions/0/return", None),
            (Goal::Entry, "/functions/1", None),
            (Goal::EmptyEffects, "/functions/1/effects", None),
            (Goal::Postcondition, "/functions/1/ensures", None),
            (Goal::Binding, "/functions/1/locals/0", None),
            (Goal::UniqueReturn, "/functions/1/return", None),
            (
                Goal::Call(0),
                "/functions/1/return/0/call",
                Some("/functions/0")
            ),
        ]
    );
}

#[test]
fn equivalent_encodings_keep_the_program_but_invalidate_the_old_sites() {
    let input = GREET.as_bytes();
    let machine = parse(input).unwrap();
    let original = source(SOURCE);
    for other in [
        format!(" {GREET}"),
        GREET.replace("World", r"\u0057orld"),
        GREET.replace(
            r#""result":"Text","effects":[]"#,
            r#""effects":[],"result":"Text""#,
        ),
    ] {
        let bytes = other.as_bytes();
        let revised = parse(bytes).unwrap();
        assert_eq!(machine.candidate, revised.candidate);
        assert_ne!(machine.digest, revised.digest);
        assert_eq!(
            machine.view(input).unwrap().0,
            revised.view(bytes).unwrap().0
        );
        for target in machine.targets() {
            assert_eq!(revised.locate(bytes, target), Err(Failure::Stale));
            assert_eq!(machine.locate(bytes, target), Err(Failure::Stale));
        }
        assert_eq!(revised.evaluate(input), Err(Failure::Stale));
        assert_eq!(machine.view(bytes).unwrap_err(), Failure::Stale);
        let diff = Original::Machine(&machine, input)
            .compare(Original::Machine(&revised, bytes))
            .unwrap();
        assert!(!diff.implementation_changed && !diff.guarantee_changed);
        assert_eq!(
            Original::Source(&original, SOURCE)
                .compare(Original::Machine(&revised, input))
                .unwrap_err(),
            Failure::Stale
        );
        assert_eq!(
            Original::Machine(&machine, input)
                .compare(Original::Source(&original, ""))
                .unwrap_err(),
            Failure::Stale
        );
    }
}

fn prepend_helper(callee: &str) -> String {
    let inserted = r#"{"role":"helper","params":["Text"],"result":"Text","effects":[],
                       "locals":[],"return":[{"text":"Hello World"}]},"#;
    GREET
        .replace(r#""functions":["#, &format!(r#""functions":[{inserted}"#))
        .replace(r#""call":"0""#, &format!(r#""call":"{callee}""#))
}

#[test]
fn a_stale_but_valid_ordinal_is_observable_without_inventing_intent() {
    for (who, expected, same_result) in
        [("World", "Hello World", true), ("Ada", "Hello Ada", false)]
    {
        let program = |callee| {
            prepend_helper(callee)
                .replace(r#""text":"World""#, &format!(r#""text":"{who}""#))
                .replace(
                    r#""ensures":"Hello World""#,
                    &format!(r#""ensures":"{expected}""#),
                )
        };
        let baseline = program("1");
        let stale = program("0");
        let old = parse(baseline.as_bytes()).unwrap();
        let new = parse(stale.as_bytes()).unwrap();
        let diff = Original::Machine(&old, baseline.as_bytes())
            .compare(Original::Machine(&new, stale.as_bytes()))
            .unwrap();
        assert!(diff.implementation_changed && !diff.guarantee_changed && diff.old_meets_old);
        assert_eq!(
            (diff.new_meets_old, diff.new_meets_new),
            (same_result, same_result)
        );
        // 去掉未使用的 fixed 后，greet 又排在第 0 位。即使调用结果相同也不能漏掉定义。
        if same_result {
            assert_eq!(
                old.candidate.read_back(SOURCE).unwrap_err(),
                ProjectionError::Mismatch
            );
        }
        let (view, projected) = new.view(stale.as_bytes()).unwrap();
        assert!(view.contains("return f0(v0)"));
        assert_eq!(
            old.candidate.read_back(&view).unwrap_err(),
            ProjectionError::Mismatch
        );
        if same_result {
            assert_eq!(
                new.evaluate(stale.as_bytes()).unwrap(),
                Outcome::Satisfied(expected.into())
            );
        } else {
            assert_eq!(
                new.evaluate(stale.as_bytes()).unwrap(),
                Outcome::Violated {
                    expected,
                    returned: "Hello World".into(),
                    guarantee: "/functions/2/ensures",
                    body: "/functions/2/return",
                }
            );
            assert!(matches!(projected.evaluate(&view).unwrap(),
                super::super::TextOutcome::Violated { expected: "Hello Ada", returned, .. }
                    if returned == "Hello World"));
        }
    }
}

#[test]
fn repeated_calls_keep_distinct_sites_and_bind_to_the_selected_definition() {
    let first = r#"{"call":"1","args":[[{"slot":"0"}]]}"#;
    let second = first.replace(r#""call":"1""#, r#""call":"0""#);
    let twice = |tail: &str| {
        prepend_helper("1")
            .replace(first, &format!("{first},{tail}"))
            .replace(
                r#""ensures":"Hello World""#,
                r#""ensures":"Hello WorldHello World""#,
            )
    };
    let a = twice(first);
    let b = twice(&second);
    let old = parse(a.as_bytes()).unwrap();
    let new = parse(b.as_bytes()).unwrap();
    for (entry, input, last) in [(&old, &a, "/functions/1"), (&new, &b, "/functions/0")] {
        let calls = entry
            .targets()
            .filter_map(|t| {
                let site = entry.locate(input.as_bytes(), t).unwrap();
                Some((site.path.as_str(), site.definition.as_deref()?))
            })
            .collect::<Vec<_>>();
        assert_eq!(
            calls,
            [
                ("/functions/2/return/0/call", "/functions/1"),
                ("/functions/2/return/1/call", last)
            ]
        );
    }
    let diff = Original::Machine(&old, a.as_bytes())
        .compare(Original::Machine(&new, b.as_bytes()))
        .unwrap();
    assert!(
        diff.implementation_changed
            && !diff.guarantee_changed
            && diff.old_meets_old
            && diff.new_meets_old
            && diff.new_meets_new
    );
}

#[test]
fn an_agent_cannot_replace_the_owners_original_guarantee_by_changing_its_claim() {
    let wrong = SOURCE.replace(r#"let who = "World""#, r#"let who = "Ada""#);
    let owner = source(&wrong);
    let claim = GREET
        .replace(r#""text":"World""#, r#""text":"Ada""#)
        .replace("Hello World", "Hello Ada");
    let proposed = parse(claim.as_bytes()).unwrap();
    let diff = Original::Source(&owner, &wrong)
        .compare(Original::Machine(&proposed, claim.as_bytes()))
        .unwrap();
    assert!(diff.guarantee_changed && !diff.implementation_changed);
    assert!(!diff.old_meets_old && !diff.new_meets_old && diff.new_meets_new);
    let repair = parse(GREET.as_bytes()).unwrap();
    let diff = Original::Source(&owner, &wrong)
        .compare(Original::Machine(&repair, GREET.as_bytes()))
        .unwrap();
    assert!(!diff.guarantee_changed && diff.implementation_changed);
    assert!(!diff.old_meets_old && diff.new_meets_old && diff.new_meets_new);
}

fn rejected(input: &str, expected_path: &str) -> &'static str {
    let Failure::Static { path, reason } = parse(input.as_bytes()).unwrap_err() else {
        panic!("应在静态检查阶段拒绝")
    };
    assert_eq!(path, expected_path, "{reason}");
    reason
}

#[test]
fn json_syntax_and_shape_errors_refer_to_the_machine_original() {
    use crate::json::JsonErrorKind;
    for (bytes, reason, at) in [
        (&b"\xff"[..], JsonErrorKind::InvalidUtf8, 0),
        (br#"{"x":1}"#, JsonErrorKind::NumberOrNull, 5),
        (br#"{"x":null}"#, JsonErrorKind::NumberOrNull, 5),
        (br#"{"x":[],"\u0078":[]}"#, JsonErrorKind::DuplicateKey, 8),
        (b"{}{}", JsonErrorKind::TrailingData, 2),
        (br#""\uD800""#, JsonErrorKind::UnpairedSurrogate, 1),
    ] {
        assert_eq!(
            parse(bytes).unwrap_err(),
            Failure::Json(JsonError {
                kind: reason,
                offset: at
            })
        );
    }
    for member in [
        "digest", "checked", "status", "id", "display", "trust", "patch", "external",
    ] {
        let forged = GREET.replacen(r#""role""#, &format!(r#""{member}":"x","role""#), 1);
        assert_eq!(rejected(&forged, "/functions/0"), "含未声明的成员");
    }
    for (old, new, path) in [
        (r#""effects":[],"#, "", "/functions/0"),
        (
            r#""role":"helper""#,
            r#""role":"main""#,
            "/functions/0/role",
        ),
        (
            r#""role":"main""#,
            r#""role":"helper""#,
            "/functions/1/role",
        ),
        (
            r#""params":[]"#,
            r#""params":["Text"]"#,
            "/functions/1/params/0",
        ),
        (r#""ensures":"Hello World","#, "", "/functions/1"),
        (
            r#""ensures":"Hello World""#,
            r#""ensures":true"#,
            "/functions/1/ensures",
        ),
        (
            r#""return":[{"slot":"1"},{"slot":"0"}]"#,
            r#""return":[]"#,
            "/functions/0/return",
        ),
        (
            r#""text":"World""#,
            r#""text":"World","slot":"0""#,
            "/functions/1/locals/0/0",
        ),
        (
            r#""text":"World""#,
            r#""println":"World""#,
            "/functions/1/locals/0/0",
        ),
        (r#","args":[[{"slot":"0"}]]"#, "", "/functions/1/return/0"),
        (
            r#""args":[[{"slot":"0"}]]"#,
            r#""args":[]"#,
            "/functions/1/return/0/args",
        ),
        (
            r#""args":[[{"slot":"0"}]]"#,
            r#""args":[[],[]]"#,
            "/functions/1/return/0/args",
        ),
    ] {
        let bad = GREET.replacen(old, new, 1);
        assert_ne!(bad, GREET);
        rejected(&bad, path);
    }
    assert_eq!(
        rejected(r#"{"functions":[]}"#, "/functions"),
        "需要末尾的 main"
    );
    assert!(compile_entry(GREET).is_err());
}

#[test]
fn check_unused_helpers_and_reject_nonlocal_or_not_yet_bound_slots() {
    let unused = prepend_helper("1");
    for (old, new, path) in [
        (r#""Text""#, r#""Bool""#, "/functions/0/params/0"),
        (
            r#""result":"Text""#,
            r#""result":"Bool""#,
            "/functions/0/result",
        ),
        (
            r#""effects":[]"#,
            r#""effects":["stdout"]"#,
            "/functions/0/effects",
        ),
        (
            r#""effects":[]"#,
            r#""effects":[],"ensures":"Hello World""#,
            "/functions/0/ensures",
        ),
        (
            r#""text":"Hello World""#,
            r#""call":"0","args":[]"#,
            "/functions/0/return/0/call",
        ),
        (
            r#""text":"Hello World""#,
            r#""call":"1","args":[]"#,
            "/functions/0/return/0/call",
        ),
    ] {
        rejected(&unused.replacen(old, new, 1), path);
    }
    for bad in [
        "",
        "00",
        "-1",
        "+1",
        " 0",
        "０",
        "1",
        "2",
        "18446744073709551616",
        "123456789012345678901",
    ] {
        let input = GREET.replace(r#""call":"0""#, &format!(r#""call":"{bad}""#));
        rejected(&input, "/functions/1/return/0/call");
    }
    let caller = GREET.replace(r#""args":[[{"slot":"0"}]]"#, r#""args":[[{"slot":"1"}]]"#);
    rejected(&caller, "/functions/1/return/0/args/0/0/slot");
    // 对第二个辅助函数而言，位置 0 是形参，位置 1 在局部初始化完成前还不可读。
    let nested = unused.replace(
        r#""text":"Hello ""#,
        r#""call":"0","args":[[{"slot":"0"}]]"#,
    );
    let valid = parse(nested.as_bytes()).unwrap();
    valid.view(nested.as_bytes()).unwrap();
    let too_soon = nested.replacen(r#""slot":"0""#, r#""slot":"1""#, 1);
    rejected(&too_soon, "/functions/1/locals/0/0/args/0/0/slot");
}

#[test]
fn zero_arity_helper_keeps_its_role_and_exact_unicode_value() {
    let raw = br#"{"functions":[
        {"role":"helper","params":[],"result":"Text","effects":[],"locals":[],
         "return":[{"text":"e\u0301\n\uD83D\uDE80 "}]},
        {"role":"main","params":[],"result":"Text","effects":[],"ensures":"e\u0301\n\uD83D\uDE80 ",
         "locals":[],"return":[{"call":"0","args":[]}]}
    ]}"#;
    let machine = parse(raw).unwrap();
    assert_eq!(
        machine.evaluate(raw).unwrap(),
        Outcome::Satisfied("e\u{301}\n🚀 ".into())
    );
    let (view, projected) = machine.view(raw).unwrap();
    assert!(view.contains("return f0()"));
    assert_eq!(projected.candidate, machine.candidate);
}

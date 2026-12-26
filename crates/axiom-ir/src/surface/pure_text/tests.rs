use super::*;
use crate::surface::{Diagnostic, Entry, compile, compile_entry};

mod feedback;
mod transfer;

const MAIN: &str = include_str!("../../../examples/rax/hello-main.rax");
const GREET: &str = include_str!("../../../examples/rax/greet.rax");
const TABLE: &str = include_str!("../../../examples/rax/hello-short.rax");

fn text(src: &str) -> TextEntry {
    let Entry::Text(entry) = compile_entry(src).unwrap() else {
        panic!("expected a pure text entry");
    };
    entry
}

pub(super) fn greet_candidate() -> Candidate {
    // 直接从示例手算。两个函数的位置 0 分别是 name 和 who。
    Candidate {
        expected: "Hello World".into(),
        functions: vec![
            Function {
                arity: 1,
                locals: vec![vec![Term::Literal("Hello ".into())]],
                returned: vec![Term::Slot(1), Term::Slot(0)],
            },
            Function {
                arity: 0,
                locals: vec![vec![Term::Literal("World".into())]],
                returned: vec![Term::Call {
                    function: 0,
                    args: vec![vec![Term::Slot(0)]],
                }],
            },
        ],
    }
}

#[test]
fn greet_matches_the_handwritten_bindings_before_and_after_projection() {
    use TextGoal as Goal;

    let expected = greet_candidate();
    let original = text(GREET);
    let view = original.view(GREET).unwrap();
    let projected = text(&view);
    assert_ne!(original.source_digest(), projected.source_digest());
    for (entry, source, other) in [
        (&original, GREET, &projected),
        (&projected, &view, &original),
    ] {
        assert_eq!(entry.candidate, expected);
        assert!(
            matches!(entry.evaluate(source), Ok(TextOutcome::Satisfied(s)) if s == "Hello World")
        );
        let targets = entry.targets();
        // 两处空效果的文字相同，仍须分别紧跟各自的函数签名。
        for pair in targets.windows(2) {
            if pair[1].goal() == Goal::EmptyEffects {
                assert!(matches!(pair[0].goal(), Goal::Helper | Goal::Entry));
                let gap = pair[0].location().bytes.end..pair[1].location().bytes.start;
                assert_eq!(source.get(gap), Some(" "));
            }
        }
        let sites = targets
            .into_iter()
            .map(|target| {
                let site = entry.locate(source, target).unwrap();
                let definition = target.definition().map(|loc| &source[loc.bytes.clone()]);
                (target.goal(), &source[site.bytes], definition)
            })
            .collect::<Vec<_>>();
        assert_eq!(
            sites,
            [
                (Goal::Helper, "fn greet(name: Text) -> Text", None),
                (Goal::EmptyEffects, "effects []", None),
                (Goal::Binding, r#"let prefix = "Hello ""#, None),
                (Goal::HelperReturn, "return prefix + name", None),
                (Goal::Concat, "prefix + name", None),
                (Goal::Entry, "fn main() -> Text", None),
                (Goal::EmptyEffects, "effects []", None),
                (
                    Goal::Postcondition,
                    r#"ensures result == "Hello World""#,
                    None
                ),
                (Goal::Binding, r#"let who = "World""#, None),
                (Goal::UniqueReturn, "return greet(who)", None),
                (
                    Goal::Call(0),
                    "greet(who)",
                    Some("fn greet(name: Text) -> Text")
                ),
            ]
        );
        for target in other.targets() {
            assert!(entry.locate(source, target).is_err());
        }
    }
}

#[test]
fn reversing_greet_preserves_the_violation_even_after_projection() {
    let wrong = GREET.replace("return prefix + name", "return name + prefix");
    let view = text(&wrong).view(&wrong).unwrap();
    for source in [&wrong, &view] {
        let entry = text(source);
        assert_eq!(
            entry.candidate.functions[0].returned,
            [Term::Slot(0), Term::Slot(1)]
        );
        let TextOutcome::Violated {
            expected,
            returned,
            guarantee,
            body,
        } = entry.evaluate(source).unwrap()
        else {
            panic!("reversing the operands must violate the original guarantee");
        };
        assert_eq!(
            (expected, returned.as_str()),
            ("Hello World", "WorldHello ")
        );
        assert_eq!(
            &source[guarantee.bytes],
            r#"ensures result == "Hello World""#
        );
        assert_eq!(&source[body.bytes], "return greet(who)");
    }
}

#[test]
fn table_only_compilation_and_dispatch_agree_but_do_not_export_main() {
    assert!(compile(MAIN).is_err());
    let Entry::Transform(table) = compile_entry(TABLE).unwrap() else {
        panic!("expected a transform");
    };
    let old = compile(TABLE).unwrap();
    assert_eq!(
        old.document().canonical_bytes(),
        table.document().canonical_bytes()
    );
    assert_eq!(
        old.obligations().canonical_bytes(),
        table.obligations().canonical_bytes()
    );
}

#[test]
fn contract_and_body_have_distinct_identities_and_witnesses() {
    let original = text(MAIN);
    let body = MAIN.replace(r#"return "Hello World""#, r#"return "Another""#);
    let claim = MAIN.replace(r#"== "Hello World""#, r#"== "Another""#);
    let both = MAIN.replace("Hello World", "Another");
    for (src, expected, returned, same_task) in [
        (&body, "Hello World", "Another", true),
        (&claim, "Another", "Hello World", false),
    ] {
        let changed = text(src);
        assert_eq!(original.same_task(&changed), same_task);
        assert!(!original.same_candidate(&changed));
        for goal in original.targets() {
            assert!(changed.locate(src, goal).is_err());
        }
        let TextOutcome::Violated {
            expected: required,
            returned: actual,
            guarantee,
            body,
        } = changed.evaluate(src).unwrap()
        else {
            panic!("an unequal pair must be reported");
        };
        assert_eq!((required, actual.as_str()), (expected, returned));
        assert_eq!(
            &src[guarantee.bytes],
            format!("ensures result == {expected:?}")
        );
        assert_eq!(&src[body.bytes], format!("return {returned:?}"));
    }
    let revised = text(&both);
    assert!(!original.same_task(&revised));
    assert!(revised.same_task(&text(&claim)));
    assert!(!revised.same_candidate(&text(&claim)));
    assert!(matches!(
        revised.evaluate(&both),
        Ok(TextOutcome::Satisfied(value)) if value == "Another"
    ));
    assert!(original.evaluate(&both).is_err());
}

#[test]
fn equivalent_source_preserves_candidate_but_cannot_reuse_positions() {
    let original = text(MAIN);
    let changed = format!("// 另一个位置\r\n{}", MAIN.replace("Hello", r"\u0048ello"));
    let entry = text(&changed);
    assert_ne!(original.source_digest(), entry.source_digest());
    assert!(original.same_task(&entry) && original.same_candidate(&entry));
    assert!(original.evaluate(&changed).is_err());
    let mut roles = Vec::new();
    for (before, after) in original.targets().into_iter().zip(entry.targets()) {
        assert!(entry.locate(&changed, before).is_err());
        assert!(entry.locate(MAIN, after).is_err());
        let a = original.locate(MAIN, before).unwrap();
        let b = entry.locate(&changed, after).unwrap();
        assert_eq!((a.line + 1, a.column), (b.line, b.column));
        let slice = &changed[b.bytes];
        assert_eq!(slice, MAIN[a.bytes].replace("Hello", r"\u0048ello"));
        let keyword = match after.goal() {
            TextGoal::Entry => "fn main() -> Text",
            TextGoal::EmptyEffects => "effects []",
            TextGoal::UniqueReturn => "return ",
            TextGoal::Postcondition => "ensures result == ",
            _ => panic!("literal main has no helper or binding targets"),
        };
        assert!(slice.starts_with(keyword));
        assert!(!roles.contains(&after.goal()));
        roles.push(after.goal());
    }
    assert_eq!(roles.len(), 4);
}

#[test]
fn rejection_blames_the_first_unacceptable_token() {
    for (old, new, bad) in [
        ("main()", "main(x)", "x"),
        ("Text effects", "Bool effects", "Bool"),
        ("effects []\n", "effects [stdout]\n", "stdout"),
        ("ensures result", "ensures actual", "actual"),
        ("result == ", "result != ", "!="),
        (r#"return "Hello World""#, "return result", "result"),
        (r#"return "Hello World""#, "return print()", "print"),
        (
            r#"return "Hello World""#,
            r#"return "x" return "y""#,
            "return",
        ),
    ] {
        let src = MAIN.replace(old, new);
        let err = compile_entry(&src).unwrap_err();
        let diagnostic = err.downcast_ref::<Diagnostic>().unwrap();
        assert_eq!(&src[diagnostic.bytes.clone()], bad, "{new}");
    }
}

#[test]
fn nested_calls_link_to_definitions_and_evaluate_only_their_bound_slots() {
    let src = r#"fn join(a: Text, b: Text) -> Text effects [] { return b + a }
fn twice(x: Text) -> Text effects [] { let y = x + x return y }
fn main() -> Text effects [] ensures result == "人人!"
{ let x = "!" return join(x, twice("人")) }"#;
    let entry = text(src);
    let mut calls = Vec::new();
    for target in entry.targets() {
        let loc = entry.locate(src, target).unwrap();
        assert_eq!(loc.bytes, target.location().bytes);
        if let Some(definition) = target.definition() {
            calls.push((&src[loc.bytes], &src[definition.bytes.clone()]));
        }
    }
    assert_eq!(
        calls,
        [
            (
                r#"join(x, twice("人"))"#,
                "fn join(a: Text, b: Text) -> Text"
            ),
            (r#"twice("人")"#, "fn twice(x: Text) -> Text"),
        ]
    );
    assert!(matches!(entry.evaluate(src), Ok(TextOutcome::Satisfied(s)) if s == "人人!"));
    let other = src.replace("b + a", "a + b");
    let changed = text(&other);
    let diff = entry.compare(src, &changed, &other).unwrap();
    assert!(diff.implementation_changed && !diff.guarantee_changed);
    assert!(diff.old_meets_old && !diff.new_meets_old && !diff.new_meets_new);
    assert!(entry.compare(&other, &changed, &other).is_err());
    assert!(entry.compare(src, &changed, src).is_err());
    assert!(entry.locate(src, changed.targets()[0]).is_err());
}

#[test]
fn cumulative_work_is_bounded_even_with_small_results() {
    let program = |repeats| {
        let mut src = format!(
            "fn main() -> Text effects [] ensures result == \"\" {{ let value = \"{}\" ",
            "x".repeat(32768)
        );
        for i in 0..repeats {
            src.push_str(&format!("let v{i} = value "));
        }
        src.push_str("return \"\" }");
        src
    };
    let exact = program(31);
    assert!(matches!(text(&exact).evaluate(&exact), Ok(TextOutcome::Satisfied(s)) if s.is_empty()));
    let over = program(32);
    assert_eq!(
        text(&over).evaluate(&over).unwrap_err(),
        "累计文本超过 1 MiB"
    );
}

#[test]
fn expression_depth_and_dynamic_call_depth_are_distinct() {
    let id = "fn id(x: Text) -> Text effects [] { return x }\n";
    let nested = |n| format!("{}\"a\"{}", "id(".repeat(n), ")".repeat(n));
    let main = |expr: &str| {
        format!("fn main() -> Text effects [] ensures result == \"a\" {{ return {expr} }}")
    };
    let limit = format!("{id}{}", main(&nested(19)));
    assert!(matches!(text(&limit).evaluate(&limit), Ok(TextOutcome::Satisfied(s)) if s == "a"));
    assert!(compile_entry(&format!("{id}{}", main(&nested(20)))).is_err());

    // 各个函数的语法深度合法，组合后仍可能超过调用求值预算。
    let mut src = format!("{id}fn f0() -> Text effects [] {{ return \"a\" }}\n");
    for i in 1..=4 {
        let inner = format!("{}f{}(){}", "id(".repeat(17), i - 1, ")".repeat(17));
        src.push_str(&format!(
            "fn f{i}() -> Text effects [] {{ return {inner} }}\n"
        ));
    }
    src.push_str(&main("f4()"));
    assert_eq!(
        text(&src).evaluate(&src).unwrap_err(),
        "表达式求值深度超过 64 层"
    );
}

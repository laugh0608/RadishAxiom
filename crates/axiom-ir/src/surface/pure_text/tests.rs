use super::*;
use crate::surface::{Diagnostic, Entry, compile, compile_entry};

const MAIN: &str = include_str!("../../../examples/rax/hello-main.rax");
const TABLE: &str = include_str!("../../../examples/rax/hello-short.rax");

fn text(src: &str) -> TextEntry {
    let Entry::Text(entry) = compile_entry(src).unwrap() else {
        panic!("expected a pure text entry");
    };
    entry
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
        assert_eq!((required, actual), (expected, returned));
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
        Ok(TextOutcome::Satisfied("Another"))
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

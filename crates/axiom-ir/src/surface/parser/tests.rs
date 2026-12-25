use super::*;

const ORDERS: &str = include_str!("../../../examples/rax/orders.rax");

#[test]
fn declarations_and_paths_keep_their_source_positions() {
    let p = parse(ORDERS).unwrap();
    assert_eq!(p.types.len(), 4);
    assert_eq!(&ORDERS[p.map_source.span], "kept");
    assert_eq!(
        &ORDERS[p.filter.unwrap().predicate.span],
        "o.state == OrderState.settled"
    );
    assert_eq!(
        &ORDERS[p.fields[1].1.span.clone()],
        "o.subtotal_cents - o.discount_cents"
    );
    assert!(matches!(p.requires.unwrap().kind, Kind::Forall { .. }));
    assert!(matches!(p.ensures.kind, Kind::Forall { .. }));
}

fn parse_value(value: &str) -> Parsed<Program> {
    parse(&format!(
        "table In key(id) capacity(1) {{ id: public Text }}
         table Out key(id) capacity(1) {{ id: public Text, value: public Text }}
         transform greet(seeds: In) -> greetings: Out
         effects [] ensures {{ forall s in seeds {{ true }} }}
         {{ return seeds.map(s => {{ id: s.id, value: {value}, }}) }}"
    ))
}

#[test]
fn text_uses_json_escapes_and_preserves_comment_markers() {
    let p = parse_value(r#""😀//\"\\\n\u597d""#).unwrap();
    assert!(p.requires.is_none() && p.filter.is_none());
    assert!(matches!(&p.fields[1].1.kind, Kind::Text(t) if t == "😀//\"\\\n好"));
    for invalid in [r#""\uDBFF""#, r#""\q""#, "\"\n\"", "\"missing", "\"end\\"] {
        assert!(parse_value(invalid).is_err(), "{invalid:?}");
    }
}

#[test]
fn precedence_and_comparison_chains() {
    let mut p = parse_value("a.x == b.y + c.z - d.w && e.i != f.j").unwrap();
    let Kind::Binary(Op::And, left, right) = p.fields.pop().unwrap().1.kind else {
        panic!("expected conjunction");
    };
    assert!(matches!(right.kind, Kind::Binary(Op::Ne, ..)));
    let Kind::Binary(Op::Eq, _, amount) = left.kind else {
        panic!("expected comparison");
    };
    let Kind::Binary(Op::Sub, sum, _) = amount.kind else {
        panic!("expected subtraction");
    };
    assert!(matches!(sum.kind, Kind::Binary(Op::Add, ..)));
    assert!(parse_value("a.x == b.y != c.z").is_err());
}

#[test]
fn rejecting_incomplete_or_extra_syntax_names_the_offending_token() {
    for (original, changed, offending) in [
        ("type Money", "type table", "table"),
        ("type Money", "type 7name", "7"),
        ("0..=100000", "00..=100000", "00"),
        ("key(order_id)", "key(order_id,state)", ","),
        ("public Money", "sensitive Money", "sensitive"),
        ("public Text", "Text", "Text"),
        ("effects []", "effects [io]", "io"),
        ("ensures", "", "{"),
        ("none => false,", "", "some"),
        (", some(n) => false", "", "}"),
        ("else", "", "{"),
        ("o.state", "o.状态", "状"),
    ] {
        let source = ORDERS.replacen(original, changed, 1);
        let err = parse(&source).unwrap_err();
        assert_eq!(&source[err.span], offending, "{original}");
    }
    let truncated = ORDERS.trim_end().strip_suffix('}').unwrap();
    assert_eq!(
        parse(truncated).unwrap_err().span,
        truncated.len()..truncated.len()
    );
    let extra = format!("{ORDERS}// comment\r\nextra");
    assert_eq!(&extra[parse(&extra).unwrap_err().span], "extra");
    let bare_cr = format!("// comment\r{ORDERS}");
    assert_eq!(&bare_cr[parse(&bare_cr).unwrap_err().span], "\r");
}

#[test]
fn source_token_and_depth_limits() {
    let full = format!("{ORDERS}//{}", "x".repeat(SOURCE_LIMIT - ORDERS.len() - 2));
    assert!(parse(&full).is_ok());
    assert_eq!(parse(&(full + "x")).unwrap_err().span.start, SOURCE_LIMIT);
    assert_eq!(lexer::lex(&"{".repeat(8192)).unwrap().len(), 8192);
    assert_eq!(lexer::lex(&"{".repeat(8193)).unwrap_err().span.start, 8192);
    for build in [
        |n| format!("{}true{}", "(".repeat(n), ")".repeat(n)),
        |n| format!("{}true", "not ".repeat(n)),
        |n| format!("{}true", "true && ".repeat(n)),
        |n| {
            format!(
                "{}true{}",
                "if true { ".repeat(n),
                " } else { false }".repeat(n)
            )
        },
    ] {
        assert!(parse_value(&build(DEPTH - 1)).is_ok());
        assert_eq!(parse_value(&build(DEPTH)).unwrap_err().message, TOO_DEEP);
    }
    assert_eq!(
        parse_value(&"(".repeat(6000)).unwrap_err().message,
        TOO_DEEP
    );
}

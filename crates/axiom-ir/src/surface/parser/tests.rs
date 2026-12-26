use super::*;

const ORDERS: &str = include_str!("../../../examples/rax/orders.rax");

#[test]
fn declarations_and_paths_keep_their_source_positions() {
    let p = parse(ORDERS).unwrap();
    assert_eq!(p.types.len(), 4);
    let Body::Map { filter, map } = p.body else {
        panic!("expected map");
    };
    assert_eq!(&ORDERS[map.source.span], "kept");
    assert_eq!(
        &ORDERS[filter.unwrap().predicate.span],
        "o.state == OrderState.settled"
    );
    assert_eq!(
        &ORDERS[map.fields[1].1.span.clone()],
        "o.subtotal_cents - o.discount_cents"
    );
    assert!(matches!(p.requires.unwrap().kind, Kind::Forall { .. }));
    assert!(matches!(p.ensures.kind, Kind::Forall { .. }));
}

fn parse_value(value: &str) -> Parsed<Kind> {
    let p = parse(&format!(
        "table In key(id) capacity(1) {{ id: public Text }}
         table Out key(id) capacity(1) {{ id: public Text, value: public Text }}
         transform greet(seeds: In) -> greetings: Out
         effects [] ensures {{ forall s in seeds {{ true }} }}
         {{ return seeds.map(s => {{ id: s.id, value: {value}, }}) }}"
    ))?;
    assert!(p.requires.is_none() && p.right.is_none());
    let Body::Map {
        filter: None,
        mut map,
    } = p.body
    else {
        panic!("expected map without filter");
    };
    Ok(map.fields.pop().unwrap().1.kind)
}

#[test]
fn text_uses_json_escapes_and_preserves_comment_markers() {
    let p = parse_value(r#""😀//\"\\\n\u597d""#).unwrap();
    assert!(matches!(p, Kind::Text(t) if t == "😀//\"\\\n好"));
    for invalid in [r#""\uDBFF""#, r#""\q""#, "\"\n\"", "\"missing", "\"end\\"] {
        assert!(parse_value(invalid).is_err(), "{invalid:?}");
    }
}

#[test]
fn precedence_and_comparison_chains() {
    let p = parse_value("a.x == b.y + c.z - d.w && e.i != f.j").unwrap();
    let Kind::Binary(Op::And, left, right) = p else {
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
fn join_and_group_keep_separate_binders_and_original_spans() {
    let join = "transform test(xs: X, ys: Y) -> zs: Z effects [] ensures { true } {
        return xs.lookup_join(ys, (a, b) => a.id == b.id, (x, y) => { id: x.id, v: y.v })
    }";
    let p = parse(join).unwrap();
    assert_eq!(p.right.unwrap().name.text, "ys");
    let Body::Join(j) = p.body else {
        panic!("expected join");
    };
    assert_eq!(&join[j.condition.span], "a.id == b.id");
    assert_eq!(&join[j.condition_rows.0.span], "a");
    assert_eq!(&join[j.projection_rows.1.span], "y");
    assert_eq!(&join[j.fields[1].1.span.clone()], "y.v");
    let group = "transform test(xs: X) -> zs: Z effects [] ensures { true } {
        let prepared = xs.map(v => { id: v.id, units: 1 })
        return prepared.group(by: id, aggregates: { n: count(), total: sum(units) })
    }";
    let Body::Group {
        prepare: Some((name, map)),
        group: g,
    } = parse(group).unwrap().body
    else {
        panic!("expected map and group");
    };
    assert_eq!(name.text, "prepared");
    assert!(matches!(&map.fields[1].1.kind, Kind::Int(n) if n.text == "1"));
    assert_eq!(&group[g.aggregates[0].span.clone()], "count()");
    assert_eq!(&group[g.aggregates[1].span.clone()], "sum(units)");
}

#[test]
fn methods_leave_ordinary_names_available() {
    for name in [
        "group",
        "lookup_join",
        "count",
        "sum",
        "by",
        "aggregates",
        "count_where",
        "sum_where",
    ] {
        assert!(
            matches!(parse_value(&format!("s.{name}")).unwrap(), Kind::Member(_, field) if field.text == name)
        );
    }
    let agg = parse_value("xs.sum_where(x => x.id == s.id, y => y.units)").unwrap();
    assert!(
        matches!(agg, Kind::Aggregate { row, sum: Some((value_row, _)), .. }
        if row.text == "x" && value_row.text == "y")
    );
    for bad in [
        "01",
        "-1",
        "xs.count()",
        "xs.count_where(true)",
        "xs.count_where(x => true, y => y.units)",
        "xs.sum_where(x => true)",
        "xs.sum_where(x => true, x.units)",
    ] {
        assert!(parse_value(bad).is_err(), "{bad}");
    }
}

#[test]
fn reject_unsupported_operator_combinations_and_arities() {
    for (body, token) in [
        (
            "return xs.lookup_join(ys, (x) => x.id == y.id, (x,y) => {id: x.id})",
            ")",
        ),
        ("return xs.lookup_join(ys, (x,y) => x.id == y.id)", ")"),
        (
            "return xs.group(by: id, k, aggregates: { n: count() })",
            "k",
        ),
        (
            "return xs.group(by: id, aggregates: { n: count(id) })",
            "id",
        ),
        ("return xs.group(by: id, aggregates: { n: sum() })", ")"),
        ("return xs.group(by: id, aggregates: { n: sum(a,b) })", ","),
        ("return xs.group(by: id, aggregates: { n: avg(a) })", "avg"),
        (
            "let p = xs.map(v => {id: v.id}) return p.map(v => {id: v.id})",
            "map",
        ),
        (
            "let p = xs.filter(v => true) return p.group(by: id, aggregates: { n: count() })",
            "group",
        ),
    ] {
        let src =
            format!("transform test(xs: X) -> zs: Z effects [] ensures {{ true }} {{ {body} }}");
        assert_eq!(&src[parse(&src).unwrap_err().span], token, "{body}");
    }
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
        |n| format!("{}true{}", "xs.count_where(x => ".repeat(n), ")".repeat(n)),
        |n| {
            format!(
                "{}true{}",
                "xs.sum_where(x => true, y => ".repeat(n),
                ")".repeat(n)
            )
        },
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

//! 简写只有一种展开。对照已有源码和迁移原件，并单独检查原始位置。
use super::*;
use crate::surface::{Diagnostic, compile};

const HELLO: &str = include_str!("../../../examples/rax/hello.rax");
const SHORT: &str = include_str!("../../../examples/rax/hello-short.rax");
const ORDERS: &str = include_str!("../../../examples/rax/orders.rax");
const SHORT_ORDERS: &str = include_str!("../../../examples/rax/orders-short.rax");
const TIERS: &str = include_str!("../../../examples/rax/tiers.rax");

fn equivalent(full: &str, short: &str) {
    let a = compile(full).unwrap();
    let b = compile(short).unwrap();
    assert_ne!(a.source_digest(), b.source_digest());
    assert_eq!(
        a.document().canonical_bytes(),
        b.document().canonical_bytes()
    );
    assert_eq!(
        a.obligations().canonical_bytes(),
        b.obligations().canonical_bytes()
    );
    let id = a.document().document_id();
    for target in a.obligations().obligations() {
        assert!(a.locate(short, id, target.id()).is_err());
        let pos = b.locate(short, id, target.id()).unwrap();
        assert!(!short[pos.bytes].is_empty());
    }
}

#[test]
fn fewer_tokens_same_ir_and_obligations() {
    for (name, full, short) in [("hello", HELLO, SHORT), ("orders", ORDERS, SHORT_ORDERS)] {
        let before = lexer::lex(full).unwrap().len();
        let after = lexer::lex(short).unwrap().len();
        println!("{name} tokens {before} -> {after}");
        assert!(after < before);
        equivalent(full, short);
    }
}

#[test]
fn lookup_does_not_capture_users_or_hide_their_spans() {
    let source = SHORT_ORDERS
        .replace("o.", "found.")
        .replace("forall o ", "forall found ")
        .replace("(o =>", "(found =>");
    equivalent(ORDERS, &source);
    let parsed = parse(&source).unwrap();
    let checked = crate::surface::check::check(&parsed).unwrap();
    for (needle, index) in [
        ("found.order_id)", 0),
        ("must_find(found.", 0),
        ("found.subtotal_cents -", 1),
    ] {
        assert_eq!(checked.indices[&source.find(needle).unwrap()], index);
    }
    let compiled = compile(&source).unwrap();
    let target = compiled
        .obligations()
        .obligations()
        .iter()
        .find(|o| {
            matches!(o.subject(crate::surface::JSON).unwrap(),
            crate::obligations::ObligationSubject::Contract { path, .. } if !path.is_empty())
        })
        .unwrap();
    let loc = compiled
        .locate(&source, compiled.document().document_id(), target.id())
        .unwrap();
    assert_eq!(
        &source[loc.bytes],
        "found.subtotal_cents - found.discount_cents"
    );
}

#[test]
fn nested_lookup_and_two_projection_scopes_preserve_row_order() {
    let start = TIERS.find("match order_tiers.lookup").unwrap();
    let end = start + TIERS[start..].find('}').unwrap() + 1;
    let mut short = TIERS.to_owned();
    short.replace_range(
        start..end,
        "order_tiers.must_find(o.order_id).tier == c.tier",
    );
    let short = short.replace("order_id: o.order_id, tier: c.tier", "o.order_id, c.tier");
    equivalent(TIERS, &short);
    let c = compile(&short).unwrap();
    assert_eq!(
        c.document().canonical_bytes(),
        include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b02-correct.jcs")
    );
    assert_eq!(
        c.obligations().canonical_bytes(),
        include_bytes!(
            "../../../../../contracts/ir-derived-obligations-v0.2/sets/ax-b02-correct.jcs"
        )
    );
    // 换成一个同类型、来自右行的键仍须拒绝。
    let bad = short.replace("o.order_id, c.tier", "order_id: c.customer_id, c.tier");
    assert!(compile(&bad).unwrap_err().to_string().contains("主键"));
}

#[test]
fn method_name_is_contextual_and_lookups_never_create_defaults() {
    let full = HELLO.replace("message", "must_find");
    let short = SHORT.replace("message", "must_find");
    equivalent(&full, &short);
    let shifted = format!(
        "// 位置移动\r\n{}",
        SHORT.replace("must_find(", "must_find(\n    ")
    );
    equivalent(HELLO, &shifted);
    for (old, new, offending) in [
        ("must_find(s.id)", "must_find(s.bad)", "bad"),
        (".message ==", ".missing ==", "missing"),
        ("greetings.must_find", "seeds.must_find", "seeds"),
        ("must_find(s.id)", "must_find(true)", "true"),
        ("s.id, message:", "s.id, id: s.id, message:", "id"),
        ("s.id, message:", "t.id, message:", "t"),
        ("s.id, message:", "s.id + s.id, message:", "+"),
        ("s.id, message:", "s.bad, message:", "bad"),
        ("s.id, message:", "id, message:", ","),
    ] {
        let changed = SHORT.replacen(old, new, 1);
        assert_ne!(changed, SHORT);
        let err = compile(&changed).unwrap_err();
        let d = err.downcast_ref::<Diagnostic>().unwrap();
        assert_eq!(&changed[d.bytes.clone()], offending, "{new} -> {d}");
    }
    for expr in [
        "greetings.must_find(s.id)",
        "greetings.must_find(s.id).message",
        "greetings.must_find(s.id).message != s.id",
        "greetings.must_find(s.id).message == s.id == true",
        "greetings.must_find(s.id).message == s.id and true",
        "not greetings.must_find(s.id).message == s.id",
        "true and greetings.must_find(s.id).message == s.id",
        "s.id == greetings.must_find(s.id).message",
    ] {
        let bad = SHORT.replace(
            r#"greetings.must_find(s.id).message == "Hello World""#,
            expr,
        );
        assert!(parse(&bad).is_err(), "{expr}");
    }
    let bad = SHORT.replace(
        r#"message: "Hello World""#,
        "message: greetings.must_find(s.id).message",
    );
    assert!(parse(&bad).is_err());
    let enum_field =
        SHORT_ORDERS.replace("o.order_id, net_cents:", "OrderState.settled, net_cents:");
    assert!(parse(&enum_field).unwrap_err().message.contains("行变量"));
}

#[test]
fn expanded_depth_counts_the_match_and_its_comparison() {
    // forall + match + equality + literal, then the surrounding parentheses.
    for (needle, limit) in [(r#""Hello World""#, DEPTH - 4), ("s.id", DEPTH - 3)] {
        let nested = |n| format!("{}{}{}", "(".repeat(n), needle, ")".repeat(n));
        for source in [HELLO, SHORT] {
            let exact = source.replacen(needle, &nested(limit), 1);
            assert!(parse(&exact).is_ok());
            let over = source.replacen(needle, &nested(limit + 1), 1);
            assert_eq!(parse(&over).unwrap_err().message, TOO_DEEP);
        }
    }
}

#[test]
fn absence_is_a_complete_assertion_and_cannot_supply_a_row() {
    let key = "net_orders.must_miss(o.order_id)";
    let full = SHORT_ORDERS.replace(
        key,
        "match net_orders.lookup(o.order_id) { none => true, some(x) => false }",
    );
    equivalent(&full, SHORT_ORDERS);
    for bad in [
        "net_orders.must_miss()",
        "net_orders.must_miss(o.order_id, o.order_id)",
        "net_orders.must_miss(o.order_id).net_cents == o.subtotal_cents",
        "net_orders.must_miss(o.order_id) == true",
        "net_orders.must_miss(o.order_id) and true",
        "not net_orders.must_miss(o.order_id)",
    ] {
        assert!(parse(&SHORT_ORDERS.replace(key, bad)).is_err(), "{bad}");
    }
    for (old, new) in [
        (key, "net_orders.must_miss(o.state)"),
        (key, "kept.must_miss(o.order_id)"),
        ("o.discount_cents <= o.subtotal_cents", key),
    ] {
        let err = compile(&SHORT_ORDERS.replacen(old, new, 1)).unwrap_err();
        assert!(err.is::<Diagnostic>());
    }
    equivalent(
        &HELLO.replace("message", "must_miss"),
        &SHORT.replace("message", "must_miss"),
    );
}

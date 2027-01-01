use super::*;

pub(super) mod review;

const ORDERS: &str = include_str!("../../examples/rax/orders.rax");

fn code_line(source: &str, needle: &str) -> usize {
    source
        .lines()
        .position(|l| !l.trim_start().starts_with("//") && l.contains(needle))
        .unwrap()
        + 1
}

#[test]
fn names_types_and_branches() {
    let p = parser::parse(ORDERS).unwrap();
    let checked = check::check(&p).unwrap();
    assert_eq!(checked.indices[&ORDERS.find("n.net_cents").unwrap()], 0);
    assert_eq!(
        checked.indices[&ORDERS.find("o.subtotal_cents -").unwrap()],
        1
    );
    for (good, bad) in [
        ("forall o in orders", "forall o in kept"),
        ("none => false", "none => n.net_cents == o.discount_cents"),
        ("some(n) => n.", "some(o) => o."),
        ("o.order_id)", "o.state)"),
        ("OrderState.settled", "OrderState.paid"),
        ("o.discount_cents <=", "o.unknown <="),
        (
            "net_cents: o.subtotal_cents - o.discount_cents",
            "net_cents: o.order_id",
        ),
        (
            "o.discount_cents <= o.subtotal_cents",
            "o.order_id <= o.order_id",
        ),
        ("return kept", "return orders"),
        ("order_id: o.order_id,", ""),
        (
            "order_id: o.order_id,",
            "order_id: o.order_id, order_id: o.order_id,",
        ),
        ("pending, settled", "pending, pending"),
        ("key(order_id)", "key(missing)"),
        ("0..=100000", "2..=1"),
        ("capacity(100)", "capacity(0)"),
    ] {
        let source = ORDERS.replacen(good, bad, 1);
        assert_ne!(source, ORDERS);
        let prog = parser::parse(&source).unwrap();
        let err = check::check(&prog).err().unwrap_or_else(|| panic!("{bad}"));
        assert!(!source[err.span].is_empty());
    }
}

const ADD: &str = include_str!("../../examples/rax/orders-wrong-add.rax");
const DROP_ZERO: &str = include_str!("../../examples/rax/orders-wrong-drop-zero.rax");

#[test]
fn valid_mistakes_remain_well_typed() {
    for source in [ORDERS, ADD, DROP_ZERO] {
        let p = parser::parse(source).unwrap();
        let typed = check::check(&p).unwrap();
        assert_eq!(typed.tables.len(), 2);
        assert_eq!(typed.tables["Orders"].capacity, "100");
        assert_eq!(typed.tables["NetOrders"].key, "order_id");
    }
}

#[test]
fn source_diagnostics_use_original_character_position() {
    let source = format!(
        "// 文字\r\n{}",
        ORDERS.replace(
            "o.state == OrderState.settled",
            "o.缺失 == OrderState.settled"
        )
    );
    let e = Diagnostic::at(&source, parser::parse(&source).unwrap_err());
    assert_eq!((e.line, e.column), (code_line(&source, "o.缺失"), 14));
    assert_eq!(&source[e.bytes], "缺");
}

#[test]
fn orders_match_frozen_ir_and_complete_p2() {
    for (source, candidate) in [
        (ORDERS, "correct"),
        (ADD, "wrong-add"),
        (DROP_ZERO, "wrong-drop-zero"),
    ] {
        let result = compile(source).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let file = format!("ax-b01-{candidate}.jcs");
        let ir = std::fs::read(root.join("tests/fixtures/v0.2/migrated").join(&file)).unwrap();
        let p2 = std::fs::read(
            root.join("../../contracts/ir-derived-obligations/v0.2/sets")
                .join(file),
        )
        .unwrap();
        assert_eq!(
            std::str::from_utf8(result.document.canonical_bytes()).unwrap(),
            std::str::from_utf8(&ir).unwrap()
        );
        assert_eq!(result.obligations.obligations().len(), 13);
        assert_eq!(result.obligations.canonical_bytes(), p2);
        let mut numeric = Vec::new();
        for target in result.obligations.obligations() {
            let loc = result
                .locate(source, result.document.document_id(), target.id())
                .unwrap();
            let expr = &source[loc.bytes];
            assert!(!expr.is_empty());
            if target.kind() == crate::obligations::ObligationKind::NumericRange {
                numeric.push((loc.line, expr));
            }
        }
        numeric.sort();
        assert_eq!(numeric.len(), 2);
        assert_eq!(
            numeric[0],
            (
                code_line(source, "n.net_cents =="),
                "o.subtotal_cents - o.discount_cents"
            )
        );
        assert_eq!(numeric[1].0, code_line(source, "net_cents: o."));
        assert_eq!(
            numeric[1].1,
            if candidate == "wrong-add" {
                "o.subtotal_cents + o.discount_cents"
            } else {
                "o.subtotal_cents - o.discount_cents"
            }
        );
    }
}

#[test]
fn positions_belong_to_the_exact_source_and_candidate() {
    let base = compile(ORDERS).unwrap();
    let changed = compile(ADD).unwrap();
    let renamed = format!(
        "// 订单\n{}",
        ORDERS
            .replace("forall o in orders", "forall entry in orders")
            .replace("o.", "entry.")
            .replace("(o =>", "(entry =>")
    );
    let same = compile(&renamed).unwrap();
    assert_eq!(
        same.document.canonical_bytes(),
        base.document.canonical_bytes()
    );
    assert_eq!(same.obligations, base.obligations);
    assert_ne!(same.source_digest(), base.source_digest());
    let id = base.document.document_id();
    let target = base
        .obligations
        .obligations()
        .iter()
        .find(|o| o.kind() == crate::obligations::ObligationKind::ContractGuarantee)
        .unwrap()
        .id();
    let guarantee = ORDERS
        .lines()
        .position(|line| line.trim() == "forall o in orders {")
        .unwrap()
        + 1;
    assert_eq!(base.locate(ORDERS, id, target).unwrap().line, guarantee);
    assert_eq!(
        same.locate(&renamed, id, target).unwrap().line,
        guarantee + 1
    );
    assert!(base.locate(&renamed, id, target).is_err());
    assert!(
        base.locate(ORDERS, changed.document.document_id(), target)
            .is_err()
    );
    assert!(
        changed
            .locate(ADD, changed.document.document_id(), target)
            .is_err()
    );
    assert!(base.locate(ORDERS, id, &target[..16]).is_err());
    let comment = format!("// hello\n{ORDERS}");
    assert!(base.locate(&comment, id, target).is_err());
    assert_eq!(compile(&comment).unwrap().document.document_id(), id);
}

#[test]
fn changed_claims_and_changed_programs_are_distinct() {
    let baseline = compile(ORDERS).unwrap();
    let weak = compile(&ORDERS.replacen("none => false", "none => true", 1)).unwrap();
    let tightened = compile(&ORDERS.replace(
        "o.discount_cents <= o.subtotal_cents",
        "o.discount_cents == o.subtotal_cents",
    ))
    .unwrap();
    let addition = compile(ADD).unwrap();
    assert_ne!(baseline.document.document_id(), weak.document.document_id());
    assert_ne!(baseline.obligations, tightened.obligations);
    assert_ne!(weak.obligations, addition.obligations);
    let ne = DROP_ZERO.replace(
        "(o.state == OrderState.settled) and not (o.discount_cents == o.subtotal_cents)",
        "o.state == OrderState.settled && o.subtotal_cents != o.discount_cents",
    );
    assert_ne!(ne, DROP_ZERO);
    assert_eq!(
        compile(&ne).unwrap().obligations,
        compile(DROP_ZERO).unwrap().obligations
    );
}

#[test]
fn arithmetic_requires_an_explicit_destination_and_keys_require_projection() {
    for (old, new, why) in [
        (
            "o.discount_cents <= o.subtotal_cents",
            "o.discount_cents + o.subtotal_cents == o.subtotal_cents + o.discount_cents",
            "范围",
        ),
        (
            "net_cents: o.subtotal_cents - o.discount_cents",
            "net_cents: o.subtotal_cents + o.discount_cents - o.discount_cents",
            "范围",
        ),
        ("order_id: o.order_id", r#"order_id: "one""#, "主键"),
        (
            "o.state == OrderState.settled)",
            "o.subtotal_cents - o.discount_cents == o.subtotal_cents)",
            "范围",
        ),
    ] {
        let source = ORDERS.replace(old, new);
        let err = compile(&source).unwrap_err();
        assert!(
            err.downcast_ref::<Diagnostic>()
                .unwrap()
                .message
                .contains(why),
            "{err}"
        );
    }
    let reversed = ORDERS.replace(
        "n.net_cents == o.subtotal_cents - o.discount_cents",
        "o.subtotal_cents - o.discount_cents == n.net_cents",
    );
    assert_eq!(
        compile(ORDERS).unwrap().obligations,
        compile(&reversed).unwrap().obligations
    );
}

const TIERS: &str = include_str!("../../examples/rax/tiers.rax");
const USAGE: &str = include_str!("../../examples/rax/usage.rax");
const UNIT: &str = include_str!("../../examples/rax/usage-wrong-unit-sum.rax");

#[test]
fn relational_sources_require_typed_explicit_inputs_and_fields() {
    for (src, old, new, message) in [
        (
            TIERS,
            "lookup_join(customers,",
            "lookup_join(orders,",
            "端口",
        ),
        (
            TIERS,
            "o.customer_id == c.customer_id",
            "c.customer_id == o.customer_id",
            "连接条件",
        ),
        (
            TIERS,
            "o.customer_id == c.customer_id",
            "o.customer_id == c.tier",
            "类型",
        ),
        (
            TIERS,
            "o.customer_id == c.customer_id",
            "o.region == o.region",
            "连接条件",
        ),
        (
            TIERS,
            "order_id: o.order_id",
            "order_id: c.customer_id",
            "主键",
        ),
        (
            TIERS,
            "match customers.lookup",
            "match order_tiers.lookup",
            "端口",
        ),
        (TIERS, "r.tier == c.tier", "r.tier == o.tier", "字段"),
        (TIERS, "(o, c) => {", "(o, o) => {", "遮蔽"),
        (USAGE, "by: account_id", "by: event_id", "分组字段"),
        (USAGE, "sum(units)", "sum(event_id)", "整数"),
        (
            USAGE,
            "total_units: sum(units)",
            "event_count: sum(units)",
            "重复",
        ),
        (USAGE, "event_count: count(), ", "", "缺少"),
        (
            USAGE,
            "total_units: sum(units)",
            "total_units: count()",
            "范围",
        ),
        (USAGE, "u => u.units", "x => u.units", "行变量"),
        (USAGE, "u => u.units", "x => x.event_id", "整数"),
        (USAGE, "u => u.units", "g => g.units", "遮蔽"),
        (
            USAGE,
            "usage_events.sum_where",
            "account_usage.sum_where",
            "原输入",
        ),
        (USAGE, "g.total_units ==", "e.units ==", "命中输出"),
        (UNIT, "prepared.group", "usage_events.group", "前一步"),
        (UNIT, "units: 1", "units: 1001", "范围"),
        (
            UNIT,
            "units: 1",
            "units: 999999999999999999999999999999999",
            "32 位",
        ),
        (
            UNIT,
            "usage_events.count_where",
            "prepared.count_where",
            "原输入",
        ),
    ] {
        let changed = src.replacen(old, new, 1);
        assert_ne!(changed, src);
        let error = compile(&changed).unwrap_err();
        let diagnostic = error.downcast_ref::<Diagnostic>().unwrap();
        assert!(!changed[diagnostic.bytes.clone()].is_empty());
        assert!(diagnostic.message.contains(message), "{new} -> {error}");
    }
}

#[test]
fn independent_binders_and_aggregate_sorting_preserve_canonical_identity() {
    let aliases = TIERS.replace(
        "(o, c) => { order_id: o.order_id, tier: c.tier }",
        "(x, y) => { tier: y.tier, order_id: x.order_id }",
    );
    let reordered = USAGE.replace("u => u.units", "x => x.units").replace(
        "event_count: count(), total_units: sum(units)",
        "total_units: sum(units), event_count: count()",
    );
    for (src, other) in [(TIERS, aliases), (USAGE, reordered)] {
        let base = compile(src).unwrap();
        let changed = compile(&other).unwrap();
        assert_ne!(base.source_digest(), changed.source_digest());
        assert_eq!(base.obligations(), changed.obligations());
        for target in changed.obligations().obligations() {
            let id = changed.document().document_id();
            let loc = changed.locate(&other, id, target.id()).unwrap();
            assert!(changed.locate(src, id, target.id()).is_err());
            if let crate::obligations::ObligationSubject::Node { path, .. } =
                target.subject(JSON).unwrap()
                && path.first().is_some_and(|s| s == "aggregates")
            {
                assert_eq!(
                    &other[loc.bytes],
                    ["count()", "sum(units)"][path[1].parse::<usize>().unwrap()]
                );
            }
        }
    }
}

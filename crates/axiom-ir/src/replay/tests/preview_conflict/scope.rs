use super::*;

// 两行均查 K。提醒时刻均为 94，检票时刻分别要求 108 和 70。
const ROWS: &str = r#"{"trips":[
    {"id":"J","service":"K","depart":"117","gap":"9","lead":"23","buffer":"2"},
    {"id":"K","service":"K","depart":"101","gap":"31","lead":"7","buffer":"1"}]}"#;
const SECOND: &str = "t.depart - t.lead == s.warn";

#[test]
fn renamed_fields_and_wide_integers_use_the_normalized_clause() {
    // 两个发车时刻同时增加 10^20。换名后 alarm 排在 ticket 前，原文顺序不变。
    let rename = |s: &str| {
        s.replace("service", "route")
            .replace("depart", "start")
            .replace("gap", "offset")
            .replace("lead", "notice")
            .replace("gate", "ticket")
            .replace("warn", "alarm")
    };
    let src = rename(REPAIR).replace("0..=120", "0..=100000000000000000120");
    let rows = rename(ROWS)
        .replace("117", "100000000000000000117")
        .replace("101", "100000000000000000101");
    let p = compile(&src).unwrap();
    let world = p.input_world(rows.as_bytes()).unwrap();
    let mut cap = ReplayLimits {
        integer_digits: 21,
        ..limits()
    };
    let (r, report) = inspect(&p, &world, cap);
    assert_eq!(r.reason, Some("false"));
    assert_eq!(r.usage.integer_digits, 21);
    assert_eq!(report.total.integer_digits, 21);
    cap.integer_digits -= 1;
    let rejected = observed(&p, &world, cap);
    assert!(matches!(
        rejected,
        Err(ReplayError::ResourceLimit {
            resource: ReplayResource::IntegerDigits,
            ..
        })
    ));
    assert!(p.preview_base(&world, &generator(), cap, false).is_err());
    let Outcome::Pair([a, b]) = report.outcome else {
        panic!("应找到 ticket 的两条要求");
    };
    for (item, row, value) in [
        (a, "J", "100000000000000000108"),
        (b, "K", "100000000000000000070"),
    ] {
        assert_eq!(item.row, row);
        assert_eq!(item.key, "K");
        assert_eq!(item.field, "ticket");
        assert_eq!(item.clause, 1);
        assert_eq!(item.required, value);
    }
}

#[test]
fn a_false_guarantee_does_not_admit_unsupported_shapes() {
    // 全部命中且保证为假。筛选保留两行，主键查找另改实现使其确实失败。
    for (name, src) in [
        (
            "筛选后映射",
            REPAIR.replace(
                "return trips.map",
                "let kept = trips.filter(t => t.buffer <= t.depart)\n    return kept.map",
            ),
        ),
        ("混合等式", REPAIR.replace(SECOND, "s.warn == t.depart")),
        (
            "三式",
            REPAIR.replace(
                SECOND,
                &format!("{SECOND} and s.gate == t.depart - t.buffer"),
            ),
        ),
        (
            "换边后折为单式",
            REPAIR.replace(SECOND, "t.depart - t.gap == s.gate"),
        ),
        ("允许缺行", REPAIR.replace("none => false", "none => true")),
        (
            "本行主键",
            REPAIR
                .replace("lookup(t.service)", "lookup(t.id)")
                .replace("gate: t.depart - t.gap", "gate: t.depart - t.lead"),
        ),
    ] {
        let p = compile(&src).unwrap();
        let world = p.input_world(ROWS.as_bytes()).unwrap();
        let (r, report) = inspect(&p, &world, limits());
        assert_eq!(
            r.observation.outcome(),
            ReplayOutcome::TargetViolated,
            "{name}"
        );
        assert_eq!(r.reason, Some("false"), "{name}");
        assert!(matches!(report.outcome, Outcome::Unsupported), "{name}");
    }
}

#[test]
fn the_surface_rejects_even_an_unreferenced_sensitive_declaration() {
    let source = format!(
        "table Unused key(id) capacity(1) {{ id: public Text, note: sensitive Text }}\n{REPAIR}"
    );
    let error = compile(&source).unwrap_err();
    let diagnostic = error.downcast_ref::<crate::surface::Diagnostic>().unwrap();
    assert_eq!(&source[diagnostic.bytes.clone()], "sensitive");
    assert_eq!(diagnostic.message, "原型仅支持显式 public 字段");
}

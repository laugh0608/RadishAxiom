//! 只核对三个公开等级样例。读保证比较的值索引，不向连接器添加行配对记录。
//! 索引只在同一个 Engine 内有意义，不随观察保存，也不能跨重放比较。
use super::*;
use crate::{
    json,
    replay::{
        ReplayOutcome, ReplayWorldInput, check_target_replay, diagnose_target,
        flat::Json,
        tests::{generator, limits},
    },
    surface::compile,
};
use ReplayError::BindingMismatch;
use ReplayOutcome::{PreRejected, TargetNotViolated, TargetViolated};
use ReplayProfile::MapFilterJoinV0_2;

const CORRECT: &str = include_str!("../../../examples/rax/tiers.rax");
const REGION: &str = include_str!("../../../examples/rax/tiers-wrong-region-join.rax");
const CONSTANT: &str = include_str!("../../../examples/rax/tiers-wrong-constant-tier.rax");

#[derive(Debug, PartialEq, Eq)]
enum Projection {
    Customer(String),
    Literal,
}

#[derive(Debug, PartialEq, Eq)]
struct Comparison {
    order: String,
    reference: String,
    expected: String,
    projection: Projection,
    actual: String,
}

// 值相等不参与归属判断。也不依赖行顺序、记录分配顺序或输入槽位连续。
// 同一个槽位若被两行共享，必须拒绝归属。测试同时覆盖这种可能的实现变化。
fn owner(
    slots: impl Iterator<Item = (usize, usize)>,
    value: usize,
    b: &mut Budget,
) -> Result<Option<usize>> {
    let mut found = None;
    for (row, slot) in slots {
        b.step()?;
        b.charge(R::Comparisons, 1)?;
        if slot == value && found.replace(row).is_some() {
            return Err(BindingMismatch);
        }
    }
    Ok(found)
}

fn comparison_rows(e: &Engine<'_>, b: &mut Budget) -> Result<Vec<Comparison>> {
    b.stage = ReplayStage::Diagnosis;
    if !e.public_fields(b)? {
        return Err(BindingMismatch);
    }
    let orders = e.interfaces[&("input", "orders")];
    let customers = e.interfaces[&("input", "customers")];
    let output = e.interfaces[&("output", "order_tiers")];
    let join = e.node_definition(output);
    if text(join, "kind") != "lookup_join"
        || text(join, "left") != orders
        || text(join, "right") != customers
    {
        return Err(BindingMismatch);
    }
    let tier = array(get(join, "fields"))
        .iter()
        .find(|f| text(f, "name") == "tier")
        .ok_or(BindingMismatch)?;
    let expr = get(tier, "expression");
    let input = &e.computed[customers].rows;
    let customer =
        |value, b: &mut Budget| owner(input.iter().map(|&r| (r, e.field(r, "tier"))), value, b);
    let key = |row, name, b: &mut Budget| match &e.values[e.field(row, name)] {
        Val::Text(s) => b.text_copy(s),
        _ => Err(BindingMismatch),
    };
    let member = |value: usize, b: &mut Budget| match e.values[value] {
        Val::Enum(ty, i) => b.text_copy(&e.enums[ty].members[i]),
        _ => Err(BindingMismatch),
    };
    let mut result = Vec::new();
    e.visit_traced_rows(&e.computed[orders].rows, b, |body, row, event, b| {
        let Event::Equality(eq, l, r) = event else {
            return Err(BindingMismatch);
        };
        if row_lookup(body, "input") != Some(("customers", "customer_id"))
            || !ptr::eq(eq, get(get(body, "some"), "some"))
        {
            return Err(BindingMismatch);
        }
        // 契约内层 some 中 bound(0) 为输出，bound(1) 为契约查到的客户。
        // 连接投影中的 bound(1) 则是唯一命中的右行。两个作用域不能互换。
        let (a, c) = (get(eq, "left"), get(eq, "right"));
        let (actual, expected) =
            if bound_field(a, "0") == Some("tier") && bound_field(c, "1") == Some("tier") {
                (l, r)
            } else if bound_field(c, "0") == Some("tier") && bound_field(a, "1") == Some("tier") {
                (r, l)
            } else {
                return Err(BindingMismatch);
            };
        let reference = customer(expected, b)?.ok_or(BindingMismatch)?;
        let projection = match customer(actual, b)? {
            Some(r) if bound_field(expr, "1") == Some("tier") => {
                Projection::Customer(key(r, "customer_id", b)?)
            }
            None if text(expr, "op") == "literal_enum" => Projection::Literal,
            _ => return Err(BindingMismatch),
        };
        b.charge(R::ValueCells, 1)?;
        result.push(Comparison {
            order: key(row, "order_id", b)?,
            reference: key(reference, "customer_id", b)?,
            expected: member(expected, b)?,
            projection,
            actual: member(actual, b)?,
        });
        Ok(())
    })?;
    Ok(result)
}

struct Review {
    ordinary: DiagnosedReplay,
    rows: Vec<Comparison>,
    extra: ReplayUsage,
}

fn review(source: &str, rows: &str, budget: ReplayLimits) -> Result<Review> {
    if ![CORRECT, REGION, CONSTANT].contains(&source) {
        return Err(BindingMismatch);
    }
    let program = compile(source).unwrap();
    let target = program.guarantee()?;
    let world = program.input_world(rows.as_bytes()).unwrap();
    let input = ReplayInput {
        document: program.document(),
        obligations: program.obligations(),
        obligation_id: target.id(),
        world: ReplayWorldInput::Provided(&world),
        generator: &generator(),
    };
    let ordinary = diagnose_target(MapFilterJoinV0_2, input, limits())?;
    let checked = check_target_replay(
        ordinary.observation.canonical_bytes(),
        MapFilterJoinV0_2,
        input,
        limits(),
    )?;
    assert_eq!(ordinary.observation.usage(), checked.usage());
    // 程序失败时未执行保证比较。直接故障仍按原观察解释，不能给出成功行。
    if !matches!(
        (checked.outcome(), ordinary.reason),
        (TargetNotViolated, None) | (TargetViolated, Some("false"))
    ) {
        return Ok(Review {
            ordinary,
            rows: vec![],
            extra: ReplayUsage::default(),
        });
    }

    // 和原有表对照一样启用逐行事件。另跑一次，在释放 Engine 前逐字节比对结果正文。
    let ir = json::parse(input.document.canonical_bytes(), limits().ir_json).unwrap();
    let def = json::parse(target.canonical_definition(), limits().ir_json).unwrap();
    let mut b = Budget::new(limits());
    let (j, root) = Json::parse(&world, &mut b)?;
    let mut e = Engine::new(input.document, &ir, &def, target.kind(), &mut b)?;
    e.trace = Some(RowTrace::new(true));
    let (result, outcome) = e.run(&j, root, &mut b)?;
    assert_eq!(outcome, checked.outcome());
    let mut out = Json::new();
    let id = e.result_json(&result, &mut out, &mut b)?;
    let parts = out.tape(id, &mut b)?;
    assert_eq!(
        out.encode_tape(&parts, out.tape_length(&parts)?),
        checked.result_bytes()
    );
    assert!(e.context.is_empty());
    assert_eq!(
        e.computed[e.interfaces[&("output", "order_tiers")]].selected,
        e.computed[e.interfaces[&("input", "orders")]].rows
    );

    // 单列读取成本，不回填规范观察，不把第二次运行的成本算成零。
    let mut extra = Budget::new(budget);
    let rows = comparison_rows(&e, &mut extra)?;
    Ok(Review {
        ordinary,
        rows,
        extra: extra.usage,
    })
}

fn rows(c1: &str, c2: &str, tier: &str) -> String {
    format!(
        r#"{{"orders":[{{"order_id":"O1","customer_id":"C1","region":"north"}}],
      "customers":[{{"customer_id":"C1","region":"{c1}","tier":"gold"}},
                   {{"customer_id":"C2","region":"{c2}","tier":"{tier}"}}]}}"#
    )
}

fn expected(projection: Projection, actual: &str) -> Comparison {
    Comparison {
        order: "O1".into(),
        reference: "C1".into(),
        expected: "gold".into(),
        projection,
        actual: actual.into(),
    }
}

#[test]
fn same_order_five_worlds_and_three_projections() {
    use Projection::{Customer, Literal};
    for (name, world, matched, tier) in [
        ("零", rows("south", "south", "silver"), vec![], None),
        (
            "多",
            rows("north", "north", "silver"),
            vec!["C1", "C2"],
            None,
        ),
        (
            "唯一同一客户",
            rows("north", "south", "silver"),
            vec!["C1"],
            Some("gold"),
        ),
        (
            "唯一异客异值",
            rows("south", "north", "silver"),
            vec!["C2"],
            Some("silver"),
        ),
        (
            "唯一异客同值",
            rows("south", "north", "gold"),
            vec!["C2"],
            Some("gold"),
        ),
    ] {
        let correct = review(CORRECT, &world, limits()).unwrap();
        let region = review(REGION, &world, limits()).unwrap();
        let fixed = review(CONSTANT, &world, limits()).unwrap();
        assert_eq!(correct.rows, [expected(Customer("C1".into()), "gold")]);
        assert_eq!(correct.ordinary.observation.outcome(), TargetNotViolated);
        assert_eq!(fixed.rows, [expected(Literal, "silver")]);
        assert_eq!(fixed.ordinary.reason, Some("false"));
        let obs = &region.ordinary.observation;
        println!(
            "{name} · {:?} · {:?} · {:?}",
            obs.outcome(),
            region.ordinary.join_matches,
            region.rows
        );
        if let Some(value) = tier {
            assert_eq!(region.ordinary.join_matches, None);
            assert_eq!(region.rows, [expected(Customer(matched[0].into()), value)]);
            let control = if value == "gold" { &correct } else { &fixed };
            assert_eq!(obs.outcome(), control.ordinary.observation.outcome());
            // 普通结果与逐行问题相同。不同候选的完整观察、目标 ID 和绑定仍需分开。
            assert_eq!(
                obs.result_bytes(),
                control.ordinary.observation.result_bytes()
            );
            assert_ne!(
                obs.canonical_bytes(),
                control.ordinary.observation.canonical_bytes()
            );
            if value == "gold" {
                assert_eq!(region.ordinary.diagnosis, RowDiagnosis::NotApplicable);
            } else {
                let (RowDiagnosis::Explained(a), RowDiagnosis::Explained(b)) =
                    (&region.ordinary.diagnosis, &fixed.ordinary.diagnosis)
                else {
                    panic!("expected row mismatches")
                };
                assert_eq!(a.key, b.key);
                assert_eq!(a.issue, b.issue);
            }
        } else {
            assert_eq!(obs.outcome(), TargetViolated);
            assert_eq!(region.ordinary.reason, Some("program-fault"));
            assert_eq!(region.ordinary.join_matches, Some(matched.len()));
            assert!(region.rows.is_empty());
            let result = json::parse(obs.result_bytes(), limits().ir_json).unwrap();
            let cause = get(get(&result, "witness"), "cause");
            assert_eq!(text(&array(get(cause, "left_key"))[0], "value"), "O1");
            assert_eq!(
                array(get(cause, "right_keys"))
                    .iter()
                    .map(|k| text(&array(k)[0], "value"))
                    .collect::<Vec<_>>(),
                matched
            );
        }
    }
}

#[test]
fn equal_silver_values_do_not_make_a_literal_a_customer_field() {
    let silver = rows("south", "north", "silver").replace("gold", "silver");
    for (source, projection) in [
        (CORRECT, Projection::Customer("C1".into())),
        (REGION, Projection::Customer("C2".into())),
        (CONSTANT, Projection::Literal),
    ] {
        let same = review(source, &silver, limits()).unwrap();
        assert_eq!(same.ordinary.observation.outcome(), TargetNotViolated);
        assert_eq!(
            same.rows,
            [Comparison {
                expected: "silver".into(),
                ..expected(projection, "silver")
            }]
        );
    }
    // 只改变 C2，只有直接取 C2.tier 的输出随之改变。
    let changed = silver.replacen(r#""north","tier":"silver""#, r#""north","tier":"gold""#, 1);
    assert_ne!(silver, changed);
    for (source, tier) in [(CORRECT, "silver"), (REGION, "gold"), (CONSTANT, "silver")] {
        let variant = review(source, &changed, limits()).unwrap();
        assert_eq!(variant.rows[0].expected, "silver");
        assert_eq!(variant.rows[0].actual, tier);
    }
}

#[test]
fn no_partial_or_invented_ownership() {
    let mut b = Budget::new(limits());
    assert_eq!(
        owner([(1, 50), (2, 51)].into_iter(), 52, &mut b).unwrap(),
        None
    );
    assert!(matches!(
        owner([(1, 50), (2, 50)].into_iter(), 50, &mut b),
        Err(BindingMismatch)
    ));
    let empty = review(REGION, r#"{"orders":[],"customers":[]}"#, limits()).unwrap();
    assert_eq!(empty.ordinary.observation.outcome(), TargetNotViolated);
    assert!(empty.rows.is_empty());
    let missing = rows("south", "north", "gold").replacen("C1", "C3", 1);
    let pre = review(REGION, &missing, limits()).unwrap();
    assert_eq!(pre.ordinary.observation.outcome(), PreRejected);
    assert!(pre.rows.is_empty());
    // O1 有唯一匹配，O2 无匹配。全图失败，不能声称曾对 O1 检查保证。
    let mixed = rows("south", "north", "gold").replacen(
        "}]",
        r#"},{"order_id":"O2","customer_id":"C2","region":"east"}]"#,
        1,
    );
    let failed = review(REGION, &mixed, limits()).unwrap();
    assert_eq!(failed.ordinary.join_matches, Some(0));
    assert!(failed.rows.is_empty());
    let p = compile(REGION).unwrap();
    let d = crate::replay::tests::with_sensitive_declaration(p.document());
    let ir = json::parse(d.canonical_bytes(), limits().ir_json).unwrap();
    let target = p.guarantee().unwrap();
    let def = json::parse(target.canonical_definition(), limits().ir_json).unwrap();
    let engine = Engine::new(&d, &ir, &def, target.kind(), &mut b).unwrap();
    assert!(matches!(
        comparison_rows(&engine, &mut b),
        Err(BindingMismatch)
    ));
}

fn many(n: usize) -> String {
    // 两侧按主键排序，投影来源与契约引用恰好反序。全部值相同。
    let orders = (0..n)
        .map(|i| format!(r#"{{"order_id":"O{i:03}","customer_id":"C{i:03}","region":"R{i:03}"}}"#))
        .collect::<Vec<_>>();
    let customers = (0..n)
        .map(|i| {
            format!(
                r#"{{"customer_id":"C{i:03}","region":"R{:03}","tier":"gold"}}"#,
                n - 1 - i
            )
        })
        .collect::<Vec<_>>();
    format!(
        r#"{{"orders":[{}],"customers":[{}]}}"#,
        orders.join(","),
        customers.join(",")
    )
}

#[test]
fn projection_readback_cost_and_limits_are_separate() {
    for n in [1, 10, 100] {
        let input = many(n);
        let r = review(REGION, &input, limits()).unwrap();
        assert_eq!(r.ordinary.observation.outcome(), TargetNotViolated);
        assert_eq!(r.rows.len(), n);
        for (i, row) in r.rows.iter().enumerate() {
            assert_eq!(row.order, format!("O{i:03}"));
            assert_eq!(row.reference, format!("C{i:03}"));
            assert_eq!(
                row.projection,
                Projection::Customer(format!("C{:03}", n - 1 - i))
            );
        }
        println!(
            "{n} × {n} · 普通诊断 {:?} · 另计读取 {:?}",
            r.ordinary.usage, r.extra
        );
        assert_eq!(r.extra.comparisons, 2 * n * n);
    }
    let input = many(10);
    let baseline = review(REGION, &input, limits()).unwrap();
    let mut exact = limits();
    exact.comparisons = baseline.extra.comparisons;
    exact.evaluation_steps = baseline.extra.evaluation_steps;
    exact.value_cells = baseline.extra.value_cells;
    exact.text_bytes = baseline.extra.text_bytes;
    let same = review(REGION, &input, exact).unwrap();
    assert_eq!(same.rows, baseline.rows);
    assert_eq!(
        same.ordinary.observation.canonical_bytes(),
        baseline.ordinary.observation.canonical_bytes()
    );
    for resource in [
        R::Comparisons,
        R::EvaluationSteps,
        R::ValueCells,
        R::TextBytes,
    ] {
        let mut short = exact;
        match resource {
            R::Comparisons => short.comparisons -= 1,
            R::EvaluationSteps => short.evaluation_steps -= 1,
            R::ValueCells => short.value_cells -= 1,
            R::TextBytes => short.text_bytes -= 1,
            _ => unreachable!(),
        }
        assert!(
            matches!(review(REGION, &input, short), Err(ReplayError::ResourceLimit {
            stage: ReplayStage::Diagnosis, resource: r,
        }) if r == resource)
        );
    }
}

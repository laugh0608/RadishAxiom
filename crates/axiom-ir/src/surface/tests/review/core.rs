//! 同一入口核对三个程序。账户用量没有窗口、候选或复盘单政策。
use super::*;
use crate::{
    contracts::{ContractKind, FormulaRole},
    nodes::NodeKind,
    obligations::ObligationSubject,
};

const INPUT: &[u8] = include_bytes!("../../../../examples/rax/usage.json");
const SINGLE: &str = include_str!("../../../../examples/rax/usage-wrong-single-group.rax");

#[test]
fn declarations_and_all_obligations_reach_source() {
    use NodeKind::{Filter, Group, Input, Map};
    for (src, input, key, output, columns) in [
        (
            TALLY,
            "events",
            "eid",
            "summary",
            ["bucket", "calls", "normal"],
        ),
        (
            SELECT,
            "summary",
            "bucket",
            "review",
            ["bucket", "protected_count", "revisit"],
        ),
        (
            USAGE,
            "usage_events",
            "event_id",
            "account_usage",
            ["account_id", "event_count", "total_units"],
        ),
    ] {
        let program = compile(src).unwrap();
        let doc = program.document();
        let analysis = doc.components().analysis();
        let graph = analysis.graph();
        let order = graph.topological_order();
        let nodes = order.iter().map(|&i| &graph.nodes()[i]).collect::<Vec<_>>();
        let kinds = nodes.iter().map(|n| n.kind()).collect::<Vec<_>>();
        let grouped = src != SELECT;
        let expected: &[NodeKind] = if grouped {
            &[Input, Group]
        } else {
            &[Input, Filter, Map]
        };
        assert_eq!(kinds, expected);
        assert_eq!(nodes[0].input_port(), Some(input));
        let [port] = graph.outputs() else {
            panic!("expected one output")
        };
        assert_eq!(port.name, output);
        assert_eq!(Some(&port.node), order.last());
        for (node, primary) in [(nodes[0], key), (&graph.nodes()[port.node], columns[0])] {
            let table = graph
                .types()
                .table_types()
                .iter()
                .find(|t| t.id() == node.table_type())
                .unwrap()
                .definition();
            assert_eq!(table.primary_key, [primary]);
            assert_eq!(table.capacity.as_str(), "100");
        }
        let contracts = analysis.contracts();
        let count_role = |role| {
            contracts
                .iter()
                .filter(|c| c.kind() == &ContractKind::Formula { role })
                .count()
        };
        assert_eq!(count_role(FormulaRole::Assume), usize::from(!grouped));
        assert_eq!(count_role(FormulaRole::Guarantee), 1);

        check_obligations(&program, src, output, columns, grouped);
    }
}

fn check_obligations(
    program: &Compiled,
    src: &str,
    output: &str,
    columns: [&str; 3],
    grouped: bool,
) {
    use ObligationKind::*;
    let doc = program.document();
    let set = program.obligations();
    assert_eq!(set.ir_document_digest(), doc.document_id());
    assert_eq!(set.ir_artifact(), raw_digest(doc.canonical_bytes()));
    let steps = if grouped { 1 } else { 2 };
    let obligations = set.obligations();
    assert_eq!(obligations.len(), if grouped { 14 } else { 16 });
    for (kind, count) in [
        (IrStructure, 1),
        (EffectEmpty, 1),
        (Totality, steps),
        (KeyCardinality, steps),
        (RowCoverage, steps),
        (GroupConservation, usize::from(grouped)),
        (NumericRange, 4),
        (FieldOrigin, 3),
        (ContractGuarantee, 1),
    ] {
        assert_eq!(
            obligations.iter().filter(|o| o.kind() == kind).count(),
            count,
            "{output} {kind:?}"
        );
    }
    let mut fields = Vec::new();
    let mut implementation = Vec::new();
    let mut specification = Vec::new();
    for o in obligations {
        let location = program.locate(src, doc.document_id(), o.id()).unwrap();
        let expr = &src[location.bytes];
        assert!(!expr.is_empty());
        match (o.kind(), o.subject(JSON).unwrap()) {
            (FieldOrigin, ObligationSubject::Field { name, .. }) => fields.push(name),
            (NumericRange, ObligationSubject::Node { .. }) => implementation.push(expr),
            (NumericRange, ObligationSubject::Contract { .. }) => specification.push(expr),
            (GroupConservation, _) => assert_eq!(expr, columns[0]),
            (ContractGuarantee, _) => assert!(expr.starts_with("forall ")),
            _ => {}
        }
    }
    fields.sort();
    assert_eq!(fields, columns);
    implementation.sort();
    specification.sort();
    if grouped {
        let sum = if src == TALLY {
            "sum(ordinary)"
        } else {
            "sum(units)"
        };
        assert_eq!(implementation, ["count()", sum]);
        assert_eq!(specification.len(), 2);
        assert!(specification[0].contains(".count_where("));
        assert!(specification[1].contains(".sum_where("));
    } else {
        let differences = ["g.calls - g.normal", "g.normal - g.first"];
        assert_eq!(implementation, differences);
        assert_eq!(specification, differences);
    }
}

#[test]
fn usage_matches_frozen_ir_and_complete_p2() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for (src, variant) in [
        (USAGE, "correct"),
        (UNIT, "wrong-unit-sum"),
        (SINGLE, "wrong-single-group"),
    ] {
        let program = compile(src).unwrap();
        let name = format!("ax-b03-{variant}.jcs");
        let ir = std::fs::read(root.join("tests/fixtures/v0.2/migrated").join(&name)).unwrap();
        let p2 = std::fs::read(
            root.join("../../contracts/ir-derived-obligations/v0.2/sets")
                .join(name),
        )
        .unwrap();
        assert_eq!(program.document().canonical_bytes(), ir);
        assert_eq!(program.obligations().canonical_bytes(), p2);
    }
}

fn inspect(
    source: &str,
    input: &[u8],
    port: &str,
    check: impl FnOnce(&Shape<'_>, &[Row]),
) -> Check<()> {
    let program = compile(source).unwrap();
    let world = program.input_world(input).unwrap();
    let g = generator();
    let request = Request {
        program: &program,
        source,
        target: program.guarantee().unwrap().id(),
        world: &world,
        generator: &g,
        port,
        limits: LIMITS,
    };
    let output = request.run()?;
    check(output.shape(), output.rows(&request)?);
    Ok(())
}

fn usage_rows(
    key: &str,
    total: &str,
    max: &str,
    expected: &[(&str, &str, &str)],
    shape: &Shape<'_>,
    rows: &[Row],
) {
    assert_eq!(shape.table.primary_key, [key]);
    assert_eq!(shape.fields.len(), 3);
    for field in shape.fields {
        match &field.value_type {
            ValueType::Text => assert_eq!(field.name, key),
            ValueType::Int { lower, upper } => {
                assert_eq!(lower.as_str(), "0");
                assert_eq!(
                    upper.as_str(),
                    if field.name == total { max } else { "100" }
                );
            }
            _ => panic!("unexpected field type"),
        }
    }
    assert_eq!(rows.len(), expected.len());
    for (row, &(account, count, sum)) in rows.iter().zip(expected) {
        assert_eq!(row.len(), 3);
        assert!(matches!(row.get(key), Some(Cell::Text(s)) if s == account));
        for (field, value) in [("event_count", count), (total, sum)] {
            assert!(matches!(row.get(field), Some(Cell::Int(n)) if n.as_str() == value));
        }
    }
}

#[test]
fn account_totals_and_wrong_implementations() {
    inspect(USAGE, INPUT, "account_usage", |shape, rows| {
        usage_rows(
            "account_id",
            "total_units",
            "100000",
            &[("A1", "2", "10"), ("A2", "1", "3")],
            shape,
            rows,
        )
    })
    .unwrap();
    for source in [SINGLE, UNIT] {
        assert_eq!(
            inspect(source, INPUT, "account_usage", |_, _| panic!()),
            Err(Error::Outcome(ReplayOutcome::TargetViolated))
        );
    }
}

#[test]
fn zero_counts_and_bounds_follow_declarations() {
    let changed = USAGE
        .replace("account_id", "client")
        .replace("units", "samples")
        .replace("Int<0..=1000>", "Int<0..=2>")
        .replace("Int<0..=100000>", "Int<0..=200>");
    for (src, key, field, limit, max, sum) in [
        (USAGE, "account_id", "units", 1000, "100000", "2000"),
        (changed.as_str(), "client", "samples", 2, "200", "4"),
    ] {
        let events = |last| {
            format!(
                r#"{{"usage_events":[
            {{"event_id":"E1","{key}":"A","{field}":"0"}},
            {{"event_id":"E2","{key}":"A","{field}":"{limit}"}},
            {{"event_id":"E3","{key}":"A","{field}":"{last}"}}
        ]}}"#
            )
        };
        inspect(
            src,
            events(limit).as_bytes(),
            "account_usage",
            |shape, rows| {
                usage_rows(
                    key,
                    &format!("total_{field}"),
                    max,
                    &[("A", "3", sum)],
                    shape,
                    rows,
                )
            },
        )
        .unwrap();
        assert_eq!(
            inspect(
                src,
                events(limit + 1).as_bytes(),
                "account_usage",
                |_, _| panic!()
            ),
            Err(Error::Outcome(ReplayOutcome::InputRejected))
        );
    }
}

#[test]
fn capacity_and_flag_are_input_checks() {
    // 101 个相异主键，分组结果只需一行。拒绝发生在读入，不能归因于保证耗尽预算。
    let events = (0..101)
        .map(|i| Event {
            id: format!("E{i:03}"),
            bucket: "A".into(),
            ordinary: false,
        })
        .collect::<Vec<_>>();
    let invalid_flag = br#"{"events":[{"eid":"E000","bucket":"A","ordinary":"2"}]}"#;
    for rows in [project(&events), invalid_flag.to_vec()] {
        assert_eq!(
            inspect(TALLY, &rows, "summary", |_, _| panic!()),
            Err(Error::Outcome(ReplayOutcome::InputRejected))
        );
    }
}

#[test]
fn enum_output_is_not_deliverable_even_when_empty() {
    for input in [
        include_bytes!("../../../../examples/rax/tiers.json").as_slice(),
        br#"{"orders":[],"customers":[]}"#,
    ] {
        let program = compile(TIERS).unwrap();
        let world = program.input_world(input).unwrap();
        let (replay, _) = program.preview(&world, &generator(), LIMITS).unwrap();
        assert_eq!(
            replay.observation.outcome(),
            ReplayOutcome::TargetNotViolated
        );
        assert_eq!(
            inspect(TIERS, input, "order_tiers", |_, _| panic!()),
            Err(Error::Replay(ReplayError::BindingMismatch))
        );
    }
}

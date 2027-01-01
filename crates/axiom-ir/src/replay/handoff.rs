//! 本机交接只读当前引擎，不保留 arena 引用、不生成展示文本或新的规范观察。
use super::{
    Budget, DiagnosedReplay, ReplayError, ReplayInput, ReplayLimits, ReplayOutcome, ReplayProfile,
    ReplayResource as R, Result, Trace, arithmetic,
    engine::{Engine, Val},
    preview,
};
use crate::{declarations::ValueType, integer::Integer, obligations::ObligationKind};
use std::{cmp::Ordering, collections::BTreeMap};

#[derive(PartialEq, Eq)]
pub(crate) enum Cell {
    Text(String),
    Int(Integer),
}

pub(crate) type Row = BTreeMap<String, Cell>;

pub(crate) struct Report {
    pub replay: DiagnosedReplay,
    pub rows: Result<Option<Vec<Row>>>,
}

pub(crate) fn evaluate(
    profile: ReplayProfile,
    input: ReplayInput<'_>,
    port: Option<&str>,
    limits: ReplayLimits,
    precheck: usize,
) -> Result<Report> {
    if !input
        .obligations
        .obligations()
        .iter()
        .any(|o| o.id() == input.obligation_id && o.kind() == ObligationKind::ContractGuarantee)
    {
        return Err(ReplayError::BindingMismatch);
    }
    let mut rows = Err(ReplayError::Internal("missing capture"));
    let replay = super::run(
        profile,
        input,
        limits,
        Trace::Handoff {
            port,
            precheck,
            output: &mut rows,
        },
    )?;
    if let Ok(table) = &rows
        && table.is_some()
            != (port.is_some() && replay.observation.outcome() == ReplayOutcome::TargetNotViolated)
    {
        return Err(ReplayError::Internal("inconsistent table outcome"));
    }
    Ok(Report { replay, rows })
}

fn cell(value: &Val<'_>, ty: &ValueType, b: &mut Budget) -> Result<Cell> {
    b.step()?;
    match (value, ty) {
        (Val::Text(s), ValueType::Text) => {
            b.charge(R::OutputBytes, s.len())?;
            Ok(Cell::Text(b.text_copy(s)?))
        }
        (Val::Int(i), ValueType::Int { lower, upper }) => {
            if arithmetic::compare(i, lower, b)?.is_lt()
                || arithmetic::compare(i, upper, b)?.is_gt()
            {
                return Err(ReplayError::BindingMismatch);
            }
            b.charge(R::OutputBytes, i.as_str().len())?;
            Ok(Cell::Int(arithmetic::parse(i.as_str(), b)?))
        }
        _ => Err(ReplayError::BindingMismatch),
    }
}

pub(super) fn capture(engine: &Engine<'_>, port: &str, b: &mut Budget) -> Result<Vec<Row>> {
    for record in engine.records.values() {
        b.charge(R::TypeItems, record.fields.len())?;
    }
    b.charge(R::TypeItems, engine.interfaces.len())?;
    let (name, output) = preview::public_output(engine)?;
    let preview::Output {
        table,
        fields,
        rows,
    } = output;
    if name != port
        || fields
            .iter()
            .any(|f| !matches!(f.value_type, ValueType::Text | ValueType::Int { .. }))
    {
        return Err(ReplayError::BindingMismatch);
    }
    b.charge(R::Rows, rows.len())?;
    b.charge(R::ValueCells, rows.len())?;
    let count = arithmetic::parse(&rows.len().to_string(), b)?;
    if arithmetic::compare(&count, &table.capacity, b)?.is_gt() {
        return Err(ReplayError::BindingMismatch);
    }

    let mut result = Vec::with_capacity(rows.len());
    for (index, &id) in rows.iter().enumerate() {
        b.step()?;
        let Val::Record(record, values) = &engine.values[id] else {
            return Err(ReplayError::BindingMismatch);
        };
        if *record != table.record_type
            || values.len() != fields.len()
            || (index > 0 && engine.row_cmp(rows[index - 1], id, table, b)? != Ordering::Less)
        {
            return Err(ReplayError::BindingMismatch);
        }
        b.charge(R::ValueCells, fields.len())?;
        let mut row = Row::new();
        for (field, &value) in fields.iter().zip(values) {
            b.charge(R::OutputBytes, field.name.len())?;
            let name = b.text_copy(&field.name)?;
            let value = cell(&engine.values[value], &field.value_type, b)?;
            if row.insert(name, value).is_some() {
                return Err(ReplayError::BindingMismatch);
            }
        }
        result.push(row);
    }
    Ok(result)
}

#[test]
fn only_one_ready_valid_output() {
    use super::{engine::Table, tests::limits};
    use crate::{json, surface};
    use std::sync::Arc;
    let p = surface::compile(include_str!("../../examples/rax/review/tally.rax")).unwrap();
    let mut b = Budget::new(limits());
    let ir = json::parse(p.document().canonical_bytes(), b.limits.ir_json).unwrap();
    let target = p.guarantee().unwrap();
    let definition = json::parse(target.canonical_definition(), b.limits.ir_json).unwrap();
    let mut engine = Engine::new(p.document(), &ir, &definition, target.kind(), &mut b).unwrap();
    let node = engine.interfaces[&("output", "summary")];
    assert!(capture(&engine, "summary", &mut b).is_err());
    for (ok, ready) in [(true, false), (false, true), (true, true)] {
        engine.computed.insert(
            node,
            Table {
                ready,
                ok,
                rows: Arc::default(),
                selected: Arc::default(),
                cause: None,
            },
        );
        assert_eq!(capture(&engine, "summary", &mut b).is_ok(), ok && ready);
    }
    assert!(capture(&engine, "unrelated", &mut b).is_err());
    let mut unused = (*engine.records.values().next().unwrap()).clone();
    unused.fields[0].label = crate::declarations::Label::Sensitive;
    engine.records.insert("unused", &unused);
    assert!(capture(&engine, "summary", &mut b).is_err());
    engine.records.remove("unused");
    assert!(capture(&engine, "summary", &mut b).unwrap().is_empty());
    engine.interfaces.insert(("output", "second"), node);
    assert!(capture(&engine, "summary", &mut b).is_err());
    engine.interfaces.retain(|(kind, _), _| *kind != "output");
    assert!(capture(&engine, "summary", &mut b).is_err());
}

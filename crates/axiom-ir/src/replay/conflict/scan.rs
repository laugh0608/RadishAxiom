//! 只读本次引擎的原输入。按规范合取顺序核对两个直接减法的要求。
//! 不读候选的实际输出值，不回放未执行分支，不把假设命中作为执行事实。
use super::{Binding, Demand, Engine, Outcome};
use crate::{
    declarations::ValueType,
    integer::Integer,
    json::Value,
    obligations::ObligationKind,
    replay::{
        Budget, ReplayError, ReplayResource as R, Result, arithmetic, array,
        diagnosis::{boolean, bound_field, row_lookup},
        engine::Val,
        get, text,
    },
};
use std::cmp::Ordering;

struct Term<'a> {
    field: &'a str,
    operands: [&'a str; 2],
    range: &'a Value,
}

fn term(eq: &Value) -> Option<Term<'_>> {
    if text(eq, "op") != "eq" {
        return None;
    }
    let (l, r) = (get(eq, "left"), get(eq, "right"));
    let (field, sub) = match (bound_field(l, "0"), bound_field(r, "0")) {
        (Some(name), None) => (name, r),
        (None, Some(name)) => (name, l),
        _ => return None,
    };
    if text(sub, "op") != "int_sub" {
        return None;
    }
    Some(Term {
        field,
        operands: [
            bound_field(get(sub, "left"), "1")?,
            bound_field(get(sub, "right"), "1")?,
        ],
        range: get(sub, "result_type"),
    })
}

struct Shape<'a> {
    input: &'a str,
    pk: &'a str,
    query: &'a str,
    terms: [Term<'a>; 2],
}

// P1 已检查 lookup 键、等式两侧类型和 map 的主键投影。这里再限端口和来源。
fn shape<'a>(e: &Engine<'a>, root: &'a Value) -> Option<Shape<'a>> {
    if e.interfaces.len() != 2 || text(root, "op") != "forall_rows" {
        return None;
    }
    let table = get(root, "table");
    let body = get(root, "body");
    let (output, query) = row_lookup(body, "output")?;
    if text(table, "kind") != "input" || !boolean(get(body, "none"), false) {
        return None;
    }
    let input = e.interfaces[&("input", text(table, "name"))];
    let out = e.interfaces[&("output", output)];
    let node = e.node_definition(out);
    let [pk] = e.table_type(input).primary_key.as_slice() else {
        return None;
    };
    if text(node, "kind") != "map"
        || text(node, "source") != input
        || e.table_type(out).primary_key != [pk.as_str()]
        || query == pk
    {
        return None;
    }
    let some = get(body, "some");
    if text(some, "op") != "and" {
        return None;
    }
    let [a, b] = array(get(some, "values")) else {
        return None;
    };
    Some(Shape {
        input,
        pk,
        query,
        terms: [term(a)?, term(b)?],
    })
}

struct Pending {
    row: usize,
    key: usize,
    clause: usize,
    args: [usize; 2],
    required: Integer,
}

fn number<'a>(e: &'a Engine<'_>, id: usize) -> Result<&'a Integer> {
    match &e.values[id] {
        Val::Int(n) => Ok(n),
        _ => Err(ReplayError::Internal("expected input integer")),
    }
}

impl Pending {
    fn export(&self, e: &Engine<'_>, terms: &[Term<'_>; 2], b: &mut Budget) -> Result<Box<Demand>> {
        // 只在全表核对完成后复制所选两方。规范路径不依赖源码左右次序。
        let path = super::CLAUSES[self.clause];
        let term = &terms[self.clause];
        let (Val::Text(row), Val::Text(key)) = (&e.values[self.row], &e.values[self.key]) else {
            return Err(ReplayError::Internal("expected text keys"));
        };
        b.step()?;
        b.charge(R::ValueCells, 1)?;
        b.charge(R::PathBytes, path.len())?;
        let operand = |i: usize, b: &mut Budget| -> Result<_> {
            Ok((
                b.copy(term.operands[i])?,
                b.copy(number(e, self.args[i])?.as_str())?,
            ))
        };
        Ok(Box::new(Demand {
            row: b.text_copy(row)?,
            key: b.text_copy(key)?,
            clause: self.clause,
            field: b.copy(term.field)?,
            operands: [operand(0, b)?, operand(1, b)?],
            required: b.copy(self.required.as_str())?,
            path: b.copy(path)?,
        }))
    }
}

fn scan(e: &Engine<'_>, s: &Shape<'_>, b: &mut Budget) -> Result<Outcome> {
    let fields = &e.records[e.table_type(s.input).record_type.as_str()].fields;
    // 每个静态字段只解析一次，内层直接借用已通过校验的行索引。
    let slot = |name: &str, b: &mut Budget| -> Result<usize> {
        b.charge(R::EvaluationSteps, fields.len())?;
        fields
            .iter()
            .position(|f| f.name == name)
            .ok_or(ReplayError::Internal("P1 field"))
    };
    let pk = slot(s.pk, b)?;
    let query = slot(s.query, b)?;
    if !matches!(fields[pk].value_type, ValueType::Text)
        || !matches!(fields[query].value_type, ValueType::Text)
    {
        return Ok(Outcome::Unsupported);
    }
    let prepare = |term: &Term<'_>, b: &mut Budget| -> Result<_> {
        let [x, y] = term.operands;
        Ok((
            [slot(x, b)?, slot(y, b)?],
            arithmetic::parse(text(term.range, "lower"), b)?,
            arithmetic::parse(text(term.range, "upper"), b)?,
        ))
    };
    let ready = [prepare(&s.terms[0], b)?, prepare(&s.terms[1], b)?];
    b.step()?;
    let shared = s.terms[0].field == s.terms[1].field;
    let mut first = Vec::<Pending>::new();
    let mut pair = None;
    for &index in e.computed[s.input].rows.iter() {
        b.step()?;
        let Val::Record(_, ids) = &e.values[index] else {
            return Err(ReplayError::Internal("P1 input row"));
        };
        for (clause, &([x, y], ref lo, ref hi)) in ready.iter().enumerate() {
            b.step()?;
            let args = [ids[x], ids[y]];
            let n = arithmetic::calculate(number(e, args[0])?, number(e, args[1])?, true, b)?;
            if arithmetic::compare(&n, lo, b)? == Ordering::Less
                || arithmetic::compare(&n, hi, b)? == Ordering::Greater
            {
                return Ok(Outcome::OutOfRange);
            }
            // 首对已确定后仍检查剩余减法。缺行时不借用 some 的实际求值结果。
            if pair.is_some() {
                continue;
            }
            let current = Pending {
                row: ids[pk],
                key: ids[query],
                clause,
                args,
                required: n,
            };
            let mut seen = None;
            for (i, old) in first.iter().enumerate() {
                b.step()?;
                if (!shared && old.clause != clause)
                    || e.scalar_cmp(old.key, current.key, b)? != Ordering::Equal
                {
                    continue;
                }
                seen = Some(i);
                break;
            }
            if let Some(i) = seen {
                b.charge(R::Comparisons, 1)?;
                if arithmetic::compare(&first[i].required, &current.required, b)? != Ordering::Equal
                {
                    b.charge(R::ValueCells, 1)?;
                    pair = Some((i, current));
                }
            } else {
                b.charge(R::ValueCells, 1)?;
                first.push(current);
            }
        }
    }
    let Some((i, second)) = pair else {
        return Ok(Outcome::NoConflict);
    };
    Ok(Outcome::Pair([
        first[i].export(e, &s.terms, b)?,
        second.export(e, &s.terms, b)?,
    ]))
}

pub(super) fn review(
    e: &Engine<'_>,
    source: &str,
    target: &str,
    observation: &str,
    b: &mut Budget,
) -> Result<(Outcome, Option<Binding>)> {
    if e.kind != ObligationKind::ContractGuarantee {
        return Ok((Outcome::NotApplicable, None));
    }
    if !e.public_fields(b)? {
        return Ok((Outcome::NonPublic, None));
    }
    let mut formula = None;
    for c in array(get(e.ir, "contracts")) {
        b.step()?;
        if text(c, "id") == e.target_anchor {
            formula = Some(get(get(c, "definition"), "expression"));
            break;
        }
    }
    // 固定上界的一次结构识别。只接受两条直接式，不递归搜索匹配子树。
    b.step()?;
    let Some(s) = shape(e, formula.ok_or(ReplayError::BindingMismatch)?) else {
        return Ok((Outcome::Unsupported, None));
    };
    let outcome = scan(e, &s, b)?;
    let binding = if matches!(outcome, Outcome::Pair(_)) {
        Some(Binding {
            source: b.copy(source)?,
            observation: b.copy(observation)?,
            target: b.copy(target)?,
            contract: b.copy(e.target_anchor)?,
            query: b.copy(s.query)?,
        })
    } else {
        None
    };
    Ok((outcome, binding))
}

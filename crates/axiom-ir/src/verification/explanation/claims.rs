//! 只识别已检查 IR 的有限形状，不求值，不按样例名称、摘要或字段名补全条件。
use super::*;
use crate::replay::diagnosis::{KeyLookup, boolean, bound_field, output_key_lookup, row_lookup};

fn fields<'a>(v: &'a Value, index: &str) -> Option<(&'a str, &'a str)> {
    Some((
        bound_field(get(v, "left"), index)?,
        bound_field(get(v, "right"), index)?,
    ))
}

fn enum_test(v: &Value) -> Option<(&str, &str)> {
    if text(v, "op") != "eq" {
        return None;
    }
    let (a, b) = (get(v, "left"), get(v, "right"));
    for (literal, field) in [(a, b), (b, a)] {
        if text(literal, "op") == "literal_enum" {
            return Some((bound_field(field, "0")?, text(literal, "member")));
        }
    }
    None
}

pub(super) enum Limit<'a> {
    Above(&'a str),
    AtMost(&'a str),
}

pub(super) fn integer_bound(v: &Value) -> Option<(&str, Limit<'_>)> {
    let op = text(v, "op");
    if !matches!(op, "gt" | "le") {
        return None;
    }
    let value = get(v, "right");
    if text(value, "op") != "literal_int" {
        return None;
    }
    let literal = text(value, "value");
    let bound = if op == "gt" {
        Limit::Above(literal)
    } else {
        Limit::AtMost(literal)
    };
    Some((bound_field(get(v, "left"), "0")?, bound))
}

fn positive(v: &Value) -> Option<&str> {
    match integer_bound(v)? {
        (field, Limit::Above("0")) => Some(field),
        _ => None,
    }
}

fn enum_and_other(v: &Value) -> Option<((&str, &str), &Value)> {
    if text(v, "op") != "and" {
        return None;
    }
    let [a, b] = array(get(v, "values")) else {
        return None;
    };
    enum_test(a)
        .map(|test| (test, b))
        .or_else(|| enum_test(b).map(|test| (test, a)))
}

/// 按输入条件查单键，可在查到后要求字段相等。else 为真，未要求出现也不禁止出现。
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct Presence<'a> {
    input: &'a str,
    output: &'a str,
    key: &'a str,
    test: (&'a str, &'a str),
    positive: Option<&'a str>,
    /// (输入字段, 输出字段)，不依赖 eq 规范化后的左右顺序。
    equality: Option<(&'a str, &'a str)>,
}

impl Presence<'_> {
    pub(super) fn adds_positive_guard(&self, original: &Self) -> bool {
        self.positive.is_some()
            && original.positive.is_none()
            && Self {
                positive: None,
                ..*self
            } == *original
    }

    pub(super) fn adds_equality(&self, original: &Self) -> bool {
        self.equality.is_some()
            && original.equality.is_none()
            && Self {
                equality: None,
                ..*self
            } == *original
    }

    pub(super) fn matches(&self, req: &FieldPreservationRequirement<'_>) -> bool {
        self.input == req.input
            && self.output == req.output
            && self.key == req.key
            && self.test == (req.condition_field, req.condition_member)
            && self.positive.is_none()
            && self.equality == Some((req.field, req.field))
    }

    fn write(&self, out: &mut Report) -> fmt::Result {
        let (field, member) = self.test;
        write!(
            out,
            "保证 expression/body/condition · 输入 {:?} 中 {field:?} = {member:?}",
            self.input
        )?;
        if let Some(name) = self.positive {
            write!(out, " 且 {name:?} > 0")?;
        }
        write!(
            out,
            " 时，输出 {:?} 必须存在对应 {:?} 的行（then/subject 查键，then/none 为假）。",
            self.output, self.key
        )?;
        if let Some((input, output)) = self.equality {
            write!(out, "then/some 要求输出 {output:?} 等于输入 {input:?}。")?;
        } else {
            write!(out, "then/some 为真，查到键后不再检查字段值。")?;
        }
        writeln!(out, "其他情况不要求出现，也不禁止出现（else 为真）。")
    }
}

pub(super) fn input_rows(d: &Value) -> Option<(&str, &Value)> {
    let root = get(d, "expression");
    if text(root, "op") != "forall_rows" || text(get(root, "table"), "kind") != "input" {
        return None;
    }
    Some((text(get(root, "table"), "name"), get(root, "body")))
}

pub(super) fn output_lookup(d: &Value) -> Option<KeyLookup<'_>> {
    if text(d, "kind") != "formula" || text(d, "role") != "guarantee" {
        return None;
    }
    output_key_lookup(get(d, "expression"))
}

pub(super) fn presence(d: &Value) -> Option<Presence<'_>> {
    if text(d, "kind") != "formula" || text(d, "role") != "guarantee" {
        return None;
    }
    let (input, body) = input_rows(d)?;
    if text(body, "op") != "if" || !boolean(get(body, "else"), true) {
        return None;
    }
    let yes = get(body, "then");
    let (output, key) = row_lookup(yes, "output")?;
    if !boolean(get(yes, "none"), false) {
        return None;
    }
    let some = get(yes, "some");
    let equality = if boolean(some, true) {
        None
    } else if text(some, "op") == "eq" {
        let (l, r) = (get(some, "left"), get(some, "right"));
        Some(
            bound_field(l, "1")
                .zip(bound_field(r, "0"))
                .or_else(|| bound_field(r, "1").zip(bound_field(l, "0")))?,
        )
    } else {
        return None;
    };
    let condition = get(body, "condition");
    let (test, positive) = if let Some(test) = enum_test(condition) {
        (test, None)
    } else {
        let (test, other) = enum_and_other(condition)?;
        (test, Some(positive(other)?))
    };
    Some(Presence {
        input,
        output,
        key,
        test,
        positive,
        equality,
    })
}

/// 条件和差值只引用输入行。相同输入上，改变输出不能改变分支或期望值。
pub(super) struct Difference<'a> {
    pub(super) input: &'a str,
    pub(super) output: &'a str,
    pub(super) key: &'a str,
    test: (&'a str, &'a str),
    pub(super) result: &'a str,
    pub(super) operands: (&'a str, &'a str),
}

impl<'a> Difference<'a> {
    pub(super) fn lookup(&self) -> KeyLookup<'a> {
        KeyLookup {
            input: self.input,
            output: self.output,
            key: self.key,
        }
    }
}

pub(super) fn difference(d: &Value) -> Option<Difference<'_>> {
    let (input, body) = input_rows(d)?;
    if text(body, "op") != "if" {
        return None;
    }
    let test = enum_test(get(body, "condition"))?;
    let yes = get(body, "then");
    let no = get(body, "else");
    let (output, key) = row_lookup(yes, "output")?;
    if row_lookup(no, "output")? != (output, key)
        || !boolean(get(yes, "none"), false)
        || !boolean(get(no, "none"), true)
        || !boolean(get(no, "some"), false)
    {
        return None;
    }
    let eq = get(yes, "some");
    if text(eq, "op") != "eq" {
        return None;
    }
    let sub = get(eq, "right");
    if text(sub, "op") != "int_sub" {
        return None;
    }
    Some(Difference {
        input,
        output,
        key,
        test,
        result: bound_field(get(eq, "left"), "0")?,
        operands: fields(sub, "1")?,
    })
}

pub(super) fn formula(d: &Value, out: &mut Report) -> Option<fmt::Result> {
    if let Some(KeyLookup { input, output, key }) = output_lookup(d) {
        return Some(writeln!(
            out,
            "保证 expression/body · 逐行读取输出 {output:?}，用字段 {key:?} 在输入 {input:?} 中按主键查找（subject）。必须查到对应行（some 为真，none 为假），不比较其他字段。"
        ));
    }
    let (input, body) = input_rows(d)?;
    if text(d, "role") == "assume"
        && let Some((field, bound)) = integer_bound(body)
    {
        let (op, value) = match bound {
            Limit::Above(v) => (">", v),
            Limit::AtMost(v) => ("<=", v),
        };
        return Some(writeln!(
            out,
            "前提 expression/body · 输入 {input:?} 每行 {field:?} {op} {value}。"
        ));
    }
    match (text(d, "role"), text(body, "op")) {
        ("assume", "le") => {
            let (x, y) = fields(body, "0")?;
            Some(writeln!(
                out,
                "前提 expression/body · 输入 {input:?} 每行 {x:?} <= {y:?}，允许相等。"
            ))
        }
        ("guarantee", "if") => {
            if let Some(rule) = presence(d) {
                return Some(rule.write(out));
            }
            let Difference {
                input,
                output,
                key,
                test: (field, member),
                result: net,
                operands: (x, y),
            } = difference(d)?;
            Some(writeln!(
                out,
                "保证 expression/body · 对 {input:?} 每行，用 {key:?} 在 {output:?} 查找（then/subject 与 else/subject）。\n  condition 为 {field:?} = {member:?} 时，必须有行（then/none 为假），且 then/some 要求 {net:?} = {x:?} - {y:?}，即使结果为零也要保留。\n  其余行必须缺席（else/none 为真，else/some 为假）。这条保证只检查上述输入行的查找结果，不遍历输出表。"
            ))
        }
        _ => None,
    }
}

pub(super) fn predicate(v: &Value, out: &mut Report) -> Option<fmt::Result> {
    if boolean(v, true) {
        return Some(writeln!(out, "条件恒为真，保留全部输入行。"));
    }
    if let Some((field, member)) = enum_test(v) {
        return Some(writeln!(out, "只保留 {field:?} = {member:?} 的行。"));
    }
    let ((field, member), other) = enum_and_other(v)?;
    if let Some(name) = positive(other) {
        return Some(writeln!(
            out,
            "只保留 {field:?} = {member:?} 且 {name:?} > 0 的行。"
        ));
    }
    if text(other, "op") != "not" || text(get(other, "value"), "op") != "eq" {
        return None;
    }
    let (x, y) = fields(get(other, "value"), "0")?;
    Some(writeln!(
        out,
        "要求 {field:?} = {member:?}，并额外排除 {x:?} = {y:?} 的行。被排除的键不属于该筛选的 row-coverage 期望键。"
    ))
}

pub(super) fn arithmetic(v: &Value) -> Option<(&str, &'static str, &str)> {
    match text(v, "op") {
        "int_add" => {
            let [a, b] = array(get(v, "values")) else {
                return None;
            };
            Some((bound_field(a, "0")?, "+", bound_field(b, "0")?))
        }
        "int_sub" => {
            let (a, b) = fields(v, "0")?;
            Some((a, "-", b))
        }
        _ => None,
    }
}

fn mapping(v: &Value, out: &mut Report) -> Option<fmt::Result> {
    match text(v, "op") {
        "field" => Some(writeln!(out, "{:?}", bound_field(v, "0")?)),
        "literal_int" => Some(writeln!(out, "常量 {}", text(v, "value"))),
        "if" => {
            let condition = get(v, "condition");
            if text(condition, "op") != "eq" {
                return None;
            }
            let (x, y) = fields(condition, "0")?;
            let (a, yes, b) = arithmetic(get(v, "then"))?;
            let (c, no, d) = arithmetic(get(v, "else"))?;
            Some(writeln!(
                out,
                "若 {x:?} = {y:?}，则取 {a:?} {yes} {b:?}（then），否则取 {c:?} {no} {d:?}（else）。"
            ))
        }
        _ => {
            let (x, op, y) = arithmetic(v)?;
            Some(writeln!(out, "{x:?} {op} {y:?}"))
        }
    }
}

fn show(result: Option<fmt::Result>, out: &mut Report) -> fmt::Result {
    result.unwrap_or_else(|| writeln!(out, "表达式超出当前可解释范围，保留原位置。"))
}

pub(super) fn write_contract(c: &Value, out: &mut Report) -> fmt::Result {
    let d = get(c, "definition");
    write!(out, "契约 {} ", text(c, "id"))?;
    if text(d, "kind") == "formula" {
        write!(out, "{} ", text(d, "role"))?;
        if let Some(result) = formula(d, out) {
            result
        } else {
            write!(out, "expression ")?;
            show(None, out)
        }
    } else {
        writeln!(out, "未展开 {:?}", text(d, "kind"))
    }
}

pub(super) fn write(ir: &Value, out: &mut Report, label: &str) -> fmt::Result {
    for c in array(get(ir, "contracts")) {
        write_contract(c, out)?;
    }
    writeln!(out, "{label}实际转换")?;
    for n in array(get(ir, "nodes")) {
        let d = get(n, "definition");
        write!(out, "节点 {} {} ", text(n, "id"), text(d, "kind"))?;
        match text(d, "kind") {
            "input" => writeln!(out, "port {:?}", text(d, "port"))?,
            "filter" => {
                write!(out, "来源 {} predicate · ", text(d, "source"))?;
                show(predicate(get(d, "predicate"), out), out)?;
            }
            "map" => {
                writeln!(out, "来源 {}", text(d, "source"))?;
                for (i, f) in array(get(d, "fields")).iter().enumerate() {
                    write!(out, "  fields/{i}/expression {:?} = ", text(f, "name"))?;
                    show(mapping(get(f, "expression"), out), out)?;
                }
            }
            _ => writeln!(out, "节点超出当前可解释范围。")?,
        }
    }
    for port in array(get(ir, "outputs")) {
        writeln!(
            out,
            "输出 {:?} 来自 {}",
            text(port, "name"),
            text(port, "node")
        )?;
    }
    Ok(())
}

//! P1 已检查类型和闭合成员。这里仅判定 v0.6 是否可以改写这一个目标。
//! 结构不符返回 None，计量和内部错误一直传递给调用者。
use super::{Guard, Meter, QueryError, Result, Value};
use crate::{
    obligations::ObligationKind,
    query::{array, object, planning::Plan, string},
};

pub(in crate::query) fn admit<'a>(
    root: &'a Value,
    plan: &Plan<'a>,
    kind: ObligationKind,
    subject: &Value,
    meter: &mut Meter,
) -> Result<Option<Guard<'a>>> {
    let mut scan = Scan(meter);
    scan.0.work(2)?;
    let range = match kind {
        ObligationKind::ContractGuarantee => false,
        ObligationKind::NumericRange if scan.is(subject, "kind", "contract-path")? => true,
        _ => return Ok(None),
    };
    scan.0.work(2)?; // 节点表与长度
    let [input, filter, map] = plan.nodes.as_slice() else {
        return Ok(None);
    };
    let [output] = scan.items(root, "outputs")? else {
        return Ok(None);
    };
    let src = scan.get(input, "definition")?;
    let middle = scan.get(filter, "definition")?;
    let dst = scan.get(map, "definition")?;
    let input_id = scan.text(input, "id")?;
    let filter_id = scan.text(filter, "id")?;
    let map_id = scan.text(map, "id")?;
    if !scan.is(src, "kind", "input")?
        || !scan.is(middle, "kind", "filter")?
        || !scan.is(dst, "kind", "map")?
        || !scan.is(middle, "source", input_id)?
        || !scan.is(dst, "source", filter_id)?
        || !scan.is(output, "node", map_id)?
    {
        return Ok(None);
    }

    let tables = scan.items(root, "table_types")?;
    let from = scan.table(tables, src)?;
    let via = scan.table(tables, middle)?;
    let to = scan.table(tables, dst)?;
    let capacity = scan.text(from, "capacity")?;
    // P1 已保证 filter 保持主键和记录，map 的键投影为类型相同的双射。
    let [key] = scan.items(from, "primary_key")? else {
        return Ok(None);
    };
    let key = string(key);
    let [out_key] = scan.items(to, "primary_key")? else {
        return Ok(None);
    };
    if !scan.is(via, "capacity", capacity)?
        || !scan.is(to, "capacity", capacity)?
        || !same(scan.0, key, string(out_key))?
    {
        return Ok(None);
    }
    let records = scan.items(root, "record_types")?;
    let record_id = scan.text(from, "record_type")?;
    let record = scan.definition(records, record_id)?;
    let field = scan.field(record, key)?;
    let ty = scan.get(field, "type")?;
    let projection = scan.field(dst, key)?;
    let expression = scan.get(projection, "expression")?;
    if !scan.is(ty, "kind", "text")? || !scan.direct(expression, "0", Some(key))? {
        return Ok(None);
    }

    // 行表达式不能引用接口。逐一检查其余公式，不能因选中了保证就漏掉前提里的查找。
    let mut guarantee = None;
    let target = scan.text(subject, "id")?;
    for entry in scan.items(root, "contracts")? {
        scan.0.work(1)?;
        let def = scan.get(entry, "definition")?;
        if !scan.is(def, "kind", "formula")? {
            continue;
        }
        let expr = scan.get(def, "expression")?;
        if scan.is(def, "role", "guarantee")? {
            scan.0.work(1)?;
            if guarantee.is_some() || !scan.is(entry, "id", target)? {
                return Ok(None);
            }
            guarantee = Some(expr);
        } else if !scan.no_extra_sites(expr, false)? {
            return Ok(None);
        }
    }
    scan.0.work(1)?;
    let Some(quantifier) = guarantee else {
        return Ok(None);
    };
    let port = scan.text(src, "port")?;
    if !scan.is(quantifier, "op", "forall_rows")? || !scan.interface(quantifier, "input", port)? {
        return Ok(None);
    }
    let body = scan.get(quantifier, "body")?;
    if !scan.is(body, "op", "if")? {
        return Ok(None);
    }
    let condition = scan.get(body, "condition")?;
    if !scan.no_extra_sites(condition, true)? {
        return Ok(None);
    }
    let yes = scan.get(body, "then")?;
    let no = scan.get(body, "else")?;
    let output_name = scan.text(output, "name")?;
    for branch in [yes, no] {
        scan.0.work(1)?;
        if !scan.is(branch, "op", "match_option")? {
            return Ok(None);
        }
        let lookup = scan.get(branch, "subject")?;
        if !scan.is(lookup, "op", "lookup")? || !scan.interface(lookup, "output", output_name)? {
            return Ok(None);
        }
        let [probe] = scan.items(lookup, "keys")? else {
            return Ok(None);
        };
        if !scan.direct(probe, "0", Some(key))? {
            return Ok(None);
        }
    }
    let checks = scan.get(yes, "some")?;
    if !scan.constant(yes, "none", false)?
        || !scan.constant(no, "none", true)?
        || !scan.constant(no, "some", false)?
        || !scan.is(checks, "op", "and")?
    {
        return Ok(None);
    }
    let [first, second] = scan.items(checks, "values")? else {
        return Ok(None);
    };
    let mut matched = !range;
    for (position, equation) in [("0", first), ("1", second)] {
        scan.0.work(3)?; // 数组边、等式形状和目标类别
        let Some(side) = scan.equation(equation)? else {
            return Ok(None);
        };
        if range {
            let expected = [
                "expression",
                "body",
                "then",
                "some",
                "values",
                position,
                side,
            ];
            let path = scan.items(subject, "path")?;
            if path.len() == expected.len() {
                let mut exact = true;
                for (step, name) in path.iter().zip(expected) {
                    scan.0.work(2)?;
                    if !same(scan.0, string(step), name)? {
                        exact = false;
                        break;
                    }
                }
                matched |= exact;
            }
        }
    }
    scan.0.work(1)?;
    if !matched {
        return Ok(None);
    }
    // 借用同一棵不可变规范树的量化和两个位置，运行时只比较位置身份。
    scan.0.cells(3)?;
    Ok(Some(Guard {
        port,
        key,
        quantifier,
        sites: [scan.get(yes, "subject")?, scan.get(no, "subject")?],
        origins: Vec::new(),
        output_offset: None,
        row: 0,
        branch: None,
    }))
}

/// 先计比较和长度，再逐字节核对。按首差中止，不隐藏长公共前缀的费用。
pub(super) fn same(m: &mut Meter, a: &str, b: &str) -> Result<bool> {
    m.work(3)?; // 两个长度及比较；每个字节也按两次读取与一次比较收费
    if a.len() != b.len() {
        return Ok(false);
    }
    for i in 0..a.len() {
        m.work(3)?;
        if a.as_bytes()[i] != b.as_bytes()[i] {
            return Ok(false);
        }
    }
    Ok(true)
}

struct Scan<'m>(&'m mut Meter);

impl Scan<'_> {
    fn get<'a>(&mut self, v: &'a Value, key: &str) -> Result<&'a Value> {
        self.0.work(2)?;
        for (k, child, _) in object(v) {
            self.0.work(1)?;
            if same(self.0, k, key)? {
                return Ok(child);
            }
        }
        Err(QueryError::Internal("slot admission: missing typed member"))
    }

    fn text<'a>(&mut self, v: &'a Value, key: &str) -> Result<&'a str> {
        self.0.work(1)?;
        Ok(string(self.get(v, key)?))
    }

    fn items<'a>(&mut self, v: &'a Value, key: &str) -> Result<&'a [Value]> {
        let value = self.get(v, key)?;
        self.0.work(2)?; // 数组访问与形状检查，变长扫描的边另计
        Ok(array(value))
    }

    fn is(&mut self, v: &Value, key: &str, name: &str) -> Result<bool> {
        let value = self.text(v, key)?;
        same(self.0, value, name)
    }

    fn definition<'a>(&mut self, entries: &'a [Value], id: &str) -> Result<&'a Value> {
        for entry in entries {
            self.0.work(1)?;
            if self.is(entry, "id", id)? {
                return self.get(entry, "definition");
            }
        }
        Err(QueryError::Internal("slot admission: missing declaration"))
    }

    fn table<'a>(&mut self, tables: &'a [Value], node: &Value) -> Result<&'a Value> {
        let id = self.text(node, "table_type")?;
        self.definition(tables, id)
    }

    fn field<'a>(&mut self, record: &'a Value, name: &str) -> Result<&'a Value> {
        for field in self.items(record, "fields")? {
            self.0.work(1)?;
            if self.is(field, "name", name)? {
                return Ok(field);
            }
        }
        Err(QueryError::Internal("slot admission: missing key field"))
    }

    fn interface(&mut self, expr: &Value, kind: &str, name: &str) -> Result<bool> {
        let table = self.get(expr, "table")?;
        Ok(self.is(table, "kind", kind)? && self.is(table, "name", name)?)
    }

    fn constant(&mut self, branch: &Value, arm: &str, expected: bool) -> Result<bool> {
        let expr = self.get(branch, arm)?;
        self.0.work(1)?;
        Ok(self.is(expr, "op", "literal_bool")?
            && matches!(self.get(expr, "value")?, Value::Bool(b) if *b == expected))
    }

    fn direct(&mut self, expr: &Value, index: &str, field: Option<&str>) -> Result<bool> {
        if !self.is(expr, "op", "field")? {
            return Ok(false);
        }
        self.0.work(1)?;
        if let Some(name) = field
            && !self.is(expr, "field", name)?
        {
            return Ok(false);
        }
        let record = self.get(expr, "record")?;
        Ok(self.is(record, "op", "bound")? && self.is(record, "index", index)?)
    }

    fn equation(&mut self, expr: &Value) -> Result<Option<&'static str>> {
        if !self.is(expr, "op", "eq")? {
            return Ok(None);
        }
        for (side, other) in [("left", "right"), ("right", "left")] {
            self.0.work(1)?;
            let diff = self.get(expr, side)?;
            if self.is(diff, "op", "int_sub")? {
                // P1 的同型 eq 和 int_sub 已经限定三处字段都是整数。
                let value = self.get(expr, other)?;
                let left = self.get(diff, "left")?;
                let right = self.get(diff, "right")?;
                if self.direct(value, "0", None)?
                    && self.direct(left, "1", None)?
                    && self.direct(right, "1", None)?
                {
                    return Ok(Some(side));
                }
            }
        }
        Ok(None)
    }

    fn no_extra_sites(&mut self, root: &Value, condition: bool) -> Result<bool> {
        self.0.cells(1)?;
        let mut stack = vec![root];
        while let Some(v) = stack.pop() {
            self.0.work(2)?;
            match v {
                Value::Object(fields) => {
                    for (name, child, _) in fields {
                        self.0.work(1)?;
                        if same(self.0, name, "op")? {
                            let op = string(child);
                            if same(self.0, op, "lookup")?
                                || condition
                                    && (same(self.0, op, "forall_rows")?
                                        || same(self.0, op, "match_option")?)
                            {
                                return Ok(false);
                            }
                        }
                        self.0.cells(1)?;
                        stack.push(child);
                    }
                }
                Value::Array(items) => {
                    for item in items {
                        self.0.work(1)?;
                        self.0.cells(1)?;
                        stack.push(item);
                    }
                }
                _ => {}
            }
        }
        Ok(true)
    }
}

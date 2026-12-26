//! 检查原型可无损展开的子集。规范 IR 仍由原有严格入口重新检查。
use super::ast::*;
use crate::integer::Integer;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub(super) enum Type<'a> {
    Text,
    Bool,
    Int(&'a str, &'a str),
    Enum(&'a str),
}

pub(super) struct Table<'a> {
    pub key: &'a str,
    pub capacity: &'a str,
    pub fields: BTreeMap<&'a str, Type<'a>>,
}

pub(super) struct Checked<'a> {
    pub program: &'a Program,
    pub tables: BTreeMap<&'a str, Table<'a>>,
    // The AST cannot move while these references are in use. Resolve fields once.
    pub types: BTreeMap<(usize, usize), Type<'a>>,
    pub indices: BTreeMap<usize, usize>,
    enums: BTreeMap<&'a str, &'a [Name]>,
    globals: BTreeSet<&'a str>,
}

fn error(span: &Span, message: &'static str) -> Error {
    Error {
        span: span.clone(),
        message,
    }
}

fn declare<'a>(used: &mut BTreeSet<&'a str>, name: &'a Name) -> Result<(), Error> {
    if !used.insert(&name.text) {
        return Err(error(&name.span, "名称重复或遮蔽已有声明"));
    }
    Ok(())
}

fn number(n: &Name) -> Result<Integer, Error> {
    Integer::parse(&n.text)
        .filter(|_| n.text.len() <= 32)
        .ok_or_else(|| error(&n.span, "原型只接受至多 32 位的规范非负整数"))
}

fn ports(p: &Program) -> impl Iterator<Item = &Port> {
    std::iter::once(&p.input).chain(&p.right).chain([&p.output])
}

fn schema(p: &Program) -> Result<Checked<'_>, Error> {
    let mut globals = BTreeSet::from(["Text", "Bool"]);
    let mut scalars = BTreeMap::from([("Text", Type::Text), ("Bool", Type::Bool)]);
    let mut enums = BTreeMap::new();
    for decl in &p.types {
        match decl {
            Declaration::Int { name, lower, upper } => {
                declare(&mut globals, name)?;
                if number(lower)? > number(upper)? {
                    return Err(error(&upper.span, "整数上界小于下界"));
                }
                scalars.insert(&name.text, Type::Int(&lower.text, &upper.text));
            }
            Declaration::Enum { name, members } => {
                declare(&mut globals, name)?;
                let mut names = BTreeSet::new();
                for member in members {
                    declare(&mut names, member)?;
                }
                scalars.insert(&name.text, Type::Enum(&name.text));
                enums.insert(name.text.as_str(), members.as_slice());
            }
            Declaration::Table { name, .. } => declare(&mut globals, name)?,
        }
    }
    let mut tables = BTreeMap::new();
    let mut used = BTreeSet::new();
    for decl in &p.types {
        let Declaration::Table {
            name,
            key,
            capacity,
            fields,
        } = decl
        else {
            continue;
        };
        if !ports(p).any(|port| port.table.text == name.text) {
            return Err(error(&name.span, "表未被转换签名引用"));
        }
        if number(capacity)?.as_str() == "0" {
            return Err(error(&capacity.span, "表容量必须为正"));
        }
        let mut cols = BTreeMap::new();
        for (field, ty) in fields {
            let resolved = *scalars
                .get(ty.text.as_str())
                .ok_or_else(|| error(&ty.span, "未知字段类型"))?;
            if cols.insert(field.text.as_str(), resolved).is_some() {
                return Err(error(&field.span, "字段重复"));
            }
            used.insert(ty.text.as_str());
        }
        if !cols.contains_key(key.text.as_str()) {
            return Err(error(&key.span, "表中没有该主键字段"));
        }
        tables.insert(
            name.text.as_str(),
            Table {
                key: &key.text,
                capacity: &capacity.text,
                fields: cols,
            },
        );
    }
    for decl in &p.types {
        if let Declaration::Int { name, .. } | Declaration::Enum { name, .. } = decl
            && !used.contains(name.text.as_str())
        {
            return Err(error(&name.span, "未使用的类型声明"));
        }
    }
    declare(&mut globals, &p.name)?;
    for port in ports(p) {
        declare(&mut globals, &port.name)?;
        if !tables.contains_key(port.table.text.as_str()) {
            return Err(error(&port.table.span, "转换签名引用了未知表"));
        }
    }
    match &p.body {
        Body::Map {
            filter: Some(f), ..
        } => declare(&mut globals, &f.name)?,
        Body::Group {
            prepare: Some((name, _)),
            ..
        } => declare(&mut globals, name)?,
        _ => {}
    }
    Ok(Checked {
        program: p,
        tables,
        enums,
        globals,
        types: BTreeMap::new(),
        indices: BTreeMap::new(),
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Row,
    Assume,
    Guarantee,
}
type Rows<'a> = Vec<(&'a str, &'a Port)>;

impl<'a> Checked<'a> {
    fn bind(&self, rows: &mut Rows<'a>, row: &'a Name, port: &'a Port) -> Result<(), Error> {
        if self.globals.contains(row.text.as_str()) || rows.iter().any(|(n, _)| *n == row.text) {
            return Err(error(&row.span, "行变量遮蔽已有名称"));
        }
        rows.push((&row.text, port));
        Ok(())
    }

    fn require(
        &mut self,
        e: &'a Expr,
        rows: &mut Rows<'a>,
        scope: Scope,
        expected: Type<'a>,
    ) -> Result<(), Error> {
        if self.infer(e, rows, scope)? != expected {
            return Err(error(&e.span, "表达式类型或整数范围与要求不一致"));
        }
        Ok(())
    }

    // 仅投影目标或保证中直接比较的命中行字段提供算术范围。
    // 不用操作数推测中间结果的范围。
    fn output_range(&self, expr: &Expr, rows: &Rows<'a>) -> Option<Type<'a>> {
        let Kind::Member(row, field) = &expr.kind else {
            return None;
        };
        // 输入查找与聚合也会引入行。按绑定的端口识别输出，不能按深度猜测。
        if !rows
            .iter()
            .any(|(n, port)| *n == row.text && port.name.text == self.program.output.name.text)
        {
            return None;
        }
        self.tables[self.program.output.table.text.as_str()]
            .fields
            .get(field.text.as_str())
            .copied()
    }

    fn infer(&mut self, e: &'a Expr, rows: &mut Rows<'a>, scope: Scope) -> Result<Type<'a>, Error> {
        self.with_range(e, rows, scope, None)
    }

    fn with_range(
        &mut self,
        e: &'a Expr,
        rows: &mut Rows<'a>,
        scope: Scope,
        range: Option<Type<'a>>,
    ) -> Result<Type<'a>, Error> {
        let p = self.program;
        let ty = match &e.kind {
            Kind::Bool(_) => Type::Bool,
            Kind::Int(n) => {
                let Some(ty @ Type::Int(lo, hi)) = range else {
                    return Err(error(&e.span, "整数常量需要明确的目标字段范围"));
                };
                let value = number(n)?;
                if value < Integer::parse(lo).unwrap() || value > Integer::parse(hi).unwrap() {
                    return Err(error(&e.span, "整数常量超出目标字段范围"));
                }
                ty
            }
            Kind::Aggregate {
                table,
                row,
                predicate,
                sum,
            } => {
                if scope != Scope::Guarantee
                    || !matches!(p.body, Body::Group { .. })
                    || table.text != p.input.name.text
                {
                    return Err(error(&table.span, "分组保证中的聚合须读取原输入端口"));
                }
                let Some(ty @ Type::Int(..)) = range else {
                    return Err(error(&e.span, "聚合须与命中输出行的整数字段直接比较"));
                };
                self.bind(rows, row, &p.input)?;
                self.require(predicate, rows, scope, Type::Bool)?;
                rows.pop();
                if let Some((row, value)) = sum {
                    self.bind(rows, row, &p.input)?;
                    if !matches!(self.infer(value, rows, scope)?, Type::Int(..)) {
                        return Err(error(&value.span, "sum_where 需要整数表达式"));
                    }
                    rows.pop();
                }
                ty
            }
            Kind::Text(_) => Type::Text,
            Kind::Member(owner, field) => {
                if let Some(members) = self.enums.get(owner.text.as_str()) {
                    if !members.iter().any(|m| m.text == field.text) {
                        return Err(error(&field.span, "枚举中没有该成员"));
                    }
                    Type::Enum(&owner.text)
                } else {
                    let (index, (_, port)) = rows
                        .iter()
                        .rev()
                        .enumerate()
                        .find(|(_, (n, _))| *n == owner.text)
                        .ok_or_else(|| error(&owner.span, "当前分支中没有该行变量或枚举"))?;
                    self.indices.insert(owner.span.start, index);
                    *self.tables[port.table.text.as_str()]
                        .fields
                        .get(field.text.as_str())
                        .ok_or_else(|| error(&field.span, "行中没有该字段"))?
                }
            }
            Kind::Not(child) => {
                self.require(child, rows, scope, Type::Bool)?;
                Type::Bool
            }
            Kind::Binary(op, left, right) => {
                if matches!(op, Op::Add | Op::Sub) {
                    let Some(ty @ Type::Int(..)) = range else {
                        return Err(error(&e.span, "加减法需要明确的输出字段整数范围"));
                    };
                    self.require(left, rows, scope, ty)?;
                    self.require(right, rows, scope, ty)?;
                    ty
                } else {
                    let (l, r) =
                        if scope == Scope::Guarantee && matches!(op, Op::Eq | Op::Ne | Op::Le) {
                            (
                                self.output_range(right, rows),
                                self.output_range(left, rows),
                            )
                        } else {
                            (None, None)
                        };
                    let lhs = self.with_range(left, rows, scope, l)?;
                    if lhs != self.with_range(right, rows, scope, r)? {
                        return Err(error(&right.span, "两端的类型或范围不一致"));
                    }
                    match op {
                        Op::Eq | Op::Ne => Type::Bool,
                        Op::And if lhs == Type::Bool => Type::Bool,
                        Op::Le if matches!(lhs, Type::Int(..)) => Type::Bool,
                        _ => return Err(error(&e.span, "运算符不支持该类型")),
                    }
                }
            }
            Kind::Forall { row, table, body } => {
                if scope == Scope::Row || !rows.is_empty() || table.text != p.input.name.text {
                    return Err(error(&table.span, "原型只允许契约最外层遍历输入端口"));
                }
                self.bind(rows, row, &p.input)?;
                self.require(body, rows, scope, Type::Bool)?;
                rows.pop();
                Type::Bool
            }
            Kind::If { condition, yes, no } => {
                for term in [condition, yes, no] {
                    self.require(term, rows, scope, Type::Bool)?;
                }
                Type::Bool
            }
            Kind::Match {
                table,
                key,
                none,
                row,
                some,
                ..
            } => {
                let port = if scope == Scope::Guarantee && table.text == p.output.name.text {
                    &p.output
                } else if let Some(right) = &p.right
                    && scope != Scope::Row
                    && table.text == right.name.text
                {
                    right
                } else {
                    return Err(error(
                        &table.span,
                        "契约可查找连接右表，保证还可查找输出端口",
                    ));
                };
                let out = &self.tables[port.table.text.as_str()];
                self.require(key, rows, scope, out.fields[out.key])?;
                self.require(none, rows, scope, Type::Bool)?;
                self.bind(rows, row, port)?;
                self.require(some, rows, scope, Type::Bool)?;
                rows.pop();
                Type::Bool
            }
        };
        self.types.insert((e.span.start, e.span.end), ty);
        Ok(ty)
    }
}

pub(super) fn check(p: &Program) -> Result<Checked<'_>, Error> {
    let mut c = schema(p)?;
    let mut rows = Vec::new();
    for (expr, scope) in p
        .requires
        .iter()
        .map(|e| (e, Scope::Assume))
        .chain([(&p.ensures, Scope::Guarantee)])
    {
        if !matches!(expr.kind, Kind::Forall { .. }) {
            return Err(error(&expr.span, "原型的契约须显式使用 forall"));
        }
        c.require(expr, &mut rows, scope, Type::Bool)?;
    }
    if let Some(right) = &p.right
        && !matches!(p.body, Body::Join(_))
    {
        return Err(error(&right.name.span, "第二个输入端口只用于 lookup_join"));
    }
    if c.tables[p.input.table.text.as_str()].capacity
        != c.tables[p.output.table.text.as_str()].capacity
    {
        return Err(error(&p.output.table.span, "结果表与来源表容量必须一致"));
    }
    match &p.body {
        Body::Map { filter, map } => {
            let mut source = &p.input.name;
            if let Some(f) = filter {
                from(&f.source, source)?;
                c.bind(&mut rows, &f.row, &p.input)?;
                c.require(&f.predicate, &mut rows, Scope::Row, Type::Bool)?;
                rows.pop();
                source = &f.name;
            }
            from(&map.source, source)?;
            c.map(map, &p.output)?;
        }
        Body::Join(join) => c.join(join)?,
        Body::Group { prepare, group } => {
            let mut source = &p.input.name;
            if let Some((name, map)) = prepare {
                from(&map.source, source)?;
                c.map(map, &p.input)?;
                source = name;
            }
            from(&group.source, source)?;
            c.group(group)?;
        }
    }
    Ok(c)
}

fn from(actual: &Name, expected: &Name) -> Result<(), Error> {
    if actual.text != expected.text {
        return Err(error(&actual.span, "此处须读取指定输入端口或前一步结果"));
    }
    Ok(())
}

impl<'a> Checked<'a> {
    fn map(&mut self, map: &'a Map, port: &'a Port) -> Result<(), Error> {
        let mut rows = vec![];
        self.bind(&mut rows, &map.row, &self.program.input)?;
        self.project(&map.fields, &mut rows, port, &map.source.span)
    }

    fn project(
        &mut self,
        fields: &'a Fields,
        rows: &mut Rows<'a>,
        port: &'a Port,
        span: &Span,
    ) -> Result<(), Error> {
        let mut seen = BTreeSet::new();
        let output = port.table.text.as_str();
        for (name, expr) in fields {
            declare(&mut seen, name)?;
            let expected = *self.tables[output]
                .fields
                .get(name.text.as_str())
                .ok_or_else(|| error(&name.span, "映射字段未在目标表声明"))?;
            if self.with_range(expr, rows, Scope::Row, Some(expected))? != expected {
                return Err(error(&expr.span, "映射与目标字段的类型或范围不一致"));
            }
            let input = &self.tables[self.program.input.table.text.as_str()];
            if name.text == self.tables[output].key
                && !matches!(&expr.kind, Kind::Member(owner,field)
                    if self.indices.get(&owner.span.start)==Some(&0) && field.text==input.key)
            {
                return Err(error(&expr.span, "输出主键须直接投影左侧输入主键"));
            }
        }
        if self.tables[output].fields.len() != seen.len() {
            return Err(error(span, "映射缺少目标字段"));
        }
        Ok(())
    }

    fn join(&mut self, join: &'a Join) -> Result<(), Error> {
        let p = self.program;
        let right = p
            .right
            .as_ref()
            .ok_or_else(|| error(&join.right.span, "lookup_join 需要第二个输入端口"))?;
        from(&join.source, &p.input.name)?;
        from(&join.right, &right.name)?;
        let mut rows = vec![];
        let (l, r) = &join.condition_rows;
        self.bind(&mut rows, l, &p.input)?;
        self.bind(&mut rows, r, right)?;
        if join.pair().is_none() {
            return Err(error(
                &join.condition.span,
                "连接条件须为左行字段 == 右行字段",
            ));
        }
        self.require(&join.condition, &mut rows, Scope::Row, Type::Bool)?;
        rows.clear();
        // 连接投影的 IR 环境为 [left, right]，最后绑定的行索引为 0。
        let (l, r) = &join.projection_rows;
        self.bind(&mut rows, r, right)?;
        self.bind(&mut rows, l, &p.input)?;
        self.project(&join.fields, &mut rows, &p.output, &join.source.span)
    }

    fn group(&self, group: &Group) -> Result<(), Error> {
        let input = &self.tables[self.program.input.table.text.as_str()];
        let output = &self.tables[self.program.output.table.text.as_str()];
        if group.key.text != output.key
            || input.fields.get(output.key) != Some(&output.fields[output.key])
        {
            return Err(error(&group.key.span, "分组字段须与输出主键同名同类型"));
        }
        let mut seen = BTreeSet::from([output.key]);
        for agg in &group.aggregates {
            declare(&mut seen, &agg.name)?;
            let Some(&ty @ Type::Int(..)) = output.fields.get(agg.name.text.as_str()) else {
                return Err(error(&agg.name.span, "聚合目标必须是声明过的整数字段"));
            };
            if let Some(field) = &agg.sum_field {
                if !matches!(input.fields.get(field.text.as_str()), Some(Type::Int(..))) {
                    return Err(error(&field.span, "sum 需要来源表中的整数字段"));
                }
            } else if ty != Type::Int("0", input.capacity) {
                return Err(error(&agg.span, "count 的目标范围须从 0 到输入容量"));
            }
        }
        if seen.len() != output.fields.len() {
            return Err(error(&group.source.span, "分组缺少输出字段"));
        }
        Ok(())
    }
}

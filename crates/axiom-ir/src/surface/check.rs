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
        if name.text != p.input.table.text && name.text != p.output.table.text {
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
    for port in [&p.input, &p.output] {
        declare(&mut globals, &port.name)?;
        if !tables.contains_key(port.table.text.as_str()) {
            return Err(error(&port.table.span, "转换签名引用了未知表"));
        }
    }
    if let Some(f) = &p.filter {
        declare(&mut globals, &f.name)?;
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
type Rows<'a> = Vec<(&'a str, &'a str)>;

impl<'a> Checked<'a> {
    fn bind(&self, rows: &mut Rows<'a>, row: &'a Name, table: &'a Name) -> Result<(), Error> {
        if self.globals.contains(row.text.as_str()) || rows.iter().any(|(n, _)| *n == row.text) {
            return Err(error(&row.span, "行变量遮蔽已有名称"));
        }
        rows.push((&row.text, &table.text));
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
        // forall 的第一个绑定是输入。后续每个 some 引入一行输出。
        if !rows.iter().skip(1).any(|(n, _)| *n == row.text) {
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
            Kind::Text(_) => Type::Text,
            Kind::Member(owner, field) => {
                if let Some(members) = self.enums.get(owner.text.as_str()) {
                    if !members.iter().any(|m| m.text == field.text) {
                        return Err(error(&field.span, "枚举中没有该成员"));
                    }
                    Type::Enum(&owner.text)
                } else {
                    let (index, (_, table)) = rows
                        .iter()
                        .rev()
                        .enumerate()
                        .find(|(_, (n, _))| *n == owner.text)
                        .ok_or_else(|| error(&owner.span, "当前分支中没有该行变量或枚举"))?;
                    self.indices.insert(owner.span.start, index);
                    *self.tables[table]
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
                self.bind(rows, row, &p.input.table)?;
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
            } => {
                if scope != Scope::Guarantee || table.text != p.output.name.text {
                    return Err(error(&table.span, "保证只可查找命名输出端口"));
                }
                let out = &self.tables[p.output.table.text.as_str()];
                self.require(key, rows, scope, out.fields[out.key])?;
                self.require(none, rows, scope, Type::Bool)?;
                self.bind(rows, row, &p.output.table)?;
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
    let mut source = &p.input.name;
    if let Some(f) = &p.filter {
        if f.source.text != source.text {
            return Err(error(&f.source.span, "filter 须读取输入端口"));
        }
        c.bind(&mut rows, &f.row, &p.input.table)?;
        c.require(&f.predicate, &mut rows, Scope::Row, Type::Bool)?;
        rows.pop();
        source = &f.name;
    }
    if source.text != p.map_source.text {
        return Err(error(&p.map_source.span, "map 须使用声明的输入或筛选结果"));
    }
    c.bind(&mut rows, &p.map_row, &p.input.table)?;
    let mut seen = BTreeSet::new();
    let output = p.output.table.text.as_str();
    if c.tables[p.input.table.text.as_str()].capacity != c.tables[output].capacity {
        return Err(error(
            &p.output.table.span,
            "原型的 map 与输入表容量必须一致",
        ));
    }
    for (name, expr) in &p.fields {
        declare(&mut seen, name)?;
        let expected = *c.tables[output]
            .fields
            .get(name.text.as_str())
            .ok_or_else(|| error(&name.span, "映射字段未在输出表声明"))?;
        if c.with_range(expr, &mut rows, Scope::Row, Some(expected))? != expected {
            return Err(error(&expr.span, "映射与输出字段的类型或范围不一致"));
        }
        let input = &c.tables[p.input.table.text.as_str()];
        if name.text == c.tables[output].key
            && !matches!(&expr.kind,
            Kind::Member(owner,field) if owner.text==p.map_row.text && field.text==input.key)
        {
            return Err(error(&expr.span, "输出主键须直接投影输入主键"));
        }
    }
    if c.tables[output].fields.len() != seen.len() {
        return Err(error(&p.map_source.span, "映射缺少输出字段"));
    }
    Ok(c)
}

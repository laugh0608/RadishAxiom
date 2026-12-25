//! 由已解析的声明自底向上构造内容身份。只在这里创建带位置的临时值，
//! 交给既有规范化和严格 IR 读取器的字节不包含源码位置。
use super::{
    ast::*,
    check::{Checked, Type},
    locations::Locations,
};
use crate::{
    expressions::normalization::normalize_checked,
    json::{self, Value},
    normalization::content_id,
    version::{ContentKind, IrVersion},
};
use std::collections::BTreeMap;

type Items = BTreeMap<String, Value>;

fn object<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    // Only fixed ASCII IR keys occur here. User names are values.
    let mut fields = pairs
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value, 0))
        .collect::<Vec<_>>();
    fields.sort_by(|a, b| a.0.cmp(&b.0));
    Value::Object(fields)
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn reference(kind: &str, name: &str) -> Value {
    object([("kind", text(kind)), ("name", text(name))])
}

fn bytes(value: &Value) -> Vec<u8> {
    let mut buf = Vec::new();
    json::encode(value, &mut buf);
    buf
}

fn insert(items: &mut Items, kind: ContentKind, def: Value) -> String {
    let id = content_id(&IrVersion::V0_2.domain(kind), &bytes(&def));
    // Two table aliases may intentionally have the same structural type.
    items.entry(id.clone()).or_insert(def);
    id
}

fn entries(items: Items) -> Value {
    Value::Array(
        items
            .into_iter()
            .map(|(id, def)| object([("id", Value::String(id)), ("definition", def)]))
            .collect(),
    )
}

#[derive(Default)]
struct Builder<'a> {
    enums: BTreeMap<&'a str, String>,
    marks: Vec<Span>,
    locations: Locations,
}

impl<'a> Builder<'a> {
    fn scalar(&self, ty: Type<'_>) -> Value {
        match ty {
            Type::Text => object([("kind", text("text"))]),
            Type::Bool => object([("kind", text("bool"))]),
            Type::Int(lo, hi) => object([
                ("kind", text("int")),
                ("lower", text(lo)),
                ("upper", text(hi)),
            ]),
            Type::Enum(name) => object([
                ("kind", text("enum")),
                ("enum_type", text(&self.enums[name])),
            ]),
        }
    }

    fn mark(&mut self, mut value: Value, span: &Span) -> Value {
        // The third member slot is source metadata only. Keep it with the op
        // through operand reordering; json::encode never emits this slot.
        if let Value::Object(fields) = &mut value {
            self.marks.push(span.clone());
            fields
                .iter_mut()
                .find(|m| m.0 == "op")
                .expect("expression operator")
                .2 = self.marks.len();
        }
        value
    }

    fn expr(&mut self, c: &Checked<'a>, e: &Expr) -> Value {
        let value = match &e.kind {
            Kind::Bool(v) => object([("op", text("literal_bool")), ("value", Value::Bool(*v))]),
            Kind::Text(v) => object([("op", text("literal_text")), ("value", text(v))]),
            Kind::Member(owner, field) => {
                if let Some(index) = c.indices.get(&owner.span.start) {
                    object([
                        ("op", text("field")),
                        ("field", text(&field.text)),
                        (
                            "record",
                            object([("op", text("bound")), ("index", text(&index.to_string()))]),
                        ),
                    ])
                } else {
                    object([
                        ("op", text("literal_enum")),
                        ("enum_type", text(&self.enums[owner.text.as_str()])),
                        ("member", text(&field.text)),
                    ])
                }
            }
            Kind::Not(x) => object([("op", text("not")), ("value", self.expr(c, x))]),
            Kind::Binary(op, l, r) => {
                let left = self.expr(c, l);
                let right = self.expr(c, r);
                match op {
                    Op::Eq | Op::Le | Op::Ne => {
                        let cmp = object([
                            ("op", text(if matches!(op, Op::Le) { "le" } else { "eq" })),
                            ("left", left),
                            ("right", right),
                        ]);
                        if matches!(op, Op::Ne) {
                            object([("op", text("not")), ("value", self.mark(cmp, &e.span))])
                        } else {
                            cmp
                        }
                    }
                    Op::And => object([
                        ("op", text("and")),
                        ("values", Value::Array(vec![left, right])),
                    ]),
                    Op::Add | Op::Sub => {
                        let result = self.scalar(c.types[&(e.span.start, e.span.end)]);
                        if matches!(op, Op::Add) {
                            object([
                                ("op", text("int_add")),
                                ("values", Value::Array(vec![left, right])),
                                ("result_type", result),
                            ])
                        } else {
                            object([
                                ("op", text("int_sub")),
                                ("left", left),
                                ("right", right),
                                ("result_type", result),
                            ])
                        }
                    }
                }
            }
            Kind::Forall { table, body, .. } => object([
                ("op", text("forall_rows")),
                ("table", reference("input", &table.text)),
                ("body", self.expr(c, body)),
            ]),
            Kind::If { condition, yes, no } => object([
                ("op", text("if")),
                ("condition", self.expr(c, condition)),
                ("then", self.expr(c, yes)),
                ("else", self.expr(c, no)),
                ("result_type", self.scalar(Type::Bool)),
            ]),
            Kind::Match {
                table,
                key,
                none,
                some,
                ..
            } => {
                let lookup = object([
                    ("op", text("lookup")),
                    ("table", reference("output", &table.text)),
                    ("keys", Value::Array(vec![self.expr(c, key)])),
                ]);
                object([
                    ("op", text("match_option")),
                    ("subject", self.mark(lookup, &table.span)),
                    ("none", self.expr(c, none)),
                    ("some", self.expr(c, some)),
                    ("result_type", self.scalar(Type::Bool)),
                ])
            }
        };
        self.mark(value, &e.span)
    }

    fn anchor(
        &mut self,
        items: &mut Items,
        kind: ContentKind,
        mut def: Value,
        span: &Span,
    ) -> String {
        normalize_checked(&mut def);
        let id = insert(items, kind, def);
        self.locations.record(&id, span, &items[&id], &self.marks);
        id
    }

    fn build(mut self, c: &Checked<'a>) -> (Vec<u8>, Locations) {
        let p = c.program;
        self.locations.program = p.name.span.clone();
        self.locations.precondition = p.requires.as_ref().map(|e| e.span.clone());
        let mut enums = Items::new();
        for decl in &p.types {
            if let Declaration::Enum { name, members } = decl {
                let def = object([
                    ("name", text(&name.text)),
                    (
                        "members",
                        Value::Array(members.iter().map(|m| text(&m.text)).collect()),
                    ),
                ]);
                let id = insert(&mut enums, ContentKind::EnumType, def);
                self.enums.insert(&name.text, id);
            }
        }
        let mut records = Items::new();
        let mut tables = Items::new();
        let mut ids = BTreeMap::new();
        for (name, table) in &c.tables {
            let fields = table
                .fields
                .iter()
                .map(|(n, t)| {
                    object([
                        ("name", text(n)),
                        ("label", text("public")),
                        ("type", self.scalar(*t)),
                    ])
                })
                .collect();
            let record = insert(
                &mut records,
                ContentKind::RecordType,
                object([("fields", Value::Array(fields))]),
            );
            let table_def = object([
                ("record_type", text(&record)),
                ("primary_key", Value::Array(vec![text(table.key)])),
                ("capacity", text(table.capacity)),
            ]);
            ids.insert(
                *name,
                insert(&mut tables, ContentKind::TableType, table_def),
            );
        }
        let mut nodes = Items::new();
        let input_type = &ids[p.input.table.text.as_str()];
        let input = object([
            ("kind", text("input")),
            ("port", text(&p.input.name.text)),
            ("table_type", text(input_type)),
        ]);
        let mut source = self.anchor(&mut nodes, ContentKind::Node, input, &p.input.name.span);
        if let Some(f) = &p.filter {
            let def = object([
                ("kind", text("filter")),
                ("predicate", self.expr(c, &f.predicate)),
                ("source", text(&source)),
                ("table_type", text(input_type)),
            ]);
            source = self.anchor(&mut nodes, ContentKind::Node, def, &f.predicate.span);
        }
        let mut projections = p.fields.iter().collect::<Vec<_>>();
        projections.sort_by_key(|(n, _)| &n.text);
        let fields = projections
            .into_iter()
            .map(|(n, e)| {
                self.locations.fields.insert(n.text.clone(), e.span.clone());
                object([("name", text(&n.text)), ("expression", self.expr(c, e))])
            })
            .collect();
        let mapped = object([
            ("kind", text("map")),
            ("source", text(&source)),
            ("fields", Value::Array(fields)),
            ("table_type", text(&ids[p.output.table.text.as_str()])),
        ]);
        let out = self.anchor(&mut nodes, ContentKind::Node, mapped, &p.map_source.span);
        let mut contracts = Items::new();
        for (role, expr) in p
            .requires
            .iter()
            .map(|e| ("assume", e))
            .chain([("guarantee", &p.ensures)])
        {
            let def = object([
                ("kind", text("formula")),
                ("role", text(role)),
                ("expression", self.expr(c, expr)),
            ]);
            self.anchor(&mut contracts, ContentKind::Contract, def, &expr.span);
        }
        let doc = object([
            ("format", text("axiom-ir")),
            ("ir_version", text(IrVersion::V0_2.as_str())),
            ("digest_algorithm", text("sha-256")),
            (
                "semantics",
                object([
                    ("name", text("keyed-finite-table-semantics")),
                    ("sha256", text(IrVersion::V0_2.semantics_sha256())),
                ]),
            ),
            ("effects", Value::Array(vec![])),
            ("enum_types", entries(enums)),
            ("record_types", entries(records)),
            ("table_types", entries(tables)),
            ("nodes", entries(nodes)),
            ("contracts", entries(contracts)),
            (
                "outputs",
                Value::Array(vec![object([
                    ("name", text(&p.output.name.text)),
                    ("node", text(&out)),
                ])]),
            ),
        ]);
        (bytes(&doc), self.locations)
    }
}

pub(super) fn lower(c: &Checked<'_>) -> (Vec<u8>, Locations) {
    Builder::default().build(c)
}

//! 原型的源码树。所有区间为原始 UTF-8 的左闭右开字节位置。
pub(super) type Span = std::ops::Range<usize>;

#[derive(Debug)]
pub(super) struct Error {
    pub span: Span,
    pub message: &'static str,
}

#[derive(Debug, Clone)]
pub(super) struct Name {
    pub text: String,
    pub span: Span,
}

#[derive(Debug)]
pub(super) struct Program {
    pub types: Vec<Declaration>,
    pub name: Name,
    pub input: Port,
    pub right: Option<Port>,
    pub output: Port,
    pub requires: Option<Expr>,
    pub ensures: Expr,
    pub body: Body,
}

pub(super) type Fields = Vec<(Name, Expr)>;

#[derive(Debug)]
pub(super) enum Body {
    Map {
        filter: Option<Filter>,
        map: Map,
    },
    Join(Join),
    Group {
        prepare: Option<(Name, Map)>,
        group: Group,
    },
}

#[derive(Debug)]
pub(super) struct Map {
    pub source: Name,
    pub row: Name,
    pub fields: Fields,
}

#[derive(Debug)]
pub(super) struct Join {
    pub source: Name,
    pub right: Name,
    pub condition_rows: (Name, Name),
    pub condition: Expr,
    pub projection_rows: (Name, Name),
    pub fields: Fields,
}

#[derive(Debug)]
pub(super) struct Group {
    pub source: Name,
    pub key: Name,
    pub aggregates: Vec<Aggregate>,
}

#[derive(Debug)]
pub(super) struct Aggregate {
    pub name: Name,
    pub span: Span,
    pub sum_field: Option<Name>,
}

#[derive(Debug)]
pub(super) struct Port {
    pub name: Name,
    pub table: Name,
}

#[derive(Debug)]
pub(super) enum Declaration {
    Int {
        name: Name,
        lower: Name,
        upper: Name,
    },
    Enum {
        name: Name,
        members: Vec<Name>,
    },
    Table {
        name: Name,
        key: Name,
        capacity: Name,
        fields: Vec<(Name, Name)>,
    },
}

#[derive(Debug)]
pub(super) struct Filter {
    pub name: Name,
    pub source: Name,
    pub row: Name,
    pub predicate: Expr,
}

#[derive(Debug)]
pub(super) struct Expr {
    pub span: Span,
    pub kind: Kind,
}

/// 写法随源码位置保留，不进入展开后的 IR。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LookupForm {
    Explicit,
    MustFind,
    MustMiss,
}

#[derive(Debug)]
pub(super) struct LookupCall {
    pub form: LookupForm,
    pub span: Span,
}

#[derive(Debug)]
pub(super) enum Kind {
    Bool(bool),
    Int(Name),
    Aggregate {
        table: Name,
        row: Name,
        predicate: Box<Expr>,
        sum: Option<(Name, Box<Expr>)>,
    },
    Text(String),
    Not(Box<Expr>),
    Member(Name, Name),
    Binary(Op, Box<Expr>, Box<Expr>),
    Forall {
        row: Name,
        table: Name,
        body: Box<Expr>,
    },
    If {
        condition: Box<Expr>,
        yes: Box<Expr>,
        no: Box<Expr>,
    },
    Match {
        table: Name,
        lookup: LookupCall,
        key: Box<Expr>,
        none: Box<Expr>,
        row: Name,
        some: Box<Expr>,
    },
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Op {
    Eq,
    Ne,
    Le,
    Add,
    Sub,
    And,
}

impl Join {
    pub fn pair(&self) -> Option<(&Name, &Name)> {
        let Kind::Binary(Op::Eq, left, right) = &self.condition.kind else {
            return None;
        };
        let (Kind::Member(l, a), Kind::Member(r, b)) = (&left.kind, &right.kind) else {
            return None;
        };
        (l.text == self.condition_rows.0.text && r.text == self.condition_rows.1.text)
            .then_some((a, b))
    }
}

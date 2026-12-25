//! 原型的源码树。所有区间为原始 UTF-8 的左闭右开字节位置。
pub(super) type Span = std::ops::Range<usize>;

#[derive(Debug)]
pub(super) struct Error {
    pub span: Span,
    pub message: &'static str,
}

#[derive(Debug)]
pub(super) struct Name {
    pub text: String,
    pub span: Span,
}

#[derive(Debug)]
pub(super) struct Program {
    pub types: Vec<Declaration>,
    pub name: Name,
    pub input: Port,
    pub output: Port,
    pub requires: Option<Expr>,
    pub ensures: Expr,
    pub filter: Option<Filter>,
    pub map_source: Name,
    pub map_row: Name,
    pub fields: Vec<(Name, Expr)>,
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

#[derive(Debug)]
pub(super) enum Kind {
    Bool(bool),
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

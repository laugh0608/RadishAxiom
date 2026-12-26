//! 独立指定编辑前后结构和结果。三种原件的生成器不读取这些候选。
use super::super::super::{Candidate, Function, Term, Term::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    Base,
    Insert,
    Append,
    Remove,
    Reorder,
    Parameter,
    Local,
    Swapped,
    WrongCall,
    Rename,
}

use Form::*;

pub(super) const EDITS: [(Form, Form); 8] = [
    (Base, Insert),
    (Base, Append),
    (Base, Remove),
    (Base, Reorder),
    (Base, Parameter),
    (Base, Local),
    (Swapped, Base),
    (WrongCall, Base),
];

#[derive(Clone, Copy, Debug)]
pub(super) struct Group {
    pub id: &'static str,
    pub prefix: &'static str,
    pub who: &'static str,
    pub guarantee: &'static str,
    pub swapped: &'static str,
    pub wrong_call: &'static str,
}

pub(super) const WORLD: Group = Group {
    id: "W",
    prefix: "Hello ",
    who: "World",
    guarantee: "Hello World",
    swapped: "WorldHello ",
    wrong_call: "Hello World",
};
pub(super) const ADA: Group = Group {
    id: "D",
    prefix: "Hello ",
    who: "Ada",
    guarantee: "Hello Ada",
    swapped: "AdaHello ",
    wrong_call: "Hello World",
};
pub(super) const EQUAL: Group = Group {
    id: "equal",
    prefix: "World",
    who: "World",
    guarantee: "WorldWorld",
    swapped: "WorldWorld",
    wrong_call: "WorldWorld",
};

fn helper(arity: usize, returned: Vec<Term>) -> Function {
    Function {
        arity,
        locals: vec![],
        returned,
    }
}

impl Form {
    pub fn expected(self, group: Group) -> Candidate {
        let fixed = || helper(1, vec![Literal("World".into())]);
        let identity = helper(1, vec![Slot(0)]);
        let pair = helper(2, vec![Slot(0), Slot(1)]);
        // 手算主调、嵌套调用的编号，包含未调用的定义。
        let (mut functions, outer, inner) = match self {
            Insert => (vec![fixed(), fixed(), identity, pair], 3, 2),
            Append => (vec![fixed(), identity, pair, fixed()], 2, 1),
            Remove => (vec![identity, pair], 1, 0),
            Reorder => (vec![identity, fixed(), pair], 2, 0),
            Parameter => (
                vec![fixed(), identity, helper(3, vec![Slot(1), Slot(2)])],
                2,
                1,
            ),
            WrongCall => (vec![fixed(), identity, pair], 2, 0),
            Base | Local | Rename | Swapped => (vec![fixed(), identity, pair], 2, 1),
        };
        let mut locals = vec![vec![Literal(group.prefix.into())]];
        if self == Local {
            locals.push(vec![Literal("World".into())]);
        }
        locals.push(vec![Literal(group.who.into())]);
        let who = if self == Local { 2 } else { 1 };
        let nested = vec![Call {
            function: inner,
            args: vec![vec![Slot(who)]],
        }];
        let args = match self {
            Swapped => vec![nested, vec![Slot(0)]],
            Parameter => vec![vec![Literal("!".into())], vec![Slot(0)], nested],
            _ => vec![vec![Slot(0)], nested],
        };
        functions.push(Function {
            arity: 0,
            locals,
            returned: vec![Call {
                function: outer,
                args,
            }],
        });
        Candidate {
            expected: group.guarantee.into(),
            functions,
        }
    }

    pub fn output(self, group: Group) -> &'static str {
        match self {
            Swapped => group.swapped,
            WrongCall => group.wrong_call,
            _ => group.guarantee,
        }
    }
}

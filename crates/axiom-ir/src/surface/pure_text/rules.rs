//! 在丢弃声明之前检查。入口负责解码、解析名字或序号，并保留各自的首错位置。
use super::{Function, Term};

pub const EXPRESSION_DEPTH: usize = 20;

type Check<T = ()> = Result<T, &'static str>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Helper,
    Main,
}

impl Role {
    pub fn parameter(self, index: usize) -> Check {
        match self {
            Self::Main => Err("main 不接受参数"),
            Self::Helper if index >= 16 => Err("每个辅助函数最多 16 个参数"),
            Self::Helper => Ok(()),
        }
    }

    pub fn guarantee(self, present: bool) -> Check {
        match (self, present) {
            (Self::Main, false) => Err("main 须显式声明一条返回值保证"),
            (Self::Helper, true) => Err("只有 main 声明保证"),
            _ => Ok(()),
        }
    }

    pub fn position(self, last: bool) -> Check {
        match (self, last) {
            (Self::Main, false) => Err("main 之后不能有其他声明或标记"),
            (Self::Helper, true) => Err("需要函数声明，末尾须有 main"),
            _ => Ok(()),
        }
    }
}

pub fn function(index: usize) -> Check {
    if index >= 32 {
        Err("包括 main 最多 32 个函数")
    } else {
        Ok(())
    }
}

pub fn local(index: usize) -> Check {
    if index >= 64 {
        Err("每个函数最多 64 个局部变量")
    } else {
        Ok(())
    }
}

pub fn parameter_type(ty: &str) -> Check {
    if ty == "Text" {
        Ok(())
    } else {
        Err("形参只支持公开 Text")
    }
}

pub fn return_type(ty: &str) -> Check {
    if ty == "Text" {
        Ok(())
    } else {
        Err("函数只能返回公开 Text")
    }
}

pub fn depth(remaining: usize) -> Check {
    if remaining == 0 {
        Err("文本表达式嵌套超过 20 层")
    } else {
        Ok(())
    }
}

// 两种入口都只能看见已完成的函数和已完成初始化的位置。
pub fn slot(index: Option<usize>, visible: usize) -> Check<Term> {
    index
        .filter(|i| *i < visible)
        .map(Term::Slot)
        .ok_or("只能读取本函数已声明的参数或局部变量")
}

pub fn callee(index: Option<usize>, defined: &[Function]) -> Check<(usize, usize)> {
    index
        .and_then(|i| defined.get(i).map(|f| (i, f.arity)))
        .ok_or("只允许调用已定义的纯文本辅助函数")
}

pub fn arity(expected: usize, supplied: usize) -> Check {
    match supplied.cmp(&expected) {
        std::cmp::Ordering::Less => Err("调用实参不足"),
        std::cmp::Ordering::Greater => Err("调用实参过多"),
        std::cmp::Ordering::Equal => Ok(()),
    }
}

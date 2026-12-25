//! 函数只读已绑定的位置。值按需复制，空串同样计入执行步数。
use super::{Candidate, Expression, SOURCE_LIMIT, Term};

type Value = Result<String, &'static str>;

struct Evaluation<'a> {
    program: &'a Candidate,
    steps: usize,
    bytes: usize,
}

impl Candidate {
    pub(super) fn run(&self) -> Value {
        let main = self.functions.len().checked_sub(1).ok_or("缺少 main")?;
        let mut eval = Evaluation {
            program: self,
            steps: 65_536,
            bytes: 1 << 20,
        };
        eval.call(main, Vec::new(), 0)
    }
}

impl Evaluation<'_> {
    fn call(&mut self, index: usize, mut slots: Vec<String>, depth: usize) -> Value {
        let function = self.program.functions.get(index).ok_or("未绑定调用")?;
        if slots.len() != function.arity {
            return Err("实参数量与定义不一致");
        }
        for local in &function.locals {
            let value = self.expression(local, &slots, depth)?;
            slots.push(value);
        }
        self.expression(&function.returned, &slots, depth)
    }

    fn expression(&mut self, expr: &Expression, slots: &[String], depth: usize) -> Value {
        if depth >= 64 {
            return Err("表达式求值深度超过 64 层");
        }
        let mut value = String::new();
        for term in expr {
            self.steps = self.steps.checked_sub(1).ok_or("纯文本求值步数超限")?;
            let called;
            let part = match term {
                Term::Literal(text) => text,
                Term::Slot(slot) => slots.get(*slot).ok_or("局部值未绑定")?,
                Term::Call { function, args } => {
                    let mut params = Vec::with_capacity(args.len());
                    for arg in args {
                        params.push(self.expression(arg, slots, depth + 1)?);
                    }
                    called = self.call(*function, params, depth + 1)?;
                    &called
                }
            };
            if part.len() > SOURCE_LIMIT - value.len() {
                return Err("纯文本表达式结果超过 64 KiB");
            }
            self.bytes = self
                .bytes
                .checked_sub(part.len())
                .ok_or("累计文本超过 1 MiB")?;
            value
                .try_reserve(part.len())
                .map_err(|_| "纯文本缓冲区分配失败")?;
            value.push_str(part);
        }
        Ok(value)
    }
}

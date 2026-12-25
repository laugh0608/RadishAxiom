//! 仅允许引用先前已绑定的名字。函数体一经解析，求值无需重新按名字查找。
use super::{DEPTH, Error, Name, Parsed, Parser, Span, TextEntry};
use crate::surface::pure_text::{Expression, Function, Names, Term, TextGoal};

const MAX_FUNCTIONS: usize = 32;
const MAX_PARAMS: usize = 16;
const MAX_LOCALS: usize = 64;

#[derive(Default)]
struct Module {
    functions: Vec<Function>,
    names: Vec<Names>,
    sites: Vec<(TextGoal, Span)>,
}

impl Module {
    fn index(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|f| f.name == name)
    }

    fn binding(&self, name: &Name, scope: Option<&Names>) -> Parsed<()> {
        if matches!(name.text.as_str(), "fn" | "Text" | "result" | "println")
            || self.index(&name.text).is_some()
            || scope.is_some_and(|s| {
                name.text == "main" || name.text == s.name || s.slots.contains(&name.text)
            })
        {
            return Err(Error {
                span: name.span.clone(),
                message: "不能重复定义、遮蔽或使用保留名称",
            });
        }
        Ok(())
    }
}

impl Parser<'_> {
    pub(super) fn text_entry(mut self, source: &str) -> Parsed<TextEntry> {
        let mut module = Module::default();
        loop {
            if module.functions.len() == MAX_FUNCTIONS {
                return Err(self.peek().error("包括 main 最多 32 个函数"));
            }
            let start = self.peek().start;
            self.expect("fn", "需要函数声明，末尾须有 main")?;
            let name = self.name()?;
            module.binding(&name, None)?;
            let main = name.text == "main";
            let mut scope = Names {
                name: name.text,
                slots: Vec::new(),
            };
            self.parameters(&module, &mut scope, main)?;
            let arity = scope.slots.len();
            self.expect("->", "必须声明 -> Text")?;
            self.expect("Text", "函数只能返回公开 Text")?;
            let signature = if main {
                TextGoal::Entry
            } else {
                TextGoal::Helper
            };
            module.sites.push((signature, start..self.end));

            let start = self.peek().start;
            self.empty_effects()?;
            module.sites.push((TextGoal::EmptyEffects, start..self.end));
            let expected = if main {
                let start = self.peek().start;
                self.expect("ensures", "main 须显式声明一条返回值保证")?;
                self.expect("result", "保证左侧须为 result")?;
                self.expect("==", "保证须比较 result == 文本")?;
                let expected = self.text_value("保证右侧须为文本字面量")?;
                module
                    .sites
                    .push((TextGoal::Postcondition, start..self.end));
                Some(expected)
            } else {
                None
            };

            self.expect("{", "函数体缺少左花括号，只有 main 声明保证")?;
            let mut locals = Vec::new();
            while self.peek().raw == "let" {
                if locals.len() == MAX_LOCALS {
                    return Err(self.peek().error("每个函数最多 64 个局部变量"));
                }
                let start = self.peek().start;
                self.eat("let");
                let local = self.name()?;
                module.binding(&local, Some(&scope))?;
                self.expect("=", "let 需要 = 和文本表达式")?;
                // 右侧通过后才允许在后续表达式中读取该值。
                locals.push(self.text_expression(&mut module, &scope, DEPTH)?);
                scope.slots.push(local.text);
                module.sites.push((TextGoal::Binding, start..self.end));
            }
            let start = self.peek().start;
            self.expect("return", "函数体末尾须有一次 return")?;
            let returned = self.text_expression(&mut module, &scope, DEPTH)?;
            let goal = if main {
                TextGoal::UniqueReturn
            } else {
                TextGoal::HelperReturn
            };
            module.sites.push((goal, start..self.end));
            self.expect("}", "唯一返回值后需要右花括号")?;
            module.functions.push(Function {
                arity,
                locals,
                returned,
            });
            module.names.push(scope);
            if let Some(expected) = expected {
                if !self.tokens.is_empty() {
                    return Err(self.peek().error("main 之后不能有其他声明或标记"));
                }
                return Ok(TextEntry::new(
                    source,
                    expected,
                    module.functions,
                    module.names,
                    module.sites,
                ));
            }
        }
    }

    fn parameters(&mut self, module: &Module, scope: &mut Names, main: bool) -> Parsed<()> {
        self.expect("(", "函数名后需要 (")?;
        if main {
            return self.expect(")", "main 不接受参数");
        }
        if self.eat(")") {
            return Ok(());
        }
        loop {
            if scope.slots.len() == MAX_PARAMS {
                return Err(self.peek().error("每个辅助函数最多 16 个参数"));
            }
            let name = self.name()?;
            module.binding(&name, Some(scope))?;
            self.expect(":", "形参需要类型声明")?;
            self.expect("Text", "形参只支持公开 Text")?;
            scope.slots.push(name.text);
            if self.eat(")") {
                return Ok(());
            }
            self.expect(",", "参数之间需要逗号，末尾需要右括号")?;
        }
    }

    fn text_expression(
        &mut self,
        module: &mut Module,
        scope: &Names,
        depth: usize,
    ) -> Parsed<Expression> {
        if depth == 0 {
            return Err(self.peek().error("文本表达式嵌套超过 20 层"));
        }
        let start = self.peek().start;
        let mut terms = Vec::new();
        loop {
            if self.peek().raw.starts_with('"') {
                terms.push(Term::Literal(self.text_value("需要文本字面量")?));
            } else {
                let name = self.name()?;
                if self.eat("(") {
                    let function = module.index(&name.text).ok_or(Error {
                        span: name.span.clone(),
                        message: "只允许调用已定义的纯文本辅助函数",
                    })?;
                    let arity = module.functions[function].arity;
                    let mut args = Vec::new();
                    if !self.eat(")") {
                        loop {
                            if args.len() == arity {
                                return Err(self.peek().error("调用实参过多"));
                            }
                            args.push(self.text_expression(module, scope, depth - 1)?);
                            if self.eat(")") {
                                break;
                            }
                            self.expect(",", "实参之间需要逗号，末尾需要右括号")?;
                        }
                    }
                    if args.len() != arity {
                        return Err(Error {
                            span: name.span,
                            message: "调用实参不足",
                        });
                    }
                    module
                        .sites
                        .push((TextGoal::Call(function), name.span.start..self.end));
                    terms.push(Term::Call { function, args });
                } else {
                    let slot = scope
                        .slots
                        .iter()
                        .position(|s| *s == name.text)
                        .ok_or(Error {
                            span: name.span,
                            message: "只能读取本函数已声明的参数或局部变量",
                        })?;
                    terms.push(Term::Slot(slot));
                }
            }
            if !self.eat("+") {
                break;
            }
        }
        if terms.len() > 1 {
            module.sites.push((TextGoal::Concat, start..self.end));
        }
        Ok(terms)
    }
}

//! 仅允许引用先前已绑定的名字。函数体一经解析，求值无需重新按名字查找。
use super::{Error, Name, Parsed, Parser, Span, TextEntry};
use crate::surface::pure_text::{
    Expression, Function, Names, Term, TextGoal,
    rules::{self, EXPRESSION_DEPTH, Role},
};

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
        if super::text_reserved(&name.text)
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
    fn here<T>(&self, check: Result<T, &'static str>) -> Parsed<T> {
        check.map_err(|message| self.peek().error(message))
    }

    fn text_type(&mut self, check: fn(&str) -> Result<(), &'static str>) -> Parsed<()> {
        let ty = self.peek().raw;
        self.here(check(ty))?;
        self.eat(ty);
        Ok(())
    }

    pub(super) fn text_entry(mut self, source: &str) -> Parsed<TextEntry> {
        let mut module = Module::default();
        loop {
            self.here(rules::function(module.functions.len()))?;
            let start = self.peek().start;
            self.expect("fn", "需要函数声明，末尾须有 main")?;
            let name = self.name()?;
            module.binding(&name, None)?;
            let role = if name.text == "main" {
                Role::Main
            } else {
                Role::Helper
            };
            let mut scope = Names {
                name: name.text,
                slots: Vec::new(),
            };
            self.parameters(&module, &mut scope, role)?;
            let arity = scope.slots.len();
            self.expect("->", "必须声明 -> Text")?;
            self.text_type(rules::return_type)?;
            let signature = if role == Role::Main {
                TextGoal::Entry
            } else {
                TextGoal::Helper
            };
            module.sites.push((signature, start..self.end));

            let start = self.peek().start;
            self.empty_effects()?;
            module.sites.push((TextGoal::EmptyEffects, start..self.end));
            let expected = if role == Role::Main {
                self.here(role.guarantee(self.peek().raw == "ensures"))?;
                let start = self.peek().start;
                self.eat("ensures");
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
                self.here(rules::local(locals.len()))?;
                let start = self.peek().start;
                self.eat("let");
                let local = self.name()?;
                module.binding(&local, Some(&scope))?;
                self.expect("=", "let 需要 = 和文本表达式")?;
                // 右侧通过后才允许在后续表达式中读取该值。
                locals.push(self.text_expression(&mut module, &scope, EXPRESSION_DEPTH)?);
                scope.slots.push(local.text);
                module.sites.push((TextGoal::Binding, start..self.end));
            }
            let start = self.peek().start;
            self.expect("return", "函数体末尾须有一次 return")?;
            let returned = self.text_expression(&mut module, &scope, EXPRESSION_DEPTH)?;
            let goal = if role == Role::Main {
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
                self.here(role.position(self.tokens.is_empty()))?;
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

    fn parameters(&mut self, module: &Module, scope: &mut Names, role: Role) -> Parsed<()> {
        self.expect("(", "函数名后需要 (")?;
        if self.eat(")") {
            return Ok(());
        }
        loop {
            self.here(role.parameter(scope.slots.len()))?;
            let name = self.name()?;
            module.binding(&name, Some(scope))?;
            self.expect(":", "形参需要类型声明")?;
            self.text_type(rules::parameter_type)?;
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
        self.here(rules::depth(depth))?;
        let start = self.peek().start;
        let mut terms = Vec::new();
        loop {
            if self.peek().raw.starts_with('"') {
                terms.push(Term::Literal(self.text_value("需要文本字面量")?));
            } else {
                let name = self.name()?;
                if self.eat("(") {
                    let (function, arity) =
                        rules::callee(module.index(&name.text), &module.functions).map_err(
                            |message| Error {
                                span: name.span.clone(),
                                message,
                            },
                        )?;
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
                    rules::arity(arity, args.len()).map_err(|message| Error {
                        span: name.span.clone(),
                        message,
                    })?;
                    module
                        .sites
                        .push((TextGoal::Call(function), name.span.start..self.end));
                    terms.push(Term::Call { function, args });
                } else {
                    let index = scope.slots.iter().position(|s| *s == name.text);
                    terms.push(
                        rules::slot(index, scope.slots.len()).map_err(|message| Error {
                            span: name.span,
                            message,
                        })?,
                    );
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

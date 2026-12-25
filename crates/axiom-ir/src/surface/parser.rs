//! A 类写法的有限子集。语法阶段保留声明次序和原始位置，不推断或修正作者意图。
use super::ast::*;
use super::pure_text::{TextEntry, TextSpans};
use crate::json::{self, JsonLimits, Value};
use lexer::Token;

mod body;
mod lexer;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_short;

pub(super) const SOURCE_LIMIT: usize = 64 * 1024;
const DEPTH: usize = 20;

type Parsed<T> = Result<T, Error>;

pub(super) fn parse(source: &str) -> Result<Program, Error> {
    let tokens = lexer::lex(source)?;
    Parser::new(&tokens, source.len()).program()
}

pub(super) enum ParsedEntry {
    Transform(Box<Program>),
    Text(TextEntry),
}

pub(super) fn parse_entry(source: &str) -> Parsed<ParsedEntry> {
    let tokens = lexer::lex(source)?;
    let parser = Parser::new(&tokens, source.len());
    if parser.peek().raw == "fn" {
        parser.text_entry(source).map(ParsedEntry::Text)
    } else {
        parser.program().map(Box::new).map(ParsedEntry::Transform)
    }
}

struct Parser<'a> {
    tokens: &'a [Token<'a>],
    eof: usize,
    end: usize,
}

fn reserved(name: &str) -> bool {
    matches!(
        name,
        "type"
            | "Int"
            | "enum"
            | "table"
            | "key"
            | "capacity"
            | "public"
            | "sensitive"
            | "transform"
            | "effects"
            | "requires"
            | "ensures"
            | "forall"
            | "in"
            | "if"
            | "else"
            | "match"
            | "lookup"
            | "none"
            | "some"
            | "true"
            | "false"
            | "let"
            | "filter"
            | "return"
            | "map"
            | "and"
            | "not"
    )
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token<'a>], eof: usize) -> Self {
        Self {
            tokens,
            eof,
            end: 0,
        }
    }

    fn peek(&self) -> Token<'a> {
        self.tokens.first().copied().unwrap_or(Token {
            raw: "",
            start: self.eof,
        })
    }

    fn eat(&mut self, token: &str) -> bool {
        if let Some((first, rest)) = self.tokens.split_first()
            && first.raw == token
        {
            self.end = first.span().end;
            self.tokens = rest;
            return true;
        }
        false
    }

    fn expect(&mut self, token: &str, message: &'static str) -> Parsed<()> {
        if self.eat(token) {
            Ok(())
        } else {
            Err(self.peek().error(message))
        }
    }

    fn text_value(&mut self, message: &'static str) -> Parsed<String> {
        let token = self.peek();
        if !token.raw.starts_with('"') {
            return Err(token.error(message));
        }
        let value = literal(token)?;
        self.eat(token.raw);
        Ok(value)
    }

    // 两处文本分别解码，不折叠相等的字面量，也不在这里判等。
    fn text_entry(mut self, source: &str) -> Parsed<TextEntry> {
        let start = self.peek().start;
        self.expect("fn", "入口需要 fn")?;
        self.expect("main", "仅支持 main 入口")?;
        self.expect("(", "main 后需要 (")?;
        self.expect(")", "main 不接受参数")?;
        self.expect("->", "必须声明 -> Text")?;
        self.expect("Text", "main 只能返回公开 Text")?;
        let signature = start..self.end;
        let start = self.peek().start;
        self.empty_effects()?;
        let effects = start..self.end;
        let start = self.peek().start;
        self.expect("ensures", "须显式声明一条返回值保证")?;
        self.expect("result", "保证左侧须为 result")?;
        self.expect("==", "保证须比较 result == 文本")?;
        let expected = self.text_value("保证右侧须为文本字面量")?;
        let guarantee = start..self.end;
        self.expect("{", "保证后需要函数体左花括号")?;
        let start = self.peek().start;
        self.expect("return", "函数体只支持一次 return")?;
        let returned = self.text_value("return 只接受文本字面量")?;
        let body = start..self.end;
        self.expect("}", "唯一返回值后需要右花括号")?;
        if !self.tokens.is_empty() {
            return Err(self.peek().error("main 之后不能有其他声明或标记"));
        }
        Ok(TextEntry::new(
            source,
            expected,
            returned,
            TextSpans {
                signature,
                effects,
                guarantee,
                body,
            },
        ))
    }

    fn empty_effects(&mut self) -> Parsed<()> {
        self.expect("effects", "须显式声明 effects []")?;
        self.expect("[", "须显式声明 effects []")?;
        self.expect("]", "原型仅支持空效果")
    }

    fn name(&mut self) -> Parsed<Name> {
        let token = self.peek();
        if !token
            .raw
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        {
            return Err(token.error("此处需要标识符"));
        }
        if reserved(token.raw) {
            return Err(token.error("关键字不能用作标识符"));
        }
        self.eat(token.raw);
        Ok(Name {
            span: token.span(),
            text: token.raw.to_owned(),
        })
    }

    fn number(&mut self) -> Parsed<Name> {
        let token = self.peek();
        if !token.raw.as_bytes().first().is_some_and(u8::is_ascii_digit)
            || token.raw.len() > 1 && token.raw.starts_with('0')
        {
            return Err(token.error("需要不含前导零的非负整数"));
        }
        self.eat(token.raw);
        Ok(Name {
            span: token.span(),
            text: token.raw.to_owned(),
        })
    }

    fn list<T>(&mut self, item: impl Fn(&mut Self) -> Parsed<T>) -> Parsed<Vec<T>> {
        self.expect("{", "列表缺少左花括号")?;
        let mut items = Vec::new();
        loop {
            items.push(item(self)?);
            if self.eat("}") {
                return Ok(items);
            }
            self.expect(",", "成员之间需要逗号，列表末尾需要右花括号")?;
            if self.eat("}") {
                return Ok(items);
            }
        }
    }

    fn declaration(&mut self) -> Parsed<Declaration> {
        if self.eat("type") {
            let name = self.name()?;
            self.expect("=", "别名后需要等号")?;
            self.expect("Int", "别名只支持有界 Int")?;
            self.expect("<", "Int 需要 <下界..=上界>")?;
            let lower = self.number()?;
            self.expect("..=", "整数范围需要闭区间 ..=")?;
            let upper = self.number()?;
            self.expect(">", "整数范围缺少右尖括号")?;
            Ok(Declaration::Int { name, lower, upper })
        } else if self.eat("enum") {
            Ok(Declaration::Enum {
                name: self.name()?,
                members: self.list(Self::name)?,
            })
        } else {
            self.expect("table", "需要类型、表或转换声明")?;
            let name = self.name()?;
            self.expect("key", "表须显式声明 key")?;
            self.expect("(", "key 后需要左括号")?;
            let key = self.name()?;
            self.expect(")", "key 仅支持一个字段，末尾需要右括号")?;
            self.expect("capacity", "表须显式声明 capacity")?;
            self.expect("(", "capacity 后需要左括号")?;
            let capacity = self.number()?;
            self.expect(")", "容量后需要右括号")?;
            let fields = self.list(|p| {
                let name = p.name()?;
                p.expect(":", "字段名后需要冒号")?;
                p.expect("public", "原型仅支持显式 public 字段")?;
                Ok((name, p.name()?))
            })?;
            Ok(Declaration::Table {
                name,
                key,
                capacity,
                fields,
            })
        }
    }

    fn port(&mut self) -> Parsed<Port> {
        let name = self.name()?;
        self.expect(":", "端口名后需要冒号")?;
        Ok(Port {
            name,
            table: self.name()?,
        })
    }

    fn program(mut self) -> Parsed<Program> {
        let mut types = Vec::new();
        while matches!(self.peek().raw, "type" | "enum" | "table") {
            types.push(self.declaration()?);
        }
        self.expect("transform", "缺少 transform 声明")?;
        let name = self.name()?;
        self.expect("(", "转换名后需要左括号")?;
        let input = self.port()?;
        let right = self.eat(",").then(|| self.port()).transpose()?;
        self.expect(")", "原型最多支持两个输入，末尾需要右括号")?;
        self.expect("->", "需要 -> 和具名输出")?;
        let output = self.port()?;
        self.empty_effects()?;
        let requires = if self.eat("requires") {
            Some(self.block(DEPTH)?.0)
        } else {
            None
        };
        self.expect("ensures", "须显式声明一个 ensures")?;
        let ensures = self.block(DEPTH)?.0;
        self.expect("{", "转换主体缺少左花括号")?;
        let body = self.body()?;
        self.expect("}", "转换主体缺少右花括号")?;
        if !self.tokens.is_empty() {
            return Err(self.peek().error("转换结束后有多余内容"));
        }
        Ok(Program {
            types,
            name,
            input,
            right,
            output,
            requires,
            ensures,
            body,
        })
    }
}

const TOO_DEEP: &str = "表达式嵌套或运算链超过 20 层";

fn infix(raw: &str) -> Option<(u8, Op)> {
    Some(match raw {
        "and" | "&&" => (1, Op::And),
        "==" => (2, Op::Eq),
        "!=" => (2, Op::Ne),
        "<=" => (2, Op::Le),
        "+" => (3, Op::Add),
        "-" => (3, Op::Sub),
        _ => return None,
    })
}

fn literal(token: Token<'_>) -> Parsed<String> {
    let limits = JsonLimits {
        max_input_bytes: SOURCE_LIMIT,
        max_values: 1,
        max_nesting: 1,
    };
    match json::parse(token.raw.as_bytes(), limits) {
        Ok(Value::String(s)) => Ok(s),
        _ => Err(token.error("文本中的控制字符或转义无效")),
    }
}

impl Parser<'_> {
    // remaining 限制递归调用。另跟踪已构造的高度，避免长左结合链绕开递归上限。
    fn expr(&mut self, min: u8, remaining: usize) -> Parsed<(Expr, usize)> {
        if remaining == 0 {
            return Err(self.peek().error(TOO_DEEP));
        }
        let (mut left, mut height) = self.atom(remaining - 1)?;
        let mut comparison = false;
        while let Some((level, op)) = infix(self.peek().raw) {
            if level < min {
                break;
            }
            if level == 2 && comparison {
                return Err(self.peek().error("链式比较需要显式括号或拆分为多个条件"));
            }
            comparison = level == 2;
            let operator = self.peek();
            self.eat(operator.raw);
            let (right, rhs_height) = self.expr(level + 1, remaining - 1)?;
            height = 1 + height.max(rhs_height);
            if height > remaining {
                return Err(operator.error(TOO_DEEP));
            }
            left = Expr {
                span: left.span.start..right.span.end,
                kind: Kind::Binary(op, Box::new(left), Box::new(right)),
            };
        }
        Ok((left, height))
    }

    fn block(&mut self, budget: usize) -> Parsed<(Expr, usize)> {
        self.expect("{", "表达式块缺少左花括号")?;
        let nested = self.assertion(budget)?;
        self.expect("}", "表达式块缺少右花括号")?;
        Ok(nested)
    }

    // 在整条断言的边界展开，不允许从短写中单独取值。
    // 不预留方法名，行字段和枚举成员仍可与方法同名。
    fn assertion(&mut self, budget: usize) -> Parsed<(Expr, usize)> {
        let [_, dot, method, open, ..] = self.tokens else {
            return self.expr(1, budget);
        };
        if dot.raw != "." || open.raw != "(" || !matches!(method.raw, "must_find" | "must_miss") {
            return self.expr(1, budget);
        }
        let miss = method.raw == "must_miss";
        if budget < (if miss { 2 } else { 3 }) {
            return Err(self.peek().error(TOO_DEEP));
        }
        let table = self.name()?;
        self.expect(".", "查找需要表名和点号")?;
        let method = self.name()?;
        self.expect("(", "查找后需要左括号")?;
        let (key, key_height) = self.expr(1, budget - 1)?;
        self.expect(")", "查找只接受一个键")?;

        // 源码中不能拼写这个名字。每处调用独立绑定，避免捕获右侧的用户行。
        let row = Name {
            text: format!("#found@{}", method.span.start),
            span: method.span.clone(),
        };
        let (some, height) = if miss {
            (
                Expr {
                    span: method.span.clone(),
                    kind: Kind::Bool(false),
                },
                1,
            )
        } else {
            self.found_equality(&row, budget - 1)?
        };
        if !matches!(self.peek().raw, "}" | ",") {
            return Err(self
                .peek()
                .error("查找简写须独占一条断言，复合条件请写完整 match"));
        }
        let none = Expr {
            span: method.span,
            kind: Kind::Bool(miss),
        };
        let expr = Expr {
            span: table.span.start..self.end,
            kind: Kind::Match {
                table,
                key: Box::new(key),
                none: Box::new(none),
                row,
                some: Box::new(some),
            },
        };
        Ok((expr, key_height.max(height) + 1))
    }

    fn found_equality(&mut self, row: &Name, budget: usize) -> Parsed<(Expr, usize)> {
        self.expect(".", "must_find 后须指定要比较的字段")?;
        let field = self.name()?;
        self.expect("==", "must_find 只支持完整的字段等式")?;
        // match 和命中时的等式各占一层。右侧可使用加减法，不能吃掉下一个条件。
        let (rhs, height) = self.expr(3, budget - 1)?;
        let left = Expr {
            span: row.span.start..field.span.end,
            kind: Kind::Member(row.clone(), field),
        };
        let eq = Expr {
            span: row.span.start..rhs.span.end,
            kind: Kind::Binary(Op::Eq, Box::new(left), Box::new(rhs)),
        };
        Ok((eq, height + 1))
    }

    fn atom(&mut self, budget: usize) -> Parsed<(Expr, usize)> {
        let token = self.peek();
        let (kind, child_height) = match token.raw {
            "(" => {
                self.eat("(");
                let (mut expr, height) = self.expr(1, budget)?;
                self.expect(")", "子表达式缺少右括号")?;
                expr.span = token.start..self.end;
                return Ok((expr, height + 1));
            }
            "not" => {
                self.eat("not");
                let (value, h) = self.expr(4, budget)?;
                (Kind::Not(Box::new(value)), h)
            }
            "true" | "false" => {
                self.eat(token.raw);
                (Kind::Bool(token.raw == "true"), 0)
            }
            word if word.starts_with('"') => {
                self.eat(token.raw);
                (Kind::Text(literal(token)?), 0)
            }
            word if word.as_bytes().first().is_some_and(u8::is_ascii_digit) => {
                (Kind::Int(self.number()?), 0)
            }
            "forall" => {
                self.eat("forall");
                let row = self.name()?;
                self.expect("in", "forall 行名后需要 in")?;
                let table = self.name()?;
                let (body, h) = self.block(budget)?;
                (
                    Kind::Forall {
                        row,
                        table,
                        body: Box::new(body),
                    },
                    h,
                )
            }
            "if" => {
                self.eat("if");
                let (condition, c) = self.expr(1, budget)?;
                let (yes, a) = self.block(budget)?;
                self.expect("else", "if 须显式给出 else 分支")?;
                let (no, b) = self.block(budget)?;
                (
                    Kind::If {
                        condition: Box::new(condition),
                        yes: Box::new(yes),
                        no: Box::new(no),
                    },
                    c.max(a).max(b),
                )
            }
            "match" => self.lookup(budget)?,
            _ => {
                let name = self.name()?;
                self.expect(".", "此处需要行字段或枚举成员")?;
                let member = self.name()?;
                // 有左括号才是调用。同名字段、枚举成员仍按普通成员解析。
                if self.eat("(") {
                    self.aggregate(name, member, budget)?
                } else {
                    (Kind::Member(name, member), 0)
                }
            }
        };
        Ok((
            Expr {
                span: token.start..self.end,
                kind,
            },
            child_height + 1,
        ))
    }

    fn aggregate(&mut self, table: Name, method: Name, budget: usize) -> Parsed<(Kind, usize)> {
        let is_sum = match method.text.as_str() {
            "count_where" => false,
            "sum_where" => true,
            "must_miss" => {
                return Err(Error {
                    span: method.span,
                    message: "must_miss 须独占一条断言",
                });
            }
            "must_find" => {
                return Err(Error {
                    span: method.span,
                    message: "must_find 须作为完整的字段等式，不能单独取值",
                });
            }
            _ => {
                return Err(Error {
                    span: method.span,
                    message: "此处仅支持 count_where 或 sum_where 调用",
                });
            }
        };
        let row = self.name()?;
        self.expect("=>", "聚合条件的行名后需要 =>")?;
        let (predicate, mut height) = self.expr(1, budget)?;
        let sum = if is_sum {
            self.expect(",", "sum_where 需要逗号和取值表达式")?;
            let value_row = self.name()?;
            self.expect("=>", "求和取值的行名后需要 =>")?;
            let (value, h) = self.expr(1, budget)?;
            height = height.max(h);
            Some((value_row, Box::new(value)))
        } else {
            None
        };
        self.expect(")", "聚合表达式缺少右括号")?;
        Ok((
            Kind::Aggregate {
                table,
                row,
                predicate: Box::new(predicate),
                sum,
            },
            height,
        ))
    }

    fn lookup(&mut self, budget: usize) -> Parsed<(Kind, usize)> {
        self.eat("match");
        let table = self.name()?;
        self.expect(".", "match 只支持具名表的 lookup")?;
        self.expect("lookup", "需要 lookup")?;
        self.expect("(", "lookup 后需要左括号")?;
        let (key, k) = self.expr(1, budget)?;
        self.expect(")", "lookup 仅支持单键，末尾需要右括号")?;
        self.expect("{", "查找分支缺少左花括号")?;
        self.expect("none", "首个分支须为 none")?;
        self.expect("=>", "none 后需要 =>")?;
        let (none, n) = self.expr(1, budget)?;
        self.expect(",", "none 与 some 分支之间需要逗号")?;
        self.expect("some", "缺少 some 分支")?;
        self.expect("(", "some 后需要左括号")?;
        let row = self.name()?;
        self.expect(")", "命中行名后需要右括号")?;
        self.expect("=>", "some 绑定后需要 =>")?;
        let (some, s) = self.assertion(budget)?;
        self.eat(",");
        self.expect("}", "查找分支缺少右花括号")?;
        Ok((
            Kind::Match {
                table,
                key: Box::new(key),
                none: Box::new(none),
                row,
                some: Box::new(some),
            },
            k.max(n).max(s),
        ))
    }
}

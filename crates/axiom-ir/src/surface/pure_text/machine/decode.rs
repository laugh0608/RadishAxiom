//! JSON 解码仅在此处发生。调用方选择位置或符号，均按声明顺序构造相同的候选。
use super::super::{
    Candidate, Expression, Function, Term, TextGoal,
    rules::{self, Role},
};
use super::{Checked, Failure, LIMITS, Machine, Site};
use crate::json::{self, Value};
use crate::surface::{check_empty_effects, parser::text_reserved, raw_digest};

struct Node<'a> {
    value: &'a Value,
    path: String,
}

impl<'a> Node<'a> {
    fn error(&self, reason: &'static str) -> Failure {
        Failure::Static {
            path: self.path.clone(),
            reason,
        }
    }

    fn check<T>(&self, result: Result<T, &'static str>) -> Checked<T> {
        result.map_err(|reason| self.error(reason))
    }

    fn site(&self, goal: TextGoal) -> Site {
        let definition = match goal {
            TextGoal::Call(index) => Some(format!("/functions/{index}")),
            _ => None,
        };
        Site {
            goal,
            path: self.path.clone(),
            definition,
        }
    }

    fn fields(&self, allowed: &[&str]) -> Checked<()> {
        let Value::Object(members) = self.value else {
            return Err(self.error("需要对象"));
        };
        if members
            .iter()
            .any(|(key, _, _)| !allowed.contains(&key.as_str()))
        {
            return Err(self.error("含未声明的成员"));
        }
        Ok(())
    }

    fn get(&self, name: &str) -> Option<Node<'a>> {
        let Value::Object(members) = self.value else {
            return None;
        };
        let (_, value, _) = members.iter().find(|(key, _, _)| key == name)?;
        Some(Node {
            value,
            path: format!("{}/{name}", self.path),
        })
    }

    fn field(&self, name: &'static str) -> Checked<Node<'a>> {
        // 缺项没有自己的位置，报告持有它的对象及所缺成员。
        self.get(name).ok_or_else(|| {
            self.error(match name {
                "functions" => "缺少 functions",
                "role" => "缺少 role",
                "symbol" => "缺少 symbol",
                "type" => "缺少 type",
                "value" => "缺少 value",
                "params" => "缺少 params",
                "result" => "缺少 result",
                "effects" => "缺少 effects",
                "locals" => "缺少 locals",
                "return" => "缺少 return",
                "args" => "缺少 args",
                _ => "缺少表达式种类",
            })
        })
    }

    fn items(&self) -> Checked<impl ExactSizeIterator<Item = Node<'a>> + '_> {
        let Value::Array(items) = self.value else {
            return Err(self.error("需要数组"));
        };
        Ok(items.iter().enumerate().map(|(i, value)| Node {
            value,
            path: format!("{}/{i}", self.path),
        }))
    }

    fn text(&self) -> Checked<&'a str> {
        match self.value {
            Value::String(value) => Ok(value),
            _ => Err(self.error("需要字符串")),
        }
    }

    fn index(&self) -> Checked<usize> {
        let text = self.text()?;
        if text.is_empty()
            || text.len() > 20
            || (text.len() > 1 && text.starts_with('0'))
            || !text.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(self.error("需要无前导零的无符号十进制序号"));
        }
        text.parse().map_err(|_| self.error("序号溢出"))
    }

    fn identifier(&self) -> Checked<&'a str> {
        let name = self.text()?;
        let mut bytes = name.bytes();
        if !bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            || !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(self.error("符号须为 ASCII 标识符"));
        }
        if text_reserved(name) {
            return Err(self.error("不能使用保留名称"));
        }
        Ok(name)
    }

    fn reference(&self, names: Option<&[String]>) -> Checked<Option<usize>> {
        if let Some(names) = names {
            let symbol = self.identifier()?;
            Ok(names.iter().position(|s| s == symbol))
        } else {
            self.index().map(Some)
        }
    }
}

// 名称仅在读取这一份原件时有效。声明先检查重名，实际可见范围取决于
// 已完成的函数数及已完成初始化的位置数，当前函数和局部值不能引用自身。
#[derive(Default)]
struct Symbols {
    functions: Vec<String>,
    slots: Vec<String>,
}

impl Symbols {
    fn function(&mut self, node: &Node<'_>, role: Role) -> Checked<()> {
        let field = node.field("symbol")?;
        let name = field.identifier()?;
        if (role == Role::Main) != (name == "main") {
            return Err(field.error("入口必须命名为 main，辅助函数禁止使用 main"));
        }
        if self.functions.iter().any(|s| s == name) {
            return Err(field.error("不能重复定义函数"));
        }
        self.functions.push(name.to_owned());
        self.slots.clear();
        Ok(())
    }

    fn binding(&mut self, node: &Node<'_>) -> Checked<()> {
        let field = node.field("symbol")?;
        let name = field.identifier()?;
        if name == "main" || self.functions.iter().chain(&self.slots).any(|s| s == name) {
            return Err(field.error("不能重复定义、遮蔽或使用保留名称"));
        }
        self.slots.push(name.to_owned());
        Ok(())
    }
}

struct Scope<'a> {
    defined: &'a [Function],
    visible: usize,
    symbols: Option<&'a mut Symbols>,
    sites: &'a mut Vec<Site>,
}

impl Scope<'_> {
    fn expression(&mut self, node: &Node<'_>, remaining: usize) -> Checked<Expression> {
        node.check(rules::depth(remaining))?;
        let items = node.items()?;
        if items.len() == 0 {
            return Err(node.error("表达式至少需要一项"));
        }
        if items.len() > 1 {
            self.sites.push(node.site(TextGoal::Concat));
        }
        let mut terms = Vec::new();
        for item in items {
            if let Some(value) = item.get("text") {
                item.fields(&["text"])?;
                terms.push(Term::Literal(value.text()?.to_owned()));
            } else if let Some(slot) = item.get("slot") {
                item.fields(&["slot"])?;
                let index = slot.reference(self.symbols.as_ref().map(|s| s.slots.as_slice()))?;
                terms.push(slot.check(rules::slot(index, self.visible))?);
            } else {
                item.fields(&["call", "args"])?;
                let call = item.field("call")?;
                let index =
                    call.reference(self.symbols.as_ref().map(|s| s.functions.as_slice()))?;
                let (function, arity) = call.check(rules::callee(index, self.defined))?;
                let arguments = item.field("args")?;
                let supplied = arguments.items()?;
                arguments.check(rules::arity(arity, supplied.len()))?;
                self.sites.push(call.site(TextGoal::Call(function)));
                let mut args = Vec::new();
                for arg in supplied {
                    args.push(self.expression(&arg, remaining - 1)?);
                }
                terms.push(Term::Call { function, args });
            }
        }
        Ok(terms)
    }

    fn body(&mut self, node: &Node<'_>, role: Role) -> Checked<Function> {
        let arity = self.visible;
        let mut locals = Vec::new();
        for local in node.field("locals")?.items()? {
            local.check(rules::local(locals.len()))?;
            self.sites.push(local.site(TextGoal::Binding));
            let value = if let Some(symbols) = &mut self.symbols {
                local.fields(&["symbol", "value"])?;
                symbols.binding(&local)?;
                local.field("value")?
            } else {
                local
            };
            locals.push(self.expression(&value, rules::EXPRESSION_DEPTH)?);
            self.visible += 1;
        }
        let result = node.field("return")?;
        let goal = match role {
            Role::Main => TextGoal::UniqueReturn,
            Role::Helper => TextGoal::HelperReturn,
        };
        self.sites.push(result.site(goal));
        let returned = self.expression(&result, rules::EXPRESSION_DEPTH)?;
        Ok(Function {
            arity,
            locals,
            returned,
        })
    }
}

pub(super) fn parse(input: &[u8]) -> Checked<Machine> {
    decode(input, None)
}

pub(super) fn parse_symbols(input: &[u8]) -> Checked<Machine> {
    decode(input, Some(Symbols::default()))
}

fn decode(input: &[u8], mut symbols: Option<Symbols>) -> Checked<Machine> {
    let value = json::parse(input, LIMITS).map_err(Failure::Json)?;
    let root = Node {
        value: &value,
        path: String::new(),
    };
    root.fields(&["functions"])?;
    let declarations = root.field("functions")?;
    let items = declarations.items()?;
    let total = items.len();
    let mut functions = Vec::new();
    let mut sites = Vec::new();
    let mut expected = None;
    let mut fields = vec![
        "role", "params", "result", "effects", "ensures", "locals", "return",
    ];
    if symbols.is_some() {
        fields.push("symbol");
    }
    for (i, node) in items.enumerate() {
        node.check(rules::function(i))?;
        node.fields(&fields)?;
        let tag = node.field("role")?;
        let role = match tag.text()? {
            "helper" => Role::Helper,
            "main" => Role::Main,
            _ => return Err(tag.error("未知函数角色")),
        };
        tag.check(role.position(i + 1 == total))?;
        if let Some(names) = &mut symbols {
            names.function(&node, role)?;
        }
        sites.push(node.site(match role {
            Role::Helper => TextGoal::Helper,
            Role::Main => TextGoal::Entry,
        }));
        let params = node.field("params")?;
        let parameters = params.items()?;
        let arity = parameters.len();
        for (index, param) in parameters.enumerate() {
            param.check(role.parameter(index))?;
            let ty = if let Some(names) = &mut symbols {
                param.fields(&["symbol", "type"])?;
                names.binding(&param)?;
                param.field("type")?
            } else {
                param
            };
            ty.check(rules::parameter_type(ty.text()?))?;
        }
        let result = node.field("result")?;
        result.check(rules::return_type(result.text()?))?;
        let effects = node.field("effects")?;
        effects.check(check_empty_effects(effects.items()?.len() == 0))?;
        sites.push(effects.site(TextGoal::EmptyEffects));
        let guarantee = node.get("ensures");
        guarantee
            .as_ref()
            .unwrap_or(&node)
            .check(role.guarantee(guarantee.is_some()))?;
        if let Some(claim) = guarantee {
            expected = Some(claim.text()?.to_owned());
            sites.push(claim.site(TextGoal::Postcondition));
        }
        let mut scope = Scope {
            defined: &functions,
            visible: arity,
            symbols: symbols.as_mut(),
            sites: &mut sites,
        };
        let function = scope.body(&node, role)?;
        functions.push(function);
    }
    let expected = expected.ok_or_else(|| declarations.error("需要末尾的 main"))?;
    Ok(Machine {
        digest: raw_digest(input),
        candidate: Candidate {
            expected,
            functions,
        },
        sites,
    })
}

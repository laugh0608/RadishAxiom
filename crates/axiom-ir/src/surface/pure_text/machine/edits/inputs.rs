//! 从固定任务搭出三种原件，直接拼写源码。仅使用本组已知的 ASCII 名字和无转义字面量。
use super::cases::{
    Form::{self, *},
    Group,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Route {
    A,
    B,
    Rax,
}

// 按引用的用途配对，声明挪动或交换参数时仍能找到同一处使用。
pub(super) const USES: [&str; 7] = ["x", "left", "right", "pair", "prefix", "inner", "who"];
pub(super) type Spelling = [String; USES.len()];

pub(super) struct Layout {
    functions: Vec<&'static str>,
    params: Vec<&'static str>,
    locals: Vec<(&'static str, &'static str)>,
    group: Group,
    form: Form,
}

impl Layout {
    pub fn new(form: Form, group: Group) -> Self {
        let mut functions = vec!["fixed", "copy", "pair"];
        let mut params = vec!["left", "right"];
        let mut locals = vec![("prefix", group.prefix), ("who", group.who)];
        match form {
            Insert => functions.insert(1, "extra"),
            Append => functions.push("extra"),
            Remove => {
                functions.remove(0);
            }
            Reorder => functions.swap(0, 1),
            Parameter => params.insert(0, "pad"),
            Local => locals.insert(1, ("spare", "World")),
            Rename => functions[1] = "echo",
            Base | WrongCall | Swapped => {}
        }
        Self {
            functions,
            params,
            locals,
            group,
            form,
        }
    }

    pub fn uses(&self, route: Route) -> Spelling {
        let spell = |names: &[&str], name: &str| {
            let index = names.iter().position(|s| *s == name).unwrap();
            if route == Route::A {
                index.to_string()
            } else {
                name.to_owned()
            }
        };
        let locals = self.locals.iter().map(|(s, _)| *s).collect::<Vec<_>>();
        let inner = match self.form {
            WrongCall => "fixed",
            Rename => "echo",
            _ => "copy",
        };
        [
            spell(&["x"], "x"),
            spell(&self.params, "left"),
            spell(&self.params, "right"),
            spell(&self.functions, "pair"),
            spell(&locals, "prefix"),
            spell(&self.functions, inner),
            spell(&locals, "who"),
        ]
    }

    fn source(&self, [x, left, right, pair, prefix, inner, who]: &Spelling) -> String {
        let mut source = String::new();
        for name in &self.functions {
            let (params, body) = match *name {
                "fixed" | "extra" => ("x:Text".into(), r#""World""#.into()),
                "copy" | "echo" => ("x:Text".into(), x.clone()),
                "pair" => (
                    self.params
                        .iter()
                        .map(|s| format!("{s}:Text"))
                        .collect::<Vec<_>>()
                        .join(","),
                    format!("{left}+{right}"),
                ),
                _ => unreachable!(),
            };
            let gap = if body.starts_with('"') { "" } else { " " };
            source.push_str(&format!(
                "fn {name}({params})->Text effects[]{{return{gap}{body}}}"
            ));
        }
        let guarantee = self.group.guarantee;
        source.push_str(&format!(
            r#"fn main()->Text effects[]ensures result=="{guarantee}"{{"#
        ));
        for (name, value) in &self.locals {
            source.push_str(&format!(r#"let {name}="{value}""#));
        }
        let args = match self.form {
            Parameter => format!(r#""!",{prefix},{inner}({who})"#),
            Swapped => format!("{inner}({who}),{prefix}"),
            _ => format!("{prefix},{inner}({who})"),
        };
        source.push_str(&format!("return {pair}({args})}}"));
        source
    }

    pub fn input(&self, route: Route, uses: &Spelling) -> String {
        if route == Route::Rax {
            return self.source(uses);
        }
        let [x, left, right, pair, prefix, inner, who] = uses;
        let symbol = |name: &str| match route {
            Route::B => format!(r#""symbol":"{name}","#),
            _ => String::new(),
        };
        let param = |name: &str| match route {
            Route::B => format!(r#"{{{}"type":"Text"}}"#, symbol(name)),
            _ => r#""Text""#.into(),
        };
        let slot = |key: &str| format!(r#"{{"slot":"{key}"}}"#);
        let mut functions = Vec::new();
        for name in &self.functions {
            let (params, body) = match *name {
                "fixed" | "extra" => (param("x"), r#"{"text":"World"}"#.to_owned()),
                "copy" | "echo" => (param("x"), slot(x)),
                "pair" => (
                    self.params
                        .iter()
                        .map(|s| param(s))
                        .collect::<Vec<_>>()
                        .join(","),
                    format!("{},{}", slot(left), slot(right)),
                ),
                _ => unreachable!(),
            };
            functions.push(format!(
                r#"{{"role":"helper",{}"params":[{params}],"result":"Text","effects":[],"locals":[],"return":[{body}]}}"#,
                symbol(name),
            ));
        }
        let locals = self
            .locals
            .iter()
            .map(|(name, value)| {
                let expr = format!(r#"[{{"text":"{value}"}}]"#);
                match route {
                    Route::B => format!(r#"{{{}"value":{expr}}}"#, symbol(name)),
                    _ => expr,
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        let mut args = vec![
            format!("[{}]", slot(prefix)),
            format!(r#"[{{"call":"{inner}","args":[[{}]]}}]"#, slot(who)),
        ];
        match self.form {
            Swapped => args.swap(0, 1),
            Parameter => args.insert(0, r#"[{"text":"!"}]"#.into()),
            _ => {}
        }
        functions.push(format!(
            r#"{{"role":"main",{}"params":[],"result":"Text","effects":[],"ensures":"{}","locals":[{locals}],"return":[{{"call":"{pair}","args":[{}]}}]}}"#,
            symbol("main"), self.group.guarantee, args.join(","),
        ));
        format!(r#"{{"functions":[{}]}}"#, functions.join(","))
    }
}

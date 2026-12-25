//! 从已绑定的纯文本程序生成可读源码。只使用原名字辅助显示，不复制原文。
use super::*;
use crate::surface::{Entry, compile_entry};
use std::fmt::{self, Write};

struct View(String);

impl Write for View {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        if part.len() > SOURCE_LIMIT - self.0.len() {
            return Err(fmt::Error);
        }
        self.0.push_str(part);
        Ok(())
    }
}

impl View {
    // 源码字面量采用 JSON 转义，并让终端控制字符及双向控制符可见。
    fn literal(&mut self, text: &str) -> fmt::Result {
        self.write_char('"')?;
        for ch in text.chars() {
            match ch {
                '"' => self.write_str("\\\"")?,
                '\\' => self.write_str("\\\\")?,
                '\n' => self.write_str("\\n")?,
                '\r' => self.write_str("\\r")?,
                '\t' => self.write_str("\\t")?,
                '\0'..='\x1f'
                | '\x7f'..='\u{9f}'
                | '\u{61c}'
                | '\u{200e}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}' => {
                    write!(self, "\\u{:04x}", ch as u32)?;
                }
                _ => self.write_char(ch)?,
            }
        }
        self.write_char('"')
    }

    fn expression(&mut self, terms: &Expression, slots: &[String], names: &[Names]) -> fmt::Result {
        for (i, term) in terms.iter().enumerate() {
            if i != 0 {
                self.write_str(" + ")?;
            }
            match term {
                Term::Literal(value) => self.literal(value)?,
                Term::Slot(n) => self.write_str(slots.get(*n).ok_or(fmt::Error)?)?,
                Term::Call { function, args } => {
                    write!(self, "{}(", names.get(*function).ok_or(fmt::Error)?.name)?;
                    for (j, arg) in args.iter().enumerate() {
                        if j != 0 {
                            self.write_str(", ")?;
                        }
                        self.expression(arg, slots, names)?;
                    }
                    self.write_char(')')?;
                }
            }
        }
        Ok(())
    }

    fn program(&mut self, entry: &TextEntry) -> fmt::Result {
        let functions = &entry.candidate.functions;
        for (i, function) in functions.iter().enumerate() {
            let names = entry.names.get(i).ok_or(fmt::Error)?;
            let slots = &names.slots;
            if slots.len() != function.arity + function.locals.len() {
                return Err(fmt::Error);
            }
            if i != 0 {
                self.write_char('\n')?;
            }
            write!(self, "fn {}(", names.name)?;
            for (j, param) in slots[..function.arity].iter().enumerate() {
                if j != 0 {
                    self.write_str(", ")?;
                }
                write!(self, "{param}: Text")?;
            }
            self.write_str(") -> Text effects []")?;
            if i + 1 == functions.len() {
                self.write_str("\nensures result == ")?;
                self.literal(&entry.candidate.expected)?;
                self.write_str("\n{\n")?;
            } else {
                self.write_str(" {\n")?;
            }
            for (name, value) in slots[function.arity..].iter().zip(&function.locals) {
                write!(self, "    let {name} = ")?;
                self.expression(value, slots, &entry.names)?;
                self.write_char('\n')?;
            }
            self.write_str("    return ")?;
            self.expression(&function.returned, slots, &entry.names)?;
            self.write_str("\n}\n")?;
        }
        Ok(())
    }
}

impl TextEntry {
    /// 在交付任何源码前，先回译并核对完整候选，含未调用的函数与所有绑定。
    pub fn view(&self, source: &str) -> Result<String, &'static str> {
        self.check_source(source)?;
        let mut out = View(String::new());
        out.0
            .try_reserve_exact(SOURCE_LIMIT)
            .map_err(|_| "源码投影分配失败")?;
        out.program(self)
            .map_err(|_| "源码投影超出 64 KiB 或名称绑定不完整")?;
        self.check_view(&out.0)?;
        Ok(out.0)
    }

    fn check_view(&self, view: &str) -> Result<(), &'static str> {
        match compile_entry(view) {
            Ok(Entry::Text(other)) if self.same_candidate(&other) => Ok(()),
            Ok(_) => Err("可读源码与原候选不一致"),
            Err(_) => Err("可读源码回译失败"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(src: &str) -> TextEntry {
        let Entry::Text(entry) = compile_entry(src).unwrap() else {
            panic!("expected a text entry");
        };
        entry
    }

    const PAIR: &str = r#"// omitted
fn pair(a:Text,b:Text)->Text effects[]{let left=a return left+b}
fn main()->Text effects[] ensures result=="XX"{return pair("X","X")}"#;

    #[test]
    fn alpha_renaming_and_round_trip_preserve_bindings() {
        let original = text(PAIR);
        let renamed = PAIR.replace("pair", "combine").replace("left", "first");
        let entry = text(&renamed);
        assert!(original.same_candidate(&entry));
        assert!(entry.view(PAIR).is_err());
        let view = entry.view(&renamed).unwrap();
        assert!(!view.contains("omitted"));
        assert!(
            view.contains("fn combine(a: Text, b: Text) -> Text effects [] {\n    let first = a\n")
        );
        assert!(view.ends_with("    return combine(\"X\", \"X\")\n}\n"));
        assert_eq!(text(&view).view(&view).unwrap(), view);
        // 两个实际参数取值相同。只比较输出会漏掉下面的绑定错误。
        assert!(
            original
                .check_view(&PAIR.replace("left+b", "b+left"))
                .is_err()
        );
        assert!(original.check_view(&PAIR.replace("XX", "XY")).is_err());
        assert!(original.check_view(&PAIR.replace("left+b", "z")).is_err());
    }

    #[test]
    fn escaped_literals_do_not_change_the_program() {
        let src = r#"fn main()->Text effects[] ensures result=="\u4f60\ud83d\ude80"
            {return "//\"\\\n\r\t\u0000\u001b\u0085\u061c\u200f\u2028\u202e\u2066"}"#;
        let view = text(src).view(src).unwrap();
        assert!(view.contains("ensures result == \"你🚀\""));
        assert!(
            view.contains(
                r#"return "//\"\\\n\r\t\u0000\u001b\u0085\u061c\u200f\u2028\u202e\u2066""#
            )
        );
        assert_eq!(text(&view).view(&view).unwrap(), view);
    }

    #[test]
    fn source_limit_applies_to_the_generated_bytes() {
        let compact = r#"fn main()->Text effects[] ensures result==""{return ""}"#;
        let overhead = text(compact).view(compact).unwrap().len();
        let fill = "x".repeat(SOURCE_LIMIT - overhead);
        let exact = compact.replace("return \"\"", &format!("return \"{fill}\""));
        assert_eq!(text(&exact).view(&exact).unwrap().len(), SOURCE_LIMIT);
        let over = exact.replacen("xxx", "xxxx", 1);
        assert!(over.len() <= SOURCE_LIMIT);
        assert!(text(&over).view(&over).is_err());
    }
}

//! 标记只借用原始字节。字面量解码与关键字判断留给使用该标记的语法位置。
use super::{Error, SOURCE_LIMIT, Span};

const TOKEN_LIMIT: usize = 8192;

#[derive(Debug, Clone, Copy)]
pub(super) struct Token<'a> {
    pub raw: &'a str,
    pub start: usize,
}

impl Token<'_> {
    pub fn span(self) -> Span {
        self.start..self.start + self.raw.len()
    }

    pub fn error(self, message: &'static str) -> Error {
        Error {
            span: self.span(),
            message,
        }
    }
}

// 只查找闭引号。是否为合法 JSON 字符串由仓内 JSON 读取器判定。
fn quoted(rest: &str) -> Option<usize> {
    let mut escaped = false;
    for (i, ch) in rest.char_indices().skip(1) {
        if matches!(ch, '\r' | '\n') {
            return None;
        }
        if !escaped && ch == '"' {
            return Some(i + 1);
        }
        escaped = !escaped && ch == '\\';
    }
    None
}

pub(super) fn lex(source: &str) -> Result<Vec<Token<'_>>, Error> {
    if source.len() > SOURCE_LIMIT {
        return Err(Error {
            span: source.floor_char_boundary(SOURCE_LIMIT)..source.len(),
            message: "源码超过 64 KiB",
        });
    }
    let mut tokens = Vec::new();
    let mut start = 0;
    while start < source.len() {
        let rest = &source[start..];
        let first = rest.as_bytes()[0];
        if first == b'\r' && !rest.starts_with("\r\n") {
            return Err(Error {
                span: start..start + 1,
                message: "换行仅支持 LF 或 CRLF",
            });
        }
        if matches!(first, b' ' | b'\r' | b'\n' | b'\t') {
            start += 1;
            continue;
        }
        if rest.starts_with("//") {
            start += rest.find(['\r', '\n']).unwrap_or(rest.len());
            continue;
        }
        let size = if first.is_ascii_alphabetic() || first == b'_' {
            rest.bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count()
        } else if first.is_ascii_digit() {
            rest.bytes().take_while(u8::is_ascii_digit).count()
        } else if first == b'"' {
            quoted(rest).ok_or(Error {
                span: start..source.len(),
                message: "文本缺少结束引号",
            })?
        } else if let Some(op) = ["..=", "=>", "->", "<=", "==", "!=", "&&"]
            .into_iter()
            .find(|op| rest.starts_with(op))
        {
            op.len()
        } else if b"(){}[]<>=:,.+-".contains(&first) {
            1
        } else {
            return Err(Error {
                span: start..source.ceil_char_boundary(start + 1),
                message: "不支持该字符，标识符限 ASCII 字母、数字和下划线",
            });
        };
        let token = Token {
            raw: &rest[..size],
            start,
        };
        if tokens.len() == TOKEN_LIMIT {
            return Err(token.error("源码超过 8192 个标记"));
        }
        tokens.push(token);
        start += size;
    }
    Ok(tokens)
}

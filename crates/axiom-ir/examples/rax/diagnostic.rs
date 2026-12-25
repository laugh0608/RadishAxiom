//! 只显示出错行的有限片段。把字面量内容与非 ASCII 字符逐标量遮盖，
//! 让列和指针一一对应，控制字符和尾随注释不会进入终端。
use std::ops::Range;

pub(super) fn excerpt(src: &str, span: &Range<usize>) -> String {
    let start = src[..span.start].rfind('\n').map_or(0, |i| i + 1);
    let prefix = src[start..span.start].chars().count();
    let skip = prefix.saturating_sub(48);
    let mut quoted = false;
    let mut escaped = false;
    let mut slice = String::new();
    let mut width = 0;
    for (i, (byte, ch)) in src[start..].char_indices().enumerate() {
        let pos = start + byte;
        if ch == '\n' || i >= skip + 104 || (!quoted && src[pos..].starts_with("//")) {
            break;
        }
        let delimiter = ch == '"' && !escaped;
        escaped = quoted && !escaped && ch == '\\';
        if delimiter {
            quoted = !quoted;
        }
        if i < skip {
            continue;
        }
        slice.push(match ch {
            _ if delimiter => '"',
            _ if quoted => '*',
            '\t' | '\r' => ' ',
            c if c.is_ascii_graphic() || c == ' ' => c,
            _ => '?',
        });
        if span.contains(&pos) {
            width += 1;
        }
    }
    let left = if skip > 0 { "..." } else { "" };
    let pad = " ".repeat(left.len() + prefix - skip);
    let mark = "^".repeat(width.max(1));
    format!("  | {left}{slice}\n  | {pad}{mark}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_data_and_keep_scalar_alignment() {
        let src = "前一行\r\n\t\"你好\\\"//secret\" + x.typo // comment\x1b";
        let p = src.find("typo").unwrap();
        let s = excerpt(src, &(p..p + 4));
        let (code, caret) = s.split_once('\n').unwrap();
        assert_eq!(code.find("typo"), caret.find("^^^^"));
        assert!(!s.contains("secret") && !s.contains("comment") && !s.contains('\x1b'));
        let long = "a".repeat(8192);
        let s = excerpt(&long, &(8192..8192));
        assert!(s.contains("...") && s.ends_with('^') && s.len() < 150);
    }
}

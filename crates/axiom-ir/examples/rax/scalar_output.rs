//! 纯文本入口的外围显示。只接收已通过保证比较的原值，不参与求值。
use std::io::{self, Write};

const MAX_TEXT_BYTES: usize = radishaxiom_ir::surface::SOURCE_LIMIT;

fn line(value: &str) -> io::Result<Vec<u8>> {
    if value.len() > MAX_TEXT_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "标量展示超出 64 KiB 文本预算",
        ));
    }
    // 最长的转义占六个字节，另留一个 LF。写出开始前完成整条记录。
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(6 * value.len() + 1)
        .map_err(|_| io::Error::new(io::ErrorKind::OutOfMemory, "标量展示缓冲区分配失败"))?;
    for c in value.chars() {
        match c {
            '\\' => bytes.extend_from_slice(br"\\"),
            '\0'..='\x1f'
            | '\x7f'..='\u{9f}'
            | '\u{61c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => {
                write!(bytes, "\\u{:04x}", c as u32)?;
            }
            _ => bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    bytes.push(b'\n');
    Ok(bytes)
}

pub(super) fn deliver(out: &mut impl Write, value: &str) -> io::Result<()> {
    let bytes = line(value)?;
    let mut confirmed = 0;
    let failure = |stage: &str, count: usize, err: io::Error| {
        io::Error::new(
            err.kind(),
            format!(
                "标量交付{stage}失败，已确认写入 {count}/{} 字节，{err}",
                bytes.len()
            ),
        )
    };
    // 每次只交付剩余后缀。任何错误都停止，不能在部分写入后重新发送整行。
    while confirmed < bytes.len() {
        let rest = &bytes[confirmed..];
        let n = out.write(rest).map_err(|e| failure("写出", confirmed, e))?;
        if n == 0 {
            return Err(failure("写出", confirmed, io::ErrorKind::WriteZero.into()));
        }
        if n > rest.len() {
            return Err(failure("写出", confirmed, io::Error::other("写入计数越界")));
        }
        confirmed += n;
    }
    out.flush().map_err(|e| failure("刷新", confirmed, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[test]
    fn display_is_one_line_and_distinguishes_literal_escapes() {
        for (input, expected) in [
            ("", "\n"),
            ("你好🚀 e\u{301}", "你好🚀 e\u{301}\n"),
            ("\n", "\\u000a\n"),
            (r"\u000a", "\\\\u000a\n"),
            (
                "\r\t\0\x1b\x7f\u{85}\u{9f}",
                "\\u000d\\u0009\\u0000\\u001b\\u007f\\u0085\\u009f\n",
            ),
            (
                "\u{61c}\u{200e}\u{200f}\u{2028}\u{202e}\u{2066}\u{2069}",
                "\\u061c\\u200e\\u200f\\u2028\\u202e\\u2066\\u2069\n",
            ),
        ] {
            let mut out = Vec::new();
            deliver(&mut out, input).unwrap();
            assert_eq!(out, expected.as_bytes());
        }
    }

    #[test]
    fn display_budget_counts_input_bytes_before_writing() {
        let mut out = Vec::new();
        deliver(&mut out, &"\0".repeat(MAX_TEXT_BYTES)).unwrap();
        assert_eq!(out.len(), 393_217);
        assert!(out.ends_with(b"\\u0000\n"));
        out.clear();
        let oversized = "a".repeat(MAX_TEXT_BYTES - 2) + "中";
        let err = deliver(&mut out, &oversized).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert!(out.is_empty());
    }

    #[derive(Default)]
    struct Sink {
        steps: VecDeque<io::Result<usize>>,
        written: Vec<u8>,
        flushes: usize,
        fail_flush: bool,
    }

    impl Write for Sink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let count = self.steps.pop_front().expect("意外的写入或重试")?;
            self.written.extend_from_slice(&buf[..count]);
            Ok(count)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.flushes += 1;
            if self.fail_flush {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            Ok(())
        }
    }

    #[test]
    fn short_writes_resume_at_the_exact_byte_then_flush() {
        let mut out = Sink {
            steps: [Ok(1), Ok(2), Ok(1)].into(),
            ..Sink::default()
        };
        deliver(&mut out, "中").unwrap();
        assert_eq!(out.written, "中\n".as_bytes());
        assert_eq!(out.flushes, 1);
    }

    #[test]
    fn zero_or_error_after_prefix_never_replays_or_flushes() {
        use io::ErrorKind::*;
        for (last, kind) in [
            (Ok(0), WriteZero),
            (Err(BrokenPipe.into()), BrokenPipe),
            (Err(Interrupted.into()), Interrupted),
        ] {
            let mut out = Sink {
                steps: [Ok(2), last].into(),
                ..Sink::default()
            };
            let err = deliver(&mut out, "abc").unwrap_err();
            assert_eq!(err.kind(), kind);
            assert!(err.to_string().contains("写出失败，已确认写入 2/4 字节"));
            assert_eq!(out.written, b"ab");
            assert_eq!(out.flushes, 0);
        }
    }

    #[test]
    fn flush_failure_is_not_success_even_after_a_complete_write() {
        let mut out = Sink {
            steps: [Ok(4)].into(),
            fail_flush: true,
            ..Sink::default()
        };
        let err = deliver(&mut out, "abc").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
        assert!(err.to_string().contains("刷新失败，已确认写入 4/4 字节"));
        assert_eq!(out.written, b"abc\n");
        assert_eq!(out.flushes, 1);
    }
}

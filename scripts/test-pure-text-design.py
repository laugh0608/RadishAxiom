#!/usr/bin/env python3
"""用同组手写预期核对无参纯文本入口、单行与空表。隔离运行仓内 .rax 原型。"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise RuntimeError("assertions must be enabled")

SAMPLES = Path(__file__).resolve().parents[1] / "crates/axiom-ir/examples/rax"
ONE = (SAMPLES / "hello.json").read_bytes()
EMPTY = b'{"seeds":[]}'
HELLO = '"Hello World"'
SHORT = (SAMPLES / "hello-short.rax").read_text(encoding="utf-8")
LIMIT = 64 * 1024

# 保证和实现分别给出源码中的文本字面量。两列预期是标量入口和旧表入口单行的显示字节。
# None 表示相等保证不成立，与成功返回空串分开。
CASES = (
    (HELLO, HELLO, b"Hello World\n", b"Hello World\n"),
    (HELLO, '"Hello"', None, None),
    ('"Hello"', HELLO, None, None),
    ('"Hello"', '"Hello"', b"Hello\n", b"Hello\n"),
    ('""', '""', b"\n", b"\n"),
    ('""', '" "', None, None),
    ('"你好"', r'"\u4f60\u597d"', "你好\n".encode(), "你好\n".encode()),
    ('"🚀"', r'"\ud83d\ude80"', "🚀\n".encode(), "🚀\n".encode()),
    ('"é"', r'"e\u0301"', None, None),
    (r'"\n"', r'"\u000a"', b"\\u000a\n", b'id="one"  message="\\n"\n'),
    (r'"\\u000a"', r'"\\u000a"', b"\\\\u000a\n", b"\\u000a\n"),
    (r'"\u0000"', r'"\u0000"', b"\\u0000\n", b'id="one"  message="\\0"\n'),
    (r'"\u202e"', r'"\u202E"', b"\\u202e\n", b'id="one"  message="\\u{202e}"\n'),
)


def decode(literal):
    value = json.loads(literal)
    if not isinstance(value, str):
        raise ValueError("需要文本")
    value.encode("utf-8", errors="strict")  # json.loads 单独使用会保留孤立代理项。
    return value


def display(text):
    """独立核对单行显示算法。相等判断在此之前完成。"""
    escaped = []
    for char in text:
        n = ord(char)
        if char == "\\":
            escaped.append("\\\\")
        elif (n < 32 or 127 <= n <= 159 or n in (0x061C, 0x200E, 0x200F)
              or 0x2028 <= n <= 0x202E or 0x2066 <= n <= 0x2069):
            escaped.append(f"\\u{n:04x}")
        else:
            escaped.append(char)
    return ("".join(escaped) + "\n").encode()


def design_cases():
    # 先用 Python 独立核对两处字面量与手写预期。稍后用相同预期检查真实入口。
    for expected, returned, proposed, _ in CASES:
        promise, value = decode(expected), decode(returned)
        shown = display(value) if value == promise else None
        assert shown == proposed, (expected, returned)
    for bad in ('"\\ud800"', '"\\udc00"', r'"\q"', '"\x00"', 'null', '1'):
        try:
            decode(bad)
        except ValueError:
            continue
        raise AssertionError(bad)
    assert display("\r\n\t\x1b\u0085") == b"\\u000d\\u000a\\u0009\\u001b\\u0085\n"
    assert display("\u061c\u200e\u200f\u2028\u2029\u2066\u2069") == (
        b"\\u061c\\u200e\\u200f\\u2028\\u2029\\u2066\\u2069\n")
    assert len(display("\0" * LIMIT)) == 6 * LIMIT + 1  # 单独检查显示上界，非源码样本。


def table_controls(source, invoke):
    def rows(data, code=0):
        proc = invoke("run", "--rows", "-", data=data, code=code)
        stage = "本次输入违反保证" if code == 1 else "本次输入未违反保证"
        assert stage in proc.stderr.decode()
        return proc.stdout

    # 同一旧程序的单行与空表。如果删掉输入行就让错误实现通过，不能将其当作无参调用。
    before, middle, after = SHORT.split(HELLO)
    for expected, returned, _, old in CASES:
        source.write_text(before + expected + middle + returned + after, encoding="utf-8")
        assert rows(ONE, 1 if old is None else 0) == (old or b"")
        assert rows(EMPTY) == b""

    # 这些名字在旧表程序中仍可合法使用。双写的 Unicode 转义只改变来源字节。
    source.write_text(SHORT, encoding="utf-8")
    ir = invoke("ir").stdout
    obligations = invoke("obligations").stdout
    for name in ("fn", "main", "result"):
        source.write_text(SHORT.replace("message", name), encoding="utf-8")
        assert rows(ONE) == b"Hello World\n"
    source.write_text(SHORT.replace(HELLO, r'"\u0048ello World"'), encoding="utf-8")
    assert invoke("ir").stdout == ir and invoke("obligations").stdout == obligations
    for bad in (r'"\ud800"', r'"\udc00"', r'"\q"', '"\x00"'):
        for site in (before + bad + middle + HELLO, before + HELLO + middle + bad):
            source.write_text(site + after, encoding="utf-8")
            invoke("check", code=2)

    # 旧入口不能省略输入，包含注释的源码也受 64 KiB 限制。
    raw = SHORT.encode()
    padded = raw + b"//" + b"x" * (LIMIT - len(raw) - 2)
    source.write_bytes(padded)
    assert rows(ONE) == b"Hello World\n"
    invoke("run", code=2)
    source.write_bytes(padded + b"x")
    invoke("check", code=2)

    # 提取真实且完整的表目标，供跨入口拒绝检查。
    guarantee, = (o["id"] for o in json.loads(obligations)["obligations"]
                  if o["definition"]["kind"] == "contract-guarantee")
    return guarantee


def entry(expected=HELLO, returned=HELLO):
    return (f"fn main() -> Text effects []\nensures result == {expected}\n"
            f"{{ return {returned} }}\n")


def scalar_case(source, invoke, program, expected):
    raw = program.encode()
    source.write_bytes(raw)
    report = invoke("check").stdout.decode()
    assert "源码 sha256:" + sha256(raw).hexdigest() in report
    assert re.search(r"义务数量 4\b", report) and "违反保证" not in report
    locations = {}
    for name in ("入口与绑定", "效果为空", "唯一返回与来源", "后置条件"):
        line, = (line for line in report.splitlines() if name in line)
        row_col, = re.findall(r"\b[1-9]\d*:[1-9]\d*\b", line)
        locations[name] = row_col
    for name, keyword in [("后置条件", "ensures"), ("唯一返回与来源", "return")]:
        lines = program[:program.index(keyword)].split("\n")
        position = f"{len(lines)}:{len(lines[-1]) + 1}"
        assert locations[name] == position, (name, report)

    result = invoke("run", code=1 if expected is None else 0)
    status = result.stderr.decode()
    if expected is None:
        assert "违反保证" in status
        assert "保证 " + locations["后置条件"] in status
        assert "相关实现 " + locations["唯一返回与来源"] in status
    else:
        assert result.stdout == expected, (program[:120], result.stdout[:120])
        assert "满足保证" in status and "未求解" in status


def scalar_controls(source, invoke, guarantee):
    for expected, returned, shown, _ in CASES:
        scalar_case(source, invoke, entry(expected, returned), shown)

    # 移动源码后位置随之变化。同行多字节文本的列按 Unicode 标量计数。
    shifted = "// 中文注释\r\n" + entry('"你好"', '"你"').replace("\n", "\r\n")
    scalar_case(source, invoke, shifted, None)
    scalar_case(source, invoke, shifted.replace("\r\n{", " {"), None)
    scalar_case(source, invoke, entry('"//"', '"//"'), b"//\n")
    controls = "\r\n\t\x1b\u0085\u061c\u200e\u200f\u2028\u2029\u2066\u2069"
    escaped = json.dumps(controls)
    scalar_case(source, invoke, entry(escaped, escaped), display(controls))

    valid = entry()
    padded = valid + "//" + "x" * (LIMIT - len(valid.encode()) - 2)
    scalar_case(source, invoke, padded, b"Hello World\n")
    source.write_bytes((padded + "x").encode())
    invoke("check", code=2)
    invoke("run", code=2)

    # 标量入口不可导出表 IR、P2 或消费表目标。即使提供合法世界与行数据也要拒绝。
    source.write_bytes(valid.encode())
    invoke("ir", code=2)
    invoke("obligations", code=2)
    invoke("check", "--target", guarantee, code=2)
    invoke("run", SAMPLES / "hello.world.jcs", code=2)
    invoke("run", "--rows", SAMPLES / "hello.json", code=2)
    with (SAMPLES / "hello.json").open("rb") as rows:
        invoke("run", "--rows", "-", stdin=rows, code=2)
        assert rows.tell() == 0, "拒绝参数前已消费标准输入"


def scalar_rejections(source, invoke):
    valid = entry()
    invalid = [valid + valid, valid + SHORT, SHORT + valid, valid + "other",
               valid.replace("\n", "\r"), valid.replace("main()", "other()"),
               valid.replace("main()", "main(id: Text)"), valid.replace("-> Text", ""),
               valid.replace("-> Text", "-> Bool"), valid.replace("effects []", ""),
               valid.replace("effects []", "effects [stdout]"),
               valid.replace("ensures", "requires true ensures"),
               valid.replace("ensures result == " + HELLO, ""),
               valid.replace("ensures", "ensures result == " + HELLO + " ensures"),
               valid.replace("result", "other"), valid.replace("==", "!="),
               valid.replace("return " + HELLO, ""),
               valid.replace("return", "return " + HELLO + " return"),
               valid.replace("return", "println(" + HELLO + ") return")]
    for bad in (r'"\ud800"', r'"\udc00"', r'"\q"', '"\x00"', '"open', "true", "1", "null",
                "result", "main()", 'println("Hello World")'):
        invalid.extend([entry(expected=bad), entry(returned=bad)])
    for program in invalid:
        assert program != valid
        source.write_bytes(program.encode())
        invoke("check", code=2)
        invoke("run", code=2)
    source.write_bytes(valid.encode() + b"//\xff")
    invoke("check", code=2)
    invoke("run", code=2)


def controls(exe, directory):
    source = directory / "control.rax"

    def invoke(op, *args, data=None, stdin=None, code=0):
        if stdin is None and data is None:
            stdin = subprocess.DEVNULL
        proc = subprocess.run([exe, op, source, *args], cwd=directory, input=data, stdin=stdin,
                              capture_output=True, timeout=15)
        assert proc.returncode == code and b"panicked" not in proc.stderr, (
            op, args, source.read_bytes()[:120], code, proc.returncode, proc.stderr)
        if code:
            assert not proc.stdout and proc.stderr
        return proc

    guarantee = table_controls(source, invoke)
    scalar_controls(source, invoke, guarantee)
    scalar_rejections(source, invoke)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    exe = parser.parse_args().binary.resolve(strict=True)
    design_cases()
    with TemporaryDirectory(prefix="axiom-pure-text-") as work:
        controls(exe, Path(work))
    print(f"纯文本入口通过 · {len(CASES)} 组无参调用与单行、空表对照 · 四项定位、Unicode、预算与入口隔离")


if __name__ == "__main__":
    main()

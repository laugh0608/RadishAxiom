#!/usr/bin/env python3
"""用真实 rax 子进程检查纯文本函数、绑定、有限求值与可读源码投影。"""
import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise RuntimeError("assertions must be enabled")

TABLE = Path(__file__).resolve().parents[1] / "crates/axiom-ir/examples/rax/hello-short.rax"
GREET = TABLE.with_name("greet.rax")


def helper(signature, body):
    return f"fn {signature} -> Text effects [] {{ {body} }}\n"


def main_fn(body, expected=""):
    return f"fn main() -> Text effects [] ensures result == {json.dumps(expected)} {{ {body} }}\n"


JOIN = helper("pair(left: Text, right: Text)", "let prefix = left + right return prefix")
IDENTITY = helper("identity(x: Text)", "return x")
GOOD = ("// REMOVE_COMMENT\r\n" + JOIN + helper("end()", 'return "!"')
        + main_fn('let who = "世界" return pair("Hello" + " ", pair(who, end()))', "Hello 世界!"))


def projections(source, other, call):
    source.write_bytes(GOOD.encode())
    report = call("check", source)
    for label in ("入口与绑定", "效果为空", "唯一返回与来源", "后置条件", "参数与调用", "局部绑定", "文本拼接"):
        assert label in report, (label, report)
    assert call("run", source) == "Hello 世界!\n"

    # 真正的控制字符不能直接出现在投影里。引号、反斜杠和字符串中的注释标记保留原值。
    special = '"\\//\n\x00\x1b\u0085\u202e\u2066'
    control_src = IDENTITY + main_fn(f"return identity({json.dumps(special)})", special)
    wrong = GOOD.replace("pair(who, end())", "pair(end(), who)")
    for text, output in [(GOOD, "Hello 世界!\n"), (wrong, None),
                         (control_src, '"\\\\//\\u000a\\u0000\\u001b\\u0085\\u202e\\u2066\n')]:
        source.write_bytes(text.encode())
        view = call("view", source)
        assert "REMOVE_COMMENT" not in view and "fn main" in view
        assert not any(c in view for c in "\r\x00\x1b\u0085\u202e\u2066")
        if text == GOOD:
            assert all(t in view for t in ("pair", "end", "let ", "+"))
        assert source.read_bytes() == text.encode()
        other.write_bytes(view.encode())
        assert call("view", other) == view
        assert call("run", other, code=1 if output is None else 0) == (output or "")
        diff = call("compare", source, other).splitlines()
        assert "保证 不变" in diff and "实现 不变" in diff

    call("view", TABLE, code=2)
    call("view", source, "--rows", "-", code=2)
    # 原值在限制内，按显示要求转义方向控制符后，投影超过 64 KiB。不得输出前缀。
    large = main_fn('let ignored = "' + "\u202e" * 11000 + '" return ""')
    source.write_bytes(large.encode())
    call("check", source)
    call("view", source, code=2)
    assert source.read_bytes() == large.encode()


def comparison(source, other, call):
    # 改名保留引用目标，交换同值实参、增加未调用函数或改写实现仍会改变结构。
    original = JOIN + main_fn('let a = "A" let b = "A" return pair(a, b)', "AA")
    source.write_bytes(original.encode())
    renamed = (original.replace("pair", "append").replace("left", "first").replace("right", "second")
               .replace("prefix", "answer").replace("let a =", "let name =").replace("(a, b)", "(name, b)"))
    for revised, changed in [
        (renamed, False),
        (original.replace("pair(a, b)", "pair(b, a)"), True),
        (original.replace("left + right", "right + left"), True),
        (original.replace("pair(a, b)", 'a + "A"'), True),
        (IDENTITY + original, True),
    ]:
        assert revised != original
        other.write_bytes(revised.encode())
        lines = call("compare", source, other).splitlines()
        assert "保证 不变" in lines
        assert ("实现 变化" if changed else "实现 不变") in lines
        assert "新实现对原保证 满足" in lines and "新实现对新保证 满足" in lines


def retargeted_greet(source, other, call):
    # 两份程序都含相同的两个辅助函数。只改调用目标，避免增加函数本身造成差异。
    fixed = helper("fixed(name: Text)", 'return "Hello World"')
    greet = GREET.read_text(encoding="utf-8")
    projected = source.with_name("projected.rax")

    def check_call(path, callee):
        lines = path.read_text(encoding="utf-8").splitlines()
        definition, = (i for i, line in enumerate(lines, 1) if line.startswith(f"fn {callee}("))
        site, = (i for i, line in enumerate(lines, 1) if line.strip() == f"return {callee}(who)")
        column = lines[site - 1].index(callee) + 1
        links = [line for line in call("check", path).splitlines() if line.startswith("参数与调用 ")]
        assert links == [f"参数与调用 {site}:{column} → 定义 {definition}:1"], links

    # 每组独立指定保证。组内两份源码的 who 和保证均相同。
    for name, expected, verdict in [("World", "Hello World", "满足"), ("Ada", "Hello Ada", "违反")]:
        baseline = fixed + greet.replace('let who = "World"', f'let who = "{name}"').replace(
            'ensures result == "Hello World"', f'ensures result == "{expected}"')
        source.write_bytes(baseline.encode())
        other.write_bytes(baseline.replace("return greet(who)", "return fixed(who)").encode())
        for path, callee in ((source, "greet"), (other, "fixed")):
            view = call("view", path)
            assert "fn fixed(" in view and "fn greet(" in view
            projected.write_bytes(view.encode())
            assert call("view", projected) == view
            failed = callee == "fixed" and verdict == "违反"
            for current in (path, projected):
                check_call(current, callee)
                output = call("run", current, code=1 if failed else 0)
                assert output == ("" if failed else expected + "\n")
            diff = call("compare", path, projected).splitlines()
            assert "保证 不变" in diff and "实现 不变" in diff

        diff = call("compare", source, other).splitlines()
        assert "保证 不变" in diff and "实现 变化" in diff and "原实现对原保证 满足" in diff
        assert f"新实现对原保证 {verdict}" in diff and f"新实现对新保证 {verdict}" in diff


def rejections(source, call):
    main = main_fn('return ""')
    bad_helpers = [
        IDENTITY + IDENTITY, helper("f(x: Text, x: Text)", "return x"),
        helper("f(x: Text)", "let x = x return x"), helper("f()", "return value"),
        helper("f(x: Bool)", 'return ""'), helper("f()", "return f()"),
        helper("f()", 'return identity("")') + IDENTITY,
        helper("f()", "return g()") + helper("g()", "return f()"),
        helper("f()", 'return println("x")'), IDENTITY.replace("[]", "[stdout]"),
        IDENTITY.replace(" -> Text", " -> Bool"), IDENTITY.replace("effects []", ""),
        IDENTITY.replace(" {", ' ensures result == "" {'),
    ]
    # 即使没有调用，错误的辅助函数也不能通过。
    invalid = [prefix + main for prefix in bad_helpers]
    invalid.append(main.replace('ensures result == ""', ""))
    invalid.extend([IDENTITY, main + IDENTITY, IDENTITY + main + main,
                    helper("f()", "return secret") + main_fn('let secret = "" return f()')])
    for body in ['let a = "" let a = "" return a', "let x = x return x",
                 'let a = b let b = "" return a', 'let a = "" a = "" return a',
                 'return identity()', 'return identity("", "")', "return identity(1)",
                 'return missing("")', "return result", "return x", "return main()",
                 'return "" + 1', 'return "" +', 'return identity("") return ""']:
        invalid.append(IDENTITY + main_fn(body))
    for text in invalid:
        source.write_bytes(text.encode())
        for op in ("check", "run", "view"):
            call(op, source, code=2)


def bounds(source, other, call):
    def functions(count):
        return "".join(helper(f"f{i}()", 'return ""') for i in range(count - 1)) + main_fn('return ""')

    def params(count):
        args = ", ".join(f"x{i}: Text" for i in range(count))
        values = ", ".join('""' for _ in range(count))
        return helper(f"f({args})", "return x0") + main_fn(f"return f({values})")

    def locals_count(count):
        return main_fn("".join(f'let v{i} = "" ' for i in range(count)) + "return v0")

    for build, limit in [(functions, 32), (params, 16), (locals_count, 64)]:
        source.write_bytes(build(limit).encode())
        call("check", source)
        assert call("run", source) == "\n"
        source.write_bytes(build(limit + 1).encode())
        call("check", source, code=2)
    source.write_bytes((IDENTITY + main_fn("return " + "identity(" * 21 + '""' + ")" * 21)).encode())
    call("check", source, code=2)

    # 未使用的局部值也必须求值。第一个程序放大文本，第二个只增加空串调用次数。
    double = helper("twice(x: Text)", "return x + x")
    expansion = double + main_fn('let unused = ' + 'twice(' * 8 + '"' + "x" * 512 + '"' + ")" * 8 + ' return ""')
    calls = helper("f0()", 'return ""')
    for i in range(1, 9):
        calls += helper(f"f{i}()", "return " + " + ".join([f"f{i-1}()"] * 16))
    calls += main_fn('let unused = f8() return ""')
    other.write_bytes(GOOD.encode())
    for text in (expansion, calls):
        source.write_bytes(text.encode())
        call("check", source)
        call("run", source, code=2)
        call("compare", source, other, code=2)
        call("compare", other, source, code=2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    exe = parser.parse_args().binary.resolve(strict=True)
    with TemporaryDirectory(prefix="axiom-functions-") as work:
        source, other = Path(work) / "input.rax", Path(work) / "other.rax"

        def call(op, *args, code=0):
            p = subprocess.run([exe, op, *args], cwd=work, stdin=subprocess.DEVNULL,
                               capture_output=True, timeout=15)
            assert p.returncode == code and b"panicked" not in p.stderr, (op, args, p.returncode, code, p.stderr)
            if code:
                assert not p.stdout and p.stderr, op
            return p.stdout.decode()

        projections(source, other, call)
        comparison(source, other, call)
        retargeted_greet(source, other, call)
        rejections(source, call)
        bounds(source, other, call)
    print("纯函数通过 · 调用与绑定、同值换绑与区分输入、投影回译、结构对照、静态拒绝与动态预算")


if __name__ == "__main__":
    main()

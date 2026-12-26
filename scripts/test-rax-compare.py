#!/usr/bin/env python3
"""隔离调用 rax compare，对照两份纯文本入口的要求、实现和三次判定。"""
import argparse
from itertools import product
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise RuntimeError("assertions must be enabled")

SAMPLES = Path(__file__).resolve().parents[1] / "crates/axiom-ir/examples/rax"
LEFT = "COMPARE_A_你好"
RIGHT = "COMPARE_B_🚀"


def program(expected, returned, *, escaped=False):
    promise = json.dumps(expected, ensure_ascii=escaped)
    value = json.dumps(returned, ensure_ascii=escaped)
    return (f"fn main() -> Text effects []\nensures result == {promise}\n"
            f"{{ return {value} }}\n").encode()


def check_report(report, old, new):
    # 分别比较保证和实现。更改保证后仍须按原要求检查新实现。
    labels = {
        "保证": "变化" if old[0] != new[0] else "不变",
        "实现": "变化" if old[1] != new[1] else "不变",
        "原实现对原保证": "满足" if old[1] == old[0] else "违反",
        "新实现对原保证": "满足" if new[1] == old[0] else "违反",
        "新实现对新保证": "满足" if new[1] == new[0] else "违反",
    }
    for label, expected in labels.items():
        options = ("变化", "不变") if label in ("保证", "实现") else ("满足", "违反")
        results = [line for line in report.splitlines() if line in {f"{label} {v}" for v in options}]
        assert results == [f"{label} {expected}"], (label, old, new, report)


def controls(exe, directory):
    old, new = directory / "left.rax", directory / "right.rax"

    def invoke(*args, code=0):
        proc = subprocess.run([exe, "compare", *args], cwd=directory, stdin=subprocess.DEVNULL,
                              capture_output=True, timeout=15)
        assert proc.returncode == code and b"panicked" not in proc.stderr, (args, proc.returncode, proc.stderr)
        assert b"COMPARE_" not in proc.stdout + proc.stderr, "比较报告泄露字面量或注释"
        if code:
            assert not proc.stdout and proc.stderr, args
        return proc.stdout.decode("utf-8")

    # 覆盖只改实现、只改要求、交换两者、同时变化、保持原要求修复和引入新错误。
    pairs = list(product((LEFT, RIGHT), repeat=2))
    changes = list(product(pairs, repeat=2))
    changes.extend([
        ((LEFT, RIGHT), ("COMPARE_C", "COMPARE_D")),
        ((LEFT, ""), ("", "")),
        (("COMPARE_é", "COMPARE_é"), ("COMPARE_é", "COMPARE_e\u0301")),
    ])
    for before, after in changes:
        old.write_bytes(program(*before))
        new.write_bytes(program(*after))
        check_report(invoke(old, new), before, after)

    # 字面量转义方式、位置以及注释变化都不改变解码后的保证与实现。
    pair = (LEFT, RIGHT)
    old.write_bytes(program(*pair))
    moved = b"// COMPARE_comment\n" + program(*pair, escaped=True)
    new.write_bytes(moved.replace(b"\n", b"\r\n"))
    assert old.read_bytes() != new.read_bytes()
    check_report(invoke(old, new), pair, pair)

    # 即使第一份源码有效，也不应先输出半份报告。
    table = SAMPLES / "hello-short.rax"
    valid = program(LEFT, LEFT)
    for bad in (table.read_bytes(), valid + valid, valid + b"//\xff", b"x" * 65537,
                valid.replace(b"effects []", b"effects [stdout]"),
                valid.replace(b"return ", b"return println(").replace(b" }", b") }")):
        new.write_bytes(bad)
        invoke(old, new, code=2)
        invoke(new, old, code=2)
    new.write_bytes(valid)
    for args in [(), (old,), (old, new, old), (old, new, "--rows", "-"),
                 (old, directory / "missing.rax"), (table, table)]:
        invoke(*args, code=2)
    return len(changes) + 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    exe = parser.parse_args().binary.resolve(strict=True)
    with TemporaryDirectory(prefix="axiom-compare-") as directory:
        count = controls(exe, Path(directory))
    print(f"纯文本源码对照通过 · {count} 组判定、等价转义、原表与无效输入拒绝")


if __name__ == "__main__":
    main()

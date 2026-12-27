#!/usr/bin/env python3
"""对照仓内 rax 的默认输出和显式规范冲突。仅预算边界另用下调限额的副本。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib

from p4b_replay_semantics import world_bytes
from reference_terminal_cases import TITLE, cases

if not __debug__:
    raise RuntimeError("assertions must be enabled")

ROOT = Path(__file__).resolve().parents[1]
IR = Path("crates/axiom-ir")
FLAG = "--show-conflict"
CAP = "RAX_TERMINAL_TRIAL_OUTPUT_BYTES"

# 选项接入前的 68 份默认输出。依次以 8 字节大端长度分隔样例名、退出码和两个流。
DEFAULT_DIGEST = "c9c6c1f5de5ce2583e13c4be96818993c497cc963682aac4ecf5402158aef9b5"


def build_limited(tmp):
    for name in ("Cargo.lock", "Cargo.toml", "rust-toolchain.toml"):
        shutil.copyfile(ROOT / name, tmp / name)
    for name in ("crates", "docs/adr", "docs/evidence", "docs/ir", "docs/query",
                 "contracts/execution-profiles-v0.1"):
        shutil.copytree(ROOT / name, tmp / name)
    # 仅替换限额表达式。分派、附加诊断和输出均使用正式实现，身份仍取各自的入口源码。
    main = tmp / IR / "examples/rax/main.rs"
    source = main.read_bytes()
    anchor = b"    let terminal = compiled.preview_for_terminal(world, &generator, LIMITS, show_conflict)?;"
    assert source.count(anchor) == 1 and CAP.encode() not in source
    inject = f"""    let mut limits = LIMITS;
    if let Some(n) = env::var_os("{CAP}") {{
        limits.output_bytes = limits.output_bytes.min(n.to_str().unwrap().parse()?);
    }}
""".encode()
    main.write_bytes(source.replace(anchor, inject + anchor.replace(b"LIMITS", b"limits")))
    target = tmp / "build"
    # 与 scripts/rax 一样，只选择已安装的锁定工具链。
    version = tomllib.loads((tmp / "rust-toolchain.toml").read_text(encoding="utf-8"))["toolchain"]["channel"]
    subprocess.run(["rustup", "run", version, "cargo", "build", "--locked", "--offline",
                    "-p", "radishaxiom-ir", "--example", "rax",
                    "--manifest-path", tmp / "Cargo.toml", "--target-dir", target],
                   cwd=ROOT, check=True)
    return target / "debug/examples" / ("rax.exe" if os.name == "nt" else "rax")


def run(exe, src, args, data, show=False, budget=None):
    env = os.environ.copy()
    env.pop(CAP, None)
    if budget is not None:
        env[CAP] = str(budget)
    command = [exe, "run", src, *([FLAG] if show else []), *args]
    p = subprocess.run(command, input=data, capture_output=True, cwd=src.parent, env=env, timeout=15)
    assert p.returncode in (0, 1, 2) and b"panicked" not in p.stderr, (command, p)
    return p.returncode, p.stdout, p.stderr


def check_budget(limited, src, data, base, tail):
    # 在相同的四位数上限内寻找第一次能交付原观察的边界。实测，不能沿用库测试限额。
    def call(n, show):
        return run(limited, src, ["--rows", "-"], data, show, n)

    low, high = 1000, 9999
    assert call(low, False)[0] == 2 and call(high, False) == base
    while high - low > 1:
        mid = (low + high) // 2
        if call(mid, False) == base:
            high = mid
        else:
            low = mid
    error = call(low, False)
    assert error == call(low, True) and error[:2] == (2, b"") and b"OutputBytes" in error[2], error
    title, first, second = tail.splitlines(keepends=True)
    assert title == TITLE.encode() and second.endswith(b"\n")
    assert high + len(tail) < 10000
    for extra in (0, len(title), len(title + first), len(first + second), len(tail) - 1, len(tail)):
        n = high + extra
        assert call(n, False) == base
        expected = tail if extra == len(tail) else b""
        assert call(n, True) == (1, b"", base[2] + expected), (n, extra)
    return high, len(tail), high + len(tail)


def check_first(name, result, code, first):
    status, out, err = result
    assert status == code and bool(out) == (code == 0), (name, result)
    text = err.decode()
    assert "规范冲突" not in text and "规范要求" not in text
    if first == "hidden":
        assert len(text.splitlines()) == 5 and "原因 false" in text, (name, text)
        assert not any(label in text for label in ("行键 ", "左值 ", "失败等式 ", "相关实现 "))
    elif first in ("gate", "warn"):
        assert text.count("失败等式 ") == 1 and f" 的 {first} 应为 " in text, (name, text)
        parts = ("保证查找 ", "行键 ", "操作数 ", "左值 ", "失败等式 ", "相关实现 ")
        indexes = [text.index(part) for part in parts]
        assert sorted(indexes) == indexes
    else:
        assert first == "other"


def check_arguments(rax, before, src, world, rows, base, tail):
    fixture = ROOT / IR / "tests/fixtures/trips/conflict.json"
    data = fixture.read_bytes()
    assert json.loads(data) == {"trips": rows}
    shown = (base[0], base[1], base[2] + tail)
    assert run(rax, src, ["--rows", fixture], b"", show=True) == shown
    for args, content in [([FLAG], world.read_bytes()), (["--rows", FLAG], data)]:
        (src.parent / FLAG).write_bytes(content)
        assert run(rax, src, args, b"") == base
        assert run(rax, src, args, b"", show=True) == shown
        if before:
            assert run(before, src, args, b"") == base

    # 源码路径也先按原位置读取。其他操作不接受这个前缀。
    named = src.parent / FLAG
    named.write_bytes(src.read_bytes())
    for enabled, expected in [(False, base), (True, shown)]:
        cmd = [rax, "run", FLAG, *([FLAG] if enabled else []), "--rows", fixture]
        result = subprocess.run(cmd, cwd=src.parent, capture_output=True, timeout=15)
        assert (result.returncode, result.stdout, result.stderr) == expected
    for op in ("check", "ir", "obligations"):
        result = subprocess.run([rax, op, src, FLAG], cwd=src.parent, capture_output=True, timeout=15)
        assert result.returncode == 2 and not result.stdout and TITLE.encode() not in result.stderr

    # 错位、重复前缀和缺少行文件均不匹配输入语法。两个同名参数可以是前缀加路径。
    for args in ([world, FLAG], ["--rows", "-", FLAG], [FLAG, FLAG, world], [FLAG, "--rows"]):
        code, out, err = run(rax, src, args, data)
        assert (code, out) == (2, b"") and TITLE.encode() not in err and b"rax run SOURCE" in err
    text = src.parent / "hello-main.rax"
    shutil.copyfile(ROOT / IR / "examples/rax/hello-main.rax", text)
    rejected = run(rax, text, [FLAG], b"")
    assert rejected[:2] == (2, b"") and TITLE.encode() not in rejected[2]
    if before:
        assert run(before, text, [FLAG], b"") == rejected
        assert run(before, src, ["--rows", "-"], data, show=True)[0] == 2
    unsorted = json.dumps({"trips": rows[::-1]}).encode()
    default = run(rax, src, ["--rows", "-"], unsorted)
    assert default[:2] == (2, b"") and "主键升序".encode() in default[2]
    assert default == run(rax, src, ["--rows", "-"], unsorted, show=True)
    # 正式程序没有环境变量降额入口。
    assert run(rax, src, ["--rows", "-"], data, show=True, budget=0) == shown


def compare(rax, before, limited, work):
    src = work / "trips.rax"
    file = work / "rows.json"
    world = work / "trips.world.jcs"
    matrix = list(cases((ROOT / IR / "tests/fixtures/trips/repair.rax").read_text(encoding="utf-8")))
    assert len(matrix) == len({case[0] for case in matrix}) == 68
    assert sum(bool(case[4]) for case in matrix) == 59
    measured = {}
    digest = hashlib.sha256()
    help_text = subprocess.check_output([rax, "--help"], cwd=work, timeout=15)
    assert b"[--show-conflict] WORLD" in help_text and b"[--show-conflict] --rows FILE" in help_text
    for name, source, rows, code, tail, first in matrix:
        src.write_bytes(source.encode())
        data = json.dumps({"trips": rows}, ensure_ascii=False).encode()
        file.write_bytes(data)
        doc = json.loads(subprocess.check_output([rax, "ir", src], cwd=work, timeout=15))
        world.write_bytes(world_bytes(doc, {"trips": [dict(active=True, row=r) for r in rows]}))
        reference = None
        for args, stdin in [(["--rows", "-"], data), (["--rows", file], b""), ([world], b"")]:
            base = run(rax, src, args, stdin)
            check_first(name, base, code, first)
            if reference is None:
                reference = base
            assert base == reference, (name, args)
            if before:
                assert run(before, src, args, stdin) == base, (name, args, "默认输出变化")
            assert run(limited, src, args, stdin) == base, (name, args, "副本默认输出变化")
            explicit = run(rax, src, args, stdin, show=True)
            assert run(limited, src, args, stdin, show=True) == explicit, (name, args)
            assert explicit == (code, base[1], base[2] + tail), (name, args, explicit, tail)
        for part in (name.encode(), bytes([reference[0]]), reference[1], reference[2]):
            digest.update(len(part).to_bytes(8, "big"))
            digest.update(part)
        if name in ("gate-original", "miss-original", "escaped", "cross-repeat-gap", "gate-repeat-lookup"):
            measured[name] = check_budget(limited, src, data, reference, tail)
        if name == "gate-original":
            assert len(tail) == 388 and len(TITLE.encode()) == 62
            check_arguments(rax, before, src, world, rows, reference, tail)
    assert digest.hexdigest() == DEFAULT_DIGEST, digest.hexdigest()
    assert len(measured) == 5
    print("终端对照通过 · 68 组 × 3 种入口 · 59 组完整提示，9 组无提示")
    print("原观察最小额度、附加字节、完整最小额度", measured)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rax", type=Path)
    parser.add_argument("--before", type=Path, help="另与接入前保存的 rax 逐项比较原始字节")
    args = parser.parse_args()
    exe = args.rax.resolve(strict=True)
    before = args.before.resolve(strict=True) if args.before else None
    with tempfile.TemporaryDirectory(prefix="rax-terminal-") as directory:
        tmp = Path(directory)
        inputs = tmp / "inputs"
        inputs.mkdir()
        limited = build_limited(tmp)
        compare(exe, before, limited, inputs)
        for binary in (exe, limited):
            subprocess.run([sys.executable, "-B", ROOT / "scripts/test-rax-example.py", binary],
                           cwd=ROOT, check=True, env={k: v for k, v in os.environ.items() if k != CAP})

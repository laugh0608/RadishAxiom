#!/usr/bin/env python3
"""合成班次时刻表。缩减保留了首错，但删掉的班次可能是识别另一处错绑的唯一线索。"""
import argparse
import json
from pathlib import Path
import runpy
import subprocess
from tempfile import TemporaryDirectory

from p4b_replay_semantics import observe, world_bytes

if not __debug__:
    raise RuntimeError("assertions must be enabled")

# 复用已有文件入口和独立 P2 重建，业务期望与输入另列。
TOOLS = runpy.run_path(str(Path(__file__).with_name("test-lighting-review.py")))
output, value = TOOLS["output"], TOOLS["report_value"]

SOURCE = """type Minute = Int<0..=120>
table Trips key(id) capacity(3) {
    id: public Text, service: public Text, depart: public Minute,
    gap: public Minute, lead: public Minute, buffer: public Minute
}
table Times key(id) capacity(3) {
    id: public Text, gate: public Minute, warn: public Minute
}
transform schedule(trips: Trips) -> times: Times effects []
requires {
    forall t in trips {
        t.gap <= t.depart and t.lead <= t.depart and t.buffer <= t.depart
    }
}
ensures {
    forall t in trips {
        match times.lookup(t.service) {
            none => false,
            some(s) => s.gate == t.depart - t.gap
                and t.depart - t.lead == s.warn
        }
    }
}
{
    return trips.map(t => {
        t.id,
        gate: t.depart - t.buffer,
        warn: t.depart - t.buffer
    })
}
"""
GATE = "s.gate == t.depart - t.gap"
WARN = "t.depart - t.lead == s.warn"
PARTIAL = SOURCE.replace("gate: t.depart - t.buffer", "gate: t.depart - t.gap")
PROGRAMS = {
    "original": SOURCE,
    "partial": PARTIAL,
    "repair": PARTIAL.replace("warn: t.depart - t.buffer", "warn: t.depart - t.lead"),
    "misbound": PARTIAL.replace("warn: t.depart - t.buffer", "warn: t.depart - t.gap"),
    "narrow": SOURCE.replace("t.buffer <= t.depart", "t.buffer <= t.depart and t.id == t.service"),
    "weak": SOURCE.replace(f"{GATE}\n                and {WARN}", "true"),
}
# A 共用 B 的班次。AB 的检票和提醒提前量恰好相同，C 的两者不同。
# 换乘预留量 buffer 不参与任何一项计算，A 和 B 的预留量特意不同。
A = dict(id="A", service="B", depart=70, gap=5, lead=5, buffer=1)
B = dict(id="B", service="B", depart=70, gap=5, lead=5, buffer=2)
C = dict(id="C", service="C", depart=90, gap=8, lead=12, buffer=3)
CASES = {"ABC": (A, B, C), "AB": (A, B), "conflict": (dict(A, depart=72), B)}
# 顺序为原输入 ABC、实际缩减 AB。修正候选还要重放前提允许的引用分歧。
EXIT_CODES = {
    "original": (1, 1), "partial": (1, 1), "repair": (0, 0, 1),
    "misbound": (1, 0), "narrow": (2, 2), "weak": (0, 0),
}
EXPECTED = 'gate=65  id="A"  warn=65\ngate=65  id="B"  warn=65\ngate=82  id="C"  warn=78\n'
WEAK = 'gate=69  id="A"  warn=69\ngate=68  id="B"  warn=68\ngate=87  id="C"  warn=87\n'
# 行键、实际查找键、规范子句、发车时刻、输入提前量、查到的输出值、实现字段。
FAILURES = {
    "original": ("A", "B", 0, 70, 5, 68, "buffer"),
    "partial": ("A", "B", 1, 70, 5, 68, "buffer"),
    "misbound": ("C", "C", 1, 90, 12, 82, "gap"),
    "conflict": ("A", "B", 0, 72, 5, 65, "gap"),
}


def check_failure(err, report, failure):
    key, hit, index, depart, offset, actual, used = FAILURES[failure]
    field, arg, line, expr = (("gate", "gap", "19:24", GATE), ("warn", "lead", "20:21", WARN))[index]
    expected = depart - offset
    left, right = (expected, actual) if index else (actual, expected)
    assert '保证查找 17:15  "times.lookup(t.service)"' in err, err
    summary = (f'行键 "{key}" · 查询字段 service · 查找键 "{hit}" · '
               f'命中行 "{hit}" 的 {field} 应为 {expected}，实际为 {actual}')
    assert summary in err, err
    assert f"操作数 depart={depart} · {arg}={offset}\n左值 {left} · 右值 {right}" in err, err
    assert f'失败等式 {line}  "{expr}"' in err and err.count("失败等式") == 1, err
    assert f'相关实现 {27 + index}:15  "t.depart - t.{used}"' in err, err
    detail = (f'路径 expression/body/some/and\n规范合取子句 values[{index}]\n'
              f'输入 "trips" 的 "id" = "{key}"，查询字段 "service"，查找键 "{hit}"\n'
              f'输出 "times" 命中行 "id" = "{hit}"\n输入行 "{key}" 的操作数 '
              f'"depart" = {depart}，"{arg}" = {offset}\n输出 "times" 的 "{field}" 应为 {expected}，实际为 {actual}')
    assert detail in report, report
    return f"{summary} · {expr}"


def replay(review, ir, doc, targets, goal, case, expected_kind):
    inputs = {"trips": [dict(active=True, row=row) for row in CASES[case]]}
    path = ir.parent / f"{case}.world.jcs"
    raw = world_bytes(doc, inputs)
    if path.exists():
        assert path.read_bytes() == raw
    else:
        assert case != "AB", "AB 必须来自原始错误的实际缩减"
        path.write_bytes(raw)
    selected = None
    for item in targets:
        target = item["id"]
        args = (review, "replay", ir, path, "--profile", TOOLS["PROFILE"], "--target", target)
        report = output(*args).decode()
        observed = json.loads(value(report, "原始观察"))
        assert observed == observe(doc, inputs, item["definition"]), (ir, case, item)
        kind = expected_kind if target == goal or expected_kind == "pre-rejected" else "target-not-violated"
        assert observed["kind"] == kind, (ir, case, report)
        if target != goal:
            continue
        selected = report
        if expected_kind == "pre-rejected":
            rejected = output(*args, "--reduce").decode()
            assert "未执行转换，未检查保证" in rejected and "缩减不适用" in rejected, rejected
            assert not any(s in rejected for s in ("删行尝试", "缩减输入", "逐行诊断")), rejected
        if ir.stem != "original":
            continue
        reduced = output(*args, "--reduce").decode()
        assert reduced.startswith(report)
        if case == "ABC":
            assert "同一目标复核一致，合计删除 1 行" in reduced and "删行尝试 5 次" in reduced, reduced
            kept = value(reduced, "缩减输入").encode()
            assert value(reduced, "缩减输入摘要") == TOOLS["P2"]["raw_digest"](kept)
            ab = {"trips": [dict(active=True, row=row) for row in CASES["AB"]]}
            assert json.loads(value(reduced, "缩减观察")) == observe(doc, ab, item["definition"])
            (ir.parent / "AB.world.jcs").write_bytes(kept)
        else:
            assert "本次扫描无可删行" in reduced and "删行尝试 2 次" in reduced, reduced
    assert selected is not None
    return path, selected


def check(rax, review, tmp):
    goals = set()
    total = 0
    initial_goal = None
    for name, code in PROGRAMS.items():
        source = tmp / f"{name}.rax"
        source.write_text(code, encoding="utf-8")
        ir, doc, targets, goal = TOOLS["compile_source"](rax, source, dynamic_count=6 if name == "weak" else 8)
        assert goal not in goals
        goals.add(goal)
        if name == "original":
            initial_goal = goal
        else:
            stale = subprocess.run([review, "replay", ir, tmp / "ABC.world.jcs", "--profile",
                                    TOOLS["PROFILE"], "--target", initial_goal, "--reduce"],
                                   capture_output=True, text=True, timeout=15)
            assert stale.returncode == 1 and not stale.stdout and "目标不属于本候选" in stale.stderr, stale
            comparison = output(review, "compare", tmp / "original.jcs", ir, tmp / "ABC.world.jcs").decode()
            for label, changed in (("前提", name == "narrow"), ("保证", name == "weak"),
                                   ("节点或输出绑定", name in {"partial", "repair", "misbound"})):
                assert label + ("有变化" if changed else "未变") in comparison, comparison
        # conflict 的 A 与 B 分别要求同一 gate 为 67 和 65。原前提允许它，任何实现都无法同时满足。
        cases = ("ABC", "AB", "conflict") if name == "repair" else ("ABC", "AB")
        for case, status in zip(cases, EXIT_CODES[name], strict=True):
            kind = ("target-not-violated", "target-violated", "pre-rejected")[status]
            path, report = replay(review, ir, doc, targets, goal, case, kind)
            total += len(targets)
            result = subprocess.run([rax, "run", source, path], capture_output=True, text=True, timeout=15)
            out, err = result.stdout, result.stderr
            assert result.returncode == status and "panicked" not in err, (name, case, err)
            assert (goal in err) == (status != 2), err
            if status == 2:
                assert not out and "前提拒绝，未检查保证 · 未执行转换" in err and "失败等式" not in err, err
                assert '键 "A" · 左值 "A" · 右值 "B"' in err, err
                summary = "新前提排除了 A，未检查保证"
            elif status == 1:
                assert not out and "本次输入违反保证" in err and "原因 false" in err, err
                summary = check_failure(err, report, "conflict" if case == "conflict" else name)
            else:
                expected = WEAK if name == "weak" else EXPECTED
                assert out == "".join(expected.splitlines(True)[:len(CASES[case])]), (name, case, out)
                assert "本次输入未违反保证" in err and "失败等式" not in err, err
                summary = "只查是否存在，时刻仍错" if name == "weak" else "本次时刻与手算一致"
            print(name, case, kind, summary)
    print(f"班次时刻核对通过 · {len(goals)} 份完整义务集、{total} 项动态观察，另验缩减与末轮")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rax", type=Path)
    parser.add_argument("offline_review", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="axiom-reference-") as folder:
        check(args.rax.resolve(strict=True), args.offline_review.resolve(strict=True), Path(folder))

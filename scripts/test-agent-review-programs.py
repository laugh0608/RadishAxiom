#!/usr/bin/env python3
"""以第 39 章冻结的源码和手算结果对照两段表程序。只调用仓内 rax 示例。"""
import argparse
import ast
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory


if not __debug__:
    raise RuntimeError("请启用断言")

ROOT = Path(__file__).resolve().parents[1]
CHAPTER = ROOT / "docs/records/language-design/39-replay.md"
DEMO = ROOT / "crates/axiom-ir/examples/rax/review"

# 原事件的组号与用途、汇总（总数，普通数）、候选（必做数，重复数）。
WINDOWS = (
    ("first", "A+ B+ A+ B+ B- C+ C- A+ D+ E+ F+ G-",
     [("A", 3, 3), ("B", 3, 2), ("C", 2, 1), ("D", 1, 1), ("E", 1, 1), ("F", 1, 1), ("G", 1, 0)],
     [("A", 0, 2), ("B", 1, 1)]),
    ("second", "J+ J- J+ J+ K- K+ K+ K-",
     [("J", 4, 3), ("K", 4, 2)], [("J", 1, 2), ("K", 2, 1)]),
)


def chapter_programs():
    # 只取两个顶层字符串常量。文档中的导入、命令和重放代码一律不执行。
    block, = re.findall(r"^```python\n(.*?)\n^```$", CHAPTER.read_text(encoding="utf-8"), re.S | re.M)
    assignments = [node for node in ast.parse(block).body if isinstance(node, ast.Assign)]

    def literal(name):
        node, = (stmt.value for stmt in assignments if len(stmt.targets) == 1
                 and isinstance(stmt.targets[0], ast.Name) and stmt.targets[0].id == name)
        assert isinstance(node, ast.Constant) and isinstance(node.value, str)
        return node.value

    old = literal("old")
    assert old.count("and g.normal == g.calls") == 2 and old.count("protected_count: 0") == 1
    current = old.replace("and g.normal == g.calls", "and g.first <= g.normal").replace(
        "protected_count: 0", "protected_count: g.calls - g.normal")
    assert sum(a != b for a, b in zip(old.splitlines(), current.splitlines(), strict=True)) == 3
    return literal("tally"), old, current


def digest(data):
    return "sha256:" + sha256(data).hexdigest()


def inventory(run, source, count):
    ir = run("ir", source)
    p2 = run("obligations", source)
    manifest = json.loads(p2)
    assert manifest["ir_artifact"] == digest(ir)
    raw = source.read_bytes()
    report = run("check", source).decode().splitlines()
    assert report[:4] == ["源码 " + digest(raw), "IR " + manifest["ir_document_digest"],
                          "P2 " + digest(p2), f"义务数量 {count} · 仅生成，未求解"]
    assert len(report[4:]) == len(manifest["obligations"]) == count
    lines = raw.decode().splitlines(keepends=True)
    for line, target in zip(report[4:], manifest["obligations"], strict=True):
        kind, ident, location = line.split()
        assert (kind, ident) == (target["definition"]["kind"], target["id"])
        # 注释和排版会移动坐标。逐项回查当前原件，不能沿用实验源码位置。
        focus = run("check", source, "--target", ident).decode().splitlines()
        assert len(focus) == 6 and focus[:5] == [*report[:4], line]
        row, col = map(int, location.split(":"))
        fragment = json.loads(focus[5])
        assert row >= 1 and col >= 1 and fragment
        assert "".join(lines[row - 1:])[col - 1:].startswith(fragment)
    guarantee, = (line for line in report[4:] if line.startswith("contract-guarantee "))
    return ir, p2, guarantee


def check_program(run, reference, application, count):
    ir, p2, old_goal = inventory(run, reference, count)
    actual_ir, actual_p2, goal = inventory(run, application, count)
    assert ir == actual_ir and p2 == actual_p2
    assert old_goal.split()[1] == goal.split()[1]
    print(f"{application.name} · check {count} 项 · IR {len(ir)} 字节、完整 P2 {len(p2)} 字节逐字一致")
    print(goal)


def summary(groups):
    return {"summary": [dict(bucket=k, calls=str(n), normal=str(m), first="1", minimum="2")
                        for k, n, m in groups]}


def check_windows(run, programs):
    for name, spec, groups, selected in WINDOWS:
        original = json.loads((DEMO / name / "events.json").read_bytes())
        rows = sorted(original["events"], key=lambda row: row["eid"])
        expected = [(f"E{i:02}", k, "ordinary" if sign == "+" else "required")
                    for i, (k, sign) in enumerate(spec.split(), 1)]
        assert [(r["eid"], r["bucket"], r["role"]) for r in rows] == expected
        events = {"events": [dict(eid=r["eid"], bucket=r["bucket"], ordinary=str(int(r["role"] == "ordinary")))
                             for r in rows]}
        summed = "".join(f'bucket="{k}"  calls={n}  normal={m}\n' for k, n, m in groups).encode()
        picked = "".join(f'bucket="{k}"  protected_count={p}  revisit={r}\n' for k, p, r in selected).encode()
        for tally, select in programs:
            assert run("run", tally, data=events) == summed
            # 第二段输入取手算汇总，独立于第一段的实际结果。实际转接另测。
            assert run("run", select, data=summary(groups)) == picked
    for tally, select in programs:
        assert run("run", tally, data={"events": []}) == b""
        assert run("run", select, data=summary([])) == b""


def negative_cases(run, tmp, old, current):
    cut = "\n{\n    let picked"
    old_goal, old_impl = old.split(cut)
    goal, impl = current.split(cut)
    mixed = summary([("B", 3, 2)])
    for i, code in enumerate((old_goal + cut + impl, goal + cut + old_impl,
                              current.replace("protected_count: g.calls - g.normal", "protected_count: 0"),
                              current.replace("revisit: g.normal - g.first", "revisit: g.calls - g.first"))):
        path = tmp / f"mismatch-{i}.rax"
        path.write_text(code, encoding="utf-8")
        assert "本次输入违反保证" in run("run", path, data=mixed, status=1)
    assert "前提拒绝" in run("run", DEMO / "select.rax", data=summary([("A", 1, 2)]), status=2)
    for stage in ("Output", "Evaluation"):
        rows = [dict(eid=f"E{i:03}", bucket="A", ordinary=str(int(stage == "Evaluation" or i % 3 != 0)))
                for i in range(100)]
        diagnostic = run("run", DEMO / "tally.rax", data={"events": rows}, status=2)
        assert all(s in diagnostic for s in ("ResourceLimit", "ValueCells", stage))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rax", type=Path)
    exe = parser.parse_args().rax.resolve(strict=True)
    with TemporaryDirectory() as directory:
        tmp = Path(directory)

        def run(command, source, *args, data=None, status=0):
            if data is not None:
                args = ("--rows", "-")
            payload = json.dumps(data).encode() if data is not None else b""
            result = subprocess.run([exe, command, source, *args], input=payload, capture_output=True,
                                    cwd=tmp, timeout=10)
            err = result.stderr.decode()
            assert "panicked" not in err and result.returncode == status, (command, source.name, result.returncode)
            if status:
                assert not result.stdout
                return err
            if command == "run":
                assert "本次输入未违反保证" in err
            else:
                assert not err and result.stdout
            return result.stdout

        tally, old, current = chapter_programs()
        for name, code, count in (("tally", tally, 14), ("select", current, 16)):
            reference = tmp / f"{name}.rax"
            reference.write_text(code, encoding="utf-8")
            check_program(run, reference, DEMO / reference.name, count)
        check_windows(run, [(d / "tally.rax", d / "select.rax") for d in (tmp, DEMO)])
        negative_cases(run, tmp, old, current)
    print("两窗口与空表、四份保证违反、前提拒绝和两类同组百条超限均符合预期。")


if __name__ == "__main__":
    main()

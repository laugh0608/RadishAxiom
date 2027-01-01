#!/usr/bin/env python3
"""在公开合成副本中准备维护题，并将交回的源码对照原要求。"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from typing import NamedTuple

from p4b_replay_semantics import world_bytes

if not __debug__:
    raise RuntimeError("请启用断言")

ROOT = Path(__file__).resolve().parents[1]
IR = ROOT / "crates/axiom-ir"
REVIEW = IR / "examples/rax/review"
ORIGINAL = (REVIEW / "select.rax").read_bytes()
if sha256(ORIGINAL).hexdigest() != "6b86662e975c1e2c652cc6744944e3a77f0d63fb237313a52ac5eac6c40b95bc":
    raise RuntimeError("本题绑定 d961ea6 的 select.rax，请先审阅基线变化")


def replace_once(source, old, new):
    if source.count(old) != 1:
        raise ValueError("故障注入位置不唯一")
    return source.replace(old, new)


FAULT = replace_once(ORIGINAL, b"revisit: g.normal - g.first", b"revisit: g.calls - g.first")
# 对照组仅在临时副本改保证，让它接受错绑，原保证仍须能抓住差异。
CHANGED = replace_once(FAULT, b"r.revisit == g.normal - g.first", b"r.revisit == g.calls - g.first")


def rows(*entries):
    items = [dict(bucket=k, calls=str(n), normal=str(o), first=str(f), minimum=str(m))
             for k, n, o, f, m in entries]
    return json.dumps({"summary": items}, separators=(",", ":")).encode() + b"\n"


CASES = {"case-1.json": rows(("A", 3, 3, 1, 2)), "case-2.json": rows(("B", 3, 2, 1, 2))}
GUIDE = (IR / "guides/rax-repair.md").read_bytes().split(b"---\n\n", 1)[1]


def prepare(folder, rax):
    folder.mkdir()
    shutil.copy(rax, folder / "rax")
    (folder / "README.md").write_bytes(GUIDE)
    (folder / "select.rax").write_bytes(FAULT)
    for name, data in CASES.items():
        (folder / name).write_bytes(data)


def returned_source(folder, rax):
    # 只取回源码，复核始终用验收方的二进制。
    expected = {"rax": rax.read_bytes(), "README.md": GUIDE, **CASES}
    assert {p.name for p in folder.iterdir()} == {*expected, "select.rax"}, "交回目录清单变化"
    for name, data in expected.items():
        assert (folder / name).read_bytes() == data, f"{name} 内容变化"
    fixed = (folder / "select.rax").read_bytes()
    header, marker, _ = FAULT.partition(b"\n{\n")
    assert marker and fixed.startswith(header + marker), "原声明、前提或保证发生变化"
    return fixed


def invoke(*args, data=b"", status=0, env=None):
    p = subprocess.run(args, input=data, capture_output=True, timeout=30, env=env)
    assert p.returncode == status and b"panicked" not in p.stderr, (args, p.returncode, p.stderr)
    if status:
        assert not p.stdout and p.stderr
    return p.stdout, p.stderr.decode()


def output(*args):
    raw, err = invoke(*args)
    assert raw and not err
    return raw


class Program(NamedTuple):
    path: Path
    ir: Path
    doc: dict
    obligations: bytes
    goal: str
    location: str

    def contract(self, role):
        item, = (c for c in self.doc["contracts"] if c["definition"]["role"] == role)
        return item


def digest(raw):
    return "sha256:" + sha256(raw).hexdigest()


def compile_case(tmp, rax, name, source):
    path = tmp / f"{name}.rax"
    path.write_bytes(source)
    ir = path.with_suffix(".jcs")
    ir.write_bytes(output(rax, "ir", path))
    obligations = output(rax, "obligations", path)
    manifest = json.loads(obligations)
    assert manifest["ir_artifact"] == digest(ir.read_bytes())
    lines = output(rax, "check", path).decode().splitlines()
    assert lines[:4] == ["源码 " + digest(source), "IR " + manifest["ir_document_digest"],
                         "P2 " + digest(obligations), "义务数量 16 · 仅生成，未求解"]
    assert len(lines[4:]) == len(manifest["obligations"]) == 16
    locations = {}
    for line, target in zip(lines[4:], manifest["obligations"], strict=True):
        kind, ident, loc = line.split()
        assert (kind, ident) == (target["definition"]["kind"], target["id"])
        if kind == "contract-guarantee" or (name == "fault" and kind in ("numeric-range", "field-origin")):
            focus = output(rax, "check", path, "--target", ident).decode().splitlines()
            assert focus[:5] == [*lines[:4], line] and len(focus) == 6
            fragment = json.loads(focus[5])
            locations[kind, loc] = fragment
            if kind == "contract-guarantee":
                assert fragment.startswith("forall g in summary")
    if name == "fault":
        assert locations["numeric-range", "24:34"] == "g.normal - g.first"
        for kind in ("numeric-range", "field-origin"):
            assert locations[kind, "36:18"] == "g.calls - g.first"
    (_, goal, location), = (line.split() for line in lines if line.startswith("contract-guarantee "))
    program = Program(path, ir, json.loads(ir.read_bytes()), obligations, goal, location)
    target, = (t for t in manifest["obligations"] if t["id"] == goal)
    assert target["definition"]["subject"]["id"] == program.contract("guarantee")["id"]
    print(name, *lines[:3], "保证", location, goal)
    return program


def run(rax, program, data, expected):
    # None 表示给定输入违反保证。空表则须在成功时交付空字节。
    failed = expected is None
    raw, err = invoke(rax, "run", program.path, "--rows", "-", data=data, status=int(failed))
    assert f"保证 {program.location}  {program.goal}\n" in err
    if failed:
        assert "本次输入违反保证" in err and "原因 false" in err
    else:
        assert "本次输入未违反保证" in err and raw == expected, (program.path, raw)


def compare(review, before, after, path, expected):
    # 原保证来自修复前的故障件，候选表必须来自本次候选保证的观察。
    args = before.ir, after.ir, path
    main = output(review, "compare", *args)
    full = output(review, "compare", "--check-original-guarantees", *args)
    assert full.startswith(main)
    report, tail = main.decode(), full[len(main):].decode()
    assert "用原保证复核本次候选输出" not in report
    assert tail.startswith("\n用原保证复核本次候选输出\n")
    assert "前提未变" in report and "接口未变" in report and "类型及字段标签未变" in report
    for label, changed in (("保证", before.contract("guarantee") != after.contract("guarantee")),
                           ("节点或输出绑定", before.doc["nodes"] != after.doc["nodes"])):
        assert label + ("有变化" if changed else "未变") in report
    step = report.rsplit(f"\n{after.goal} contract-guarantee  ", 1)[1]
    observation = step.split("\n  观察 ", 1)[1].splitlines()[0]
    assert f"取表所用候选目标 {after.goal}，观察 {observation}\n" in tail
    original = f"原保证目标 {before.goal}，契约 {before.contract('guarantee')['id']}\n"
    assert tail.count("原保证目标 ") == 1 and original in tail
    finding = tail.split(original)[1]
    if expected:
        assert finding == "本次输出满足这项原保证。\n", finding
    else:
        assert finding.startswith("本次输出违反这项原保证") and "满足这项" not in finding
    return observation


def table(*rows):
    return b"".join(f'bucket="{k}"  protected_count={n}  revisit={m}\n'.encode()
                    for k, n, m in rows)


def check_inputs(tmp, rax, fault, fixed, changed, layout):
    # 逐行期望手写。另取未发给维护者的 W02，J 和 K 的重复数都与错绑结果有区分。
    cases = [
        ("A", CASES["case-1.json"], table(("A", 0, 2)), None),
        ("B", CASES["case-2.json"], table(("B", 1, 1)), table(("B", 1, 2))),
        ("W02", rows(("J", 4, 3, 1, 2), ("K", 4, 2, 1, 2)),
         table(("J", 1, 2), ("K", 2, 1)), table(("J", 1, 3), ("K", 2, 3))),
    ]
    for label, data, correct, misbound in cases:
        path = tmp / f"{label}.world.jcs"
        world = {"summary": [{"active": True, "row": row} for row in json.loads(data)["summary"]]}
        path.write_bytes(world_bytes(fault.doc, world))
        observations = []
        for program, expected, satisfies in [
                (fault, None if misbound else correct, not misbound),
                (fixed, correct, True), (changed, misbound or correct, not misbound),
                (layout, correct, True)]:
            assert world_bytes(program.doc, world) == path.read_bytes()
            run(rax, program, data, expected)
            observations.append(compare(rax.with_name("offline_review"), fault, program, path, satisfies))
        assert observations[1] == observations[3]
        print(label, "原保证复核（故障、修复、只改保证、修复后只改排版）",
              "满足 满足 满足 满足" if not misbound else "违反 满足 违反 满足")

    # 维护者在表程序层自拟的输入。first、minimum 不限于应用政策。
    for n in (1, 0):
        data = rows(("Z", n, 0, 0, 0))
        run(rax, fault, data, None if n else table(("Z", 0, 0)))
        run(rax, fixed, data, table(("Z", n, 0)))
    mixed = rows(("A", 3, 3, 1, 2), ("B", 3, 2, 1, 2), ("C", 3, 1, 1, 2), ("D", 3, 2, 3, 2),
                 ("E", 100, 100, 0, 0), ("F", 100, 0, 0, 0), ("G", 2, 2, 2, 2))
    run(rax, fixed, mixed, table(("A", 0, 2), ("B", 1, 1), ("E", 0, 100), ("F", 100, 0), ("G", 0, 0)))
    run(rax, fixed, rows(), b"")
    _, err = invoke(rax, "run", fixed.path, "--rows", "-", data=rows(("N", 1, 2, 1, 2)), status=2)
    assert "前提拒绝" in err


def check_caller(tmp, rax, fault, fixed, changed):
    # 逐字复制宿主、登记表和上游程序。只给隔离的脚本目录替换第二段源码。
    driver = tmp / "scripts/agent-review.py"
    driver.parent.mkdir()
    for name in (driver.name, "agent_review_tables.py", "agent_review_page.py",
                 "agent_review_protocol.py", "agent_review_transport.py"):
        shutil.copyfile(ROOT / "scripts" / name, driver.parent / name)
    profile = Path("contracts/agent-review-handoff/v0.1/profile.json")
    (tmp / profile.parent).mkdir(parents=True)
    shutil.copyfile(ROOT / profile, tmp / profile)
    programs = tmp / REVIEW.relative_to(ROOT)
    programs.mkdir(parents=True)
    shutil.copyfile(REVIEW / "tally.rax", programs / "tally.rax")
    assert rax == rax.parents[2] / "debug/examples/rax"
    env = dict(os.environ, CARGO_TARGET_DIR=str(rax.parents[2]))
    for window in ("first", "second"):
        args = [sys.executable, "-B", driver]
        for program, status, reason in [(fault, 1, "本次输入违反保证"), (changed, 2, "成功诊断或保证目标不符")]:
            shutil.copyfile(program.path, programs / "select.rax")
            _, err = invoke(*args, "--tables", REVIEW / window, env=env, status=status)
            assert f"select.rax · {reason}" in err, err
        shutil.copyfile(fixed.path, programs / "select.rax")
        for mode in ([], ["--all"], ["--tables"]):
            out, err = invoke(*args, *mode, REVIEW / window, env=env)
            baseline, stderr = invoke(sys.executable, "-B", ROOT / "scripts" / driver.name,
                                      *mode, REVIEW / window, env=env)
            assert not err and not stderr and out == baseline and out
    print("未改调用方 · 两窗故障和改保证均被阻断，修复后默认、--all、--tables 六份输出逐字一致")


def check(tmp, rax, source):
    fault = compile_case(tmp, rax, "fault", FAULT)
    fixed = compile_case(tmp, rax, "fixed", source)
    changed = compile_case(tmp, rax, "changed", CHANGED)
    layout = compile_case(tmp, rax, "layout", b"\n" + source)
    assert len({fault.goal, fixed.goal, changed.goal}) == 3, "实现未修复或与改要求的对照混用"
    assert fault.doc["contracts"] == fixed.doc["contracts"]
    assert changed.contract("assume") == fault.contract("assume")
    assert changed.contract("guarantee") != fault.contract("guarantee")
    for key in ("nodes", "outputs"):
        assert fixed.doc[key] != fault.doc[key] == changed.doc[key]
    assert fixed.ir.read_bytes() == layout.ir.read_bytes() == output(rax, "ir", REVIEW / "select.rax")
    assert fixed.obligations == layout.obligations == output(rax, "obligations", REVIEW / "select.rax")
    assert (fixed.location, layout.location) == ("19:5", "20:5")
    _, stale = invoke(rax, "check", fixed.path, "--target", fault.goal, status=2)
    assert "完整义务 ID 不属于本候选" in stale
    check_inputs(tmp, rax, fault, fixed, changed, layout)
    check_caller(tmp, rax, fault, fixed, changed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rax", type=Path, help="同目录已有 offline_review 和 agent_review_handoff 的 debug/examples/rax")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare", type=Path, help="创建一个新目录，只交付题面与工具")
    mode.add_argument("--returned", type=Path, help="检查维护者交回的整个题目目录")
    args = parser.parse_args()
    rax = args.rax.resolve(strict=True)
    if args.prepare:
        prepare(args.prepare, rax)
    else:
        if args.returned:
            source = returned_source(args.returned, rax)
            print("复核交回副本，保留原要求")
        else:
            source = ORIGINAL
            print("用仓内正确版重放验收对照，未执行新的独立接手")
        with TemporaryDirectory() as directory:
            check(Path(directory), rax, source)

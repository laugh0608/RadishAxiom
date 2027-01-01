#!/usr/bin/env python3
"""隔离维护题的验收方。题包不含交回差异、验收输入或本脚本。"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

from agent_review_maintenance_cases import cases
import agent_review_tables as tables
from p4b_replay_semantics import world_bytes


if not __debug__:
    raise RuntimeError("验收须启用断言")

SCRIPTS = Path(__file__).resolve().parent
TASK = SCRIPTS / "agent-review-maintenance"
TRIAL = runpy.run_path(str(TASK / "trial.py"))["trial"]
APP = runpy.run_path(str(SCRIPTS / "agent-review.py"))
PROFILE = json.loads((SCRIPTS.parent / "contracts/agent-review-handoff/v0.1/profile.json")
                     .read_bytes())["stages"]
DEBUG = tables.HELPER.parent.parent
RAX = DEBUG / "examples/rax"
FILES = {
    **{f: TASK / f for f in ("main.rs", "binding.rs", "trial.py", "README.md")},
    **{f: tables.PROGRAMS / f for f in ("tally.rax", "select.rax")},
    **{f: DEBUG / f for f in ("libradishaxiom_ir.rlib", "libradishaxiom_digest.rlib")},
    "rax": RAX,
}
OLD = PROFILE["tally"]["target"]
NEW = "sha256:2a0c3114039afc35f5cd354990ba14025bc305608b018afa7c28c007f58dfd22"
MOVED = 'FromField::Rename("ordinary_seen")'
START = FILES["binding.rs"].read_text(encoding="utf-8")
STALE = START.replace(OLD, NEW)
FIXED = STALE.replace('FromField::Same("normal")', MOVED)
ORIGINAL = FILES["tally.rax"].read_bytes()
RENAMED = ORIGINAL.replace(b"normal", b"ordinary_seen")
assert ORIGINAL.count(b"normal") == 3 and START != STALE != FIXED


def prepare(path):
    path.mkdir()
    for name, item in FILES.items():
        shutil.copy(item, path / name)


def returned(path):
    # 只接受这道题指定的精确编辑。绝不执行交回目录的代码或链接其中的库。
    assert not path.is_symlink() and {p.name for p in path.iterdir()} == FILES.keys()
    edits = {"tally.rax": RENAMED, "binding.rs": FIXED.encode()}
    for name, original in FILES.items():
        p = path / name
        assert not p.is_symlink() and p.is_file() and p.stat().st_nlink == 1, name
        expected = edits[name] if name in edits else original.read_bytes()
        assert p.stat().st_size == len(expected) and p.read_bytes() == expected, name
    print("交回清单与指定的五行修改逐字节相符")


def digest(data):
    return "sha256:" + sha256(data).hexdigest()


def compile_case(path, count):
    def output(command, *args):
        p = subprocess.run([RAX, command, path, *args], capture_output=True, timeout=10)
        assert not p.returncode and p.stdout and not p.stderr, (command, p.stderr)
        return p.stdout

    ir, p2 = output("ir"), output("obligations")
    manifest = json.loads(p2)
    assert manifest["ir_artifact"] == digest(ir)
    lines = output("check").decode().splitlines()
    assert lines[:4] == ["源码 " + digest(path.read_bytes()), "IR " + manifest["ir_document_digest"],
                         "P2 " + digest(p2), f"义务数量 {count} · 仅生成，未求解"]
    assert len(manifest["obligations"]) == len(lines[4:]) == count
    for line, item in zip(lines[4:], manifest["obligations"], strict=True):
        assert line.split()[:2] == [item["definition"]["kind"], item["id"]]
    goal, = (line for line in lines[4:] if line.startswith("contract-guarantee "))
    target = goal.split()[1]
    assert output("check", "--target", target).decode().splitlines()[4] == goal
    ids = [digest(path.read_bytes()), manifest["ir_document_digest"], digest(ir), digest(p2), target]
    print(path.name, *ids)
    return ids, ir, p2


def originals(project):
    old, receiver = compile_case(project / "tally.rax", 14), compile_case(project / "select.rax", 16)
    for name, (ids, _, _) in (("tally", old), ("select", receiver)):
        assert ids == [PROFILE[name][k] for k in ("source", "document", "ir", "p2", "target")]
    path = project / "tally.rax"
    path.write_bytes(RENAMED)
    new = compile_case(path, 14)
    assert new[0][-1] == NEW and all(a != b for a, b in zip(old[0], new[0], strict=True))
    assert compile_case(project / "select.rax", 16) == receiver
    stale = subprocess.run([RAX, "check", path, "--target", OLD], capture_output=True, timeout=10)
    assert stale.returncode == 2 and not stale.stdout and "不属于本候选" in stale.stderr.decode()
    return old, new, receiver


def check_world(record, program, inputs):
    ids, ir, _ = program
    port, rows = next(iter(json.loads(inputs).items()))
    world = {port: [{"active": True, "row": r} for r in rows]}
    assert record[:-1] == [*ids, digest(world_bytes(json.loads(ir), world))]


def execute(project, source, binding, column, data, failure=None, marker=None):
    (project / "tally.rax").write_bytes(source)
    (project / "binding.rs").write_text(binding, encoding="utf-8")
    with TemporaryDirectory() as folder:
        tmp = Path(folder)
        p = TRIAL(project, tmp, column, *data)
        log, error = p.stdout.decode(), p.stderr.decode().strip()
        captures = sorted(tmp.glob("actual-*.json"))
        if failure:
            assert p.returncode == 1 and error.splitlines()[-1] == failure, (failure, error, log)
            assert not captures and "\nreview " not in log
            if marker:
                assert marker in log + error
            print("按预期拒绝", error.replace("\n", " · "))
            return
        assert not p.returncode and not error and len(captures) == 2, (error, log)
        assert "实际来源 true · 五列 true" in log
        generator = digest(b"review-maintenance\0" + FILES["main.rs"].read_bytes()
                           + b"\0" + binding.encode())
        assert log.splitlines()[0] == "生成器 " + generator
        actual = [json.loads((tmp / f"actual-{name}.json").read_bytes())
                  for name in ("summary", "review")]
        summary = tables.read_table("tally", actual[0], "summary", ("calls", column))
        review = tables.read_table("select", actual[1], "review", ("protected_count", "revisit"))
        assert (summary, review) == data[1:]
        return log, (summary, review), (tmp / "bound.json").read_bytes()


def metering(log, groups, renamed):
    # 仅解析本测试的调试记录，实际取表、放行与页面均不读取日志。
    records = [dict((k, int(v)) for k, v in re.findall(r"([a-z_]+): ([0-9]+)", line))
               for line in log.splitlines() if "ReplayUsage" in line]
    assert len(records) == 5 and all(len(r) == 13 for r in records)
    base, exported, bound, _, _ = records
    assert bound["comparisons"] - exported["comparisons"] == (50 if renamed else 40)
    # 将改名带来的已知增量扣除后，两版每一阶段的全部维度均须相同。
    if renamed:
        extra = groups * (len("ordinary_seen") - len("normal"))
        for record in (exported, bound):
            record["value_cells"] -= extra
            record["text_bytes"] -= 2 * extra
            record["output_bytes"] -= 2 * extra
        bound["comparisons"] -= 10
    assert base["rows"] + 2 * groups == exported["rows"] == bound["rows"] - groups
    return records


def check_page(page, requests, show_all):
    # 六窗均完整可比。直接用清单原序和用途核对，避免两版复用展示函数而一起漏项。
    ordinary = {}
    required = []
    trace = []
    for seq, request in enumerate(requests, 1):
        key, eid = request["bucket"], request["eid"]
        if request["role"] == "required":
            required.append(eid)
            role = "必做复核"
        else:
            assert request["role"] == "ordinary"
            ordinary[key] = ordinary.get(key, 0) + 1
            role = "普通"
        trace.append((f"{seq:02}", eid, key, role))
    shown = re.findall(r"^([A-Z])  同版.+?重复 (\d+)", page, re.M)
    assert shown == [(k, str(n - 1)) for k, n in sorted(ordinary.items())
                     if n >= (2 if show_all else 3)]
    assert re.findall(r"^(\d+)  (E\d+)  ([A-Z])  V\d+  (普通|必做复核)", page, re.M) == trace
    if required:
        block = page.split(f"保留复核（全窗已知 {len(required)} 次）", 1)[1]
        assert re.findall(r"E\d+", re.split(r"\n(?!    )", block, maxsplit=1)[0]) == required
    elif requests:
        assert "全窗没有已知必做复核。" in page
    else:
        assert "本窗口无事件。" in page


def positive(project, programs, data, pages, verbose):
    old, new, receiver = programs
    results = []
    for column, source, binding, program in (("normal", ORIGINAL, START, old),
                                              ("ordinary_seen", RENAMED, FIXED, new)):
        log, (summary, review), bound = execute(project, source, binding, column, data)
        if verbose:
            print(log, end="")
        report = [line.split()[1:] for line in log.splitlines()
                  if line.startswith(("summary ", "review "))]
        first, second = report
        check_world(first, program, data[0])
        check_world(second, receiver, bound)
        # 用实际两表复排，不向 pair 注入预期行。与原应用的进程结果逐字对照。
        source_info, events, original_pages = pages
        state, counts, _ = APP["coverage"](events)
        for show_all in (False, True):
            page = APP["page"](source_info, events, state, counts, summary, review, show_all=show_all)
            assert page == original_pages["--all" if show_all else ""]
            check_page(page, source_info["requests"], show_all)
        detail = APP["describe"](source_info["window"], events, state, counts)
        assert detail == original_pages["--source-only"]
        assert detail + tables.describe_tables(summary, review) == original_pages["--tables"]
        usage = metering(log, len(summary), column != "normal")
        results.append((bound, second[:-1], usage, first[-1], second[-1]))
    before, after = results
    assert before[:3] == after[:3] and before[3] != after[3] and before[4] != after[4]


def controls(project, equal, mixed, empty):
    def reject(data, binding, failure, marker=None):
        execute(project, RENAMED, binding, "ordinary_seen", data, failure, marker)

    reject(mixed, START, "First Binding")
    for data in (equal, mixed, empty):
        reject(data, STALE, "Bind Binding", "summary sha256:")
    swap = FIXED.replace('FromField::Same("calls")', MOVED).replace(
        f'("normal", {MOVED})', '("normal", FromField::Same("calls"))')
    reject(equal, swap, "Bind Binding")

    # 同型错绑仍可合法构造五列。只取 W71 的 L，普通次数恰等于门槛。
    only_l = tables.encode({"events": [r for r in json.loads(equal[0])["events"]
                                       if r["bucket"] == "L"]})
    alias = FIXED.replace('("minimum", FromField::Constant("2"))', f'("minimum", {MOVED})')
    alias = alias.replace(f'("normal", {MOVED})', '("normal", FromField::Constant("2"))')
    reject((only_l, {"L": (2, 2)}, {"L": (0, 1)}), alias, "Approve Rejected",
           "实际来源 false · 五列 true")
    reject(mixed, alias, "Approve Rejected", "实际来源 false · 五列 false")

    # 仅在展示副本中换列名，展示文字不参与交接。旧三列表仍无法通过新要求。
    _, actual, _ = execute(project, ORIGINAL, START, "normal", mixed)
    display = tables.describe_tables(*actual).replace("  普通 ", "  ordinary_seen ")
    assert "D  总数 4  ordinary_seen 2" in display
    execute(project, ORIGINAL, START, "ordinary_seen", mixed, "Prepare Rejected", "summary 与独立核算不符")

    # 改坏聚合后，单改保证让它接受总数。目标成功时仍须核对原事件。
    broken = RENAMED.replace(b"ordinary_seen: sum(ordinary)", b"ordinary_seen: count()")
    excused = broken.replace(b"events.sum_where(t => t.bucket == e.bucket, t => t.ordinary)",
                             b"events.count_where(t => t.bucket == e.bucket)")
    assert RENAMED != broken != excused
    for source, failure in ((broken, "First Outcome(TargetViolated)"), (excused, "Prepare Rejected")):
        path = project / "tally.rax"
        path.write_bytes(source)
        ids, _, _ = compile_case(path, 14)
        assert ids[-1] not in (OLD, NEW)
        binding = FIXED.replace(NEW, ids[-1])
        execute(project, source, binding, "ordinary_seen", equal)
        execute(project, source, binding, "ordinary_seen", mixed, failure,
                "summary 与独立核算不符" if source == excused else None)


def windows():
    yield from cases()
    # 已公开三窗仅作回归。W03 沿用迁移试验中按 K 取子窗的办法。
    for name, summary, review in [
        ("first", {"A": (3, 3), "B": (3, 2), "C": (2, 1), "D": (1, 1),
                   "E": (1, 1), "F": (1, 1), "G": (1, 0)}, {"A": (0, 2), "B": (1, 1)}),
        ("second", {"J": (4, 3), "K": (4, 2)}, {"J": (1, 2), "K": (2, 1)}),
    ]:
        source, received, _, _ = APP["read_window"](tables.PROGRAMS / name)
        yield source, received, summary, review
    subset = runpy.run_path(str(SCRIPTS / "test-agent-review-probe.py"))["window"]
    with TemporaryDirectory() as folder:
        path = subset(Path(folder), "second", bucket="K", code="W03")
        source, received, _, _ = APP["read_window"](path)
        yield source, received, {"K": (4, 2)}, {"K": (2, 1)}


def audit(tmp, verbose):
    project = tmp / "baseline"
    prepare(project)
    programs = originals(project)
    inputs = {}
    for source, received, summary, review in windows():
        label = source["window"]
        window = tmp / label
        window.mkdir()
        (window / "source.json").write_bytes(tables.encode(source))
        (window / "events.json").write_bytes(tables.encode(received))
        _, _, events, _ = APP["read_window"](window)
        projected = tables.encode({"events": [
            {"bucket": r["bucket"], "eid": r["eid"], "ordinary": str(int(r["role"] == "ordinary"))}
            for r in sorted(source["requests"], key=lambda r: r["eid"])
        ]})
        assert projected == tables.project(events)
        inputs[label] = projected, summary, review
        pages = {}
        for mode in ("", "--all", "--tables", "--source-only"):
            code, message = APP["run"](([mode] if mode else []) + [str(window)])
            assert code == 0, message
            pages[mode] = message
        print(label, len(events), "条", len(summary), "组", len(review), "候选")
        positive(project, programs, inputs[label], (source, events, pages), verbose)
        with patch.object(tables, "PROGRAMS", project):
            code, message = APP["run"]([str(window)])
            assert code == 2 and "tally.rax · 程序身份不符" in message, message
    controls(project, inputs["W71"], inputs["W72"], inputs["W73"])
    print("六窗两版、实际映射、独立世界、原应用四种视图及拒绝对照通过。仅验合成输入。")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare", type=Path, help="在不存在的目录中生成练习包")
    mode.add_argument("--returned", type=Path, help="先逐字核对交回目录")
    parser.add_argument("--verbose", action="store_true", help="逐窗列出身份、映射与各阶段计量")
    args = parser.parse_args()
    if args.prepare:
        prepare(args.prepare)
    else:
        if args.returned:
            returned(args.returned)
        with TemporaryDirectory() as folder:
            audit(Path(folder), args.verbose)

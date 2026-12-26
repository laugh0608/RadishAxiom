#!/usr/bin/env python3
"""小剧场排练单。用 rax 和 offline_review 核对业务要求、失败现场与删行重放。"""
import argparse
from collections import Counter
from difflib import unified_diff
from itertools import product
import json
from pathlib import Path
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

from p4b_replay_semantics import canonical, observe, world_bytes

if not __debug__:
    raise RuntimeError("assertions must be enabled")

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "crates/axiom-ir/tests/fixtures/lighting"
P2 = runpy.run_path(str(ROOT / "scripts/generate-p2-profile-review.py"))
PROFILE = "axiom-p4-map-filter-replay-v0.1"
STRUCTURAL = {"ir-structure", "effect-empty", "field-origin"}
SAMPLE = (("L1", 1, 3, 5),)
PAIR = (("L1", 1, 2, 5), ("L2", 0, 3, 4))
INSTANT = (("L1", 3, 3, 3),)
MIXED = (("L1", 2, 2, 4), ("L2", 1, 2, 5))
FIRST = "c.first <= c.peak"
LAST = "c.peak <= c.last"
EQUAL = "c.first == c.peak"


def edit(source, old, new):
    assert source.count(old) == 1
    return source.replace(old, new)


def candidates(tmp):
    original = (FIXTURES / "original.rax").read_text(encoding="utf-8")
    repaired = (FIXTURES / "repaired.rax").read_text(encoding="utf-8")
    assert repaired == edit(original, "fall: c.last - c.first", "fall: c.last - c.peak")
    sources = {
        "original": original,
        "K": edit(original, "f.fall == c.last - c.peak", "c.last - c.peak <= f.fall"),
        "P": edit(original, "fall: c.last - c.first", "fall: c.peak - c.first"),
        "R": edit(original, "c.first <= c.peak", "c.first == c.peak"),
        "T": repaired,
        "V": edit(repaired, "c.peak <= c.last", "c.peak <= c.last and c.first != c.last"),
    }
    for name, source in sources.items():
        path = tmp / f"{name}.rax"
        path.write_text(source, encoding="utf-8")
        if name != "original":
            print("".join(unified_diff(original.splitlines(True), source.splitlines(True),
                                       "original", name, n=0)), end="")
        # 仅这六份手写布局。在原接口、前提与保证下重新检查每份实现。
        anchor = "\n{\n    return cues.map"
        assert original.count(anchor) == source.count(anchor) == 1
        restored = original.partition(anchor)[0] + anchor + source.partition(anchor)[2]
        same, = [label for label, code in sources.items() if code == restored]
        yield name, path, same


def data(rows):
    return {"cues": [{"cue_id": k, "first": str(a), "peak": str(b), "last": str(c)}
                     for k, a, b, c in rows]}


def expected(rows):
    # 先按业务说明独立计算两段时长。非法时序没有期望输出。
    if not all(a <= b <= c for _, a, b, c in rows):
        return None
    return "".join(f'cue_id="{k}"  fall={c - b}  rise={b - a}\n' for k, a, b, c in rows)


def first_mismatch(name, rows):
    # 规范合取先比 fall，再比 rise。按输入手算各候选，不能从诊断反推出保留行。
    for row in rows:
        _, a, b, c = row
        actual = b if name == "E" else c - a
        if actual != c - b:
            return row, 0, "fall", "last", c, "peak", b, actual
        if name == "both" and b != b - a:
            return row, 1, "rise", "peak", b, "first", a, b
    raise AssertionError((name, rows))


def check_precondition(code, err, witness):
    assert "未执行转换" in err and "前提拒绝，未检查保证" in err and "原因 false" in err, err
    assert not any(s in err for s in ("违反保证", "相关实现", "分组前映射", "失败等式", "应为",
                                      "program-fault", "缩减", "删行", "hidden-note")), err
    labels = re.findall(r"^(\S+) (\d+:\d+)", err, re.M)
    root = [("前提", "10:12")]
    if witness is None:
        assert labels == root and err.count("\n  | ") == 2, err
        assert not any(s in err for s in ("失败条件", "键 ", "左值", "右值")), err
        return
    key, condition, left, right = witness
    assert code.count(condition) == 1
    before = code.partition(condition)[0]
    line, column = before.count("\n") + 1, len(before.rsplit("\n", 1)[-1]) + 1
    assert labels == root + [("失败条件", f"{line}:{column}")], err
    assert f'失败条件 {line}:{column}  "{condition}"\n' in err, err
    fragment, caret = err.partition("\n失败条件 ")[2].splitlines()[1:3]
    start = fragment.removeprefix("  | ").index(condition)
    assert caret == "  | " + " " * start + "^" * len(condition), err
    assert re.findall(r"^键 .*$", err, re.M) == [f'键 "{key}" · 左值 {left} · 右值 {right}'], err


def execute(rax, source, goal, rows, rejection=None):
    result = subprocess.run([rax, "run", source, "--rows", "-"], input=canonical(data(rows)),
                            capture_output=True, timeout=15)
    out, err = result.stdout.decode(), result.stderr.decode()
    info = source.name, rows, result.returncode, out, err
    assert result.returncode in (0, 1, 2) and "panicked" not in err, info
    if result.returncode:
        assert not out, info
    if rejection:
        assert result.returncode == 2 and "输入拒绝，未检查保证" in err, info
        assert f"原因 {rejection}" in err and goal not in err, info
        assert "前提" not in err and "失败条件" not in err and "左值" not in err, info
        return "input"
    reference = expected(rows)
    if result.returncode == 2:
        assert "前提拒绝，未检查保证" in err and "原因 false" in err and goal not in err, info
        # V 含否定，整条前提退回根位置。其余版本按规范行序和条件序独立选首错。
        witness = None
        if source.stem != "V":
            equality = source.stem == "R"
            for key, a, b, c in rows:
                rejected = a != b if equality else a > b
                if rejected:
                    witness = (key, EQUAL if equality else FIRST, a, b)
                    break
                if b > c:
                    witness = (key, LAST, b, c)
                    break
            assert witness is not None, info
        check_precondition(source.read_text(encoding="utf-8"), err, witness)
        return "pre" if reference is None else "excluded"
    assert "失败条件" not in err and "前提拒绝" not in err, info
    assert reference is not None and goal in err, info
    if result.returncode == 1:
        assert "本次输入违反保证" in err and "原因 false" in err, info
        details = [line for line in err.splitlines() if line.startswith("键 ")]
        if source.stem in ("original", "E", "both"):
            row, _, field, _, left, _, right, actual = first_mismatch(source.stem, rows)
            assert details == [f'键 "{row[0]}" 的 {field} 应为 {left - right}，实际为 {actual}'], info
            location = "16:21" if field == "fall" else "15:24"
            assert re.findall(r"^失败等式 (\d+:\d+)", err, re.M) == [location], info
        elif source.stem == "nested":
            assert not details and "应为" not in err, info
            assert re.findall(r"^(\S+) \d+:\d+", err, re.M) == ["保证"], info
        return "failed"
    assert "本次输入未违反保证" in err, info
    if out == reference:
        return "correct"
    # K 的错误也要核对到具体值，避免将少行或格式变化计入同一类。
    assert source.stem == "K" and out == "".join(
        f'cue_id="{k}"  fall={c - a}  rise={b - a}\n' for k, a, b, c in rows
    ), info
    return "wrong"


def check_rows(rax, source, goal):
    def run(*rows):
        return execute(rax, source, goal, rows)

    counts = Counter()
    for a, b, c in product(range(6), repeat=3):
        outcome = run(("L1", a, b, c))
        counts[outcome] += 1
        if not a <= b <= c:
            assert outcome == "pre", (source.name, a, b, c, outcome)
            continue
        # 逐点检查哪些时刻能区分版本。只对照总数可能遗漏两次相反的误判。
        predicted = {
            "original": "correct" if a == b else "failed",
            "K": "correct" if a == b else "wrong",
            "P": "correct" if b - a == c - b else "failed",
            "R": "correct" if a == b else "excluded",
            "T": "correct",
            "V": "excluded" if a == c else "correct",
        }
        assert outcome == predicted[source.stem], (source.name, a, b, c, outcome)
    assert counts["pre"] == 160
    assert run() == "correct"
    if source.stem == "original":
        assert [run(row) for row in MIXED] == ["correct", "failed"]
    for reason, rows in [
        ("range", (("L1", 0, 2, 6),)),
        ("duplicate-key", SAMPLE * 2),
        ("capacity", (*PAIR, ("L3", 2, 2, 4))),
    ]:
        execute(rax, source, goal, rows, reason)
    print(source.stem, dict(counts))
    return counts


def output(*args):
    result = subprocess.run(args, capture_output=True, timeout=15)
    assert result.returncode == 0 and not result.stderr and result.stdout, (args, result.stderr)
    return result.stdout


def compile_source(rax, source, *, dynamic_count=8, structural_count=5):
    ir = output(rax, "ir", source)
    doc = json.loads(ir)
    path = source.with_suffix(".jcs")
    path.write_bytes(ir)
    doc_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    targets = P2["proposed_definitions"](doc, doc_id)
    manifest = P2["obligation_set"](dict(ir=doc, ir_artifact=P2["raw_digest"](ir),
                                         ir_document_digest=doc_id, definitions=targets))
    assert output(rax, "obligations", source) == canonical(manifest)
    listing = output(rax, "check", source).decode()
    assert doc_id in listing and P2["raw_digest"](canonical(manifest)) in listing
    assert len(targets) == structural_count + dynamic_count
    for item in targets:
        assert f"{item['definition']['kind']} {item['id']} " in listing
    dynamic = [item for item in targets if item["definition"]["kind"] not in STRUCTURAL]
    assert len(dynamic) == dynamic_count
    goal, = [item["id"] for item in dynamic if item["definition"]["kind"] == "contract-guarantee"]
    return path, doc, dynamic, goal


def active_rows(rows):
    return {"cues": [dict(active=True, row=dict(cue_id=k, first=a, peak=b, last=c))
                     for k, a, b, c in rows]}


def report_value(report, label):
    value, = (s.split("  ", 1)[1] for s in report.splitlines() if s.startswith(label + "  "))
    return value


def check_reduction(review, ir, doc, item, rows, report):
    if ir.stem == "nested":
        assert "尚无可靠的逐行解释" in report and "缩减不适用" in report
        assert "逐行诊断" not in report and "缩减输入" not in report
        return
    row, index, field, x, a, y, b, actual = first_mismatch(ir.stem, rows)
    detail = (f'路径 expression/body/some/and\n规范合取子句 values[{index}]\n'
              f'输入 "cues" 的 "cue_id" = "{row[0]}"，"{x}" = {a}，"{y}" = {b}\n'
              f'输出 "fades" 的 "{field}" 应为 {a - b}，实际为 {actual}')
    check_retained_row(review, ir, doc, item, rows, row, detail, report)


def check_retained_row(review, ir, doc, item, rows, row, detail, report):
    assert detail in report and f"同一目标复核一致，合计删除 {len(rows) - 1} 行" in report, report
    assert f"删行尝试 {len(rows) + 1} 次" in report
    kept = active_rows([row])
    saved = ir.with_suffix(".reduced.jcs")
    saved.write_bytes(report_value(report, "缩减输入").encode())
    assert saved.read_bytes() == world_bytes(doc, kept)
    assert report_value(report, "缩减输入摘要") == P2["raw_digest"](saved.read_bytes())
    again = output(review, "replay", ir, saved, "--profile", PROFILE, "--target", item["id"], "--reduce").decode()
    assert detail in again and "本次扫描无可删行" in again and "删行尝试 1 次" in again
    digest = report_value(report, "缩减观察摘要")
    assert digest != report_value(report, "原始观察摘要") and digest == report_value(again, "原始观察摘要")
    assert report_value(again, "原始观察") == report_value(report, "缩减观察")
    assert json.loads(report_value(again, "原始观察")) == observe(doc, kept, item["definition"])


def output_lookup_reduction(rax, review, tmp):
    # A 满足要求。B 与 C 的数值完全相同，两行都会违反同一保证。
    rows = (("A", 0, 0, 3), ("B", 1, 2, 5), ("C", 1, 2, 5))
    src = (FIXTURES / "original.rax").read_text(encoding="utf-8").replace("capacity(2)", "capacity(3)")
    body = src[src.index("match fades."):src.index("\n    }\n}")]
    find = "fades.must_find(c.cue_id).fall == c.last - c.peak"
    for query, predicate, leaf, issue in [
        (find, EQUAL, "none/value", '输出 "fades" 缺少该键对应的行'),
        ("fades.must_miss(c.cue_id)", "c.first != c.peak", "some/value",
         '输出 "fades" 列出了该键对应的行，当前分支要求该行缺席'),
        (find, None, "some/eq", '"last" = 5，"peak" = 2\n输出 "fades" 的 "fall" 应为 3，实际为 4'),
    ]:
        text = edit(src, body, query)
        if predicate:
            text = edit(text, "return cues.map", f"let kept = cues.filter(c => {predicate})\n    return kept.map")
        path = tmp / "output.rax"
        path.write_text(text, encoding="utf-8")
        ir = path.with_suffix(".jcs")
        ir.write_bytes(output(rax, "ir", path))
        doc = json.loads(ir.read_bytes())
        items = json.loads(output(rax, "obligations", path))["obligations"]
        item, = [x for x in items if x["definition"]["kind"] == "contract-guarantee"]
        world = tmp / "output.world.jcs"
        world.write_bytes(world_bytes(doc, active_rows(rows)))
        report = output(review, "replay", ir, world, "--profile", PROFILE, "--target", item["id"], "--reduce").decode()
        assert json.loads(report_value(report, "原始观察")) == observe(doc, active_rows(rows), item["definition"])
        detail = f'路径 expression/body/{leaf}\n输入 "cues" 的 "cue_id" = "B"，{issue}'
        check_retained_row(review, ir, doc, item, rows, rows[1], detail, report)


def replay(review, world, ir, doc, targets, goal, rows, decision):
    inputs = active_rows(rows)
    payload = world.read_bytes()
    assert world_bytes(doc, inputs) == payload
    for item in targets:
        target = item["id"]
        args = ("replay", ir, world, "--profile", PROFILE, "--target", target)
        if target == goal and (ir.stem in ("both", "nested") or (ir.stem in ("original", "E") and rows == MIXED)):
            report = output(review, *args, "--reduce").decode()
            check_reduction(review, ir, doc, item, rows, report)
        else:
            report = output(review, *args).decode()
        observed = json.loads(report_value(report, "原始观察"))
        assert observed == observe(doc, inputs, item["definition"]), (ir, rows, target)
        assert target in report and P2["raw_digest"](payload) in report
        if decision == "excluded":
            assert observed["kind"] == "pre-rejected" and observed["reason"] == "false"
            assert f'首个拒绝前提 {observed["contract"]}' in report and "未执行转换，未检查保证" in report
            assert "逐行诊断" not in report and "失败条件" not in report
        elif decision == "failed" and target == goal:
            assert observed["kind"] == "target-violated" and observed["witness"]["reason"] == "false"
        else:
            assert observed["kind"] == "target-not-violated"


def compare(review, tmp, ir, world, name):
    report = output(review, "compare", tmp / "original.jcs", ir, world).decode()
    for path in (world, ir, tmp / "original.jcs"):
        assert P2["raw_digest"](path.read_bytes()) in report
    for field, changed in (("前提", {"R", "V"}), ("保证", {"K"}), ("节点或输出绑定", {"P", "T", "V"})):
        assert field + ("有变化" if name in changed else "未变") in report
    assert "接口未变" in report and "类型及字段标签未变" in report
    assert report.count("5 项结构材料，8 项本机观察") == 2
    assert "归因未确定" in report and "未执行求解器" in report
    assert "候选转换定义" in report and "候选实际转换" not in report
    assert report.count("未执行转换，未检查保证") == int(name == "R")
    if name == "R":
        assert "前提未通过 8，未违反 0，违反 0" in report
        assert "候选契约 · 前提检查未通过\n  首个拒绝前提 " in report and "实现修正" not in report


def split_review(rax, review, world, programs):
    # 第二次试读沿用四份程序并重新编号。E 直接读 peak，少一个减法范围目标。
    original, _ = programs["original"]
    e = original.with_name("E.rax")
    e.write_text(edit(original.read_text(encoding="utf-8"), "fall: c.last - c.first", "fall: c.peak"),
                 encoding="utf-8")
    ir, doc, targets, goal = compile_source(rax, e, dynamic_count=7)
    replay(review, world, ir, doc, targets, goal, MIXED, "failed")
    programs["E"] = (e, goal)
    for label, name, outcome in [
        ("original", "original", "failed"), ("A", "V", "correct"), ("B", "R", "excluded"),
        ("C", "K", "wrong"), ("D", "T", "correct"), ("E", "E", "failed"),
    ]:
        source, goal = programs[name]
        joined = execute(rax, source, goal, MIXED)
        separate = [execute(rax, source, goal, [row]) for row in MIXED]
        assert joined == outcome and separate == ["correct", outcome], (label, joined, separate)
        print(label, "双行", joined, "拆行", *separate)


def multiple_failures(rax, review, original):
    both = edit(original.read_text(encoding="utf-8"), "rise: c.peak - c.first", "rise: c.peak")
    # 若删 B，A 的 active 会先失败。后续 backup 查找可能覆盖该现场，嵌套形态拒绝解释。
    nested = edit(both, "fall: public Tick", "fall: public Tick, active: public Bool, backup: public Bool")
    nested = edit(nested, "fall: c.last - c.first", "fall: c.last - c.first, active: true, backup: true")
    nested = edit(nested, "and f.fall == c.last - c.peak", """and f.fall == c.last - c.peak
                and f.active == (match fades.lookup("B") { none => false, some(g) => true })
                and f.backup == (match fades.lookup(c.cue_id) { none => false, some(g) => true })""")
    # 首例两行各错两式且数值相同，次例 A 只错第二式，B 仍两式都错。
    twins = (("A", 1, 2, 5), ("B", 1, 2, 5))
    rise = (("A", 1, 1, 3), ("B", 2, 4, 4))
    for name, code, structural, cases in [
        ("both", both, 5, (twins, rise)), ("nested", nested, 7, (twins, twins[:1])),
    ]:
        source = original.with_name(name + ".rax")
        source.write_text(code, encoding="utf-8")
        ir, doc, targets, goal = compile_source(rax, source, dynamic_count=7, structural_count=structural)
        world = source.with_suffix(".world.jcs")
        for rows in cases:
            assert execute(rax, source, goal, rows) == "failed"
            world.write_bytes(world_bytes(doc, active_rows(rows)))
            replay(review, world, ir, doc, targets, goal, rows, "failed")


def check_locations(rax, tmp, variants, rows, guarantee, detail, *, prepared=False):
    # 每组程序只改写源码。位置应随原始区间改变，规范 IR 和完整 P2 必须逐字相同。
    path = tmp / "locations.rax"
    baseline = None
    for code, equation in variants:
        path.write_text(code, encoding="utf-8")
        identity = (output(rax, "ir", path), output(rax, "obligations", path))
        if baseline is None:
            baseline = identity
        assert identity == baseline
        goal, = [o["id"] for o in json.loads(identity[1])["obligations"]
                 if o["definition"]["kind"] == "contract-guarantee"]
        result = subprocess.run([rax, "run", path, "--rows", rows], capture_output=True, timeout=15)
        err = result.stderr.decode()
        assert result.returncode == 1 and not result.stdout and "原因 false" in err, err
        assert f"保证 {guarantee}  {goal}" in err and detail in err, err
        labels = re.findall(r"^(\S+) \d+:\d+", err, re.M)
        if equation is None:
            assert labels == ["保证"] and err.count("\n  | ") == 2, err
            continue
        expected_labels = ["保证", "失败等式", "相关实现"] + (["分组前映射"] if prepared else [])
        assert sorted(labels) == sorted(expected_labels), err
        assert code.count(equation) == 1
        before = code.partition(equation)[0]
        line = before.count("\n") + 1
        column = len(before.rsplit("\n", 1)[-1]) + 1
        assert re.findall(r"^失败等式 (\d+:\d+)", err, re.M) == [f"{line}:{column}"], err
        fragment, caret = err.partition("\n失败等式 ")[2].splitlines()[1:3]
        visible = equation.splitlines()[0].replace('"A2"', '"**"')
        assert fragment.removeprefix("  | ")[column - 1:].startswith(visible), err
        assert caret == "  | " + " " * (column - 1) + "^" * len(visible), err
        assert '"A2"' not in err and "//" not in err and "hidden-note" not in err, err


def equation_locations(rax, tmp):
    source = (FIXTURES / "original.rax").read_text(encoding="utf-8")
    rise, fall = "f.rise == c.peak - c.first", "f.fall == c.last - c.peak"
    reverse = "c.last - c.peak == f.fall"
    sep = "\n                and "
    pair = rise + sep + fall
    lookup = "match fades.lookup(c.cue_id) {\n            none => false,\n            some(f) => " + pair + "\n        }"
    renamed = edit(lookup, pair, reverse + sep + rise).replace("some(f)", "some(z)").replace("f.", "z.")
    variants = [
        (source, fall),
        (edit(source, pair, reverse + sep + rise), reverse),
        (edit(source, pair, rise + sep + "(c.peak - c.first == f.rise" + sep + fall + ")"), fall),
        (edit(source, fall, fall + sep + reverse), None),
        (edit(source, lookup, lookup + "\n        and " + renamed), None),
    ]
    check_locations(rax, tmp, variants, FIXTURES / "mixed.json", "12:5", '键 "L2" 的 fall 应为 3，实际为 4')

    examples = ROOT / "crates/axiom-ir/examples/rax"
    group = (examples / "usage-wrong-unit-sum.rax").read_text(encoding="utf-8")
    total = "g.total_units == usage_events.sum_where(\n                    u => u.account_id == e.account_id, u => u.units)"
    other = "usage_events.sum_where(w => e.account_id == w.account_id, w => w.units) == g.total_units"
    variants = [(group, total), (edit(group, total, total + sep + other), None)]
    check_locations(rax, tmp, variants, examples / "usage.json", "21:5", "total_units 应为 10，实际为 2", prepared=True)
    # 单式与两条完全合并的等式得到同一规范 eq，不能仅凭没有合取下标就判唯一。
    single = 'g.total_units == usage_events.sum_where(u => u.account_id == "A2", u => u.units)'
    head, rest = group.split("some(g) =>")
    _, tail = rest.split("}", 1)
    body = head + "some(g) =>\n                " + single + " // hidden-note\n        }" + tail
    variants = [(body, single), (edit(body, single, single + sep + single), None)]
    check_locations(rax, tmp, variants, examples / "usage.json", "21:5", "total_units 应为 3，实际为 2", prepared=True)


def precondition_locations(rax, review, tmp):
    original = (FIXTURES / "original.rax").read_text(encoding="utf-8")
    source = tmp / "precondition.rax"
    world = tmp / "precondition.world.jcs"
    first = (("A", 4, 2, 5),)
    both = (("A", 4, 3, 2), ("B", 5, 2, 1))
    crossed = (("A", 1, 4, 3), ("B", 4, 2, 5))
    later = (("A", 1, 2, 5), ("B", 4, 2, 5))
    reverse = "c.peak == c.first"
    pair = FIRST + " and " + LAST

    def variants(*cases):
        # 同组改写的 IR、P2 原件和同输入的 P4-B 观察都不随源码位置或歧义改变。
        baseline, observations = None, {}
        for body, rows, witness in cases:
            code = edit(original, pair, body)
            source.write_text(code, encoding="utf-8")
            ir, doc, targets, goal = compile_source(rax, source)
            identity = (ir.read_bytes(), output(rax, "obligations", source))
            if baseline is None:
                baseline = identity
            assert identity == baseline
            inputs = active_rows(rows)
            world.write_bytes(world_bytes(doc, inputs))
            result = subprocess.run([rax, "run", source, world], capture_output=True, timeout=15)
            err = result.stderr.decode()
            assert result.returncode == 2 and not result.stdout and goal not in err, err
            check_precondition(code, err, witness)
            report = output(review, "replay", ir, world, "--profile", PROFILE, "--target", goal, "--reduce").decode()
            observed = json.loads(report_value(report, "原始观察"))
            item, = [t for t in targets if t["id"] == goal]
            assert observed == observe(doc, inputs, item["definition"])
            assert observed["kind"] == "pre-rejected" and observed["reason"] == "false"
            assert observed["location"] == dict(anchor=observed["contract"], path=["expression"], context=[])
            digest = report_value(report, "原始观察摘要")
            assert observations.setdefault(rows, digest) == digest
            assert "缩减不适用" in report and not any(s in report for s in ("逐行诊断", "删行尝试", "缩减输入"))

    # A 单独执行会违反保证，但 B 被排除时，整份输入都不能执行转换。
    variants((FIRST, later, ("B", FIRST, 4, 2)), (FIRST + " and " + FIRST, later, None))
    variants((pair, both, ("A", FIRST, 4, 3)),
             (LAST + "\n    and " + FIRST + " // hidden-note\n", both, ("A", FIRST, 4, 3)),
             (LAST + " and " + FIRST, crossed, ("A", LAST, 4, 3)),
             (pair + " and " + FIRST, crossed, ("A", LAST, 4, 3)),
             (pair + " and " + FIRST, both, None),
             (f"({pair}) and ({LAST} and {FIRST})", both, None))
    variants((EQUAL, first, ("A", EQUAL, 4, 2)), (reverse, first, ("A", reverse, 2, 4)),
             (reverse + " and " + EQUAL, first, None))
    variants((EQUAL + " and " + LAST, both, ("A", EQUAL, 4, 3)),
             (LAST + " and " + reverse, both, ("A", reverse, 3, 4)),
             (LAST + " and " + reverse + " and " + EQUAL, both, None))
    tail = "c.peak == c.last"
    variants((tail + " and " + reverse, both, ("A", reverse, 3, 4)),
             (EQUAL + " and " + tail, (("A", 1, 1, 5), *both[1:]), ("A", tail, 1, 5)))
    variants(("not (" + EQUAL + ")", INSTANT, None), ("c.first != c.peak", INSTANT, None))
    variants(("if " + EQUAL + " { " + LAST + " } else { " + FIRST + " }", first, None))


def check(rax, review, tmp):
    equation_locations(rax, tmp)
    precondition_locations(rax, review, tmp)
    output_lookup_reduction(rax, review, tmp)
    assert json.loads((FIXTURES / "rehearsal.json").read_bytes()) == data(SAMPLE)
    assert json.loads((FIXTURES / "mixed.json").read_bytes()) == data(MIXED)
    # 不把候选自己的成功当作符合原业务要求。每列依次为正确输出、错误输出、保证为假、排除合法输入。
    expected_counts = {
        "original": (21, 0, 35, 0), "K": (21, 35, 0, 0), "P": (12, 0, 44, 0),
        "R": (21, 0, 0, 35), "T": (56, 0, 0, 0), "V": (50, 0, 0, 6),
    }
    # 单独核对第二行才出错和两行时长相反的输入。
    decisions = {
        "original": ("failed", "failed", "correct", "failed"),
        "K": ("wrong", "wrong", "correct", "wrong"),
        "P": ("correct", "failed", "correct", "failed"),
        "R": ("excluded", "excluded", "correct", "excluded"),
        "T": ("correct", "correct", "correct", "correct"),
        "V": ("correct", "correct", "excluded", "correct"),
    }
    restored, results, programs = {}, {}, {}
    worlds = (SAMPLE, PAIR, INSTANT, MIXED)
    for name, source, label in candidates(tmp):
        restored[name] = label
        ir, doc, targets, goal = compile_source(rax, source)
        programs[name] = (source, goal)
        counts = check_rows(rax, source, goal)
        assert tuple(counts[k] for k in ("correct", "wrong", "failed", "excluded")) == expected_counts[name]
        results[name] = tuple(execute(rax, source, goal, rows) for rows in worlds)
        assert results[name] == decisions[name], (name, results[name])
        for index, rows in enumerate(worlds):
            world = tmp / f"input-{index}.jcs"
            if name == "original":
                world.write_bytes(world_bytes(doc, active_rows(rows)))
            replay(review, world, ir, doc, targets, goal, rows, results[name][index])
            if index == 0 and name != "original":
                compare(review, tmp, ir, world, name)
    assert restored == {"original": "original", "K": "original", "P": "P", "R": "original", "T": "T", "V": "T"}
    for name, label in restored.items():
        print(name, "保留实现并恢复原前提和保证，与以下已复跑源码相同", label, results[label])
    split_review(rax, review, tmp / f"input-{worlds.index(MIXED)}.jcs", programs)
    multiple_failures(rax, review, programs["original"][0])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rax", type=Path)
    parser.add_argument("offline_review", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="axiom-lighting-") as folder:
        check(args.rax.resolve(strict=True), args.offline_review.resolve(strict=True), Path(folder))
    print("排练单通过 · 六份源码、每份 216 组单行刻度、四组输入的 192 项动态观察、五组离线对照。"
          "另验拆行与 E 的 7 项观察、双错和嵌套的 28 项观察及删行复核、九份失败等式源码定位、"
          "19 组前提拒绝定位与观察原件、三类输出查找的删行与末轮复核")


if __name__ == "__main__":
    main()

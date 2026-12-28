#!/usr/bin/env python3
"""合成班次的修改前后对照。固定输入，分别检查原要求、当前保证和实际终端提示。"""
import argparse
from collections import Counter
from itertools import combinations
import json
import os
from pathlib import Path
import runpy
import subprocess
from tempfile import TemporaryDirectory
from typing import NamedTuple

from p3_query_semantics import Interpreter
from p4b_replay_semantics import canonical, observe, world_bytes
from reference_terminal_cases import AND, LEAD, TITLE, _tail

if not __debug__:
    raise RuntimeError("assertions must be enabled")

# 沿用原始六份手写候选、三份输入和独立的全量行对枚举。
REQ = runpy.run_path(str(Path(__file__).with_name("test-reference-requirements.py")))
BASE, Trip = REQ["BASE"], REQ["Trip"]
REF, TOOLS = BASE["REF"], BASE["TOOLS"]
output, digest = REF["output"], BASE["digest"]
FIXTURES = BASE["FIXTURE"].parent
# 映射取值按手写候选列出，独立于导出的 IR 和首错诊断。
OFFSETS = {
    "original": ("buffer", "buffer"), "partial": ("gap", "buffer"),
    "repair": ("gap", "lead"), "misbound": ("gap", "gap"),
    "narrow": ("buffer", "buffer"), "weak": ("buffer", "buffer"),
    "only-gate": ("gap", "lead"),
}
# 各列按 ABC、实际缩减 AB、两行查 B、三行查 C、缺 C 的顺序排列。
# 每格是退出码、原保证在本候选输出上是否成立、是否追加冲突。
# P 表示原保证通过，F 表示仍违反，- 表示前提拒绝，未执行。
EXPECTED = {
    "original":  "1F 1F 1F+ 1F+ 1F+",
    "partial":   "1F 1F 1F+ 1F+ 1F+",
    "repair":    "0P 0P 1F+ 1F+ 1F+",
    "misbound":  "1F 0P 1F+ 1F+ 1F+",
    "narrow":    "2- 2- 2- 2- 2-",
    "weak":      "0F 0F 0F 0F 1F",
    "only-gate": "0P 0P 1F 1F 1F",
}
HEADING = "\n用原保证复核本次候选输出\n"


class Candidate(NamedTuple):
    name: str
    source: Path
    ir: Path
    doc: dict
    targets: list
    goal: str

    def contract(self, role):
        item, = (c for c in self.doc["contracts"] if c["definition"]["role"] == role)
        return item


def candidates(rax, tmp):
    repair = BASE["FIXTURE"].read_text(encoding="utf-8")
    assert repair == REF["PROGRAMS"]["repair"] and repair.count(AND + LEAD) == 1
    programs = {**REF["PROGRAMS"], "only-gate": repair.replace(AND + LEAD, "")}
    assert programs.keys() == OFFSETS.keys() == EXPECTED.keys()
    for name, code in programs.items():
        source = tmp / f"{name}.rax"
        source.write_bytes(code.encode())
        dynamic = {"weak": 6, "only-gate": 7}.get(name, 8)
        c = Candidate(name, source, *TOOLS["compile_source"](rax, source, dynamic_count=dynamic))
        goal, = (t for t in c.targets if t["id"] == c.goal)
        assert goal["definition"]["subject"]["id"] == c.contract("guarantee")["id"]
        assert output(rax, "check", source).decode().splitlines()[0] == "源码 " + digest(code.encode())
        yield c


def cases():
    for label in ("ABC", "AB", "conflict"):
        yield label, [Trip(**r) for r in REF["CASES"][label]]
    rows = json.loads((FIXTURES / "conflict.json").read_bytes())["trips"]
    trips = [Trip(**{k: v if k in ("id", "service") else int(v) for k, v in r.items()}) for r in rows]
    yield "shared", trips
    yield "missing", trips[:2]


def check_delta(old, new):
    # only-gate 的实现固定为 repair。其他变体都和 original 比。
    name = new.name
    pre = name == "narrow"
    post = name in ("weak", "only-gate")
    impl = name in ("partial", "repair", "misbound")
    assert (old.contract("assume") != new.contract("assume")) == pre
    assert (old.contract("guarantee") != new.contract("guarantee")) == post
    assert (old.doc["nodes"] != new.doc["nodes"]) == impl
    assert (old.doc["outputs"] != new.doc["outputs"]) == impl
    for field in old.doc.keys() - {"nodes", "outputs", "contracts"}:
        assert old.doc[field] == new.doc[field], (name, field)
    if pre:
        def conditions(c):
            return {canonical(e) for e in c.contract("assume")["definition"]["expression"]["body"]["values"]}

        before, after = conditions(old), conditions(new)
        assert before < after and len(after - before) == 1
        extra, = (json.loads(x) for x in after - before)
        assert extra["op"] == "eq" and {extra[k]["field"] for k in ("left", "right")} == {"id", "service"}
    if post:
        expr = old.contract("guarantee")["definition"]["expression"]
        gate, warn = expr["body"]["some"]["values"]
        assert (gate["left"]["field"], warn["left"]["field"]) == ("gate", "warn")
        keep = gate if name == "only-gate" else {"op": "literal_bool", "value": True}
        assert new.contract("guarantee")["definition"]["expression"] == {
            **expr, "body": {**expr["body"], "some": keep}}
    return {"前提": pre, "保证": post, "节点或输出绑定": impl, "接口": False, "类型及字段标签": False}


def formula(evaluator, c, role):
    rule = c.contract(role)
    return evaluator.expr(rule["definition"]["expression"], [], rule["id"], ("expression",))


def evaluate(original, candidate, rows, world):
    # 只在已核对接口、类型和标签的五组输入上独立解释。先判断准入，不给被排除的输入虚构输出。
    evaluator = Interpreter(candidate.doc, world)
    assert evaluator.wf() and formula(evaluator, original, "assume") is True
    assert all(max(r.gap, r.lead, r.buffer) <= r.depart for r in rows)
    admitted = candidate.name != "narrow" or all(r.id == r.service for r in rows)
    assert formula(evaluator, candidate, "assume") is admitted
    if not admitted:
        assert evaluator.interfaces["output", "times"] not in evaluator.computed
        return 2, "-", None

    gate, warn = OFFSETS[candidate.name]
    table = {r.id: dict(id=r.id, gate=r.depart - getattr(r, gate), warn=r.depart - getattr(r, warn))
             for r in rows}
    assert evaluator.node(evaluator.interfaces["output", "times"]) == list(table.values())

    def meets(fields):
        return all(r.service in table and all(table[r.service][f] == r.depart - getattr(r, arg)
                                              for f, arg in fields) for r in rows)

    both = (("gate", "gap"), ("warn", "lead"))
    current = {"weak": (), "only-gate": both[:1]}.get(candidate.name, both)
    # 当前输出上重查原公式。保留缺行分支，不能把缺行算作某次减法比较失败。
    original_ok, current_ok = meets(both), meets(current)
    assert formula(evaluator, original, "guarantee") is original_ok
    assert formula(evaluator, candidate, "guarantee") is current_ok
    return int(not current_ok), "P" if original_ok else "F", table


def check_observations(review, candidate, world, path, status):
    expected = ("target-not-violated", "target-violated", "pre-rejected")[status]
    for target in candidate.targets:
        args = [review, "replay", candidate.ir, path, "--profile", TOOLS["PROFILE"], "--target", target["id"]]
        raw = output(*args).decode()
        result = json.loads(REF["value"](raw, "原始观察"))
        assert result == observe(candidate.doc, world, target["definition"]), (candidate.name, path, target)
        kind = expected if status == 2 or target["id"] == candidate.goal else "target-not-violated"
        assert result["kind"] == kind, (candidate.name, path, target, raw)
    return len(candidate.targets)


def compare(review, before, after, path, delta):
    raw = output(review, "compare", before.ir, after.ir, path)
    report = raw.decode()
    for label, changed in delta.items():
        assert label + ("有变化" if changed else "未变") in report
    assert before.goal in report and after.goal in report
    assert "归因未确定" in report and "实现修正 ·" not in report
    # 即使两版共用原保证，也不能直接拿旧目标标识新的执行。
    stale = subprocess.run([review, "replay", after.ir, path, "--profile", TOOLS["PROFILE"],
                            "--target", before.goal], capture_output=True, timeout=15)
    assert stale.returncode == 1 and not stale.stdout and "目标不属于本候选" in stale.stderr.decode()
    return raw


def check_original_section(review, before, after, path, raw, expected):
    # 同一生成器下逐字节核对，前提排除时连空标题都不应出现。
    assert HEADING.encode() not in raw
    full = output(review, "compare", "--check-original-guarantees", before.ir, after.ir, path)
    assert full.startswith(raw), (after.name, path)
    tail = full[len(raw):].decode()
    if expected == "-":
        assert not tail, (after.name, path, tail)
        return tail
    # 以主报告中候选保证自己的观察核对取表身份。自比时同一目标出现两次。
    step = raw.decode().rsplit(f"\n{after.goal} contract-guarantee  ", 1)[1]
    observation = step.split("\n  观察 ", 1)[1].splitlines()[0]
    prefix = (HEADING + "仅限本次输入，保留两侧各自的观察，不能据此认定修复或契约等价。\n"
              f"取表所用候选目标 {after.goal}，观察 {observation}\n"
              f"原保证目标 {before.goal}，契约 {before.contract('guarantee')['id']}\n")
    assert tail.startswith(prefix) and tail.count(HEADING) == tail.count("原保证目标 ") == 1, tail
    assert "实现修正" not in tail and "公式求值失败" not in tail, tail
    finding = tail[len(prefix):]
    if expected == "P":
        assert finding == "本次输出满足这项原保证。\n", finding
    else:
        assert expected == "F" and "满足这项原保证" not in finding, finding
        assert (finding.startswith("本次输出违反这项原保证。\n") or
                finding == "本次输出违反这项原保证，缺少可靠的逐行解释。\n"), finding
    return tail


def check_deleted_warning(rax, review, tmp, variants, worlds):
    # 在错绑版本上只删提醒等式。另一个 only-gate 样例的实现已修正，两者必须分开。
    before = variants["misbound"]
    code = before.source.read_text(encoding="utf-8")
    assert code.count(AND + LEAD) == 1
    source = tmp / "deleted-warn.rax"
    source.write_text(code.replace(AND + LEAD, ""), encoding="utf-8")
    after = Candidate("deleted-warn", source, *TOOLS["compile_source"](rax, source, dynamic_count=7))
    assert after.doc == {**before.doc, "contracts": variants["only-gate"].doc["contracts"]}
    for label, expected in (("ABC", "F"), ("AB", "P")):
        world, path, _ = worlds[label]
        evaluator = Interpreter(after.doc, world)
        assert evaluator.wf() and formula(evaluator, after, "assume") is True
        evaluator.node(evaluator.interfaces["output", "times"])
        assert formula(evaluator, after, "guarantee") is True
        assert formula(evaluator, before, "guarantee") is (expected == "P")
        raw = output(review, "compare", before.ir, after.ir, path)
        assert "归因未确定" in raw.decode()
        tail = check_original_section(review, before, after, path, raw, expected)
        if label == "ABC":
            for detail in ('规范合取子句 values[1]', '查询字段 "service"，查找键 "C"',
                           '输出 "times" 命中行 "id" = "C"',
                           '输入行 "C" 的操作数 "depart" = 90，"lead" = 12',
                           '输出 "times" 的 "warn" 应为 78，实际为 82'):
                assert tail.count(detail) == 1, tail
            assert "values[0]" not in tail


def original_pairs(label, rows):
    pairs = list(REQ["by_hand"](rows, False))
    expected = {
        "ABC": [], "AB": [],
        "conflict": [("A", "B", "gate"), ("A", "B", "warn")],
        "shared": [("A", "B", "warn"), ("A", "C", "gate"), ("B", "C", "gate"), ("A", "C", "warn")],
        "missing": [("A", "B", "warn")],
    }
    assert [(a.origin.row, b.origin.row, a.field) for a, b in pairs] == expected[label]
    for a, b in pairs:
        assert a.service == b.service == ("B" if label == "conflict" else "C")
        assert (a.value, b.value) == (67, 65)
    return pairs


def check_current_pairs(candidate, rows, world, pairs):
    # 已准入才读候选自身的 IR。即使查不到行也只重算规范要求，不添加执行记录。
    evaluator = Interpreter(candidate.doc, world)
    rule = candidate.contract("guarantee")
    branch = rule["definition"]["expression"]["body"]
    lookup = branch["subject"]
    query, = lookup["keys"]
    assert query["field"] == "service" and lookup["table"] == {"kind": "output", "name": "times"}
    assert branch["none"] == {"op": "literal_bool", "value": False}
    some = branch["some"]
    if candidate.name == "weak":
        assert some == {"op": "literal_bool", "value": True}
        return 0
    single = candidate.name == "only-gate"
    # 删除一个子句后直接定位 some，不能继续沿用原 values[0] 的路径。
    root = ("expression", "body", "some")
    terms = [(root, some)] if single else [(root + ("values", str(i)), t) for i, t in enumerate(some["values"])]
    items = []
    for r in rows:
        row = r._asdict()
        key = evaluator.expr(query, [row], rule["id"], ("expression", "body", "subject", "keys", "0"))
        for path, term in terms:
            field, sub = term["left"]["field"], term["right"]
            assert term["op"] == "eq" and sub["op"] == "int_sub"
            args = tuple((sub[k]["field"], row[sub[k]["field"]]) for k in ("left", "right"))
            value = evaluator.expr(sub, [None, row], rule["id"], path + ("right",))
            assert type(value) is int and not evaluator.overflow
            items.append((r.id, path, key, field, args, value))
    found = {(a, b) for a, b in combinations(items, 2) if a[2:4] == b[2:4] and a[-1] != b[-1]}

    def expected(d):
        path = root if single else root + ("values", str(d.origin.clause))
        return d.origin.row, path, d.service, d.field, d.operands, d.value

    assert found == {(expected(a), expected(b)) for a, b in pairs if not single or a.field == "gate"}
    return len(found)


def check_terminal(rax, candidate, rows, path, code, table, pair):
    def run(*flags):
        proc = subprocess.run([rax, "run", candidate.source, *flags, path], capture_output=True, timeout=15)
        assert proc.returncode == code and b"panicked" not in proc.stderr, (candidate.name, path, proc)
        return proc.stdout, proc.stderr

    out, err = run()
    text = err.decode()
    assert "规范冲突" not in text and "规范要求" not in text
    assert (candidate.goal in text) == (code != 2)
    if code == 2:
        assert "前提拒绝，未检查保证 · 未执行转换" in text
        assert f'键 "A" · 左值 "A" · 右值 "{rows[0].service}"' in text and "失败等式" not in text
    elif code == 0:
        expected = "".join(f'gate={r["gate"]}  id="{r["id"]}"  warn={r["warn"]}\n' for r in table.values())
        assert out == expected.encode() and "本次输入未违反保证" in text
    else:
        assert "原因 false" in text and "本次输入违反保证" in text
        if rows[0].service not in table:
            assert "失败等式" not in text and "实际为" not in text
            if candidate.name in ("weak", "only-gate"):
                assert "被引用行不存在" in text
            else:
                assert len(text.splitlines()) == 5
        else:
            fields = (("gate", "gap"), ("warn", "lead"))
            if candidate.name == "only-gate":
                fields = fields[:1]
            r, field, want, got = next(
                (r, f, r.depart - getattr(r, arg), table[r.service][f])
                for r in rows for f, arg in fields if table[r.service][f] != r.depart - getattr(r, arg))
            assert f'行键 "{r.id}" · 查询字段 service · 查找键 "{r.service}" · ' in text
            assert f'命中行 "{r.service}" 的 {field} 应为 {want}，实际为 {got}' in text
            assert text.count("失败等式 ") == 1
    assert (not out) == (code != 0)
    tail = b""
    if pair:
        by_id = {r.id: i for i, r in enumerate(rows)}
        sides = [(by_id[d.origin.row], d.origin.clause, d.value) for d in pair]
        tail = _tail(candidate.source.read_text(encoding="utf-8"), [r._asdict() for r in rows],
                     sides, pair.left.field)
        assert tail.startswith(TITLE.encode())
    assert run("--show-conflict") == (out, err + tail), (candidate.name, path)


def check_rust_reports(tmp):
    # 临时目录内只有本次合成输入和进程输出。仅给指定的 Rust 测试传递报告位置。
    test = ("replay::tests::original_guarantees::comparison::"
            "original_report_is_unchanged_for_every_matrix_entry")
    run = subprocess.run(
        ["cargo", "test", "--locked", "--offline", "-p", "radishaxiom-ir", "--lib",
         test, "--", "--exact", "--nocapture"],
        cwd=Path(__file__).resolve().parents[1],
        env=dict(os.environ, RADISHAXIOM_COMPARE_BASELINES=str(tmp.resolve())),
        stdout=subprocess.PIPE, text=True,
    )
    print(run.stdout, end="")
    run.check_returncode()
    assert "1 passed" in run.stdout, "未执行指定的报告对照测试"


def check(rax, review, tmp, *, rust_reports=False):
    variants = {c.name: c for c in candidates(rax, tmp)}
    original = variants["original"]
    assert len({c.goal for c in variants.values()}) == 7
    assert len({digest(c.ir.read_bytes()) for c in variants.values()}) == 7
    inputs = dict(cases())
    worlds = {}
    for label, rows in inputs.items():
        path = tmp / f"{label}.world.jcs"
        world = BASE["world"](rows)
        raw = world_bytes(original.doc, world)
        if label == "AB":
            report = output(review, "replay", original.ir, worlds["ABC"][1], "--profile",
                            TOOLS["PROFILE"], "--target", original.goal, "--reduce").decode()
            kept = REF["value"](report, "缩减输入").encode()
            assert kept == raw and digest(kept) == REF["value"](report, "缩减输入摘要")
            raw = kept
        path.write_bytes(raw)
        worlds[label] = world, path, original_pairs(label, rows)
    assert len({p.read_bytes() for _, p, _ in worlds.values()}) == 5

    total = 0
    counts, transitions = Counter(), Counter()
    runs = {}
    for name, candidate in variants.items():
        before = variants["repair"] if name == "only-gate" else original
        delta = check_delta(before, candidate)
        cells = []
        for label, rows in inputs.items():
            world, path, pairs = worlds[label]
            assert world_bytes(candidate.doc, world) == path.read_bytes()
            code, old, table = evaluate(original, candidate, rows, world)
            active = None if table is None else check_current_pairs(candidate, rows, world, pairs)
            total += check_observations(review, candidate, world, path, code)
            if name != "original":
                raw = compare(review, before, candidate, path, delta)
            else:
                raw = output(review, "compare", before.ir, candidate.ir, path)
            check_original_section(review, before, candidate, path, raw, old)
            if rust_reports:
                (tmp / f"{name}-{label}.txt").write_bytes(raw)
            pair = pairs[0] if active and code == 1 and not delta["保证"] else None
            check_terminal(rax, candidate, rows, path, code, table, pair)
            cells.append(f"{code}{old}" + ("+" if pair else ""))
            if name != "original":
                prior, prior_table = runs[before.name, label]
                if delta["保证"]:
                    assert table == prior_table
                if prior and not pair:
                    assert old != "P"
                    transitions[name, code, active] += 1
                else:
                    assert pair == prior
                    transitions["保留首对" if prior else "两侧无提示"] += 1
            runs[name, label] = pair, table
        assert cells == EXPECTED[name].split(), (name, cells)
        counts.update(cells)
        print(name, *cells)
    # 仅统计从有提示变为无提示的九次。单式仍违反时，分别剩一对、两对和缺行。
    assert transitions == {
        "保留首对": 9, "两侧无提示": 12, ("narrow", 2, None): 3,
        ("weak", 0, 0): 2, ("weak", 1, 0): 1,
        ("only-gate", 1, 1): 1, ("only-gate", 1, 2): 1, ("only-gate", 1, 0): 1,
    }, transitions
    assert total == 265 and counts == {"1F+": 12, "2-": 5, "0F": 4, "0P": 5, "1F": 9}, counts
    print("班次修改对照通过 · 30 组基础、5 组只保留检票等式、265 项动态观察、30 次跨候选对照")
    check_deleted_warning(rax, review, tmp, variants, worlds)
    print("原保证复核通过 · 35 份主报告逐字节保留，5 份成立、25 份违反、5 份前提排除，另验删提醒等式的 ABC 和 AB")
    if rust_reports:
        check_rust_reports(tmp)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rax", type=Path)
    parser.add_argument("offline_review", type=Path)
    parser.add_argument("--check-rust-reports", action="store_true",
                        help="逐字节核对 Rust 试验主报告与 35 份 compare 进程输出")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="rax-changes-") as directory:
        check(args.rax.resolve(strict=True), args.offline_review.resolve(strict=True), Path(directory),
              rust_reports=args.check_rust_reports)

#!/usr/bin/env python3
"""合成班次测试。指定冲突的逐轮复核与全量枚举对照，不发现新的冲突。"""
from collections import Counter
from itertools import product
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

from p3_query_semantics import Interpreter
from p4b_replay_semantics import canonical, world_bytes

BASE = runpy.run_path(str(Path(__file__).with_name("test-reference-conflict.py")))
Review, Trip, Source, Conflict = (BASE[k] for k in ("Review", "Trip", "Source", "Conflict"))
Trial, Record, Limit = (BASE[k] for k in ("Trial", "Record", "Limit"))
require, reject, world = (BASE[k] for k in ("require", "reject", "world"))


def row_lengths(raw, original):
    # 仅用于已重新编码核对、单表、无嵌套记录的固定 IR。在原件上定位，绝不预编码单行候选。
    # 字符串里的引号须转义，不会伪造下列带裸引号的结构标记。
    marker = b'{"fields":['
    end = raw.rfind(b'],"table_type":')
    start = len(b'[{"interface":"trips","rows":[')
    require(raw.startswith(b'[{"interface":"trips","rows":[') and start < end)
    sizes = {}
    for row in original:
        require(raw.startswith(marker, start))
        following = raw.find(marker, start + len(marker), end)
        stop = end if following < 0 else following - 1
        require(raw[stop - 1] == ord("}") and (stop == end or raw[stop] == ord(",")))
        sizes[row.id] = stop - start
        start = stop + 1
    require(start == end + 1)
    return sizes


class Encoder:
    """只计候选正文。超限试验的第一个禁止调用会直接使测试失败。"""

    def __init__(self, allowed=5):
        self.allowed = allowed
        self.calls = 0
        self.total = 0

    def encode(self, doc, rows, expected_size):
        self.calls += 1
        assert self.calls <= self.allowed, "超限候选已进入正文编码"
        data = world_bytes(doc, world(rows))
        assert len(data) == expected_size
        self.total += len(data)
        return data


class TrialReplay:
    """逐轮重建候选，具体试验提供原件、目标与 retained 的判定。"""

    def regenerate(self, original, pick, encoder, attempts=5, byte_limit=8192):
        require(pick.target == self.target and self.retained(original, pick.conflict))
        current = world_bytes(self.doc, world(original))
        require(current == pick.original)
        sizes = row_lengths(current, original)
        rows = original
        log = []
        scan = 0
        used = 0
        while True:
            scan += 1
            start = rows
            for row in start:
                if len(log) >= attempts:
                    raise Limit("attempts")
                size = len(current) - sizes[row.id] - int(len(rows) > 1)
                if size > byte_limit - used:
                    raise Limit("bytes")
                used += size
                rest = tuple(t for t in rows if t.id != row.id)
                data = encoder.encode(self.doc, rest, size)
                keep = self.retained(rest, pick.conflict)
                log.append(Trial(scan, row.id, data, keep))
                if keep:
                    rows, current = rest, data
            if rows == start:
                require(self.retained(rows, pick.conflict))
                return Record(pick, tuple(log), current)

    def check(self, original, selected, record, attempts=5, byte_limit=8192):
        # 同样接受原试验的错绑、篡改与边界控制。避免把 Python 的 True 当成 1。
        require(record.selected == selected and canonical(record.selected.conflict) == canonical(selected.conflict))
        require(all(type(t.scan) is int and type(t.keep) is bool for t in record.trials))
        encoder = Encoder()
        require(self.regenerate(original, selected, encoder, attempts, byte_limit) == record)
        return encoder.total


class Selected(TrialReplay, Review):
    # 复用固定的 IR、完整 P2 和目标准入。以下生成路径不读取原枚举结果、试删表或末轮答案。
    def retained(self, rows, issue):
        evaluator = Interpreter(self.doc, world(rows))
        require(evaluator.wf() and [t.id for t in rows] == sorted(t.id for t in rows))
        pre = self.pre
        require(evaluator.expr(pre["definition"]["expression"], [], pre["id"], ("expression",)) is True)
        self.work.update(inputs=1, rows=len(rows))

        # 即使来源之一已经被删，仍须先验完整输入和前提。
        a, b = issue.left.key, issue.right.key
        require(a < b)
        index = issue.clause[1]
        branch = self.expression["body"]
        require(branch["none"] == {"op": "literal_bool", "value": False})
        terms = branch["some"]["values"]
        require(type(index) is int and 0 <= index < len(terms))
        term = terms[index]
        path = ("expression", "body", "some", "and", "values")
        clause = ("/".join(path), index, term["left"]["field"])
        require(issue.clause == clause)
        selected = [t for t in rows if t.id == a or t.id == b]
        if len(selected) != 2:
            return False

        self.work["pairs"] += 1
        lookup = branch["subject"]
        key, = lookup["keys"]
        anchor = self.target[-1]
        entries = [t._asdict() for t in selected]
        refs = [evaluator.expr(key, [row], anchor, ("expression", "body", "subject", "keys", "0"))
                for row in entries]
        if refs[0] != refs[1]:
            return False
        reference = self.expression["table"]["name"], key["field"], refs[0], lookup["table"]["name"]
        self.work["clauses"] += 1
        difference = term["right"]
        sides = []
        for row in entries:
            # 已固定的规范等式右侧仅含输入行的两个字段。原始操作数仍要逐项对照。
            x, y = (difference[pos]["field"] for pos in ("left", "right"))
            required = evaluator.expr(difference, [None, row], anchor, (*path, str(index), "right"))
            require(type(required) is int and not evaluator.overflow)
            sides.append(Source(row["id"], ((x, row[x]), (y, row[y])), required))
        return (sides[0].required != sides[1].required
                and canonical(Conflict(reference, clause, *sides)) == canonical(issue))


def blocked(review, rows, pick, calls, consumed, attempts, limit, cause):
    encoder = Encoder(calls)
    try:
        review.regenerate(rows, pick, encoder, attempts, limit)
    except Limit as err:
        assert err.args == (cause,)
        assert (encoder.calls, encoder.total) == (calls, consumed)
        return
    raise AssertionError("超限试删产生了结果")


def compare(full, direct, rows, issue, positions):
    pick = BASE["selection"](full, rows, issue)
    reference = BASE["propose_record"](full.doc, pick, rows)
    trials = reference.trials
    size = sum(len(t.candidate) for t in trials)
    # 全枚举先独立核对业务脚本给出的每次决定及末轮。
    assert full.check(rows, pick, reference, len(trials), size) == size
    before = direct.work.copy()
    encoder = Encoder(len(trials))
    actual = direct.regenerate(rows, pick, encoder, len(trials), size)
    assert actual.selected == pick
    for expected, observed in zip(trials, actual.trials, strict=True):
        assert expected == observed, (rows, issue, expected, observed)
    assert actual.final == reference.final
    assert (encoder.calls, encoder.total) == (len(trials), size)
    usage = direct.work - before

    # 次数和字节分别卡在每个前缀之前。拒绝的试删不退款，末轮继续累计。
    consumed = 0
    for i, trial in enumerate(trials):
        positions[i + 1] += 1
        blocked(direct, rows, pick, i, consumed, i, size, "attempts")
        short = consumed + len(trial.candidate) - 1
        blocked(direct, rows, pick, i, consumed, len(trials), short, "bytes")
        consumed += len(trial.candidate)
    return usage, size, sum(t.keep for t in actual.trials)


def controls(full, direct):
    # 原试验的伪造原选择、变更中途材料、换轮次、换末轮、同值换来源等继续拒绝。
    BASE["check_controls"](direct)
    a, b, c = (Trip(**BASE["REF"][k]) for k in "ABC")
    a = a._replace(depart=72)
    b = b._replace(service="A")
    c = c._replace(service="B", gap=23, lead=25)
    rows = (a, b, c)
    issue, = BASE["proposals"](rows)
    assert direct.retained(rows, issue)
    assert direct.retained((a, c), issue)  # B 缺席，不改变 A 和 C 的原要求。
    assert not direct.retained((a, b), issue)
    assert not direct.retained((a, b, c._replace(lead=23)), issue)
    assert not direct.retained((), issue)
    # 同一个键、字段和数值，换掉其中一个来源时，剩余冲突不能顶替原选择。
    triple = tuple(Trip(k, "A", 1, 0, int(k != "A"), 0) for k in "ABC")
    ab, ac = BASE["proposals"](triple)
    assert not direct.retained(triple[::2], ab) and direct.retained(triple[::2], ac)

    # B 不在指定行对内。独立核验必须检查 B，连 A 或 C 已经删除时也一样。
    invalid = b._replace(buffer=71)
    for bad in ((a, invalid, c), (a, invalid), (invalid, c), (a, b._replace(gap=121), c),
                (a, b._replace(gap=True), c), (a, a, c), (a, c, b), (a, b, c, c._replace(id="D"))):
        reject(lambda: full.conflicts(bad))
        reject(lambda: direct.retained(bad, issue))
    # 换输入后即使所选的两条要求都没变，也不能沿用旧的原件绑定。
    pick = BASE["selection"](full, rows, issue)
    reject(lambda: direct.regenerate((a, b._replace(buffer=1), c), pick, Encoder(0)))

    # 三组与 Rust 原生编码测试对照，另试原文内看起来像结构标记的字符串。
    for suffix, expected in (("", 3611), ("班" * 256, 8987), ('"\\\n\x1f', 3695),
                             ('{"fields":[}],"table_type":🚏e\u0301', None)):
        key = "B" + suffix
        changed = (a._replace(service=key), b._replace(id=key), c._replace(service=key))
        selected, = BASE["proposals"](changed)
        work, size, keep = compare(full, direct, changed, selected, Counter())
        assert keep == 1 and work["inputs"] == 7
        if expected is not None:
            assert size == expected
        if suffix == "班" * 256:
            pick = BASE["selection"](full, changed, selected)
            log = BASE["propose_record"](full.doc, pick, changed)
            blocked(direct, changed, pick, 4, sum(len(t.candidate) for t in log.trials[:4]), 5, 8192, "bytes")
        print("键后缀字符数", len(suffix), "候选总字节", size)


def exhaustive(full, direct):
    options = [None, *product("ABC", range(2), range(2))]
    positions = Counter()
    # 仅统计成功复核整条记录的工作量。枚举输入、选择冲突和负例另计。
    reference_work, selected_work = Counter(), Counter()
    inputs = records = total_bytes = accepted = 0
    for choices in product(options, repeat=3):
        rows = tuple(Trip(k, opt[0], 1, opt[1], opt[2], 0)
                     for k, opt in zip("ABC", choices, strict=True) if opt is not None)
        inputs += 1
        proposals = tuple(BASE["proposals"](rows))
        assert len(proposals) == len(set(proposals)) and set(proposals) == full.conflicts(rows)
        for issue in proposals:
            before = full.work.copy()
            work, size, kept = compare(full, direct, rows, issue, positions)
            baseline = full.work - before
            assert work["inputs"] == baseline["inputs"] and work["rows"] == baseline["rows"]
            assert work["pairs"] <= baseline["pairs"] and work["clauses"] <= baseline["clauses"]
            selected_work.update(work)
            reference_work.update(baseline)
            records += 1
            total_bytes += size
            accepted += kept
    assert (inputs, records, total_bytes, accepted) == (2197, 1872, 6_375_168, 1728)
    assert positions == {1: 1872, 2: 1872, 3: 1728, 4: 1728, 5: 1728}
    assert reference_work == dict(inputs=12672, rows=21600, pairs=10656, clauses=14400)
    assert selected_work == dict(inputs=12672, rows=21600, pairs=5472, clauses=5472)
    print("全量枚举", dict(reference_work), "指定行对", dict(selected_work))
    print("见证", records, "试删", sum(positions.values()), "接受", accepted, "累计字节", total_bytes)
    print("逐前缀超限检查，次数和字节各一遍", dict(positions))


def different_contract(rax, path):
    # 临时负对照。两条不同的等式都约束 gate，单行即可冲突。不能套用双行试验。
    tools = BASE["TOOLS"]
    old = "t.depart - t.lead == s.warn"
    new = "t.depart - t.lead == s.gate"
    source = BASE["FIXTURE"].read_text(encoding="utf-8")
    assert source.count(old) == 1
    path.write_text(source.replace(old, new), encoding="utf-8")
    ir, doc, _, goal = tools["compile_source"](rax, path)
    raw, manifest = ir.read_bytes(), tools["output"](rax, "obligations", path)
    reject(lambda: Selected(raw, manifest, goal))
    for key, status in (("B", 0), ("C", 1)):
        t = Trip(**BASE["REF"][key])
        assert t.id == t.service
        data = path.with_suffix(".world.jcs")
        data.write_bytes(world_bytes(doc, world((t,))))
        run = subprocess.run([rax, "run", path, data], capture_output=True, text=True, timeout=15)
        assert run.returncode == status and goal in run.stderr
        if key == "B":
            assert t.depart - t.gap == t.depart - t.lead == 65
            assert "本次输入未违反保证" in run.stderr
        else:
            assert (t.depart - t.gap, t.depart - t.lead) == (82, 78)
            assert '命中行 "C" 的 gate 应为 78，实际为 82' in run.stderr and new in run.stderr


def main(rax):
    tools = BASE["TOOLS"]
    with TemporaryDirectory(prefix="axiom-pair-") as folder:
        path = Path(folder) / "repair.rax"
        path.write_bytes(BASE["FIXTURE"].read_bytes())
        ir, _, _, goal = tools["compile_source"](rax, path)
        args = ir.read_bytes(), tools["output"](rax, "obligations", path), goal
        full, direct = Review(*args), Selected(*args)
        different_contract(rax, Path(folder) / "one-row.rax")
        controls(full, direct)
        exhaustive(full, direct)


if __name__ == "__main__":
    executable, = sys.argv[1:]
    main(Path(executable).resolve(strict=True))

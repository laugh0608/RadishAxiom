#!/usr/bin/env python3
"""仅限合成班次。按输入算出冲突，再从固定 IR 逐项复核所有试删。"""
from collections import Counter
from itertools import combinations, product
import json
from pathlib import Path
import runpy
import sys
from tempfile import TemporaryDirectory
from typing import NamedTuple

from p3_query_semantics import Interpreter
from p4b_replay_semantics import canonical, world_bytes

if not __debug__:
    raise RuntimeError("assertions must be enabled")

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "crates/axiom-ir/tests/fixtures/trips/repair.rax"
REF = runpy.run_path(str(ROOT / "scripts/test-reference-repair.py"))
TOOLS = REF["TOOLS"]
digest = TOOLS["P2"]["raw_digest"]
# 仅接受这份公开、容量 3、前提逐行、两条直接等式的 IR。任何变化另审。
IR = "sha256:711790c59cf240e1789b889ff37f35bc210cbabb5e0ea4db1f3b4c2483247d34"
P2 = "sha256:6566e36d829a3ee61390b6cd24b44a3797db34de3c56cf71b72512254ba916aa"


class Trip(NamedTuple):
    id: str
    service: str
    depart: int
    gap: int
    lead: int
    buffer: int


class Source(NamedTuple):
    key: str
    operands: tuple
    required: int


class Conflict(NamedTuple):
    reference: tuple
    clause: tuple
    left: Source
    right: Source


class Selection(NamedTuple):
    target: tuple
    original: bytes
    conflict: Conflict


class Trial(NamedTuple):
    scan: int
    removed: str
    candidate: bytes
    keep: bool


class Record(NamedTuple):
    selected: Selection
    trials: tuple[Trial, ...]
    final: bytes


class Invalid(Exception):
    """材料与原件不符，或不适用。"""


class Limit(Exception):
    """不返回部分结果。"""


def require(condition):
    if not condition:
        raise Invalid


def world(rows):
    return {"trips": [dict(active=True, row=r._asdict()) for r in rows]}


def proposals(rows):
    # 拟议见证只用手写的业务要求，不能从实际输出或首错反推。
    seen = {}
    for row in rows:
        for index, (name, offset, field) in enumerate((("gap", row.gap, "gate"), ("lead", row.lead, "warn"))):
            here = Source(row.id, (("depart", row.depart), (name, offset)), row.depart - offset)
            earlier = seen.setdefault((row.service, field), [])
            for other in earlier:
                if other.required != here.required:
                    yield Conflict(("trips", "service", row.service, "times"),
                                   ("expression/body/some/and/values", index, field), other, here)
            earlier.append(here)


def propose_record(doc, selected, rows):
    # 每轮扫描开始时的各行各试一次。只有原选择仍在才接受这一删除。
    trials = []
    scan = 0
    while True:
        scan += 1
        start = rows
        for row in start:
            rest = tuple(t for t in rows if t.id != row.id)
            keep = selected.conflict in proposals(rest)
            trials.append(Trial(scan, row.id, world_bytes(doc, world(rest)), keep))
            if keep:
                rows = rest
        if start == rows:
            return Record(selected, tuple(trials), world_bytes(doc, world(rows)))


class Review:
    def __init__(self, raw_ir, manifest, goal):
        require(digest(raw_ir) == IR and digest(manifest) == P2)
        self.doc = json.loads(raw_ir)
        self.pre, = [c for c in self.doc["contracts"] if c["definition"]["role"] == "assume"]
        post, = [c for c in self.doc["contracts"] if c["definition"]["role"] == "guarantee"]
        target, = [t for t in json.loads(manifest)["obligations"] if t["definition"]["kind"] == "contract-guarantee"]
        require(target["id"] == goal and target["definition"]["subject"]["id"] == post["id"])
        self.target = IR, P2, goal, post["id"]
        self.expression = post["definition"]["expression"]
        self.work = Counter()

    def conflicts(self, rows):
        # 独立逐对查原公式，读绑定、字段和两个操作数。即使实际 map 缺键也照查。
        evaluator = Interpreter(self.doc, world(rows))
        require(evaluator.wf() and [r.id for r in rows] == sorted(r.id for r in rows))
        pre = self.pre["definition"]["expression"]
        require(evaluator.expr(pre, [], self.pre["id"], ("expression",)) is True)
        self.work.update(inputs=1, rows=len(rows))
        root = self.expression
        match = root["body"]
        lookup = match["subject"]
        key, = lookup["keys"]
        require(match["none"] == {"op": "literal_bool", "value": False})
        path = ("expression", "body", "some", match["some"]["op"], "values")
        contract = self.target[-1]
        result = set()
        for a, b in combinations(rows, 2):
            self.work["pairs"] += 1
            pair = (a._asdict(), b._asdict())
            keys = [evaluator.expr(key, [r], contract, ("expression", "body", "subject", "keys", "0"))
                    for r in pair]
            if keys[0] != keys[1]:
                continue
            ref = root["table"]["name"], key["field"], keys[0], lookup["table"]["name"]
            for index, term in enumerate(match["some"]["values"]):
                self.work["clauses"] += 1
                expr = term["right"]
                location = (*path, str(index), "right")
                sources = []
                for r in pair:
                    # 0 是输出行占位，原 IR 的右侧只读取 1 号输入行。
                    env = [None, r]
                    operands = tuple((expr[k]["field"], evaluator.expr(expr[k], env, contract, (*location, k)))
                                     for k in ("left", "right"))
                    value = evaluator.expr(expr, env, contract, location)
                    require(type(value) is int and not evaluator.overflow)
                    sources.append(Source(r["id"], operands, value))
                if sources[0].required != sources[1].required:
                    clause = "/".join(path), index, term["left"]["field"]
                    result.add(Conflict(ref, clause, *sources))
        return result

    def check(self, original, selected, record, attempts=5, byte_limit=8192):
        # 复核者从报告外取得原选择。报告不得自行改选另一对。
        require(record.selected == selected and selected.target == self.target)
        issue = selected.conflict
        # Python 的 True == 1，直接比较 tuple 会放过替换过的子句下标或整数。
        require(canonical(record.selected.conflict) == canonical(issue))
        require(any(canonical(w) == canonical(issue) for w in self.conflicts(original)))
        require(selected.original == world_bytes(self.doc, world(original)))
        pair = issue.left.key, issue.right.key
        rows = original
        # 单行前提和行内算式不随其他行变化。可删的只有第三行，第二轮再试两条来源。
        schedule = [(1, t.id) for t in original]
        if len(original) > 2:
            schedule.extend((2, k) for k in pair)
        require(len(record.trials) == len(schedule))
        total = 0
        for n, (trial, (scan, key)) in enumerate(zip(record.trials, schedule, strict=True), 1):
            if n > attempts:
                raise Limit("attempts")
            require(type(trial.scan) is int and (trial.scan, trial.removed) == (scan, key))
            current = tuple(r for r in rows if r.id != key)
            require(len(current) + 1 == len(rows))
            expected = world_bytes(self.doc, world(current))
            total += len(expected)
            if total > byte_limit:
                raise Limit("bytes")
            require(trial.candidate == expected)
            retained = issue in self.conflicts(current)
            require(trial.keep is retained and retained == (key not in pair))
            if retained:
                rows = current
        require(record.final == world_bytes(self.doc, world(rows)))
        require(tuple(r.id for r in rows) == pair and issue in self.conflicts(rows))
        return total


def selection(review, rows, issue):
    return Selection(review.target, world_bytes(review.doc, world(rows)), issue)


def reject(action, error=Invalid):
    try:
        action()
    except error:
        return
    raise AssertionError(f"expected {error.__name__}")


def check_controls(review):
    a, b, c = (Trip(**REF[k]) for k in "ABC")
    rows = (a._replace(depart=72), b._replace(service="A"), c._replace(service="B", gap=23, lead=25))
    issue, = proposals(rows)
    assert issue == Conflict(("trips", "service", "B", "times"),
                             ("expression/body/some/and/values", 1, "warn"),
                             Source("A", (("depart", 72), ("lead", 5)), 67),
                             Source("C", (("depart", 90), ("lead", 25)), 65))
    assert review.conflicts(rows) == {issue}
    assert not review.conflicts((*rows[:2], rows[2]._replace(lead=23)))
    assert not review.conflicts(()) and not review.conflicts((a, b)) and not review.conflicts((a,))
    chosen = selection(review, rows, issue)
    record = propose_record(review.doc, chosen, rows)
    assert [(t.scan, t.removed, t.keep) for t in record.trials] == [
        (1, "A", False), (1, "B", True), (1, "C", False), (2, "A", False), (2, "C", False)]
    size = review.check(rows, chosen, record)
    assert review.check(rows, chosen, record, 5, size) == size
    reject(lambda: review.check(rows, chosen, record, 4, size), Limit)
    reject(lambda: review.check(rows, chosen, record, 5, size - 1), Limit)
    print("提醒冲突保留 AC，5 次试删累计字节", size)

    # 不改行数、要求值或引用关系。仅加长 B 的键，在首次试删前无法按行数推算总字节。
    key = "B" + "班" * 256
    wide = (rows[0]._replace(service=key), rows[1]._replace(id=key), rows[2]._replace(service=key))
    wide_issue, = proposals(wide)
    wide_pick = selection(review, wide, wide_issue)
    wide_run = propose_record(review.doc, wide_pick, wide)
    reject(lambda: review.check(wide, wide_pick, wide_run), Limit)
    wide_size = size + 7 * len("班".encode()) * 256
    assert review.check(wide, wide_pick, wide_run, 5, wide_size) == wide_size
    reject(lambda: review.check(wide, wide_pick, wide_run, 5, wide_size - 1), Limit)
    print("长键对照，5 次试删累计字节", wide_size)

    # 重新绑定过的错误声明也须被独立公式核对拦下。换行和同值换操作数分开验。
    ref, clause, left, right = issue
    for fake in (
        issue._replace(reference=("trips", "id", "B", "times")),
        issue._replace(reference=("trips", "service", "C", "times")),
        issue._replace(clause=(clause[0], 0, "warn")),
        issue._replace(clause=(clause[0], True, "warn")),
        issue._replace(clause=(clause[0], 1, "gate")),
        issue._replace(clause=("expression/body/none", 1, "warn")),
        issue._replace(left=right, right=left),
        issue._replace(right=right._replace(key="B")),
        issue._replace(left=left._replace(operands=(("depart", 72), ("gap", 5)))),
        issue._replace(left=left._replace(operands=(("depart", 70), ("lead", 3)))),
        issue._replace(right=right._replace(required=67)),
    ):
        bad = chosen._replace(conflict=fake)
        reject(lambda: review.check(rows, bad, record._replace(selected=bad)))
        reject(lambda: review.check(rows, chosen, record._replace(selected=bad)))
    for pos in range(len(chosen.target)):
        target = list(chosen.target)
        target[pos] = "other"
        bad = chosen._replace(target=tuple(target))
        reject(lambda: review.check(rows, bad, record._replace(selected=bad)))

    # 保留相同要求与来源，改一个无关值也不能借用原件或在删行时夹带改值。
    moved = (rows[0]._replace(buffer=2), *rows[1:])
    assert review.conflicts(moved) == {issue}
    reject(lambda: review.check(moved, chosen, record))
    for invalid in ((a, a), (b, a), (rows[0]._replace(buffer=73), *rows[1:]), (*rows, c._replace(id="D"))):
        reject(lambda: review.conflicts(invalid))
    trials = record.trials
    alias = trials[0]._replace(scan=True)
    reject(lambda: review.check(rows, chosen, record._replace(trials=(alias, *trials[1:]))))
    reject(lambda: review.check(rows, chosen, record._replace(trials=trials[:-1])))
    reject(lambda: review.check(rows, chosen, record._replace(trials=trials[::-1])))
    reject(lambda: review.check(rows, chosen, record._replace(final=trials[0].candidate)))
    changed = world_bytes(review.doc, world((moved[0], moved[2])))
    for i, t in enumerate(trials):
        for fake in (t._replace(candidate=changed), t._replace(keep=not t.keep),
                     t._replace(removed="Z"), t._replace(scan=3)):
            bad_record = record._replace(trials=(*trials[:i], fake, *trials[i + 1:]))
            reject(lambda: review.check(rows, chosen, bad_record))

    # A、B 的提醒冲突改成 A、C。数值、命中键、字段均相同，另一份完整记录仍不适用。
    triple = tuple(Trip(k, "A", 1, 0, int(k != "A"), 0) for k in "ABC")
    ab, ac = proposals(triple)
    assert review.conflicts(triple) == {ab, ac}
    assert review.conflicts(triple[::2]) == {ac}
    assert ab._replace(right=ab.right._replace(key="C")) == ac
    one, two = [selection(review, triple, w) for w in (ab, ac)]
    other_record = propose_record(review.doc, two, triple)
    review.check(triple, two, other_record)
    reject(lambda: review.check(triple, one, other_record))
    reject(lambda: review.check(triple, one, other_record._replace(selected=one)))
    altered = ac._replace(right=ac.right._replace(required=False))
    reject(lambda: review.check(triple, two, other_record._replace(selected=two._replace(conflict=altered))))


def exhaustive(review):
    # 各键缺席或取任一查询键与 0/1 提前量。所有并存的行对、所有冲突字段都分别选一次。
    options = [None, *product("ABC", range(2), range(2))]
    per_input, independent = Counter(), Counter()
    scans = accepted = candidates = peak = lookalikes = 0
    for slots in product(options, repeat=3):
        rows = tuple(Trip(k, opt[0], 1, opt[1], opt[2], 0)
                     for k, opt in zip("ABC", slots, strict=True) if opt is not None)
        original = tuple(proposals(rows))
        assert len(set(original)) == len(original)
        assert review.conflicts(rows) == set(original)
        per_input[len(original)] += 1
        for issue in original:
            # 从原表分别试删，不能把只剩另一处冲突视为保留。
            for t in rows:
                rest = tuple(r for r in rows if t.id != r.id)
                found = review.conflicts(rest)
                assert found == {w for w in original if t.id not in (w.left.key, w.right.key)}
                if issue in found:
                    independent["same"] += 1
                elif found:
                    independent["other"] += 1
                    lookalikes += any(w.reference == issue.reference and w.clause == issue.clause
                                      and w.left.required == issue.left.required
                                      and w.right.required == issue.right.required for w in found)
                else:
                    independent["none"] += 1
            # 再逐次推进。每一候选都基于上一次接受的输入，比较对象始终是原选择。
            selected = selection(review, rows, issue)
            record = propose_record(review.doc, selected, rows)
            total = review.check(rows, selected, record)
            peak = max(peak, total)
            candidates += total
            scans += len(record.trials)
            accepted += sum(t.keep for t in record.trials)
    assert per_input == {0: 1045, 1: 648, 2: 396, 4: 108}
    assert independent == {"same": 1728, "other": 864, "none": 2880} and lookalikes == 384
    assert (scans, accepted) == (8928, 1728)
    assert (candidates, peak) == (6_375_168, 4027)
    print("每输入见证数", sorted(per_input.items()))
    print("原表独立试删", dict(independent), "其中同键同字段同值换来源", lookalikes)
    print("逐轮试删", scans, "接受", accepted, "候选总字节", candidates, "单份记录候选字节峰值", peak)


def main(rax):
    with TemporaryDirectory(prefix="axiom-conflict-") as folder:
        path = Path(folder) / "repair.rax"
        src = FIXTURE.read_bytes()
        assert src == REF["PROGRAMS"]["repair"].encode()
        path.write_bytes(src)
        ir, _, _, goal = TOOLS["compile_source"](rax, path)
        manifest = TOOLS["output"](rax, "obligations", path)
        raw = ir.read_bytes()
        review = Review(raw, manifest, goal)
        reject(lambda: Review(raw, manifest, review.target[-1]))
        reject(lambda: Review(raw, manifest + b" ", goal))
        # 不对改前提、弱保证、同契约的另一个实现沿用本试验的资格。
        for name in ("narrow", "weak", "original"):
            path.write_text(REF["PROGRAMS"][name], encoding="utf-8")
            alt_ir = TOOLS["output"](rax, "ir", path)
            alt_manifest = TOOLS["output"](rax, "obligations", path)
            reject(lambda: Review(alt_ir, alt_manifest, goal))
        check_controls(review)
        exhaustive(review)


if __name__ == "__main__":
    executable, = sys.argv[1:]
    main(Path(executable).resolve(strict=True))

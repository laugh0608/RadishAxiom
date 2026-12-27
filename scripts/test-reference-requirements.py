#!/usr/bin/env python3
"""固定公开班次的两份契约。每条要求的来源是当前目标内的行键和规范子句。"""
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

PAIR = runpy.run_path(str(Path(__file__).with_name("test-reference-pair.py")))
BASE = PAIR["BASE"]
Trip, Trial, Record, Selection = (BASE[k] for k in ("Trip", "Trial", "Record", "Selection"))
require, reject, world, digest = (BASE[k] for k in ("require", "reject", "world", "digest"))
ORIGINAL = BASE["IR"], BASE["P2"]
SHARED = (
    "sha256:00f9c0feef826fa49a2ae429cbe7c96124a1e745c4cfe831b95f9f8a63a7a5a4",
    "sha256:8efa4694e976a84a8f61710e605da16839f3d8c8e06c340a68135e15f4d0df73",
)
SAME_ROW, SAME_CLAUSE, DIFFERENT = "同行异式", "异行同式", "异行异式"


class Origin(NamedTuple):
    row: str
    clause: int


class Demand(NamedTuple):
    origin: Origin
    service: str
    field: str
    operands: tuple
    value: int


class Witness(NamedTuple):
    left: Demand
    right: Demand

    def category(self):
        a, b = self.left.origin, self.right.origin
        assert a < b
        if a.row == b.row:
            return SAME_ROW
        return SAME_CLAUSE if a.clause == b.clause else DIFFERENT


def by_hand(rows, shared):
    # 独立枚举每一条要求，不先按行配对。子句 0 按 gap，1 按 lead。
    groups = {}
    for r in rows:
        for i, name in enumerate(("gap", "lead")):
            field = "gate" if shared or i == 0 else "warn"
            offset = r.gap if i == 0 else r.lead
            operands = (("depart", r.depart), (name, offset))
            here = Demand(Origin(r.id, i), r.service, field, operands, r.depart - offset)
            earlier = groups.setdefault((r.service, field), [])
            for prior in earlier:
                if prior.value != here.value:
                    yield Witness(prior, here)
            earlier.append(here)


class Requirements(PAIR["TrialReplay"]):
    def __init__(self, raw, manifest, goal):
        identity = digest(raw), digest(manifest)
        require(identity in (ORIGINAL, SHARED))
        self.doc = json.loads(raw)
        self.pre, = [c for c in self.doc["contracts"] if c["definition"]["role"] == "assume"]
        post, = [c for c in self.doc["contracts"] if c["definition"]["role"] == "guarantee"]
        target, = [t for t in json.loads(manifest)["obligations"] if t["definition"]["kind"] == "contract-guarantee"]
        require(goal == target["id"] and target["definition"]["subject"]["id"] == post["id"])
        root = post["definition"]["expression"]
        branch = root["body"]
        require(branch["none"] == {"op": "literal_bool", "value": False})
        self.anchor = post["id"]
        self.path = ("expression", "body", "some", "and", "values")
        lookup = branch["subject"]
        self.key, = lookup["keys"]
        self.terms = branch["some"]["values"]
        ports = root["table"]["name"], self.key["field"], lookup["table"]["name"]
        self.target = (*identity, goal, self.anchor, ports, self.path)

    def eligible(self, rows):
        evaluator = Interpreter(self.doc, world(rows))
        require(evaluator.wf() and [r.id for r in rows] == sorted(r.id for r in rows))
        pre = self.pre
        require(evaluator.expr(pre["definition"]["expression"], [], pre["id"], ("expression",)) is True)
        return evaluator

    def read(self, evaluator, row, index):
        require(type(index) is int and 0 <= index < len(self.terms))
        term = self.terms[index]
        dest = evaluator.expr(self.key, [row], self.anchor, ("expression", "body", "subject", "keys", "0"))
        rhs = term["right"]
        env = [None, row]
        path = (*self.path, str(index), "right")
        operands = tuple((rhs[k]["field"], evaluator.expr(rhs[k], env, self.anchor, (*path, k)))
                         for k in ("left", "right"))
        val = evaluator.expr(rhs, env, self.anchor, path)
        require(type(val) is int and not evaluator.overflow)
        return Demand(Origin(row["id"], index), dest, term["left"]["field"], operands, val)

    def all_conflicts(self, rows):
        evaluator = self.eligible(rows)
        items = [self.read(evaluator, t._asdict(), i) for t in rows for i in range(len(self.terms))]
        assert len(set(d.origin for d in items)) == len(items)
        return {Witness(a, b) for a, b in combinations(items, 2)
                if a.service == b.service and a.field == b.field and a.value != b.value}

    def retained(self, rows, issue):
        evaluator = self.eligible(rows)
        first, second = issue.left.origin, issue.right.origin
        require(first < second)
        table = {t.id: t._asdict() for t in rows}
        if first.row not in table or second.row not in table:
            return False
        a, b = (self.read(evaluator, table[k.row], k.clause) for k in (first, second))
        return (a.service == b.service and a.field == b.field and a.value != b.value
                and canonical(Witness(a, b)) == canonical(issue))


def hand_record(model, rows, issue, shared):
    pick = Selection(model.target, world_bytes(model.doc, world(rows)), issue)
    log = []
    needed = {issue.left.origin.row, issue.right.origin.row}
    # 此夹具的前提、要求都只取本行。原表先试一轮，若能删行则再试余下全部来源。
    for scan in (1, 2):
        start = rows
        for row in start:
            rest = tuple(t for t in rows if t.id != row.id)
            keep = issue in by_hand(rest, shared)
            assert keep == (row.id not in needed)
            log.append(Trial(scan, row.id, world_bytes(model.doc, world(rest)), keep))
            if keep:
                rows = rest
        if rows == start:
            break
    assert rows == start and {r.id for r in rows} == needed
    return Record(pick, tuple(log), world_bytes(model.doc, world(rows)))


def exercise(model, rows, issue, shared, *, budgets=False):
    expected = hand_record(model, rows, issue, shared)
    pick = expected.selected
    size = sum(len(t.candidate) for t in expected.trials)
    n = len(expected.trials)
    assert model.check(rows, pick, expected, n, size) == size
    if budgets:
        spent = 0
        for i, trial in enumerate(expected.trials):
            PAIR["blocked"](model, rows, pick, i, spent, i, size, "attempts")
            PAIR["blocked"](model, rows, pick, i, spent, n, spent + len(trial.candidate) - 1, "bytes")
            spent += len(trial.candidate)
    return expected


def controls(old, shared):
    a, b, c = (Trip(**BASE["REF"][k]) for k in "ABC")
    a = a._replace(depart=72, lead=7)
    rows = (a, b)
    found = sorted(shared.all_conflicts(rows))
    assert found == sorted(by_hand(rows, True))
    assert [w.category() for w in found] == [SAME_ROW, SAME_CLAUSE, DIFFERENT]
    assert {w.left.origin for w in found} == {Origin("A", 0)}
    assert [w.right.origin for w in found] == [Origin("A", 1), Origin("B", 0), Origin("B", 1)]
    assert {(w.left.value, w.right.value) for w in found} == {(67, 65)}
    assert old.all_conflicts(rows) == {found[1]}
    assert not old.all_conflicts((c,)) and not shared.all_conflicts((b,))
    single, = shared.all_conflicts((c,))
    assert (single.left.value, single.right.value) == (82, 78)
    exercise(shared, (c,), single, True, budgets=True)

    records = [exercise(shared, rows, w, True, budgets=True) for w in found]
    assert records[0].final == world_bytes(shared.doc, world((a,)))
    assert records[1].final == records[2].final == records[0].selected.original
    assert records[1].trials == records[2].trials
    for i, record in enumerate(records):
        for j, other in enumerate(records):
            if i != j:
                reject(lambda: shared.check(rows, record.selected, other))
    # 原目标与变体都存在完全相同的一对要求。世界与要求相同不能替代目标身份。
    previous = exercise(old, rows, found[1], False)
    reject(lambda: shared.check(rows, previous.selected, previous))
    reject(lambda: old.check(rows, records[1].selected, records[1]))

    # 只改来源下标，两个提前量数值相同，仍须从该子句重新读出正确操作数名。
    ref = records[1]
    left, right = found[1]
    for fake in (
        right._replace(origin=Origin("B", 1)),
        right._replace(origin=Origin("B", False)),
        right._replace(origin=Origin("B", -1)),
        right._replace(origin=Origin("B", 2)),
        right._replace(origin=Origin("A", 0)),
        right._replace(field="warn"), right._replace(service="C"),
        right._replace(operands=(("depart", 71), ("gap", 6))),
        right._replace(value=67),
    ):
        bad = ref.selected._replace(conflict=Witness(left, fake))
        reject(lambda: shared.check(rows, bad, ref._replace(selected=bad)))
    swapped = ref.selected._replace(conflict=Witness(right, left))
    reject(lambda: shared.check(rows, swapped, ref._replace(selected=swapped)))
    # 未选中的第三行也必须通过前提。合法却改值的原表仍需另外绑定。
    reject(lambda: shared.retained((a, b, c._replace(buffer=91)), found[0]))
    reject(lambda: shared.retained((a, a, b), found[0]))
    reject(lambda: shared.check((a, b._replace(buffer=3)), ref.selected, ref))

    # 三行都查 B。删 B 后，A/C 的同值要求不能顶替 A/B。
    third = b._replace(id="C")
    triple = (a, b, third)
    for issue in found:
        exercise(shared, triple, issue, True, budgets=True)
    assert shared.retained((a, third), found[0])
    assert not shared.retained((a, third), found[2])
    assert shared.retained((a, third), Witness(left, found[2].right._replace(origin=Origin("C", 1))))


def exhaustive(model, shared):
    choices = [None, *product("ABC", range(2), range(2))]
    counts, coverage, scans, accepted, patterns = (Counter() for _ in range(5))
    sizes = Counter()
    ambiguous = 0
    for combo in product(choices, repeat=3):
        rows = tuple(Trip(k, v[0], 1, v[1], v[2], 0)
                     for k, v in zip("ABC", combo, strict=True) if v is not None)
        manual = tuple(by_hand(rows, shared))
        calculated = model.all_conflicts(rows)
        assert len(set(manual)) == len(manual) and calculated == set(manual)
        categories = frozenset(w.category() for w in manual)
        patterns[categories] += 1
        coverage.update(categories)
        if shared and SAME_ROW not in categories:
            assert (SAME_CLAUSE in categories) == (DIFFERENT in categories)
        histories = {}
        for issue in manual:
            kind = issue.category()
            record = exercise(model, rows, issue, shared)
            counts[kind] += 1
            scans[kind] += len(record.trials)
            accepted[kind] += sum(t.keep for t in record.trials)
            # 只在同一原始输入内比较。试删决定、所有候选字节和最终输入都可能相同。
            history = record.trials, record.final
            for other in histories.setdefault(history, []):
                assert record.selected != other.selected
                reject(lambda: model.check(rows, record.selected, other))
                reject(lambda: model.check(rows, other.selected, record))
            histories[history].append(record)
        sizes.update(len(group) for group in histories.values())
        ambiguous += any(len(group) > 1 for group in histories.values())
    if shared:
        assert ambiguous == 1320 and sizes == {1: 3042, 2: 1404, 4: 234}
        assert counts == {SAME_ROW: 3042, SAME_CLAUSE: 1872, DIFFERENT: 1872}
        assert coverage == {SAME_ROW: 1854, SAME_CLAUSE: 1152, DIFFERENT: 1158}
        assert scans == {SAME_ROW: 11682, SAME_CLAUSE: 8928, DIFFERENT: 8928}
        assert accepted == {SAME_ROW: 5616, SAME_CLAUSE: 1728, DIFFERENT: 1728}
        assert patterns == {frozenset(): 235, frozenset([SAME_ROW]): 642,
                            frozenset([SAME_ROW, SAME_CLAUSE]): 162, frozenset([SAME_ROW, DIFFERENT]): 168,
                            frozenset([SAME_CLAUSE, DIFFERENT]): 108, frozenset([SAME_ROW, SAME_CLAUSE, DIFFERENT]): 882}
    else:
        assert ambiguous == 432 and sizes == {1: 936, 2: 468}
        assert counts == {SAME_CLAUSE: 1872} and coverage == {SAME_CLAUSE: 1152}
        assert scans == {SAME_CLAUSE: 8928} and accepted == {SAME_CLAUSE: 1728}
    print("变体" if shared else "原契约", "见证", dict(counts), "覆盖输入", dict(coverage))
    print("试删", dict(scans), "接受", dict(accepted), "没有冲突的输入", patterns[frozenset()])
    print("出现相同记录的输入", ambiguous, "每组记录对应的选择数及组数", dict(sizes))


def main(rax):
    tools = BASE["TOOLS"]
    with TemporaryDirectory(prefix="axiom-sources-") as folder:
        def compile_case(name, src, dynamic=8):
            source = Path(folder) / (name + ".rax")
            source.write_text(src, encoding="utf-8")
            ir, _, _, goal = tools["compile_source"](rax, source, dynamic_count=dynamic)
            return ir.read_bytes(), tools["output"](rax, "obligations", source), goal

        original = BASE["FIXTURE"].read_text(encoding="utf-8")
        first = "s.gate == t.depart - t.gap"
        second = "t.depart - t.lead == s.gate"
        sep = "\n                and "
        shared = original.replace("s.warn", "s.gate")
        pair = first + sep + second
        assert shared.count(pair) == 1
        old_args = compile_case("original", original)
        args = compile_case("shared", shared)
        old, changed = Requirements(*old_args), Requirements(*args)
        assert old.target[:2] == ORIGINAL and changed.target[:2] == SHARED
        reject(lambda: Requirements(args[0], old_args[1], args[2]))
        reject(lambda: Requirements(args[0], args[1], old_args[2]))
        # 同一规范目标。位置仍由 Rust 测试在各自源码上独立检查。
        for i, terms in enumerate(((second, first), ("s.gate == t.depart - t.lead", "t.depart - t.gap == s.gate"),
                                   (first, second, first), (second, first, second))):
            assert compile_case(f"equivalent{i}", shared.replace(pair, sep.join(terms))) == args
        # 两个相同的源子句规范化成单式，不能制造一对要求。
        merged = compile_case("merged", shared.replace(pair, first + sep + first), 7)
        assert merged == compile_case("single", shared.replace(pair, first), 7)
        reject(lambda: Requirements(*merged))
        controls(old, changed)
        exhaustive(old, False)
        exhaustive(changed, True)


if __name__ == "__main__":
    executable, = sys.argv[1:]
    main(Path(executable).resolve(strict=True))

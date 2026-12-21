"""AX-B04 单世界保证的原始 IR、旧查询与二值赋值对照。"""
from copy import copy
from itertools import product
from pathlib import Path
import runpy

from ax_b04_sources import SEM, canonical, rescale
from p3_query_semantics import Interpreter

if not __debug__:
    raise RuntimeError("assertions must be enabled")

BITMAP = runpy.run_path(str(Path(__file__).with_name("check-p3-join-assignments.py")))
CompactSmt = BITMAP["CompactSmt"]
EMAIL = "a@example.test"
FIELDS = ("category", "contact_email", "internal_note", "priority", "ticket_id")
DOMAINS = ((False, True), (0, 1), ("", EMAIL), ("", "N"), (0, 1), ("A", "B"))
SORTS = ("Bool", "Int", "Text", "Text", "Int", "Text")


def _original(source, n, v):
    doc = rescale(v, n)
    assert source["ir"] == canonical(doc), (n, v, "IR")
    target, = [t for t in SEM["dynamic_targets"](doc) if t["definition"]["kind"] == "contract-guarantee"]
    assert source["target"] == target, (n, v, "target")
    slots = {(str(i), part): 6 * i + j for i in range(n)
             for j, part in enumerate(("active", "0", "1", "2", "3", "4"))}
    literals = {""} if v == "correct" else {"", EMAIL}
    symbols, bindings = [], {}
    for s in source["symbols"]:
        name, origin = s["name"], s["origin"]
        assert name not in bindings
        if origin["kind"] == "text-literal":
            text = origin["value"]
            assert s["sort"] == "Text" and text in literals
            literals.remove(text)
            bindings[name] = (None, (text,))
            s = dict(s, origin={"kind": "text", "value": text})
        else:
            assert origin["kind"] == "input" and origin["interface"] == "tickets"
            bit = slots.pop((origin["slot"], origin["component"]))
            assert s["sort"] == SORTS[bit % 6]
            bindings[name] = (bit, DOMAINS[bit % 6])
        symbols.append(s)
    assert not slots and not literals
    smt = CompactSmt(source["query"])
    assert smt.symbols == {s["name"]: s["sort"] for s in symbols}
    return doc, target, symbols, smt, bindings


def evaluate(smt, bindings, n):
    """接收 CompactSmt 和原始符号映射。固定每个字面量，保留不同的 Text 值。"""
    assert n in (2, 3) and smt.symbols.keys() == bindings.keys()
    assert sorted(b for b, _ in bindings.values() if b is not None) == list(range(6 * n))
    fixed = copy(smt)
    fixed.instructions = smt.instructions.copy()
    for i, (sort, op, name) in enumerate(smt.instructions):
        if op == "input":
            bit, domain = bindings[name]
            if bit is None:
                value, = domain
                assert sort == "Text" and type(value) is str
                fixed.instructions[i] = ("Text", "literal", value)
            else:
                assert domain == DOMAINS[bit % 6] and sort == SORTS[bit % 6]
    size = 1 << (6 * n)
    return BITMAP["evaluate"](fixed, bindings, (1 << size) - 1, size)


def _slot(code):
    values = [pair[(code >> j) & 1] for j, pair in enumerate(DOMAINS)]
    return {"active": values[0], "row": dict(zip(FIELDS, values[1:], strict=True))}


def _truth_table(doc, target, n):
    """每槽 32 种活动行各自保留，32 种非活动编码共享一次原 IR 解释。"""
    size = 1 << (6 * n)
    truth = bytearray(size // 8)
    inactive = range(0, 64, 2)
    count = 0
    for codes in product((0, *range(1, 64, 2)), repeat=n):
        view = Interpreter(doc, {"tickets": [_slot(c) for c in codes]})
        violated, = view.results([target])
        count += 32 ** codes.count(0)
        if violated:
            for raw in product(*(inactive if c == 0 else (c,) for c in codes)):
                index = sum(c << (6 * i) for i, c in enumerate(raw))
                truth[index // 8] |= 1 << (index % 8)
    assert count == size
    return int.from_bytes(truth, "little")


def oracle(source, n, v):
    """返回全符号映射与逐位违反真值。低位从第 0 槽活动位起，字段按原 IR 排列。"""
    assert n in (2, 3)
    doc, target, _, smt, bindings = _original(source, n, v)
    expected = _truth_table(doc, target, n)
    actual = evaluate(smt, bindings, n)
    assert expected == actual, (n, v, "old query", BITMAP["first"](expected ^ actual))
    assert bool(expected) == (v != "correct")
    for j in {0, (1 << (6 * n)) - 1, BITMAP["first"](actual)} - {None}:
        assignment = BITMAP["assignment"](bindings, j)
        assert smt.evaluate(assignment) is bool((actual >> j) & 1), (n, v, j)
    return bindings, expected


def _samples(n):
    """末两列分别为错误筛选、错误优先级的手算违反结果。high=0，low=1。"""
    full = [(i % 2, EMAIL, "", 0, f"T{i}") for i in range(n)]
    mid = n // 2
    yield "full", full, False, False
    filtered = full.copy()
    filtered[mid] = (mid % 2, "", "", 1, f"T{mid}")
    yield "filter-middle", filtered, True, False
    altered = full.copy()
    altered[mid] = (mid % 2, EMAIL, "", 1, f"T{mid}")
    yield "priority-middle", altered, False, True

    a = (0, EMAIL, "", 0, "A")
    yield "empty", [], False, False
    yield "aligned", [a], False, False
    yield "note-only", [(0, EMAIL, "N", 0, "A")], False, False
    yield "filter-only", [(0, "", "", 1, "A")], True, False
    # 被删行的所有公开字段都正好等于 lookup 默认值，仍须有命中位。
    yield "missing-default", [(0, "", "", 0, "")], True, True
    yield "other-contact", [(1, "other@example.test", EMAIL, 1, "A")], True, False
    yield "priority-then", [(0, EMAIL, "", 1, "A")], False, True
    yield "priority-else", [(0, "", "", 0, "A")], True, True
    yield "empty-text-key", [(1, EMAIL, EMAIL, 1, "")], False, True
    yield "literal-key", [(1, "", "", 1, EMAIL)], True, False
    yield "duplicate-key", [a, (1, "", "N", 0, "A")], False, False
    yield "invalid-category", [(2, "", "", 0, "A")], False, False
    yield "invalid-priority", [(0, "", "", -1, "A")], False, False
    last = [None] * (n - 1) + [(1, "", "N", 0, "A")]
    yield "last-slot", last, True, True
    yield "inactive-noise", last, True, True


def examples(source, n, v):
    """逐例核对手算结果、单世界 IR 与原 SMT，返回标签、全部自由标量、违反布尔值。"""
    doc, target, symbols, smt, bindings = _original(source, n, v)
    for label, rows, filtered, priority in _samples(n):
        ignored = (2, EMAIL, "N", -1, "A") if label == "inactive-noise" else (0, "", "", 0, "")
        slots = [{"active": row is not None, "row": dict(zip(FIELDS, row or ignored, strict=True))}
                 for row in rows + [None] * (n - len(rows))]
        assert len(slots) == n
        view = Interpreter(doc, {"tickets": slots})
        assert view.wf() == (label not in {"duplicate-key", "invalid-category", "invalid-priority"})
        manual = {"correct": False, "wrong-sensitive-filter": filtered, "wrong-sensitive-priority": priority}[v]
        truth, = view.results([target])
        assert truth is manual, (n, v, label, "IR")
        assignment = view.assignment(symbols)
        assert smt.evaluate(assignment) is truth, (n, v, label, "old query")
        if truth:
            # 仅修改空文本锚点，保留邮箱比较的分支，避免错误被另一条分支抵消。
            empty, = [name for name, (bit, values) in bindings.items() if bit is None and values == ("",)]
            assert smt.evaluate(assignment | {empty: EMAIL}) is False, (n, v, label, "literals")
        yield label, assignment, truth

"""用手算、逐行扫描的 IR 解释和实际 SMT 全文核对保键查找试算。"""
from pathlib import Path
import runpy

from p3_query_semantics import Interpreter

if not __debug__:
    raise RuntimeError("请启用断言")

independent_smt = runpy.run_path(str(Path(__file__).with_name("check-query-compaction.py")))["independent_smt"]


def _slot(key, calls=3, normal=2, first=1, minimum=2, active=True):
    return {"active": active, "row": {"bucket": key, "calls": calls, "normal": normal,
                                     "first": first, "minimum": minimum}}


def _examples():
    # 第三列手列保证查询为真的变体。前两种故障的差别在于程序失败后保证内的范围不可达。
    reversed_revisit = {"map_fault", "contract_fault", "strict"}
    mixed = {"misbound", "protected_fault", "missing"}
    bad_hit = reversed_revisit | mixed
    yield "empty", [], set()
    yield "hit-A", [_slot("A", normal=3)], reversed_revisit
    yield "hit-B", [_slot("B")], bad_hit
    yield "first-equal", [_slot("B", first=2)], mixed | {"strict"}
    yield "below-first", [_slot("B", first=3)], set()
    yield "below-minimum", [_slot("B", minimum=3)], {"extra"}
    yield "pre-false", [_slot("B", calls=1)], set()
    yield "duplicate-active", [_slot("B"), _slot("B", minimum=3)], set()
    yield "outside-domain", [_slot("B", calls=101)], set()
    # 未活动行可以与活动行同键。全扫描在未活动行上仍能看见另一行，整项结果必须忽略它。
    yield "inactive-alias", [_slot("B", minimum=3, active=False), _slot("B", calls=2, first=2)], {"strict"}
    holes = [_slot("B", calls=101, active=False) for _ in range(98)]
    yield "sparse-last", [_slot("X", minimum=3), *holes, _slot("B")], bad_hit | {"extra"}
    yield "full", [_slot(str(i), calls=100, normal=i) for i in range(100)], bad_hit | {"extra"}


def _check_origins(symbols):
    sorts = {"active": "Bool", "0": "Text", "1": "Int", "2": "Int", "3": "Int", "4": "Int"}
    expected = {(str(i), component): sort for i in range(100) for component, sort in sorts.items()}
    assert len(symbols) == len({s["name"] for s in symbols}) == 601
    literals = []
    for symbol in symbols:
        origin = symbol["origin"]
        if origin["kind"] == "text":
            literals.append((origin["value"], symbol["sort"]))
        else:
            assert origin["kind"] == "input" and origin["interface"] == "summary"
            assert expected.pop((origin["slot"], origin["component"])) == symbol["sort"]
    assert not expected and literals == [("", "Text")]


def check_worlds(variant, document, obligations, symbols, bodies):
    """按保证、重复数范围、必做数范围核对三个目标。只返回比较过的世界数。"""
    assert variant in {"correct", "misbound", "map_fault", "contract_fault", "protected_fault",
                       "extra", "missing", "strict"}
    assert len(obligations) == len(bodies) == 3
    assert [o["definition"]["kind"] for o in obligations] == ["contract-guarantee", "numeric-range", "numeric-range"]
    assert len({o["definition"]["subject"]["id"] for o in obligations}) == 1
    _check_origins(symbols)
    if variant == "strict":
        # 规范顺序中，前一个等式为假也不能屏蔽后一个越界。
        subject = obligations[0]["definition"]["subject"]
        expr = next(c["definition"]["expression"] for c in document["contracts"] if c["id"] == subject["id"])
        checks = expr["body"]["then"]["some"]
        assert checks["op"] == "and"
        assert [item["left"]["field"] for item in checks["values"]] == ["protected_count", "revisit"]

    cases = []
    for name, rows, violations in _examples():
        hit = variant in violations
        revisit_fault = variant == "contract_fault" or (
            variant == "strict" and name not in {"first-equal", "inactive-alias"})
        expected = [hit, hit and revisit_fault, hit and variant == "protected_fault"]
        concrete = Interpreter(document, {"summary": rows})
        assert concrete.results(obligations) == expected, (variant, name, "IR")
        cases.append((name, concrete.assignment(symbols), expected))

    for index, body in enumerate(bodies):
        smt, alpha = independent_smt(body)
        assert smt.symbols == {alpha[s["name"]]: s["sort"] for s in symbols}
        for name, assignment, expected in cases:
            actual = smt.evaluate({alpha[k]: v for k, v in assignment.items()})
            assert actual is expected[index], (variant, name, obligations[index]["id"], "SMT")
    return len(cases)

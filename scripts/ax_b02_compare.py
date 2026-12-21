"""AX-B02 单保证目标的独立 IR 与原查询对照。仅消费导出的字节，不运行求解器。"""
from pathlib import Path
import runpy

if not __debug__:
    raise RuntimeError("assertions must be enabled")

CAP3 = runpy.run_path(str(Path(__file__).with_name("review-p3-join-cap3.py")))
BITMAP = CAP3["M"]
SEM = CAP3["SEM"]


def _original(source, capacity, variant):
    """从规范输入重新推导目标。只转换空文本字面量的旧导出拼法。"""
    assert capacity in (2, 3, 100) and variant in CAP3["VARIANTS"]
    doc = SEM["rescale_ax_b02"](variant, str(capacity))
    assert source["ir"] == SEM["canonical"](doc), (variant, capacity, "IR")
    target, = [t for t in SEM["dynamic_targets"](doc) if t["definition"]["kind"] == "contract-guarantee"]
    assert source["target"] == target, (variant, capacity, "target")
    pending = {(port, str(i), part) for port in ("customers", "orders")
               for i in range(capacity) for part in ("active", "0", "1", "2")}
    symbols = []
    for s in source["symbols"]:
        origin = s["origin"]
        if origin == {"kind": "text-literal", "value": ""}:
            assert s["sort"] == "Text"
            s = dict(s, origin={"kind": "text", "value": ""})
        else:
            assert origin["kind"] == "input"
            leaf = (origin["interface"], origin["slot"], origin["component"])
            assert leaf in pending, (variant, capacity, "duplicate or unknown input", leaf)
            pending.remove(leaf)
        symbols.append(s)
    smt = BITMAP["CompactSmt"](source["query"])
    assert not pending and len(symbols) == len(smt.symbols) == 8 * capacity + 1
    assert {s["name"]: s["sort"] for s in symbols} == smt.symbols
    return doc, target, symbols, smt


def oracle(source, capacity, variant):
    """第 j 位是原始赋值 j 的违反真值，保留脱活槽的全部二值载荷。"""
    assert capacity in (2, 3)
    doc, target, symbols, smt = _original(source, capacity, variant)
    ports, axes = BITMAP["layout"](doc, capacity)
    bindings = BITMAP["bind_symbols"](symbols, axes)
    size = 1 << len(axes)
    if capacity == 3:
        ports = CAP3["merge_invalid"](doc, ports)
        actual = CAP3["evaluate"](smt, bindings)
    else:
        actual = BITMAP["evaluate"](smt, bindings, (1 << size) - 1, size)
    (expected,), counts, _ = BITMAP["expected"](doc, [target], ports)
    assert sum(counts.values()) == size
    assert expected == actual, (variant, capacity, "old query", BITMAP["first"](actual ^ expected))
    assert bool(expected) == (variant != "correct")
    return bindings, expected


def _samples(capacity):
    """客户行按 id、区域、等级，订单行按 id、外键、区域。末两列为两个错误候选的手算违反值。"""
    a = ("A", "A", 0)
    b = ("B", "B", 1)
    x = ("O", "A", "A")
    y = ("P", "B", "B")
    yield "empty", [], [], False, False
    yield "customers-only", [a, b], [], False, False
    yield "orders-only", [], [x], False, False
    yield "same-tier", [("A", "A", 1), b], [("O", "A", "B")], False, False
    yield "wrong-tier", [a, b], [("O", "A", "B")], True, True
    yield "zero-match", [a], [("O", "A", "B")], True, True
    yield "multi-match", [a, ("B", "A", 1)], [x], True, True
    yield "shared-foreign-key", [b], [y, ("O", "B", "B")], False, False
    yield "missing-foreign-key", [a], [x, y], False, False
    yield "duplicate-customer", [a, ("A", "B", 1)], [x], False, False
    yield "duplicate-order", [a, b], [x, ("O", "B", "B")], False, False
    yield "invalid-tier", [("A", "A", 2)], [x], False, False
    yield "empty-text-key", [("", "", 0)], [("", "", "")], True, False

    # 最后槽活动，其余槽的载荷单独扰动为重复键、相同区域和非法枚举。
    holes = [None] * (capacity - 1)
    yield "last-slot", holes + [a], holes + [x], True, False
    yield "inactive-noise", holes + [a], holes + [x], True, False

    if capacity == 100:
        # 只有中间一笔订单应取 0。常量输出和区域错连都恰好错这一行。
        mid = capacity // 2
        ids = [f"M{i}" for i in range(capacity)]
        customers = [(k, k, int(i != mid)) for i, k in enumerate(ids)]
        orders = [(k, k, ids[0] if i == mid else k) for i, k in enumerate(ids)]
        yield "middle-only", customers, orders, True, True

    # 同时让订单主键和客户主键取自同一集合，倒序引用另一个接口。
    for n in ([3, capacity] if capacity > 3 else [capacity]):
        keys = [chr(65 + i) if i < 3 else f"K{i}" for i in range(n)]
        customers = [(k, k, i % 2) for i, k in enumerate(keys)]
        orders = [(order, fk, fk) for order, fk in zip(keys, reversed(keys))]
        yield "full" if n == capacity else "three-keys", customers, orders, True, False


def examples(source, capacity, variant):
    """逐项返回 (标签, 全部标量赋值, 违反布尔值)，定向样例不计入位图分母。"""
    doc, target, symbols, smt = _original(source, capacity, variant)
    assume, = [c for c in doc["contracts"] if c["definition"]["role"] == "assume"]

    def slots(fields, rows, default):
        assert len(rows) <= capacity
        return [{"active": r is not None, "row": dict(zip(fields, r or default, strict=True))}
                for r in rows + [None] * (capacity - len(rows))]

    for label, customers, orders, constant, region in _samples(capacity):
        noise = label == "inactive-noise"
        world = {
            "customers": slots(("customer_id", "region", "tier"), customers,
                               ("A", "A", -1) if noise else ("", "", 0)),
            "orders": slots(("order_id", "customer_id", "region"), orders,
                            ("O", "B", "A") if noise else ("", "", "")),
        }
        interp = BITMAP["JoinInterpreter"](doc, world)
        valid = label not in {"duplicate-customer", "duplicate-order", "invalid-tier"}
        assert interp.wf() == valid, (label, "WF")
        if valid:
            pre = interp.expr(assume["definition"]["expression"], [], assume["id"], ("expression",))
            assert pre is (label not in {"missing-foreign-key", "orders-only"}), (label, "Pre")
        expected = {"correct": False, "wrong-constant-tier": constant, "wrong-region-join": region}[variant]
        assert interp.target_violated(target["definition"]) is expected, (variant, capacity, label, "IR")
        assignment = interp.assignment(symbols)
        assert smt.evaluate(assignment) is expected, (variant, capacity, label, "old query")
        yield label, assignment, expected

"""AX-B02 保证、总性、键与容量及行覆盖目标的独立 IR 与原查询对照。不运行求解器。"""
from collections import Counter
from pathlib import Path
import runpy

if not __debug__:
    raise RuntimeError("assertions must be enabled")

CAP3 = runpy.run_path(str(Path(__file__).with_name("review-p3-join-cap3.py")))
BITMAP = CAP3["M"]
SEM = CAP3["SEM"]


def _original(source, capacity, variant, kind):
    """从规范输入重新推导目标。只转换空文本字面量的旧导出拼法。"""
    assert capacity in (2, 3, 100) and variant in CAP3["VARIANTS"]
    assert kind in ("contract-guarantee", "totality", "key-cardinality", "row-coverage")
    doc = SEM["rescale_ax_b02"](variant, str(capacity))
    assert source["ir"] == SEM["canonical"](doc), (variant, capacity, "IR")
    target, = [t for t in SEM["dynamic_targets"](doc) if t["definition"]["kind"] == kind]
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


def oracle(source, capacity, variant, kind="contract-guarantee"):
    """第 j 位是原始赋值 j 的违反真值，保留脱活槽的全部二值载荷。"""
    assert capacity in (2, 3)
    doc, target, symbols, smt = _original(source, capacity, variant, kind)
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
    if kind == "totality":
        # 与 2026-12-21 的原 join v0.1 逐赋值记录对照。错值不一定导致节点无结果。
        hits = {2: 7_424, 3: 1_695_744}[capacity] if variant == "wrong-region-join" else 0
        assert expected.bit_count() == hits, (variant, capacity, kind, expected.bit_count())
    elif kind in ("key-cardinality", "row-coverage"):
        assert expected == 0, (variant, capacity, kind, BITMAP["first"](expected))
    else:
        assert bool(expected) == (variant != "correct")
    return bindings, expected


def coverage_counts(selected, outputs):
    """分别按两侧活动行遍历，保留重复键的每次出现，不要求行序相同。"""
    selected, outputs = tuple(selected), tuple(outputs)
    source_counts, output_counts = Counter(selected), Counter(outputs)
    return tuple(output_counts[k] for k in selected), tuple(source_counts[k] for k in outputs)


def _check_coverage(view, node):
    """从左表活动槽重建选择及键映射，实际键只读取容量检查前的派生行。"""
    join = view.nodes[node]
    left = view.nodes[join["left"]]
    assert join["kind"] == "lookup_join" and left["kind"] == "input" and left["port"] == "orders"
    selected = [slot["row"] for slot in view.world[left["port"]] if slot["active"]]
    assert selected == view.selected_rows[node]
    key, = view.tables[join["table_type"]]["primary_key"]
    projection, = (field["expression"] for field in join["fields"] if field["name"] == key)
    assert projection["op"] == "field" and projection["record"] == {"op": "bound", "index": "0"}
    expected = [row[projection["field"]] for row in selected]
    actual = [row[key] for row in view.prepared_rows[node]]
    forward, backward = coverage_counts(expected, actual)
    assert all(count == 1 for count in forward), ("Forward", forward)
    assert all(count == 1 for count in backward), ("Backward", backward)


def _check_prepared(view, node, capacity, kind):
    """仅用于三份固定 IR 的合法且满足外键前提的输入。读取容量检查前的候选行。"""
    view.node(node)
    if not view.ready[node]:
        assert node not in view.prepared_rows
        assert node not in view.selected_rows
        return False
    if kind == "row-coverage":
        _check_coverage(view, node)
        return True
    table = view.tables[view.nodes[node]["table_type"]]
    assert table["primary_key"] == ["order_id"] and int(table["capacity"]) == capacity
    keys = [row["order_id"] for row in view.prepared_rows[node]]
    assert keys == [slot["row"]["order_id"] for slot in view.world["orders"] if slot["active"]]
    assert len(set(keys)) == len(keys) <= capacity
    return True


def ready_bitmap(source, capacity, variant, kind="key-cardinality"):
    """按 oracle 的原始赋值编号返回 WF ∧ Pre ∧ Ready 位图，独立读取解释器的 ready。"""
    assert capacity in (2, 3)
    assert kind in ("key-cardinality", "row-coverage")
    doc, target, symbols, _ = _original(source, capacity, variant, kind)
    node = target["definition"]["subject"]["id"]
    assume, = [c for c in doc["contracts"] if c["definition"]["role"] == "assume"]
    ports, axes = BITMAP["layout"](doc, capacity)
    BITMAP["bind_symbols"](symbols, axes)
    if capacity == 3:
        ports = CAP3["merge_invalid"](doc, ports)
    # 与独立 IR 位图一致，低位是客户槽，高位是订单槽。展开未活动载荷的全部原像。
    _, customers, width = ports["customers"]
    _, orders, height = ports["orders"]
    stride = width // 8
    bits = bytearray(stride * height)
    for order_rows, indices, _ in orders:
        block = 0
        for customer_rows, _, mask in customers:
            view = BITMAP["JoinInterpreter"](doc, {"customers": customer_rows, "orders": order_rows})
            if not view.wf():
                continue
            pre = view.expr(assume["definition"]["expression"], [], assume["id"], ("expression",))
            if pre is True and _check_prepared(view, node, capacity, kind):
                block |= mask
        data = block.to_bytes(stride, "little")
        for index in indices:
            bits[index * stride:(index + 1) * stride] = data
    result = int.from_bytes(bits, "little")
    # 旧有限域记录中的 admissible 减去连接失败数，仅用作三份固定 IR 的计数交叉检查。
    admissible, failures = {2: (28_672, 7_424), 3: (4_685_824, 1_695_744)}[capacity]
    assert result.bit_count() == admissible - (failures if variant == "wrong-region-join" else 0)
    return result


def _samples(capacity):
    """客户行按 id、区域、等级，订单行按 id、外键、区域。末两列为两个错误候选的保证违反值。"""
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


def _totality_samples(capacity):
    """外键均按客户主键查找。区域错连只有在合规输入上零或多匹配才违反总性。"""
    for label, customers, orders, _, _ in _samples(capacity):
        yield label, customers, orders, False, label in {"zero-match", "multi-match"}
    # 只有未活动槽的默认区域与订单相同，不能算作命中。
    yield "inactive-only-match", [("A", "A", 0)], [("O", "A", "")], False, True

    if capacity == 100:
        # 两张满表中仅中间订单连接失败。末笔订单改为合法复用首个客户，
        # 使末位客户可与中间客户同区域，且不会额外引入零匹配。
        mid = capacity // 2
        ids = [f"M{i}" for i in range(capacity)]
        customers = [(k, k, 1) for k in ids]
        orders = [(k, k, k) for k in ids]
        orders[mid] = (ids[mid], ids[mid], "absent")
        yield "middle-zero", customers, orders, False, True
        repeated = customers[:-1] + [(ids[-1], ids[mid], 1)]
        shared = [(k, k, k) for k in ids[:-1]] + [(ids[-1], ids[0], ids[0])]
        yield "middle-multi", repeated, shared, False, True


def observations(source, capacity, variant, kind):
    """手算、IR 和旧正文的定向对照。键与容量、行覆盖目标另保留 WF ∧ Pre ∧ Ready。"""
    doc, target, symbols, smt = _original(source, capacity, variant, kind)
    assume, = [c for c in doc["contracts"] if c["definition"]["role"] == "assume"]

    def slots(fields, rows, default):
        assert len(rows) <= capacity
        return [{"active": r is not None, "row": dict(zip(fields, r or default, strict=True))}
                for r in rows + [None] * (capacity - len(rows))]

    samples = _samples if kind == "contract-guarantee" else _totality_samples
    for label, customers, orders, constant, region in samples(capacity):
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
        pre = False
        if valid:
            pre = interp.expr(assume["definition"]["expression"], [], assume["id"], ("expression",))
            assert pre is (label not in {"missing-foreign-key", "orders-only"}), (label, "Pre")
        expected = {"correct": False, "wrong-constant-tier": constant, "wrong-region-join": region}[variant]
        guard = None
        if kind in ("key-cardinality", "row-coverage"):
            # 同一组手算总性样例。连接失败时守卫关闭，成功时键与行数由订单逐行继承。
            guard = valid and pre and _check_prepared(interp, target["definition"]["subject"]["id"], capacity, kind)
            assert guard is (valid and pre and not expected), (variant, capacity, label, "Ready")
            expected = False
        assert interp.target_violated(target["definition"]) is expected, (variant, capacity, label, "IR")
        assignment = interp.assignment(symbols)
        assert smt.evaluate(assignment) is expected, (variant, capacity, label, "old query")
        yield label, assignment, expected, guard


def examples(source, capacity, variant, kind="contract-guarantee"):
    """逐项返回 (标签, 全部标量赋值, 违反布尔值)，定向样例不计入位图分母。"""
    for label, assignment, expected, _ in observations(source, capacity, variant, kind):
        yield label, assignment, expected

"""在 AX-B02 隔离试验的实际 SMT 字节上检查具体 UF 解释。仅作定向样例，不穷举函数空间。"""
from dataclasses import replace
from pathlib import Path
import re
import runpy

if not __debug__:
    raise RuntimeError("assertions must be enabled")

HERE = Path(__file__).resolve().parent
parse_sexp = runpy.run_path(str(HERE / "check-p3-join-semantics.py"))["parse_sexp"]
projections = runpy.run_path(str(HERE / "review-p4-uf-pairing.py"))["projections"]
TYPES = {"Bool": bool, "Int": int, "Text": str}


class ScalarQuery:
    """按声明次序检查类型并编译成标量指令。所有 assert 和分支都求值。"""

    def __init__(self, raw, symbols, functions, *, kind="contract-guarantee"):
        assert raw.isascii() and b"\r" not in raw and b";" not in raw and raw.endswith(b"\n")
        lines = raw.decode("ascii").splitlines()
        assert lines[:2] == ["(set-logic QF_UFLIA)", "(declare-sort Text 0)"]
        assert lines[-1] == "(check-sat)"
        self.free = {s["name"]: s["sort"] for s in symbols}
        expected = {s.name: (s.argument, s.result) for s in functions}
        self.steps, self.assertions, self.names, self.functions = [], [], {}, {}
        for line in lines[2:-1]:
            command, *args = parse_sexp(line)
            if command == "assert":
                expr, = args
                sort, at = self.compile(expr)
                assert sort == "Bool"
                self.assertions.append(at)
                continue
            name = args[0]
            assert name not in self.names and name not in self.functions, name
            if command == "declare-const":
                _, sort = args
                assert re.fullmatch(r"s\d+", name) and self.free.get(name) == sort
                self.names[name] = self.emit(sort, "input", name)
            elif command == "declare-fun":
                _, [argument], result = args
                assert (argument, result) == expected.get(name)
                self.functions[name] = (argument, result)
            else:
                assert command == "define-fun" and re.fullmatch(r"d\d+", name)
                _, params, sort, expr = args
                term = self.compile(expr)
                assert not params and term[0] == sort, name
                self.names[name] = term
        assert self.assertions and self.free.keys() <= self.names.keys()
        counts = {"contract-guarantee": 23, "totality": 10, "key-cardinality": 14, "row-coverage": 18}
        assert self.functions == expected and len(expected) == counts[kind]

    def emit(self, sort, op, args):
        self.steps.append((op, args))
        return sort, len(self.steps) - 1

    def compile(self, expr):
        if isinstance(expr, str):
            if expr in self.names:
                return self.names[expr]
            if expr in ("true", "false"):
                return self.emit("Bool", "literal", expr == "true")
            assert re.fullmatch(r"0|[1-9][0-9]*", expr), expr
            return self.emit("Int", "literal", int(expr))
        op, *args = expr
        sorts, refs = zip(*(self.compile(arg) for arg in args))
        result = "Bool"
        if op in self.functions:
            argument, result = self.functions[op]
            assert sorts == (argument,)
        elif op == "=":
            assert len(sorts) == 2 and sorts[0] == sorts[1]
        elif op in ("and", "or"):
            assert len(sorts) >= 2 and set(sorts) == {"Bool"}
        elif op in ("<", "<=", "+"):
            assert sorts == ("Int", "Int")
            result = "Int" if op == "+" else "Bool"
        elif op == "ite":
            assert len(sorts) == 3 and sorts[0] == "Bool" and sorts[1] == sorts[2]
            result = sorts[1]
        else:
            assert op in ("not", "=>") and sorts == ("Bool",) * (1 if op == "not" else 2), op
        return self.emit(result, op, refs)

    def evaluate(self, assignment, tables, *, observe=None):
        assert assignment.keys() == self.free.keys() and tables.keys() == self.functions.keys()
        for name, sort in self.free.items():
            assert type(assignment[name]) is TYPES[sort], name
        values = []
        for op, args in self.steps:
            if op == "input":
                value = assignment[args]
            elif op == "literal":
                value = args
            elif op in tables:
                cases, default = tables[op]
                value = cases.get(values[args[0]], default)
                assert type(value) is TYPES[self.functions[op][1]], op
            elif op == "and":
                value = all(values[i] for i in args)
            elif op == "or":
                value = any(values[i] for i in args)
            elif op == "not":
                value = not values[args[0]]
            elif op == "ite":
                value = values[args[1] if values[args[0]] else args[2]]
            else:
                a, b = (values[i] for i in args)
                if op == "=>":
                    value = not a or b
                elif op == "=":
                    value = a == b
                elif op == "<":
                    value = a < b
                elif op == "<=":
                    value = a <= b
                else:
                    assert op == "+"
                    value = a + b
            values.append(value)
        if observe is not None:
            for name in observe:
                observe[name] = values[self.names[name][1]]
        return [values[i] for i in self.assertions]


def slot_tables(symbols, assignment, capacity, variant, *, kind="contract-guarantee",
                duplicate=False, coverage_rows=None):
    """按 IR 字段顺序还原全部槽。不从索引端点反推连接结果。"""
    fields = {"orders": ("customer_id", "order_id", "region"),
              "customers": ("customer_id", "region", "tier")}
    rows = {port: [{} for _ in range(capacity)] for port in fields}
    for symbol in symbols:
        origin, value = symbol["origin"], assignment[symbol["name"]]
        if origin["kind"] == "text-literal":
            assert value == origin["value"] == ""
            continue
        port, component = origin["interface"], origin["component"]
        field = "active" if component == "active" else fields[port][int(component)]
        rows[port][int(origin["slot"])][field] = value
    customers, orders = rows["customers"], rows["orders"]
    key = "region" if variant == "wrong-region-join" else "customer_id"
    other = "customer_id" if key == "region" else "region"
    def inverse(table, field):
        # 重复活动主键只留下最后一个下标，另一个槽的逆映射断言必然失败。
        return {row[field]: j for j, row in enumerate(table) if row["active"]}

    primary = [(orders, "order_id"), (customers, "customer_id")]
    cases = [inverse(table, field) for table, field in primary]
    inverse_ok = [
        not row["active"] or not any(t["active"] and t[field] == row[field] for t in table[j + 1:])
        for table, field in primary for j, row in enumerate(table)
    ]
    misses = {}
    assert not duplicate or kind == "key-cardinality"
    assert coverage_rows is None or kind == "row-coverage"
    if kind in ("totality", "key-cardinality", "row-coverage"):
        views = ((customers, key, ()), (customers, "customer_id", ()))
        if kind == "key-cardinality":
            # 只改变合成负例的输出，不改变参与输入 WF 检查的订单主键。
            output = [dict(order) for order in orders]
            if duplicate:
                output[1]["order_id"] = output[0]["order_id"]
            views += ((output, "order_id", ()),)
        if kind == "row-coverage":
            # 参考投影和派生表分别构造，合成对照可以单独改变任一侧。
            selected = [(o["active"], o["order_id"]) for o in orders]
            produced = [(o["active"], o["order_id"]) for o in orders]
            if coverage_rows is not None:
                selected, produced = coverage_rows
            for side in (selected, produced):
                assert len(side) == capacity
                table = [dict(active=a, order_id=k) for a, k in side]
                views += ((table, "order_id", ()),)
    else:
        output = []
        for row in orders:
            tier = 0
            for customer in customers:
                if customer["active"] and customer[key] == row[key]:
                    tier = customer["tier"]
            output.append(dict(active=row["active"], order_id=row["order_id"],
                               tier=1 if variant == "wrong-constant-tier" else tier))
        views = (
            (customers, key, (other, "tier")),
            (customers, "customer_id", ()),
            (customers, "customer_id", ("region", "tier")),
            (output, "order_id", ("tier",)),
        )
    for table, field, payload in views:
        lo, hi = {}, {}
        for j, row in enumerate(table):
            if row["active"]:
                lo.setdefault(row[field], j)
                hi[row[field]] = j
        # 越界槽刻意返回未匹配的键，避免范围检查缺失被无关默认值掩盖。
        misses[len(cases) + 3] = next((o[field] for o in orders if o["active"] and o[field] not in hi), "")
        cases.extend((lo, hi))
        for column in ("active", field, *payload):
            cases.append({j: row[column] for j, row in enumerate(table)})
    return cases, misses, inverse_ok


def signatures(variant, kind):
    assert variant in ("correct", "wrong-constant-tier", "wrong-region-join")
    functions = projections("ax-b02-" + variant)
    if kind == "contract-guarantee":
        return functions
    assert kind in ("totality", "key-cardinality", "row-coverage")
    # 按目标从冻结保证目录独立选取逆映射、端点、活动位和键。
    selected = functions[:6] + functions[8:12]
    if kind == "row-coverage":
        selected += tuple(replace(f, origin="selected.orders.order_id." + f.origin.split(".")[-1])
                          for f in functions[18:22])
    if kind in ("key-cardinality", "row-coverage"):
        selected += functions[18:22]
    return tuple(replace(f, name=f"u{i:03}") for i, f in enumerate(selected))


def tables_for(functions, cases, misses, outside):
    tables = {}
    for i, (fn, entries) in enumerate(zip(functions, cases, strict=True)):
        text = misses.get(i, "")
        default = {"Int": outside, "Bool": outside != 0, "Text": text if outside else text + "!"}
        tables[fn.name] = entries, default[fn.result]
    return tables


def evaluate_node(symbols, capacity, variant, raw, assignment, *, kind="totality", duplicate=False):
    """负例也须完整解析，核对索引成立后再看目标的真假。"""
    functions = signatures(variant, kind)
    query = ScalarQuery(raw, symbols, functions, kind=kind)
    cases, misses, inverse_ok = slot_tables(symbols, assignment, capacity, variant,
                                           kind=kind, duplicate=duplicate)
    results = query.evaluate(assignment, tables_for(functions, cases, misses, 0))
    assert all(inverse_ok) and all(results[:-1])
    return results[-1]


def witness_checks(source, capacity, variant, raw: bytes, examples, *, kind="contract-guarantee",
                   guard=None, guard_values=None):
    """对同一赋值构造三种全函数解释。修改已约束点，逐个检查辅助断言会拒绝。"""
    functions = signatures(variant, kind)
    symbols = source["symbols"]
    query = ScalarQuery(raw, symbols, functions, kind=kind)
    counts = dict(examples=0, hits=0, assertions=len(query.assertions), interpretations=0, tamper_rejections=0)
    guarded = kind in ("key-cardinality", "row-coverage")
    if guarded:
        projected = ScalarQuery(guard, symbols, functions, kind=kind)
        counts["ready_examples"] = 0
    for label, assignment, expected in examples:
        cases, misses, inverse_ok = slot_tables(symbols, assignment, capacity, variant, kind=kind)
        counts["examples"] += 1
        counts["hits"] += expected
        if guarded:
            counts["ready_examples"] += guard_values[label]
        for outside in (0, -1, capacity):
            tables = tables_for(functions, cases, misses, outside)
            results = query.evaluate(assignment, tables)
            # 先逐项核对两张表的主键逆映射及各视图。假目标不能掩盖错误的辅助解释。
            assert results[:2 * capacity] == inverse_ok, (capacity, variant, label, outside, "inverse")
            assert all(results[2 * capacity:-1]), (capacity, variant, label, outside, "index")
            assert all(results) is expected, (capacity, variant, label, outside, results.count(False))
            if guarded:
                diagnostic = projected.evaluate(assignment, tables)
                assert diagnostic[:-1] == results[:-1]
                assert all(diagnostic) is guard_values[label], (capacity, variant, label, outside, "Ready")
            counts["interpretations"] += 1
        tamper = expected and counts["hits"] == 1 if kind == "contract-guarantee" else label == "full"
        if tamper:
            for name, (entries, default) in tables.items():
                key = next(iter(entries))
                value = entries[key]
                changed = (not value if type(value) is bool else
                           value + 1 if type(value) is int else value + "!")
                broken = tables | {name: (entries | {key: changed}, default)}
                assert not all(query.evaluate(assignment, broken)[:-1]), (capacity, variant, label, name)
                counts["tamper_rejections"] += 1
    expected_hits = {"contract-guarantee": variant != "correct", "totality": variant == "wrong-region-join",
                     "key-cardinality": False, "row-coverage": False}
    assert counts["examples"] and bool(counts["hits"]) == expected_hits[kind]
    return counts

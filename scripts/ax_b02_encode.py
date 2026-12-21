"""一次性 AX-B02 试验。只接收已核对的三个 IR 的保证目标，不注册生产版本。"""
from dataclasses import asdict

from ax_b02_sources import CASES, PAIRING, SEM, canonical

# 试验的展开、渲染上限。节点与边按写出的表达式树计，不冒充生产 DAG 账本。
LIMITS = dict(slots=200, symbols=801, functions=23, pins=1600, endpoints=400, probes=400,
              definitions=1000, applications=20000, terms=200000, edges=200000,
              depth=64, assertions=3000, inventory_bytes=262144, integer_digits=3,
              render_steps=500000, fragment_bytes=256, output_bytes=1048576)
MAX_COUNT = (1 << 64) - 1


class Limit(ValueError):
    pass


def product(a, b):
    if b and a > MAX_COUNT // b:
        raise Limit("overflow")
    return a * b


class Writer:
    def __init__(self, limits):
        if limits.keys() != LIMITS.keys() or any(type(v) is not int or v < 0 or v > LIMITS[k]
                                                for k, v in limits.items()):
            raise ValueError("limits")
        self.limits = limits
        self.used = dict.fromkeys(LIMITS, 0)
        self.output = bytearray()
        self.derived = {}

    def charge(self, key, amount=1):
        if amount > MAX_COUNT - self.used[key]:
            raise Limit("overflow")
        peak = key in ("depth", "fragment_bytes", "integer_digits")
        cost = max(self.used[key], amount) if peak else self.used[key] + amount
        if cost > self.limits[key]:
            raise Limit(key)
        self.used[key] = cost

    def put(self, text):
        if not text.isascii():
            raise ValueError("non-ascii")
        self.charge("render_steps")
        self.charge("fragment_bytes", len(text))
        self.charge("output_bytes", len(text))
        self.output.extend(text.encode("ascii"))

    def term(self, expr, depth=1):
        self.charge("depth", depth)
        self.charge("terms")
        self.charge("render_steps")
        if isinstance(expr, str):
            if expr.isdecimal():
                self.charge("integer_digits", len(expr))
            self.put(expr)
            return
        op, *args = expr
        if op.startswith("u"):
            self.charge("applications")
        self.charge("edges", len(args))
        self.charge("render_steps", len(args))
        self.put("(" + op)
        for a in args:
            self.put(" ")
            self.term(a, depth + 1)
        self.put(")")

    def define(self, sort, expr):
        self.charge("definitions")
        name = f"d{len(self.derived)}"
        self.charge("inventory_bytes", len(canonical(dict(name=name, sort=sort))))
        self.derived[name] = sort
        self.put(f"(define-fun {name} () {sort} ")
        self.term(expr)
        self.put(")\n")
        return name

    def require(self, expr):
        self.charge("assertions")
        self.put("(assert ")
        self.term(expr)
        self.put(")\n")


def aggregate(op, items):
    """保持操作数次序。加法使用二元平衡树，避免行数成为表达式深度。"""
    while len(items) > 1:
        items = [(op, a, b) for a, b in zip(items[::2], items[1::2])] + (items[-1:] if len(items) % 2 else [])
    return items[0]


def input_rows(doc, symbols, n):
    records = {t["id"]: t["definition"]["fields"] for t in doc["record_types"]}
    tables = {t["id"]: t["definition"] for t in doc["table_types"]}
    ports = {node["definition"]["port"]: tables[node["definition"]["table_type"]]
             for node in doc["nodes"] if node["definition"]["kind"] == "input"}
    rows = {name: [{} for _ in range(n)] for name in ports}
    literal = []
    for s in symbols:
        o = s["origin"]
        if o == {"kind": "text-literal", "value": ""}:
            assert s["sort"] == "Text"
            literal.append(s["name"])
            continue
        assert o["kind"] == "input"
        port, component = o["interface"], o["component"]
        name, sort = "active", "Bool"
        if component != "active":
            field = records[ports[port]["record_type"]][int(component)]
            name = field["name"]
            sort = {"enum": "Int", "text": "Text"}[field["type"]["kind"]]
        row = rows[port][int(o["slot"])]
        assert name not in row and s["sort"] == sort
        row[name] = s["name"]
    assert len(literal) == 1 and all(len(row) == 4 for table in rows.values() for row in table)
    return rows, {name: table["primary_key"][0] for name, table in ports.items()}


def valid(view, key, index, n):
    return ("and", ("<=", "0", index), ("<", index, str(n)),
            (view["active"], index), ("=", (view["key"], index), key))


def bind_view(w, view, rows, key_name):
    n = len(rows)
    for j, row in enumerate(rows):
        for field, name in view.items():
            if field not in ("lo", "hi"):
                w.require(("=", (name, str(j)), row[key_name if field == "key" else field]))
        key = row[key_name]
        lo, hi = (view["lo"], key), (view["hi"], key)
        w.require(("=>", row["active"], ("and", valid(view, key, lo, n), valid(view, key, hi, n),
                                        ("<=", lo, str(j)), ("<=", str(j), hi))))


def probe(w, view, key, n, *, join=False):
    hi = (view["hi"], key)
    hit = w.define("Bool", valid(view, key, hi, n))
    ok = w.define("Bool", ("and", hit, ("=", (view["lo"], key), hi))) if join else hit
    tier = w.define("Int", ("ite", hit, (view["tier"], hi), "0")) if "tier" in view else None
    return ok, tier


def encode(source, n, variant, limits=LIMITS):
    """输入来自 ax_b02_sources 的精确复建。契约与两表形状锁定，键和 tier 从 IR 读取。"""
    if (n, variant) not in CASES:
        raise ValueError("unsupported trial")
    doc = SEM["rescale_ax_b02"](variant, str(n))
    if canonical(doc) != source["ir"]:
        raise ValueError("ir mismatch")
    target, = [t for t in SEM["dynamic_targets"](doc) if t["definition"]["kind"] == "contract-guarantee"]
    if target != source["target"]:
        raise ValueError("target mismatch")
    node, = [j["definition"] for j in doc["nodes"] if j["definition"]["kind"] == "lookup_join"]
    pair, = node["pairs"]
    tier_expr = next(f["expression"] for f in node["fields"] if f["name"] == "tier")
    enum, = doc["enum_types"]
    members = enum["definition"]["members"]
    constant = None
    if tier_expr["op"] == "literal_enum":
        constant = str(members.index(tier_expr["member"]))
    else:
        assert tier_expr == {"op": "field", "field": "tier", "record": {"index": "1", "op": "bound"}}

    w = Writer(limits)
    w.charge("slots", product(2, n))
    w.charge("symbols", product(8, n) + 1)
    symbols = source["symbols"]
    assert len(symbols) == len({s["name"] for s in symbols}) == 8 * n + 1
    functions = PAIRING["projections"]("ax-b02-" + variant)
    w.charge("functions", len(functions))
    inventory = [asdict(f) for f in functions]
    for item in (*symbols, *inventory):
        w.charge("inventory_bytes", len(canonical(item)))
    inverse, views = {}, {}
    for f in functions:
        if f.origin.endswith(".inverse"):
            inverse[f.origin.split(".")[0]] = f.name
        else:
            prefix, field = f.origin.rsplit(".", 1)
            views.setdefault(prefix, {})[field] = f.name
    w.charge("pins", product(n, sum(len(v) - 2 for v in views.values())))
    w.charge("endpoints", product(len(views), n))
    w.charge("probes", product(len(views), n))
    rows, primary = input_rows(doc, symbols, n)
    orders, customers = rows["orders"], rows["customers"]
    w.put("(set-logic QF_UFLIA)\n")
    w.put("(declare-sort Text 0)\n")
    for s in symbols:
        w.put(f"(declare-const {s['name']} {s['sort']})\n")
    for f in functions:
        w.put(f"(declare-fun {f.name} ({f.argument}) {f.result})\n")

    # 仅正向 WF 允许逆映射。region 绝不能预设唯一。
    for port, name in inverse.items():
        for j, row in enumerate(rows[port]):
            w.require(("=>", row["active"], ("=", (name, row[primary[port]]), str(j))))
    wf = [("=>", c["active"], ("and", ("<=", "0", c["tier"]), ("<", c["tier"], str(len(members)))))
          for c in customers]

    join = views["join.customers." + pair["right"]]
    pre = views["pre.customers.customer_id"]
    expected = views["post.customers.customer_id"]
    actual = views["post.order_tiers.order_id"]
    bind_view(w, join, customers, pair["right"])
    bind_view(w, pre, customers, "customer_id")
    bind_view(w, expected, customers, "customer_id")
    outputs, success, assumptions = [], [], []
    for order in orders:
        one, tier = probe(w, join, order[pair["left"]], n, join=True)
        exists, _ = probe(w, pre, order["customer_id"], n)
        assumptions.append(("=>", order["active"], exists))
        success.append(("=>", order["active"], one))
        outputs.append(dict(active=order["active"], order_id=order["order_id"],
                            tier=tier if constant is None else constant))
    count = aggregate("+", [("ite", row["active"], "1", "0") for row in outputs])
    success.append(("<=", count, str(n)))
    bind_view(w, actual, outputs, "order_id")
    guarantees = []
    for order in orders:
        found, wanted = probe(w, expected, order["customer_id"], n)
        present, result = probe(w, actual, order["order_id"], n)
        guarantees.append(("=>", order["active"], ("and", found, present, ("=", wanted, result))))
    program = w.define("Bool", ("and", *success))
    holds = w.define("Bool", ("and", *guarantees))
    w.require(("and", ("and", *wf), ("and", *assumptions), ("not", ("and", program, holds))))
    w.put("(check-sat)\n")
    raw = bytes(w.output)
    assert w.used["output_bytes"] == len(raw)
    return raw, w.used, inventory, w.derived

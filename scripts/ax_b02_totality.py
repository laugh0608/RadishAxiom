"""AX-B02 三个连接节点的总性试验。只接受已复建的材料，不生成请求。"""
from dataclasses import asdict

from ax_b02_encode import LIMITS, Writer, aggregate, bind_view, input_rows, probe, product
from ax_b02_sources import CASES, P2, PAIRING, SEM, canonical


def check_source(source, n, variant):
    if (n, variant) not in CASES:
        raise ValueError("case")
    doc = SEM["rescale_ax_b02"](variant, str(n))
    if canonical(doc) != source["ir"]:
        raise ValueError("ir")
    doc_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    definitions = P2["proposed_definitions"](doc, doc_id)
    p2 = canonical(P2["obligation_set"]({
        "ir": doc, "ir_artifact": P2["raw_digest"](source["ir"]),
        "ir_document_digest": doc_id, "definitions": definitions,
    }))
    if p2 != source["p2"] or P2["raw_digest"](p2) != source["p2_digest"]:
        raise ValueError("p2")
    target, = (o for o in definitions if o["definition"]["kind"] == "totality")
    if target != source["target"]:
        raise ValueError("target")
    nodes = {node["id"]: node["definition"] for node in doc["nodes"]}
    join = nodes[target["definition"]["subject"]["id"]]
    assert join["kind"] == "lookup_join" and len(nodes) == 3
    assert [nodes[join[k]]["port"] for k in ("left", "right")] == ["orders", "customers"]
    assert all(t["definition"]["capacity"] == str(n) for t in doc["table_types"])
    # 这三份 IR 只读字段或枚举常量。不能对含部分运算的投影省略字段成功条件。
    assert all(field["expression"]["op"] in ("field", "literal_enum") for field in join["fields"])
    assume, = (c for c in doc["contracts"] if c["definition"]["role"] == "assume")
    assert assume["id"] == "sha256:79085e462255900ed51950a452bf46b00850e0c8152675f7370ee1a95e12acc1"
    pair, = join["pairs"]
    return doc, pair


def encode(source, n, variant, limits=LIMITS):
    doc, pair = check_source(source, n, variant)
    w = Writer(limits)
    w.charge("slots", product(2, n))
    w.charge("symbols", 8 * n + 1)
    w.charge("functions", 10)
    w.charge("pins", product(4, n))
    w.charge("endpoints", product(2, n))
    w.charge("probes", product(2, n))
    symbols = source["symbols"]
    assert len(symbols) == len({s["name"] for s in symbols}) == 8 * n + 1
    rows, primary = input_rows(doc, symbols, n)
    assert primary == {"orders": "order_id", "customers": "customer_id"}
    orders, customers = rows["orders"], rows["customers"]
    enum, = doc["enum_types"]
    assert len(enum["definition"]["members"]) == 2
    functions = []

    def declare(origin, argument="Text", result="Int"):
        name = f"u{len(functions):03}"
        functions.append(PAIRING["Signature"](name, "uf", origin, result, argument))
        return name

    def view(label):
        return dict(lo=declare(label + ".lo"), hi=declare(label + ".hi"),
                    active=declare(label + ".active", "Int", "Bool"),
                    key=declare(label + ".key", "Int", "Text"))

    inverse = {p: declare(f"{p}.{primary[p]}.inverse") for p in ("orders", "customers")}
    join = view("join.customers." + pair["right"])
    pre = view("pre.customers.customer_id")
    inventory = [asdict(f) for f in functions]
    for item in (*symbols, *inventory):
        w.charge("inventory_bytes", len(canonical(item)))

    w.put("(set-logic QF_UFLIA)\n")
    w.put("(declare-sort Text 0)\n")
    for s in symbols:
        w.put(f"(declare-const {s['name']} {s['sort']})\n")
    for f in functions:
        w.put(f"(declare-fun {f.name} ({f.argument}) {f.result})\n")
    for port, name in inverse.items():
        for j, row in enumerate(rows[port]):
            w.require(("=>", row["active"], ("=", (name, row[primary[port]]), str(j))))
    wf = [("=>", c["active"], ("and", ("<=", "0", c["tier"]), ("<", c["tier"], "2")))
          for c in customers]
    bind_view(w, join, customers, pair["right"])
    bind_view(w, pre, customers, "customer_id")
    success, assumptions = [], []
    for order in orders:
        one, _ = probe(w, join, order[pair["left"]], n, join=True)
        hit, _ = probe(w, pre, order["customer_id"], n)
        success.append(("=>", order["active"], one))
        assumptions.append(("=>", order["active"], hit))
    count = aggregate("+", [("ite", row["active"], "1", "0") for row in orders])
    ok = w.define("Bool", ("and", *success, ("<=", count, str(n))))
    w.require(("and", ("and", *wf), ("and", *assumptions), ("not", ok)))
    w.put("(check-sat)\n")
    return bytes(w.output), w.used, inventory, w.derived

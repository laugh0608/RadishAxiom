"""固定 AX-B04 三个单世界保证的隔离试验，不产生正式查询或请求身份。"""
from dataclasses import asdict
from itertools import combinations

from ax_b02_encode import LIMITS, Writer, aggregate, bind_view, product, valid
from ax_b02_sources import PAIRING
from ax_b04_sources import P2, canonical, rescale


def check_source(source, n, variant):
    doc = rescale(variant, n)
    if canonical(doc) != source["ir"]:
        raise ValueError("ir")
    doc_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    definitions = P2["proposed_definitions"](doc, doc_id)
    p2 = canonical(P2["obligation_set"]({
        "ir": doc, "ir_artifact": P2["raw_digest"](source["ir"]),
        "ir_document_digest": doc_id, "definitions": definitions,
    }))
    if source["p2"] != p2 or source["p2_digest"] != P2["raw_digest"](p2):
        raise ValueError("p2")
    target, = (o for o in definitions if o["definition"]["kind"] == "contract-guarantee")
    if source["target"] != target:
        raise ValueError("target")
    return doc


def layout(doc, symbols, n):
    tables = {t["id"]: t["definition"] for t in doc["table_types"]}
    nodes = {node["definition"]["kind"]: node for node in doc["nodes"]}
    assert doc["outputs"] == [{"name": "export", "node": nodes["map"]["id"]}]
    source = nodes["input"]
    for stage in ("filter", "map"):
        if stage in nodes:
            assert nodes[stage]["definition"]["source"] == source["id"]
            source = nodes[stage]
    table = tables[nodes["input"]["definition"]["table_type"]]
    assert all(t["primary_key"] == ["ticket_id"] and t["capacity"] == str(n) for t in tables.values())
    fields, = (r["definition"]["fields"] for r in doc["record_types"] if r["id"] == table["record_type"])
    rows, literals = [{} for _ in range(n)], {}
    for s in symbols:
        origin = s["origin"]
        if origin["kind"] == "text-literal":
            assert s["sort"] == "Text" and origin["value"] not in literals
            literals[origin["value"]] = s["name"]
            continue
        assert origin["kind"] == "input" and origin["interface"] == "tickets"
        row = rows[int(origin["slot"])]
        name, sort = "active", "Bool"
        if origin["component"] != "active":
            field = fields[int(origin["component"])]
            name = field["name"]
            sort = {"enum": "Int", "text": "Text"}[field["type"]["kind"]]
        assert name not in row and s["sort"] == sort
        row[name] = s["name"]
    assert all(len(row) == 6 for row in rows) and "" in literals
    return nodes, rows, literals


def encode(source, n, variant, limits=LIMITS):
    doc = check_source(source, n, variant)
    symbols = source["symbols"]
    w = Writer(limits)
    w.charge("slots", n)
    w.charge("symbols", len(symbols))
    assert len(symbols) == len({s["name"] for s in symbols}) == 6 * n + (1 if variant == "correct" else 2)
    functions = PAIRING["projections"]("ax-b04-" + variant)
    w.charge("functions", len(functions))
    w.charge("pins", product(n, 4))
    w.charge("endpoints", n)
    w.charge("probes", n)
    inventory = [asdict(f) for f in functions]
    for item in (*symbols, *inventory):
        w.charge("inventory_bytes", len(canonical(item)))
    nodes, rows, literals = layout(doc, symbols, n)
    members = {t["id"]: t["definition"]["members"] for t in doc["enum_types"]}
    assert all(len(values) == 2 for values in members.values())
    inverse, *rest = functions
    view = {f.origin.rsplit(".", 1)[1]: f.name for f in rest}
    assert tuple(view) == ("lo", "hi", "active", "key", "category", "priority")

    def expr(e, row):
        match e["op"]:
            case "field":
                assert e["record"] == {"op": "bound", "index": "0"}
                return row[e["field"]]
            case "eq":
                return ("=", expr(e["left"], row), expr(e["right"], row))
            case "literal_text":
                return literals[e["value"]]
            case "literal_enum":
                return str(members[e["enum_type"]].index(e["member"]))
            case "if":
                return ("ite", expr(e["condition"], row), expr(e["then"], row), expr(e["else"], row))
            case _:
                raise ValueError("expression outside B04")

    w.put("(set-logic QF_UFLIA)\n")
    w.put("(declare-sort Text 0)\n")
    for s in symbols:
        w.put(f"(declare-const {s['name']} {s['sort']})\n")
    for f in functions:
        w.put(f"(declare-fun {f.name} ({f.argument}) {f.result})\n")

    wf = [("not", ("=", literals[x], literals[y])) for x, y in combinations(sorted(literals), 2)]
    outputs = []
    for j, row in enumerate(rows):
        active = row["active"]
        w.require(("=>", active, ("=", (inverse.name, row["ticket_id"]), str(j))))
        ranges = [("and", ("<=", "0", row[k]), ("<", row[k], "2")) for k in ("category", "priority")]
        wf.append(("=>", active, ("and", *ranges)))
        if "filter" in nodes:
            predicate = expr(nodes["filter"]["definition"]["predicate"], row)
            active = w.define("Bool", ("and", active, predicate))
        output = {"active": active}
        for field in nodes["map"]["definition"]["fields"]:
            value = expr(field["expression"], row)
            output[field["name"]] = w.define("Int", value) if isinstance(value, tuple) else value
        outputs.append(output)

    # 逐槽保留 filter 后的空洞。两阶段均继承原槽数和活动位，各查自身容量。
    count = aggregate("+", [("ite", r["active"], "1", "0") for r in outputs])
    success = [w.define("Bool", ("<=", count, str(n))) for stage in ("filter", "map") if stage in nodes]
    bind_view(w, view, outputs, "ticket_id")
    holds = []
    for row in rows:
        key = row["ticket_id"]
        hi = (view["hi"], key)
        hit = w.define("Bool", valid(view, key, hi, n))
        checks = []
        for name, column, sort, default in (("category", "category", "Int", "0"),
                                             ("priority", "priority", "Int", "0"),
                                             ("ticket_id", "key", "Text", literals[""])):
            value = w.define(sort, ("ite", hit, (view[column], hi), default))
            checks.append(("=", row[name], value))
        # forall_rows 的活动位来自 tickets，不能用已经筛过的 export 缩小检查范围。
        holds.append(("=>", row["active"], ("and", hit, *checks)))
    guarantee = w.define("Bool", ("and", *holds))
    w.require(("and", ("and", *wf), ("not", ("and", *success, guarantee))))
    w.put("(check-sat)\n")
    raw = bytes(w.output)
    assert w.used["output_bytes"] == len(raw)
    return raw, w.used, inventory, w.derived

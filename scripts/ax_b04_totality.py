"""AX-B04 固定三个候选的单世界节点总性。仅输出本地试验正文。"""
from dataclasses import asdict
from itertools import combinations

from ax_b02_encode import LIMITS, Writer, aggregate
from ax_b02_sources import PAIRING
from ax_b04_encode import layout
from ax_b04_node_sources import check_source
from ax_b04_sources import canonical


def require_total_expression(expr, literals, members):
    """只省略经逐项核对的全定义表达式。其他运算需要显式成功条件。"""
    match expr["op"]:
        case "field":
            assert expr["record"] == {"op": "bound", "index": "0"}
        case "literal_enum":
            assert expr["member"] in members[expr["enum_type"]]
        case "literal_text":
            assert expr["value"] in literals
        case "eq":
            for part in ("left", "right"):
                require_total_expression(expr[part], literals, members)
        case "if":
            for part in ("condition", "then", "else"):
                require_total_expression(expr[part], literals, members)
        case _:
            raise ValueError("expression outside B04 totality")


def encode(source, n, variant, stage, limits=LIMITS):
    doc = check_source(source, n, variant, stage)
    symbols = source["symbols"]
    w = Writer(limits)
    w.charge("slots", n)
    w.charge("symbols", len(symbols))
    w.charge("functions")
    assert len(symbols) == len({s["name"] for s in symbols}) == 6 * n + (1 if variant == "correct" else 2)
    nodes, rows, literals = layout(doc, symbols, n)
    members = {t["id"]: t["definition"]["members"] for t in doc["enum_types"]}
    tables = {t["id"]: t["definition"] for t in doc["table_types"]}
    assert all(len(values) == 2 for values in members.values())
    assert not any(c["definition"].get("role") == "assume" for c in doc["contracts"])
    assert nodes[stage]["id"] == source["target"]["definition"]["subject"]["id"]
    for field in nodes["map"]["definition"]["fields"]:
        require_total_expression(field["expression"], literals, members)
    if "filter" in nodes:
        predicate = nodes["filter"]["definition"]["predicate"]
        require_total_expression(predicate, literals, members)
        assert predicate["op"] == "eq" and predicate["left"]["op"] == "field"
        assert predicate["right"]["op"] == "literal_text"

    # 只有输入 WF 需要键唯一性。没有契约查表，不引入导出表视图或查找端点。
    inverse = PAIRING["projections"]("ax-b04-" + variant)[0]
    inventory = [asdict(inverse)]
    for item in (*symbols, *inventory):
        w.charge("inventory_bytes", len(canonical(item)))
    w.put("(set-logic QF_UFLIA)\n")
    w.put("(declare-sort Text 0)\n")
    for s in symbols:
        w.put(f"(declare-const {s['name']} {s['sort']})\n")
    w.put(f"(declare-fun {inverse.name} ({inverse.argument}) {inverse.result})\n")
    wf = [("not", ("=", literals[x], literals[y])) for x, y in combinations(sorted(literals), 2)]
    for j, row in enumerate(rows):
        w.require(("=>", row["active"], ("=", (inverse.name, row["ticket_id"]), str(j))))
        ranges = [("and", ("<=", "0", row[k]), ("<", row[k], "2")) for k in ("category", "priority")]
        wf.append(("=>", row["active"], ("and", *ranges)))
    valid = w.define("Bool", ("and", *wf))
    active = [row["active"] for row in rows]
    if "filter" in nodes:
        literal = literals[predicate["right"]["value"]]
        active = [w.define("Bool", ("and", row["active"], ("=", row[predicate["left"]["field"]], literal)))
                  for row in rows]

    # map 保留全部来源活动位及空洞，可以共享活动数。容量条件仍逐节点生成。
    count = w.define("Int", aggregate("+", [("ite", a, "1", "0") for a in active]))
    success = []
    for name in ("filter", "map"):
        if name in nodes:
            capacity = tables[nodes[name]["definition"]["table_type"]]["capacity"]
            success.append(w.define("Bool", ("<=", count, capacity)))
            if name == stage:
                break
    ok = success[0] if len(success) == 1 else ("and", *success)
    w.require(("and", valid, ("not", ok)))
    w.put("(check-sat)\n")
    return bytes(w.output), w.used, inventory, w.derived

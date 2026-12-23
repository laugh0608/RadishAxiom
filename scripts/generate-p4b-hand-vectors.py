#!/usr/bin/env python3
"""P4-B 手算区分与深度合成材料；只写调用方指定的测试目录。"""
import argparse
import json
from pathlib import Path
import runpy
from p4b_replay_semantics import canonical, world_bytes, observe, Interpreter

ROOT = Path(__file__).resolve().parents[1]
IR = runpy.run_path(str(ROOT / "scripts/generate-ir-v02-vectors.py"))
Q = runpy.run_path(str(ROOT / "scripts/generate-p3-query-vectors.py"))
P2 = runpy.run_path(str(ROOT / "scripts/generate-p2-profile-review.py"))
KINDS = {"numeric-range", "totality", "key-cardinality", "row-coverage", "contract-guarantee"}


def targets(doc):
    return [o for o in P2["proposed_definitions"](doc, P2["identity"]("axiom-ir-v0.2:document", doc)) if o["definition"]["kind"] in KINDS]


def write_case(dest, name, doc, world):
    ts = targets(doc)
    (dest / f"{name}.ir.jcs").write_bytes(canonical(doc))
    (dest / f"{name}.world.jcs").write_bytes(world_bytes(doc, world))
    data = {"name": name, "targets": [t["id"] for t in ts], "results": [observe(doc, world, t["definition"]) for t in ts]}
    (dest / f"{name}.expected.jcs").write_bytes(canonical(data))
    return data


def stock_review(dest):
    """独立规范审查输入。仅生成原件，手算期望由回归单独给出。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    field, access = IR["field"], IR["access"]
    count = {"kind": "int", "lower": "0", "upper": "100"}
    status = identify("enum-type", {"name": "SaleStatus", "members": ["withdrawn", "listed"]})
    listed = Q["compare"]("eq", access("status"),
                          {"op": "literal_enum", "enum_type": status["id"], "member": "listed"})
    positive = Q["compare"]("gt", access("stock"), Q["literal"](0, count))
    both = {"op": "and", "values": [listed, positive]}
    # 零库存减一超出声明范围，前提求值错误不能算作成功得到假值。
    previous = Q["arithmetic"]("int_sub", access("stock"), Q["literal"](1, count), count)

    def candidate(predicate, required, *assumptions, output="catalog", stock_label="public",
                  stock_expression=None, preserve_stock=False):
        row = IR["record_type"]([field("sku", IR["TEXT"]), field("stock", count, stock_label),
                                 field("status", {"kind": "enum", "enum_type": status["id"]})])
        table = identify("table-type", {"record_type": row["id"], "primary_key": ["sku"], "capacity": "3"})
        source = identify("node", {"kind": "input", "port": "items", "table_type": table["id"]})
        filtered = identify("node", normal({"kind": "filter", "source": source["id"],
                                            "predicate": predicate, "table_type": table["id"]}))
        nodes = [source, filtered]
        if stock_expression is not None:
            fields = {"sku": access("sku"), "status": access("status"), "stock": stock_expression}
            nodes.append(identify("node", normal({
                "kind": "map", "source": filtered["id"], "table_type": table["id"],
                "fields": [{"name": name, "expression": expr} for name, expr in sorted(fields.items())]})))
        lookup = {"op": "lookup", "table": {"kind": "output", "name": output}, "keys": [access("sku")]}
        some = Q["compare"]("eq", access("stock"), access("stock", "1")) if preserve_stock else IR["YES"]
        present = {"op": "match_option", "subject": lookup, "none": IR["NO"],
                   "some": some, "result_type": IR["BOOL"]}
        # 未要求的行可以存在也可以缺席。
        body = Q["choose"](required, present, IR["YES"], IR["BOOL"])
        formulas = [("guarantee", body)]
        formulas.extend(("assume", assume) for assume in assumptions)
        contracts = [identify("contract", normal({"kind": "formula", "role": role,
                     "expression": Q["forall"](expr, name="items")})) for role, expr in formulas]
        return IR["ordered_document"]({
            "format": "axiom-ir", "ir_version": "0.2", "digest_algorithm": "sha-256",
            "semantics": {"name": "keyed-finite-table-semantics", "sha256": IR["SEMANTICS"]},
            "effects": [], "enum_types": [status], "record_types": [row], "table_types": [table],
            "nodes": nodes, "outputs": [{"name": output, "node": nodes[-1]["id"]}],
            "contracts": contracts})

    def at_most(n):
        return Q["compare"]("le", access("stock"), Q["literal"](n, count))

    def write_review(name, doc, world):
        (dest / f"stock-{name}.ir.jcs").write_bytes(canonical(doc))
        (dest / f"stock-{name}.world.jcs").write_bytes(world_bytes(doc, world))

    zero = {"items": [{"active": True, "row": {"sku": "A", "status": 1, "stock": 0}}]}
    for name, doc in [
        ("baseline", candidate(both, listed)),
        # 只改字段声明并重建引用身份。外部要求不从候选或本脚本生成。
        ("sensitive", candidate(both, listed, stock_label="sensitive")),
        ("fixed", candidate(listed, listed)),
        ("narrow", candidate(both, listed, positive)),
        # 两个独立的逐行前提仅上限不同。空表上两条 forall_rows 都为真。
        ("conflict", candidate(both, listed, positive, at_most(0))),
        ("bounded", candidate(both, listed, positive, at_most(7))),
        ("pre-fault", candidate(both, listed, Q["compare"]("gt", previous, Q["literal"](0, count)))),
        ("weak", candidate(both, both)),
        ("fixed-weak", candidate(listed, both)),
        ("renamed", candidate(listed, listed, output="published")),
    ]:
        write_review(name, doc, zero)

    # 与零库存案例分开。先只改查到键后的保证，再只改 map 的库存表达式。
    inventory = {"items": [{"active": True, "row": {"sku": sku, "status": state, "stock": n}}
                           for sku, state, n in [("A", 1, 7), ("B", 1, 0), ("C", 0, 9)]]}
    overwrite = Q["literal"](0, count)
    for name, doc in [
        ("presence", candidate(listed, listed, stock_expression=overwrite)),
        ("equality", candidate(listed, listed, stock_expression=overwrite, preserve_stock=True)),
        ("fixed", candidate(listed, listed, stock_expression=access("stock"), preserve_stock=True)),
        ("guarded", candidate(listed, both, stock_expression=overwrite, preserve_stock=True)),
        ("sensitive-presence", candidate(listed, listed, stock_label="sensitive", stock_expression=overwrite)),
        ("sensitive", candidate(listed, listed, stock_label="sensitive",
                                stock_expression=overwrite, preserve_stock=True)),
    ]:
        write_review("value-" + name, doc, inventory)

    # 两张同型表只有 reserve 有行。改变上界作用的表，检验冲突是否限于对应输入。
    for name, port in [("separate", "reserve"), ("local-conflict", "items")]:
        doc = candidate(both, listed, positive)
        reserve = identify("node", {"kind": "input", "port": "reserve",
                                    "table_type": doc["table_types"][0]["id"]})
        doc["nodes"].append(reserve)
        doc["outputs"].append({"name": "remaining", "node": reserve["id"]})
        doc["contracts"].append(identify("contract", {"kind": "formula", "role": "assume",
                                  "expression": Q["forall"](at_most(0), name=port)}))
        write_review(name, IR["ordered_document"](doc), {"items": [], "reserve": zero["items"]})


def deep_world(doc):
    # Explicit writer avoids Python recursion and intentionally does not use Rust.
    interp = Interpreter(doc, {})
    node = next(n for n in interp.nodes.values() if n["kind"] == "input")
    table = interp.tables[node["table_type"]]
    out = [b'[{"interface":"in","rows":[']
    tasks = [{"kind": "record", "record_type": table["record_type"]}]
    while tasks:
        ty = tasks.pop()
        if isinstance(ty, bytes):
            out.append(ty)
        elif ty["kind"] == "record":
            out.append(b'{"fields":[')
            tasks.append(b'],"kind":"record","record_type":' + canonical(ty["record_type"]) + b'}')
            fields = interp.records[ty["record_type"]]["fields"]
            for index, f in reversed(list(enumerate(fields))):
                tasks.extend([b'}', f["type"], b'{"name":' + canonical(f["name"]) + b',"value":'])
                if index:
                    tasks.append(b',')
        elif ty["kind"] == "bool":
            out.append(b'{"kind":"bool","value":false}')
        elif ty["kind"] == "int":
            out.append(canonical({"kind": "int", "value": ty["lower"]}))
        else:
            raise AssertionError(ty)
    out.append(b'],"table_type":' + canonical(node["table_type"]) + b'}]')
    return b''.join(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--stock-only", action="store_true", help="只生成独立库存案例的 IR 和输入世界")
    args = parser.parse_args()
    dest = args.directory
    dest.mkdir(parents=True, exist_ok=True)
    # 与下方 P4-B 历史矩阵隔离，不加入 names 或冻结语料。
    stock_review(dest)
    if args.stock_only:
        return
    names = []
    for variant in ["correct", "wrong-add", "wrong-drop-zero"]:
        name = "ax-b01-" + variant
        doc = json.loads((ROOT / f"crates/axiom-ir/tests/fixtures/v0.2/migrated/{name}.jcs").read_bytes())
        rows = [{"order_id": "a", "state": 1, "subtotal_cents": 10, "discount_cents": 10},
                {"order_id": "b", "state": 1, "subtotal_cents": 20, "discount_cents": 5},
                {"order_id": "c", "state": 0, "subtotal_cents": 8, "discount_cents": 0}]
        world = {"orders": [{"active": True, "row": r} for r in rows]}
        data = write_case(dest, name, doc, world)
        # Hand result: correct -> a:0,b:15; wrong-add -> a:20,b:25;
        # wrong-drop-zero -> b:15. Each faithful built-in coverage still holds.
        for result in data["results"]:
            detail = result.get("witness", result.get("observation"))
            if detail["kind"] == "contract-guarantee":
                assert (result["kind"] == "target-violated") == (variant != "correct")
            if detail["kind"] == "row-coverage":
                assert result["kind"] == "target-not-violated"
        names.append(name)
    # One false guarantee cannot poison a different true guarantee.
    _, doc = Q["build"]("two-guarantees", formula=IR["YES"])
    doc["contracts"].append(IR["identified"]("contract", {"kind": "formula", "role": "guarantee", "expression": IR["NO"]}))
    doc = IR["ordered_document"](doc)
    write_case(dest, "two-guarantees", doc, {"in": []})
    names.append("two-guarantees")
    # Input foreign-key-like assumption, expressed solely through declared lookup.
    lookup = {"op": "lookup", "table": {"kind": "input", "name": "in"}, "keys": [Q["literal"](1, {"kind": "int", "lower": "0", "upper": "2"})]}
    assume = {"op": "match_option", "subject": lookup, "none": IR["NO"], "some": IR["YES"], "result_type": IR["BOOL"]}
    _, doc = Q["build"]("foreign-key", assumes=[assume])
    interp = Interpreter(doc, {})
    node = next(n for n in interp.nodes.values() if n["kind"] == "input")
    row = interp.default({"kind": "record", "record_type": interp.tables[node["table_type"]]["record_type"]})
    for key in [0, 1]:
        row = {**row, "key": key}
        name = "foreign-key-" + str(key)
        write_case(dest, name, doc, {"in": [{"active": True, "row": row}]})
        names.append(name)
    # Reuse separately hand-written P4-A semantic values, retaining 100-digit Int,
    # Fixed coefficients, nested Option/Record, Enum declaration order and Unicode.
    doc = json.loads((ROOT / "contracts/solver-model-v0.1/inputs/composite.jcs").read_bytes())
    hand = json.loads((ROOT / "contracts/solver-model-v0.1/hand-cases.json").read_bytes())
    interp = Interpreter(doc, {})
    def native(ty, v):
        kind = ty["kind"]
        if kind in {"int", "fixed"}:
            return int(v)
        if kind == "enum":
            return interp.enums[ty["enum_type"]].index(v)
        if kind == "text":
            return v["text-class"] if isinstance(v, dict) else v
        if kind == "option":
            return None if v is None else {"some": native(ty["inner"], v["some"])}
        if kind == "record":
            return {f["name"]: native(f["type"], v[f["name"]]) for f in interp.records[ty["record_type"]]["fields"]}
        return v
    world = {}
    for node in interp.nodes.values():
        ty = {"kind": "record", "record_type": interp.tables[node["table_type"]]["record_type"]}
        world[node["port"]] = [{"active": True, "row": native(ty, r)} for r in hand["expected_rows"][node["port"]]]
    write_case(dest, "composite-values", doc, world)
    names.append("composite-values")
    # Deep Record reading / destruction uses the existing 5,002 type DAG.
    doc = json.loads((ROOT / "contracts/solver-model-v0.1/inputs/deep-type.jcs").read_bytes())
    (dest / "deep-record.ir.jcs").write_bytes(canonical(doc))
    (dest / "deep-record.world.jcs").write_bytes(deep_world(doc))
    # 1,500 dependent maps propagate a single range fault with a flat cause chain.
    _, doc = Q["build"]("deep-graph", updates={"x": Q["arithmetic"]("int_add", Q["literal"](2), Q["literal"](1))})
    first = next(n for n in doc["nodes"] if n["definition"]["kind"] == "map")
    predecessor = first
    fields = [{"name": f["name"], "expression": Q["access"](f["name"])} for f in next(r for r in doc["record_types"] if r["id"] == next(t for t in doc["table_types"] if t["id"] == first["definition"]["table_type"])["definition"]["record_type"])["definition"]["fields"]]
    for _ in range(1500):
        predecessor = IR["identified"]("node", {"kind": "map", "source": predecessor["id"], "table_type": first["definition"]["table_type"], "fields": fields})
        doc["nodes"].append(predecessor)
    doc["outputs"] = [{"name": "out", "node": predecessor["id"]}]
    doc = IR["ordered_document"](doc)
    (dest / "deep-graph.ir.jcs").write_bytes(canonical(doc))
    (dest / "deep-graph.world.jcs").write_bytes(world_bytes(doc, {"in": [{"active": True, "row": row}]}))
    (dest / "deep-graph.target.txt").write_text(predecessor["id"])
    # Unsupported work remains rejected even in an unselected guarantee branch.
    exists = {"op": "exists_rows", "table": {"kind": "input", "name": "in"}, "body": IR["NO"]}
    _, unsupported = Q["build"]("unsupported-dead-branch", formula={"op": "if", "condition": IR["YES"], "then": IR["YES"], "else": exists, "result_type": IR["BOOL"]})
    (dest / "unsupported.ir.jcs").write_bytes(canonical(unsupported))
    # Huge declaration never expands actual rows.
    _, doc = Q["build"]("huge-capacity", capacity=int("9" * 100))
    write_case(dest, "huge-capacity", doc, {"in": []})
    names.append("huge-capacity")
    (dest / "names.jcs").write_bytes(canonical(names))


if __name__ == "__main__":
    main()

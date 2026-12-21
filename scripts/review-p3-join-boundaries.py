"""离线核对容量 3 的连接与下游筛选，只在临时副本运行 Rust 导出。"""
import itertools
import json
import runpy
import shutil
import sys
from collections import Counter
from pathlib import Path

if not __debug__:
    raise RuntimeError("assertions must be enabled")

sys.dont_write_bytecode = True
from p3_review_workspace import ROOT, run_tests, workspace
sys.path.insert(0, str(ROOT / "scripts"))
M = runpy.run_path(str(ROOT / "scripts/check-p3-join-semantics.py"))
IR = M["IR"]
identify = IR["identified"]


def document(capacity):
    number = {"kind": "int", "lower": "0", "upper": "5"}

    def record(**types):
        return IR["record_type"]([IR["field"](k, v) for k, v in types.items()])

    def table(rec, key, n):
        return identify("table-type", {
            "record_type": rec["id"], "primary_key": [key], "capacity": str(n),
        })

    def field(i, name):
        return {"op": "field", "record": {"op": "bound", "index": str(i)}, "field": name}

    text = IR["TEXT"]
    left = record(id=text, k=text, x=number)
    right = record(rid=text, k=text, y=number)
    out = record(id=text, z=number)
    lt, rt, ot = table(left, "id", 3), table(right, "rid", 3), table(out, "id", capacity)
    a = identify("node", {"kind": "input", "port": "left", "table_type": lt["id"]})
    b = identify("node", {"kind": "input", "port": "right", "table_type": rt["id"]})
    join = identify("node", {
        "kind": "lookup_join", "left": a["id"], "right": b["id"], "table_type": ot["id"],
        "pairs": [{"left": "k", "right": "k"}],
        "fields": [
            {"name": "id", "expression": field(0, "id")},
            {"name": "z", "expression": IR["normal_expression"]({
                "op": "int_add", "values": [field(0, "x"), field(1, "y")], "result_type": number,
            })},
        ],
    })
    nodes, tables = [a, b, join], [lt, rt, ot]
    if capacity == 3:
        small = table(out, "id", 2)
        tables.append(small)
        nodes.append(identify("node", {
            "kind": "filter", "source": join["id"], "predicate": IR["YES"], "table_type": small["id"],
        }))
    return M["build_doc"]([], [left, right, out], tables, nodes,
                          [{"name": "out", "node": nodes[-1]["id"]}], [])


def export(tmp):
    test = tmp / "crates/axiom-ir/src/query/tests/join.rs"
    shutil.copyfile(Path(__file__).with_suffix(".rs"), test.with_name("boundaries.rs"))
    with test.open("a", encoding="utf-8") as f:
        f.write('\n#[path = "boundaries.rs"]\nmod boundaries;\n')
    directory = tmp / "boundary"
    directory.mkdir()
    for cap in (2, 3, 4):
        name = "valid" if cap == 3 else f"reject-{cap}"
        (directory / f"{name}.jcs").write_bytes(M["canonical"](document(cap)))
    run_tests(tmp, "--exact", "query::tests::join::boundaries::export_join_boundaries")
    return directory


def slots(mask, keys, primary, field, value):
    return [{"active": bool(mask & (1 << i)), "row": {primary: str(i), "k": k, field: value}}
            for i, k in enumerate(keys)]


def worlds():
    for a, b, keys, x, y in itertools.product(range(8), range(8), ("AAA", "AAB", "ABB", "BBB"),
                                             (0, 5), (0, 5)):
        yield {"left": slots(a, "AAB", "id", "x", x), "right": slots(b, keys, "rid", "y", y)}, True
    for side, field, value in (("left", "id", "0"), ("right", "rid", "0"),
                               ("left", "x", -1), ("right", "y", 6)):
        world = {"left": slots(7, "AAB", "id", "x", 0), "right": slots(7, "ABB", "rid", "y", 5)}
        world[side][2]["row"][field] = value
        yield world, False


def manual(world, wf, counts):
    if not wf:
        counts["invalid"] += 1
        return set(), False
    left, right = ([s["row"] for s in world[side] if s["active"]] for side in ("left", "right"))
    multiplicity = Counter(r["k"] for r in right)
    hits = [multiplicity[l["k"]] for l in left]
    for n in hits:
        counts[f"hits_{n}"] += 1
    overflow = any(n == 1 and l["k"] == r["k"] and l["x"] + r["y"] > 5
                   for l, n in zip(left, hits) for r in right)
    mismatch = any(n != 1 for n in hits)
    if overflow or mismatch:
        counts["mixed" if overflow and mismatch else "overflow" if overflow else "match_fault"] += 1
        violations = {"lookup_join.totality", "filter.totality"}
        if overflow:
            violations.add("lookup_join.numeric-range")
        return violations, False
    if len(left) == 3:
        counts["filter_capacity"] += 1
        return {"filter.totality", "filter.key-cardinality"}, True
    counts["ok"] += 1
    return set(), True


def verify(directory):
    doc = json.loads((directory / "valid.jcs").read_bytes())
    nodes = {n["id"]: n["definition"]["kind"] for n in doc["nodes"]}
    targets = M["dynamic_targets"](doc)
    stems = {t["id"].split(":")[1] for t in targets}
    assert len(targets) == len(stems) == 7
    for suffix in (".smt2", ".json"):
        assert {p.stem for p in directory.glob("*" + suffix)} == stems
    models = {}
    for target in targets:
        stem = directory / target["id"].split(":")[1]
        definition = target["definition"]
        name = nodes[definition["subject"]["id"]] + "." + definition["kind"]
        smt = M["CompactSmt"](stem.with_suffix(".smt2").read_bytes())
        symbols = json.loads(stem.with_suffix(".json").read_bytes())
        assert len(symbols) == len(smt.symbols)
        assert {s["name"]: s["sort"] for s in symbols} == smt.symbols
        models[name] = definition, smt, symbols
    assert len(models) == 7

    counts, positive = Counter(), Counter()
    for i, (world, wf) in enumerate(worlds()):
        expected, ready = manual(world, wf, counts)
        for name, (definition, smt, symbols) in models.items():
            view = M["JoinInterpreter"](doc, world)
            assert view.wf() is wf
            oracle = view.target_violated(definition)
            if wf:
                assert view.ready[definition["subject"]["id"]] is ready, (i, name)
            result = smt.evaluate(view.assignment(symbols))
            assert result is oracle and result is (name in expected), (i, name, result, oracle, expected)
            positive[name] += result
            counts["comparisons"] += 1
    assert dict(counts) == {
        "ok": 284, "comparisons": 1028 * 7, "hits_0": 720, "hits_1": 528,
        "hits_2": 240, "hits_3": 48, "match_fault": 630, "overflow": 56,
        "mixed": 42, "filter_capacity": 12, "invalid": 4,
    }, counts
    assert dict(positive) == {
        "lookup_join.row-coverage": 0, "filter.row-coverage": 0, "filter.totality": 740,
        "lookup_join.totality": 728, "filter.key-cardinality": 12,
        "lookup_join.numeric-range": 98, "lookup_join.key-cardinality": 0,
    }, positive
    print(dict(counts))
    print(dict(positive))


if __name__ == "__main__":
    with workspace() as tmp:
        verify(export(tmp))

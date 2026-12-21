"""AX-B04 既有 map/filter v0.5 单世界保证。P2 全集保留独立的非干扰义务。"""
import json
from pathlib import Path
import re
import shutil
import sys

if not __debug__:
    raise RuntimeError("assertions must be enabled")

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from ax_b02_sources import P2, SEM, USAGE, canonical, check_origins, record
from p3_review_workspace import ROOT, run_tests, workspace

VARIANTS = ("correct", "wrong-sensitive-filter", "wrong-sensitive-priority")
CASES = tuple((cap, variant) for cap in (2, 3, 100) for variant in VARIANTS)
FIXTURES = Path("crates/axiom-ir/tests/fixtures/v0.2/migrated")


def rescale(variant, cap: int):
    """只重建已知三案，依次更新表、来源、节点身份和命名输出。"""
    return _rescale(ROOT, variant, cap)


def _rescale(root, variant, cap):
    if type(cap) is not int or (cap, variant) not in CASES:
        raise ValueError((variant, cap))
    original = (root / FIXTURES / f"ax-b04-{variant}.jcs").read_bytes()
    doc = json.loads(original)
    identify = SEM["IR"]["identified"]
    tables = {t["id"]: identify("table-type", {**t["definition"], "capacity": str(cap)})
              for t in doc["table_types"]}
    assert len(tables) == 2
    nodes = {}
    order = {"input": 0, "filter": 1, "map": 2}
    for old in sorted(doc["nodes"], key=lambda n: order[n["definition"]["kind"]]):
        node = old["definition"].copy()
        node["table_type"] = tables[node["table_type"]]["id"]
        if node["kind"] != "input":
            node["source"] = nodes[node["source"]]["id"]
        nodes[old["id"]] = identify("node", node)
    outputs = [{"name": o["name"], "node": nodes[o["node"]]["id"]} for o in doc["outputs"]]
    rebuilt = SEM["IR"]["ordered_document"]({
        **doc, "table_types": list(tables.values()), "nodes": list(nodes.values()), "outputs": outputs,
    })
    assert rebuilt["contracts"] == doc["contracts"]
    if cap == 100:
        assert canonical(rebuilt) == original
    return rebuilt


def export(tmp):
    for cap, variant in CASES:
        case = tmp / "sources" / str(cap) / variant
        case.mkdir(parents=True)
        (case / "ir.jcs").write_bytes(canonical(_rescale(tmp, variant, cap)))
    query = tmp / "crates/axiom-ir/src/query"
    shutil.copyfile(Path(__file__).with_name("review-b04-sources.rs"), query / "tests/b04_sources.rs")
    with (query / "tests.rs").open("a", encoding="utf-8") as f:
        f.write("\nmod b04_sources;\n")
    run_tests(tmp, "--exact", "query::tests::b04_sources::export_b04_guarantees")
    return tmp / "sources"


def validate_case(directory, cap, variant):
    doc = rescale(variant, cap)
    ir = (directory / "ir.jcs").read_bytes()
    assert ir == canonical(doc)
    doc_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    definitions = P2["proposed_definitions"](doc, doc_id)
    assert len(definitions) == (13 if variant == "wrong-sensitive-filter" else 10)
    target, = (ob for ob in definitions if ob["definition"]["kind"] == "contract-guarantee")
    pair, = (ob for ob in definitions if ob["definition"]["kind"] == "noninterference")
    assert target["id"] != pair["id"]
    p2 = (directory / "p2.jcs").read_bytes()
    assert p2 == canonical(P2["obligation_set"]({
        "ir": doc, "ir_artifact": P2["raw_digest"](ir),
        "ir_document_digest": doc_id, "definitions": definitions,
    }))
    query = (directory / "query.smt2").read_bytes()
    symbols = json.loads((directory / "symbols.json").read_bytes())
    oid, p2_digest, query_digest, *counts = (directory / "binding.tsv").read_text().strip().split("\t")
    assert oid == target["id"] and p2_digest == P2["raw_digest"](p2)
    assert query_digest == P2["raw_digest"](query)
    usage = dict(zip(USAGE, map(int, counts), strict=True))
    assert all(v > 0 for v in usage.values())
    assert usage["input_slots"] == cap and usage["output_bytes"] == len(query)
    assert len(symbols) == len({s["name"] for s in symbols}) == 6 * cap + (1 if variant == "correct" else 2)
    assert [(s["name"], s["sort"]) for s in symbols] == re.findall(
        r"^\(declare-const (s\d+) (Bool|Int|Text)\)$", query.decode("ascii"), re.M)
    for symbol in symbols:
        origin = symbol["origin"]
        assert origin["kind"] in ("text", "input")
        if origin["kind"] == "text":
            origin["kind"] = "text-literal"

    name = f"ax-b04-{variant}"
    row = None
    if cap == 100:
        assert p2 == (ROOT / f"contracts/ir-derived-obligations-v0.2/sets/{name}.jcs").read_bytes()
        row = record("p3-capacity", candidate=name, kind="ContractGuarantee")
        assert (oid, query_digest) == (row["obligation"], row["digest"])
        assert len(query) == int(row["bytes"]) and len(symbols) == int(row["symbols"])
        for key in ("slot_comparisons", "smt_nodes", "normalized_nodes"):
            assert usage[key] == int(row["normalized" if key == "normalized_nodes" else key])
    check_origins(cap, name, doc, symbols, row)
    return dict(ir=ir, p2=p2, p2_digest=p2_digest, target=target, symbols=symbols,
                query=query, usage=usage)


def load_sources(directory):
    base = Path(directory)
    return {(c, v): validate_case(base / str(c) / v, c, v) for c, v in CASES}


def sources():
    """返回 {(capacity, variant): {ir, p2, p2_digest, target, query, symbols, usage}}。"""
    with workspace() as tmp:
        return load_sources(export(tmp))


if __name__ == "__main__":
    for key, case in sources().items():
        print(*key, case["target"]["id"], len(case["query"]), len(case["symbols"]))

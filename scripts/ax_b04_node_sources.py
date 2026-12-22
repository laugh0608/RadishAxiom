"""AX-B04 map / filter 的单世界总性原件。按节点和 P2 义务绑定，不按查询正文去重。"""
import json
import re

from ax_b02_sources import P2, USAGE, canonical, record
from ax_b04_sources import CASES as INPUTS, export, load_sources, rescale
from p3_review_workspace import run_tests

CASES = tuple((n, variant, stage) for n in (2, 3, 100) for variant, stage in (
    ("correct", "map"),
    ("wrong-sensitive-filter", "filter"),
    ("wrong-sensitive-filter", "map"),
    ("wrong-sensitive-priority", "map"),
))


def _targets(doc, definitions, variant):
    """按 IR 节点 ID 选出各自的 totality，不能用义务数组次序区分同一候选的两项目标。"""
    count = 2 if variant == "wrong-sensitive-filter" else 1
    assert len(definitions) == (13 if count == 2 else 10)
    pair, = (o for o in definitions if o["definition"]["kind"] == "noninterference")
    nodes = {node["id"]: node["definition"]["kind"] for node in doc["nodes"]}
    targets = {}
    for ob in definitions:
        if ob["definition"]["kind"] != "totality":
            continue
        subject = ob["definition"]["subject"]
        assert subject["kind"] == "node" and ob["id"] != pair["id"]
        stage = nodes[subject["id"]]
        assert stage in ("map", "filter") and stage not in targets
        targets[stage] = ob
    assert len(targets) == count and "map" in targets
    return targets


def check_source(source, n, variant, stage):
    if type(n) is not int or (n, variant) not in INPUTS:
        raise ValueError("ir")
    doc = rescale(variant, n)
    if source.get("ir") != canonical(doc):
        raise ValueError("ir")
    doc_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    definitions = P2["proposed_definitions"](doc, doc_id)
    p2 = canonical(P2["obligation_set"]({
        "ir": doc, "ir_artifact": P2["raw_digest"](source["ir"]),
        "ir_document_digest": doc_id, "definitions": definitions,
    }))
    if source.get("p2") != p2 or source.get("p2_digest") != P2["raw_digest"](p2):
        raise ValueError("p2")
    targets = _targets(doc, definitions, variant)
    if stage not in targets or source.get("target") != targets[stage]:
        raise ValueError("target")
    return doc


def _load(directory, reference, target, n, variant, stage):
    # 同一候选共用经保证组核验的 IR、完整 P2 和自由标量布局。查询和用量取自目标目录。
    slot = directory / target["id"].removeprefix("sha256:")
    p2 = (slot / "p2.jcs").read_bytes()
    assert p2 == reference["p2"]
    assert (slot / "symbols.json").read_bytes() == (directory / "symbols.json").read_bytes()
    symbols = reference["symbols"]
    query = (slot / "query.smt2").read_bytes()
    oid, p2_digest, sha, *counts = (slot / "binding.tsv").read_text().strip().split("\t")
    assert oid == target["id"] != reference["target"]["id"]
    assert sha == P2["raw_digest"](query)
    usage = dict(zip(USAGE, map(int, counts), strict=True))
    assert all(v > 0 for v in usage.values())
    assert usage["input_slots"] == n and usage["output_bytes"] == len(query)
    assert [(s["name"], s["sort"]) for s in symbols] == re.findall(
        r"^\(declare-const (s\d+) (Bool|Int|Text)\)$", query.decode("ascii"), re.M)
    if n == 100:
        row = record("p3-capacity", candidate=f"ax-b04-{variant}", kind="Totality", obligation=oid)
        assert sha == row["digest"] and len(query) == int(row["bytes"])
        assert len(symbols) == int(row["symbols"])
        for key in ("slot_comparisons", "smt_nodes", "normalized_nodes"):
            assert usage[key] == int(row["normalized" if key == "normalized_nodes" else key])
    source = dict(ir=reference["ir"], p2=p2, p2_digest=p2_digest, target=target,
                  symbols=symbols, query=query, usage=usage)
    check_source(source, n, variant, stage)
    return source


def sources(tmp):
    """在新副本中分别运行保证与总性导出，共 9 份输入、12 份总性查询。"""
    base = export(tmp)
    references = load_sources(base)
    run_tests(tmp, "--exact", "query::tests::b04_sources::export_b04_totality")
    targets = {}
    for (n, v), ref in references.items():
        directory = base / str(n) / v
        group = _targets(json.loads(ref["ir"]), json.loads(ref["p2"])["obligations"], v)
        assert {p.name for p in directory.iterdir() if p.is_dir()} == {
            ob["id"].removeprefix("sha256:") for ob in group.values()}
        for stage, ob in group.items():
            targets[n, v, stage] = ob
    assert targets.keys() == set(CASES)
    return {(n, v, stage): _load(base / str(n) / v, references[n, v], targets[n, v, stage],
                                 n, v, stage) for n, v, stage in CASES}

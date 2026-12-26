"""AX-B02 保证或总性目标的原始材料。每次 sources() 都在新临时副本中运行旧 P3。"""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import runpy
import shutil
import sys
import tempfile

if not __debug__:
    raise RuntimeError("assertions must be enabled")

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from p3_review_workspace import ROOT, run_tests, workspace

VARIANTS = ("correct", "wrong-constant-tier", "wrong-region-join")
CASES = tuple((cap, variant) for cap in (2, 3, 100) for variant in VARIANTS)
TARGETS = {"contract-guarantee": ("export_b02_guarantees", "ContractGuarantee"),
           "totality": ("export_b02_totality", "Totality")}
SEM = runpy.run_path(str(ROOT / "scripts/check-p3-join-semantics.py"))
P2 = SEM["P2"]
MODEL = runpy.run_path(str(ROOT / "scripts/check-p4a-model-world.py"))
PAIRING = runpy.run_path(str(ROOT / "scripts/review-p4-uf-pairing.py"))
canonical = SEM["canonical"]
USAGE = ("input_slots", "value_cells", "expression_instances", "slot_comparisons", "smt_nodes",
         "output_bytes", "normalized_nodes", "normalized_edges", "scratch_cells", "work_steps",
         "temporary_bytes", "integer_digits", "dag_depth")


def export(tmp, kind="contract-guarantee"):
    test, _ = TARGETS[kind]
    ir = runpy.run_path(str(tmp / "scripts/check-p3-join-semantics.py"))
    for cap, variant in CASES:
        case = tmp / "sources" / str(cap) / variant
        case.mkdir(parents=True)
        (case / "ir.jcs").write_bytes(canonical(ir["rescale_ax_b02"](variant, str(cap))))
    query = tmp / "crates/axiom-ir/src/query"
    shutil.copyfile(Path(__file__).with_name("review-b02-sources.rs"), query / "tests/b02_sources.rs")
    with (query / "tests.rs").open("a", encoding="utf-8") as f:
        f.write("\nmod b02_sources;\n")
    run_tests(tmp, "--exact", f"query::tests::b02_sources::{test}")
    return tmp / "sources"


def record(suffix, **filters):
    path = ROOT / f"docs/records/2026-12-21-{suffix}.tsv"
    with path.open(encoding="utf-8") as f:
        row, = (r for r in csv.DictReader(f, delimiter="\t")
                if all(r[key] == value for key, value in filters.items()))
    return row


def digest(data):
    return hashlib.sha256(data).hexdigest()


def validate_case(directory, cap, variant, kind="contract-guarantee"):
    _, rust_kind = TARGETS[kind]
    name = f"ax-b02-{variant}"
    ir = (directory / "ir.jcs").read_bytes()
    doc = SEM["rescale_ax_b02"](variant, str(cap))
    assert ir == canonical(doc)
    doc_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    definitions = P2["proposed_definitions"](doc, doc_id)
    assert len(definitions) == 8
    target, = (d for d in definitions if d["definition"]["kind"] == kind)
    p2 = (directory / "p2.jcs").read_bytes()
    assert p2 == canonical(P2["obligation_set"]({
        "ir": doc, "ir_artifact": P2["raw_digest"](ir),
        "ir_document_digest": doc_id, "definitions": definitions,
    }))
    query = (directory / "query.smt2").read_bytes()
    original = (directory / "symbols.json").read_bytes()
    symbols = json.loads(original)
    oid, p2_digest, query_digest, *counts = (directory / "binding.tsv").read_text().strip().split("\t")
    assert oid == target["id"] and p2_digest == P2["raw_digest"](p2)
    assert query_digest == P2["raw_digest"](query)
    usage = dict(zip(USAGE, map(int, counts), strict=True))
    assert all(v > 0 for v in usage.values())
    assert usage["input_slots"] == 2 * cap and usage["output_bytes"] == len(query)
    assert len(symbols) == len({s["name"] for s in symbols}) == 8 * cap + 1
    assert [(s["name"], s["sort"]) for s in symbols] == re.findall(
        r"^\(declare-const (s\d+) (Bool|Int|Text)\)$", query.decode("ascii"), re.M)
    if cap == 100:
        assert ir == (ROOT / f"crates/axiom-ir/tests/fixtures/v0.2/migrated/{name}.jcs").read_bytes()
        assert p2 == (ROOT / f"contracts/ir-derived-obligations-v0.2/sets/{name}.jcs").read_bytes()
        row = record("p3-capacity", candidate=name, kind=rust_kind)
        assert (oid, query_digest) == (row["obligation"], row["digest"])
        assert len(query) == int(row["bytes"]) and len(symbols) == int(row["symbols"])
        for key in ("slot_comparisons", "smt_nodes", "normalized_nodes"):
            assert usage[key] == int(row["normalized" if key == "normalized_nodes" else key])
    else:
        group = f"{name}-cap{cap}"
        row = record("p3-join-assignments" if cap == 2 else "p3-join-cap3",
                     group=group, kind=kind)
        assert oid == row["target"] and digest(original) == row["symbols_sha256"]
        if cap == 2:
            sample = record("join-sample", 有限输入组=group, 目标类型=kind)
            assert sample["义务 ID"] == oid and int(sample["查询字节"]) == len(query)
            assert sample["查询 SHA-256"] == digest(query)
        else:
            assert row["query_sha256"] == digest(query)
    # 先核对 Rust 测试的原符号字节，再转换成 P4 标量读取器的 origin.kind。
    for s in symbols:
        assert s["origin"]["kind"] in ("text", "input")
        if s["origin"]["kind"] == "text":
            s["origin"]["kind"] = "text-literal"
    # P4 配对记录只覆盖保证。这里只借同候选的冻结输入核对标量布局，
    # 总性目标和旧查询的身份仍须分开通过上面的 P2 及 P3 对照。
    origin_row = row
    if cap == 100 and kind == "totality":
        origin_row = record("p3-capacity", candidate=name, kind="ContractGuarantee")
        guarantee, = (d for d in definitions if d["definition"]["kind"] == "contract-guarantee")
        assert origin_row["obligation"] == guarantee["id"] != oid
    check_origins(cap, name, doc, symbols, origin_row)
    return dict(ir=ir, p2=p2, p2_digest=p2_digest, target=target, symbols=symbols,
                query=query, usage=usage)


def check_origins(cap, name, doc, symbols, row):
    tables = {n["definition"]["port"]: n["id"] for n in doc["nodes"]
              if n["definition"]["kind"] == "input"}
    ordered = {}
    for s in symbols:
        origin = s["origin"]
        if origin["kind"] == "text-literal":
            index = (0, origin["value"])
        else:
            assert origin["kind"] == "input"
            part = origin["component"]
            index = (1, tables[origin["interface"]], int(origin["slot"]), -1 if part == "active" else int(part))
        assert index not in ordered
        ordered[index] = f"(declare-const {s['name']} {s['sort']})\n"
    expected, _, layout = MODEL["reconstruct"](doc, "".join(ordered[i] for i in sorted(ordered)).encode())
    assert expected == symbols and all(t["capacity"] == str(cap) for t in layout)
    if cap == 100:
        # 原容量表只存符号数量。另用先前标量对照的输入摘要核对名称、origin 和布局。
        free = tuple(PAIRING["Signature"](s["name"], "free", json.dumps(s["origin"], sort_keys=True), s["sort"])
                     for s in symbols)
        with tempfile.TemporaryDirectory(prefix="b02-origins-") as work:
            for filename, data in (("ir.jcs", doc), ("symbols.json", symbols), ("layout.json", layout)):
                (Path(work) / filename).write_bytes(canonical(data))
            actual = PAIRING["review_id"](Path(work), row, free + PAIRING["projections"](name))
        pin = record("p4-uf-pairing", candidate=name, cases="0")
        assert actual == pin["review_input_sha256"]


def load_sources(directory, kind="contract-guarantee"):
    """校验显式诊断副本，复用原件不替代 Rust 重跑。"""
    base = Path(directory)
    return {(c, v): validate_case(base / str(c) / v, c, v, kind) for c, v in CASES}


def sources(kind="contract-guarantee"):
    """返回 {(capacity, variant): {ir, p2, p2_digest, target, query, symbols, usage}}。"""
    with workspace() as tmp:
        return load_sources(export(tmp, kind), kind)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kind", choices=TARGETS, default="contract-guarantee")
    parser.add_argument("--export", type=Path, help="将诊断原件保存在一个新目录中")
    args = parser.parse_args()
    out = args.export
    if out is not None and (out.exists() or out.is_symlink() or not out.parent.is_dir()):
        parser.error("--export must name a new directory under an existing parent")
    with workspace() as tmp:
        directory = export(tmp, args.kind)
        for key, case in load_sources(directory, args.kind).items():
            print(*key, case["target"]["id"], len(case["query"]), len(case["symbols"]))
        if out is not None:
            shutil.copytree(directory, out)

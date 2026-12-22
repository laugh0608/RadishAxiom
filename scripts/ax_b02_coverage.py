"""AX-B02 双向行覆盖隔离试验。参考选择直接取左表，实际键从连接投影读取。"""
from dataclasses import asdict
import json
import re

from ax_b02_cardinality import output_spec
from ax_b02_encode import LIMITS, Writer, bind_view, input_rows, probe, product
from ax_b02_sources import (CASES, P2, PAIRING, SEM, USAGE, canonical, digest, export, load_sources,
                            record, run_tests, workspace)

KIND = "row-coverage"


def check_source(src, n, variant):
    if (n, variant) not in CASES:
        raise ValueError("case")
    doc = SEM["rescale_ax_b02"](variant, str(n))
    if canonical(doc) != src["ir"]:
        raise ValueError("ir")
    doc_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    definitions = P2["proposed_definitions"](doc, doc_id)
    assert len(definitions) == 8
    p2 = canonical(P2["obligation_set"]({
        "ir": doc, "ir_artifact": P2["raw_digest"](src["ir"]),
        "ir_document_digest": doc_id, "definitions": definitions,
    }))
    if p2 != src["p2"] or P2["raw_digest"](p2) != src["p2_digest"]:
        raise ValueError("p2")
    target, = (o for o in definitions if o["definition"]["kind"] == KIND)
    if target != src["target"]:
        raise ValueError("target")
    return doc


def load_case(directory, n, variant, reference, original_symbols):
    # 两次 Rust 导出共享 IR、P2 全集和自由标量。目标、正文和用量全部取自覆盖查询。
    ir = (directory / "ir.jcs").read_bytes()
    p2 = (directory / "p2.jcs").read_bytes()
    assert ir == reference["ir"] and p2 == reference["p2"]
    assert (directory / "symbols.json").read_bytes() == original_symbols
    symbols = reference["symbols"]
    target, = (o for o in json.loads(p2)["obligations"] if o["definition"]["kind"] == KIND)
    oid, p2_digest, sha, *counts = (directory / "binding.tsv").read_text().strip().split("\t")
    query = (directory / "query.smt2").read_bytes()
    assert oid == target["id"] != reference["target"]["id"]
    assert sha == P2["raw_digest"](query)
    usage = dict(zip(USAGE, map(int, counts), strict=True))
    assert all(v > 0 for v in usage.values())
    assert usage["input_slots"] == 2 * n and usage["output_bytes"] == len(query)
    assert [(s["name"], s["sort"]) for s in symbols] == re.findall(
        r"^\(declare-const (s\d+) (Bool|Int|Text)\)$", query.decode("ascii"), re.M)
    name = f"ax-b02-{variant}"
    if n == 100:
        row = record("p3-capacity", candidate=name, kind="RowCoverage")
        assert (oid, sha) == (row["obligation"], row["digest"])
        assert len(query) == int(row["bytes"]) and len(symbols) == int(row["symbols"])
        for key in ("slot_comparisons", "smt_nodes", "normalized_nodes"):
            assert usage[key] == int(row["normalized" if key == "normalized_nodes" else key])
    else:
        group = f"{name}-cap{n}"
        row = record("p3-join-assignments" if n == 2 else "p3-join-cap3", group=group, kind=KIND)
        assert oid == row["target"] and digest(original_symbols) == row["symbols_sha256"]
        if n == 2:
            sample = record("join-sample", 有限输入组=group, 目标类型=KIND)
            assert sample["义务 ID"] == oid and int(sample["查询字节"]) == len(query)
            assert sample["查询 SHA-256"] == digest(query)
        else:
            assert row["query_sha256"] == digest(query)
    src = dict(ir=ir, p2=p2, target=target, p2_digest=p2_digest, symbols=symbols, query=query, usage=usage)
    check_source(src, n, variant)
    return src


def sources():
    """复用原总性组对输入布局的核验。只在临时副本中增加 RowCoverage 的单目标测试。"""
    with workspace() as tmp:
        base = export(tmp, "totality")
        references = load_sources(base, "totality")
        paths = {(n, v): base / str(n) / v for n, v in CASES}
        originals = {k: (p / "symbols.json").read_bytes() for k, p in paths.items()}
        module = tmp / "crates/axiom-ir/src/query/tests/b02_sources.rs"
        with module.open("a", encoding="utf-8") as f:
            f.write("\n#[test]\nfn export_b02_coverage() { export_b02(ObligationKind::RowCoverage); }\n")
        run_tests(tmp, "--exact", "query::tests::b02_sources::export_b02_coverage")
        return {k: load_case(path, *k, references[k], originals[k]) for k, path in paths.items()}


def encode(source, n, variant, limits=LIMITS):
    doc = check_source(source, n, variant)
    # 固定三案都只含全定义字段，键投影为 bound(0).order_id。不能套用到任意节点。
    pair, _ = output_spec(doc, source["target"], n)
    join, = (node["definition"] for node in doc["nodes"] if node["definition"]["kind"] == "lookup_join")
    key, = (field["expression"] for field in join["fields"] if field["name"] == "order_id")
    w = Writer(limits)
    w.charge("slots", product(2, n))
    w.charge("symbols", 8 * n + 1)
    w.charge("functions", 18)
    w.charge("pins", product(8, n))
    w.charge("endpoints", product(4, n))
    w.charge("probes", product(4, n))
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
    lookup = view("join.customers." + pair["right"])
    pre = view("pre.customers.customer_id")
    reference = view("selected.orders.order_id")
    output = view("post.order_tiers.order_id")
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
    bind_view(w, lookup, customers, pair["right"])
    bind_view(w, pre, customers, "customer_id")
    bind_view(w, reference, orders, primary["orders"])

    # 每个输出槽都是已绑定的派生项。参考选择不读取这些项，按键跨表查找时不看行号。
    derived = [dict(active=w.define("Bool", left["active"]),
                    order_id=w.define("Text", left[key["field"]])) for left in orders]
    bind_view(w, output, derived, "order_id")
    success, assumptions, forward, backward = [], [], [], []
    for left, actual in zip(orders, derived, strict=True):
        match, _ = probe(w, lookup, left[pair["left"]], n, join=True)
        hit, _ = probe(w, pre, left["customer_id"], n)
        in_output, _ = probe(w, output, left[primary["orders"]], n, join=True)
        in_reference, _ = probe(w, reference, actual["order_id"], n, join=True)
        success.append(("=>", left["active"], match))
        assumptions.append(("=>", left["active"], hit))
        forward.append(("=>", left["active"], in_output))
        backward.append(("=>", actual["active"], in_reference))
    ready = w.define("Bool", ("and", *success))
    covers = w.define("Bool", ("and", *forward))
    reflects = w.define("Bool", ("and", *backward))
    violation = ("and", ready, ("not", ("and", covers, reflects)))
    w.require(("and", ("and", *wf), ("and", *assumptions), violation))
    w.put("(check-sat)\n")
    return bytes(w.output), w.used, inventory, w.derived

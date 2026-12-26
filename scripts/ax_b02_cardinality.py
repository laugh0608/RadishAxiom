"""AX-B02 的 key-cardinality 离线试验。只处理三份固定 IR 及其容量对照。"""
from dataclasses import asdict
import json
from pathlib import Path
import re
import shutil

from ax_b02_encode import LIMITS, Writer, aggregate, bind_view, input_rows, probe, product
from ax_b02_sources import (CASES, P2, PAIRING, ROOT, SEM, USAGE, canonical, check_origins,
                            digest, record, run_tests, workspace)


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
    target, = (o for o in definitions if o["definition"]["kind"] == "key-cardinality")
    if target != src["target"]:
        raise ValueError("target")
    return doc


def load_case(directory, n, variant):
    name = f"ax-b02-{variant}"
    ir = (directory / "ir.jcs").read_bytes()
    p2 = (directory / "p2.jcs").read_bytes()
    target, = (o for o in json.loads(p2)["obligations"] if o["definition"]["kind"] == "key-cardinality")
    oid, p2_digest, sha, *counts = (directory / "binding.tsv").read_text().strip().split("\t")
    src = dict(ir=ir, p2=p2, target=target, p2_digest=p2_digest)
    doc = check_source(src, n, variant)
    query = (directory / "query.smt2").read_bytes()
    original = (directory / "symbols.json").read_bytes()
    symbols = json.loads(original)
    assert oid == target["id"] and sha == P2["raw_digest"](query)
    usage = dict(zip(USAGE, map(int, counts), strict=True))
    assert all(v > 0 for v in usage.values())
    assert usage["input_slots"] == 2 * n and usage["output_bytes"] == len(query)
    assert len(symbols) == len({s["name"] for s in symbols}) == 8 * n + 1
    assert [(s["name"], s["sort"]) for s in symbols] == re.findall(
        r"^\(declare-const (s\d+) (Bool|Int|Text)\)$", query.decode("ascii"), re.M)
    if n == 100:
        assert ir == (ROOT / f"crates/axiom-ir/tests/fixtures/v0.2/migrated/{name}.jcs").read_bytes()
        assert p2 == (ROOT / f"contracts/ir-derived-obligations-v0.2/sets/{name}.jcs").read_bytes()
        row = record("p3-capacity", candidate=name, kind="KeyCardinality")
        assert (oid, sha) == (row["obligation"], row["digest"])
        assert len(query) == int(row["bytes"]) and len(symbols) == int(row["symbols"])
        for key in ("slot_comparisons", "smt_nodes", "normalized_nodes"):
            assert usage[key] == int(row["normalized" if key == "normalized_nodes" else key])
        # 只有保证组有冻结的 P4 标量布局。它仅用于核对同一输入，不能替代上面的目标。
        origin = record("p3-capacity", candidate=name, kind="ContractGuarantee")
        guarantee, = (o for o in json.loads(p2)["obligations"] if o["definition"]["kind"] == "contract-guarantee")
        assert origin["obligation"] == guarantee["id"] != oid
    else:
        group = f"{name}-cap{n}"
        origin = record("p3-join-assignments" if n == 2 else "p3-join-cap3",
                        group=group, kind="key-cardinality")
        assert oid == origin["target"] and digest(original) == origin["symbols_sha256"]
        if n == 2:
            sample = record("join-sample", 有限输入组=group, 目标类型="key-cardinality")
            assert sample["义务 ID"] == oid and int(sample["查询字节"]) == len(query)
            assert sample["查询 SHA-256"] == digest(query)
        else:
            assert origin["query_sha256"] == digest(query)
    for s in symbols:
        assert s["origin"]["kind"] in ("text", "input")
        if s["origin"]["kind"] == "text":
            s["origin"]["kind"] = "text-literal"
    check_origins(n, name, doc, symbols, origin)
    return dict(src, symbols=symbols, query=query, usage=usage)


def sources():
    """仅在新临时副本中为冻结的原查询导出器添加单目标入口。"""
    with workspace() as tmp:
        for n, v in CASES:
            case = tmp / "sources" / str(n) / v
            case.mkdir(parents=True)
            (case / "ir.jcs").write_bytes(canonical(SEM["rescale_ax_b02"](v, str(n))))
        query = tmp / "crates/axiom-ir/src/query"
        module = query / "tests/b02_sources.rs"
        shutil.copyfile(Path(__file__).with_name("review-b02-sources.rs"), module)
        with module.open("a", encoding="utf-8") as f:
            f.write("\n#[test]\nfn export_b02_cardinality() { export_b02(ObligationKind::KeyCardinality); }\n")
        with (query / "tests.rs").open("a", encoding="utf-8") as f:
            f.write("\nmod b02_sources;\n")
        run_tests(tmp, "--exact", "query::tests::b02_sources::export_b02_cardinality")
        return {(n, v): load_case(tmp / "sources" / str(n) / v, n, v) for n, v in CASES}


def output_spec(doc, target, n):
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
    table, = (t["definition"] for t in doc["table_types"] if t["id"] == join["table_type"])
    assert table["primary_key"] == ["order_id"]
    key, = (f["expression"] for f in join["fields"] if f["name"] == "order_id")
    assert key == {"op": "field", "field": "order_id", "record": {"op": "bound", "index": "0"}}
    return pair, table["capacity"]


def encode(source, n, variant, limits=LIMITS):
    doc = check_source(source, n, variant)
    pair, capacity = output_spec(doc, source["target"], n)
    w = Writer(limits)
    w.charge("slots", product(2, n))
    w.charge("symbols", 8 * n + 1)
    w.charge("functions", 14)
    w.charge("pins", product(6, n))
    w.charge("endpoints", product(3, n))
    w.charge("probes", product(3, n))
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
    bind_view(w, join, customers, pair["right"])
    bind_view(w, pre, customers, "customer_id")
    # 输出视图保留所有原槽。不得用正向逆映射预先排除待检的键冲突。
    bind_view(w, output, orders, "order_id")
    success, assumptions, keys = [], [], []
    for order in orders:
        one, _ = probe(w, join, order[pair["left"]], n, join=True)
        hit, _ = probe(w, pre, order["customer_id"], n)
        single, _ = probe(w, output, order["order_id"], n, join=True)
        keys.append(("=>", order["active"], single))
        success.append(("=>", order["active"], one))
        assumptions.append(("=>", order["active"], hit))
    ready = w.define("Bool", ("and", *success))
    unique = w.define("Bool", ("and", *keys))
    count = aggregate("+", [("ite", row["active"], "1", "0") for row in orders])
    within = w.define("Bool", ("<=", count, capacity))
    violation = ("and", ready, ("or", ("not", unique), ("not", within)))
    w.require(("and", ("and", *wf), ("and", *assumptions), violation))
    w.put("(check-sat)\n")
    return bytes(w.output), w.used, inventory, w.derived

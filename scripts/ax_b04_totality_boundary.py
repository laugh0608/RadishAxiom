"""独立的合成边界。三槽输入经容量一的 filter 再 map，两个节点共用过滤后的行数。"""
from itertools import product

from ax_b02_sources import P2, SEM, canonical, digest, run_tests
from ax_b04_compare import CompactSmt, _indices, _slot, evaluate, totality_results
from ax_b04_sources import rescale
from ax_b04_witness import FILTER


def boundary_document():
    doc = rescale(FILTER, 3)
    nodes = {e["definition"]["kind"]: e for e in doc["nodes"]}
    tables = {e["id"]: e for e in doc["table_types"]}
    original = tables[nodes["input"]["definition"]["table_type"]]
    identify = SEM["IR"]["identified"]
    new_tables, new_nodes = [original], [nodes["input"]]
    for stage in ("filter", "map"):
        old = nodes[stage]["definition"]
        ty = tables[old["table_type"]]["definition"]
        table = identify("table-type", ty | dict(capacity="1"))
        new_tables.append(table)
        new_nodes.append(identify("node", old | dict(source=new_nodes[-1]["id"], table_type=table["id"])))
    return SEM["IR"]["ordered_document"](doc | dict(
        table_types=new_tables, nodes=new_nodes, outputs=[dict(name="export", node=new_nodes[-1]["id"])]))


def export_boundary(tmp):
    """在与原查询相同的临时模块中调用 Rust 读取和编解码。保留单独的 IR 和 P2 身份。"""
    doc = boundary_document()
    directory = tmp / "filter-boundary"
    directory.mkdir()
    ir = canonical(doc)
    (directory / "ir.jcs").write_bytes(ir)
    module = tmp / "crates/axiom-ir/src/query/tests/b04_sources.rs"
    with module.open("a", encoding="utf-8") as f:
        f.write('\n#[test]\nfn export_boundary() { export_totalities(&root().join("filter-boundary")); }\n')
    run_tests(tmp, "--exact", "query::tests::b04_sources::export_boundary")
    identity = P2["identity"]("axiom-ir-v0.2:document", doc)
    definitions = P2["proposed_definitions"](doc, identity)
    p2 = canonical(P2["obligation_set"]({
        "ir": doc, "ir_artifact": P2["raw_digest"](ir),
        "ir_document_digest": identity, "definitions": definitions,
    }))
    assert len(definitions) == 13
    selected = {}
    for stage in ("filter", "map"):
        node, = (e["id"] for e in doc["nodes"] if e["definition"]["kind"] == stage)
        target, = (o for o in definitions if o["definition"]["kind"] == "totality"
                   and o["definition"]["subject"]["id"] == node)
        path = directory / target["id"].removeprefix("sha256:")
        assert (path / "p2.jcs").read_bytes() == p2
        raw = (path / "query.smt2").read_bytes()
        oid, p2_digest, query_digest, *_ = (path / "binding.tsv").read_text().split("\t")
        assert (oid, p2_digest, query_digest) == (target["id"], P2["raw_digest"](p2), P2["raw_digest"](raw))
        assert (path / "symbols.json").read_bytes() == (tmp / "sources" / "3" / FILTER / "symbols.json").read_bytes()
        selected[stage] = target, raw
    return doc, selected


def check_boundary(tmp, bindings, projections):
    doc, queries = export_boundary(tmp)
    targets = [target for target, _ in queries.values()]
    # 以相同的 18 个输入位逐一比较；每个未活动槽的 32 种原像仍各自计数。
    masks = [bytearray(1 << 15) for _ in targets]
    for codes in product((0, *range(1, 64, 2)), repeat=3):
        hits = totality_results(doc, {"tickets": [_slot(c) for c in codes]}, targets)
        for mask, hit in zip(masks, hits, strict=True):
            if hit:
                for index in _indices(codes):
                    mask[index // 8] |= 1 << (index % 8)
    result = {}
    for (stage, (target, raw)), mask in zip(queries.items(), masks, strict=True):
        expected = int.from_bytes(mask, "little")
        actual = evaluate(CompactSmt(raw), bindings, 3)
        projection = projections[stage]
        # 诊断副本仅改变该节点及其上游的容量项，不能作为原候选的正文或查询身份。
        diagnostic = projection.reduced(bounds={node: 1 for node in projection.bounds})
        assert evaluate(diagnostic, bindings, 3) == actual == expected
        assert expected.bit_count() == 12288
        result[stage] = dict(boundary_target=target["id"], boundary_query_sha256=digest(raw),
                             boundary_hits=expected.bit_count(), boundary_mask_sha256=digest(mask))
    assert masks[0] == masks[1]
    return result

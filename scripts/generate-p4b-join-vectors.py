#!/usr/bin/env python3
"""P4-B v0.2 lookup_join 独立有限验收材料；只写调用方指定的测试目录。"""
import argparse
import json
from pathlib import Path
import runpy
from p4b_replay_semantics import canonical, observe, world_bytes

ROOT = Path(__file__).resolve().parents[1]
IR = runpy.run_path(str(ROOT / "scripts/generate-ir-v02-vectors.py"))
Q = runpy.run_path(str(ROOT / "scripts/generate-p3-query-vectors.py"))
P2 = runpy.run_path(str(ROOT / "scripts/generate-p2-profile-review.py"))
KINDS = {"numeric-range", "totality", "key-cardinality", "row-coverage", "contract-guarantee"}


def targets(doc):
    doc_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    return [o for o in P2["proposed_definitions"](doc, doc_id) if o["definition"]["kind"] in KINDS]


def write_case(dest, name, doc, world):
    ts = targets(doc)
    (dest / f"{name}.ir.jcs").write_bytes(canonical(doc))
    (dest / f"{name}.world.jcs").write_bytes(world_bytes(doc, world))
    data = {
        "name": name,
        "targets": [t["id"] for t in ts],
        "results": [observe(doc, world, t["definition"]) for t in ts],
    }
    (dest / f"{name}.expected.jcs").write_bytes(canonical(data))
    return data


def active(rows):
    return [{"active": True, "row": r} for r in rows]


def build_doc(enum_types, record_types, table_types, nodes, outputs, contracts):
    return IR["ordered_document"]({
        "format": "axiom-ir",
        "ir_version": "0.2",
        "digest_algorithm": "sha-256",
        "semantics": {"name": "keyed-finite-table-semantics", "sha256": IR["SEMANTICS"]},
        "effects": [],
        "enum_types": enum_types,
        "record_types": record_types,
        "table_types": table_types,
        "nodes": nodes,
        "outputs": outputs,
        "contracts": contracts,
    })


def ax_b02_cases(dest, names):
    """AX-B02 三候选 × 五组手算区分输入 + 空表边界。"""
    # CustomerTier 声明序: ["gold", "silver"] -> 0 = gold, 1 = silver
    base_customers = [
        {"customer_id": "C1", "region": "north", "tier": 0},
        {"customer_id": "C2", "region": "north", "tier": 1},
    ]
    c1_south_customers = [
        {"customer_id": "C1", "region": "south", "tier": 0},
        {"customer_id": "C2", "region": "north", "tier": 1},
    ]
    o1 = {"order_id": "O1", "customer_id": "C1", "region": "north"}
    o2 = {"order_id": "O2", "customer_id": "C2", "region": "north"}
    o1_south = {"order_id": "O1", "customer_id": "C1", "region": "south"}
    ox_missing = {"order_id": "OX", "customer_id": "C404", "region": "north"}

    worlds = [
        ("base", {"orders": active([o1, o2]), "customers": active(base_customers)}),
        ("only-o2", {"orders": active([o2]), "customers": active(base_customers)}),
        ("zero-match", {"orders": active([o1_south]), "customers": active(base_customers)}),
        ("wrong-unique-match", {"orders": active([o1]), "customers": active(c1_south_customers)}),
        ("invalid", {"orders": active([ox_missing]), "customers": active(base_customers)}),
        ("empty-orders", {"orders": [], "customers": active(base_customers)}),
        ("empty-both", {"orders": [], "customers": []}),
    ]
    for variant in ["correct", "wrong-region-join", "wrong-constant-tier"]:
        doc = json.loads(
            (ROOT / f"crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-{variant}.jcs").read_bytes()
        )
        for scenario, world in worlds:
            name = f"ax-b02-{variant}-{scenario}"
            write_case(dest, name, doc, world)
            names.append(name)


def composite_option_join_cases(dest, names):
    """复合双列 pairs（Int + Option<Text>）与左键重命名换序。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    field, access = IR["field"], IR["access"]
    small = {"kind": "int", "lower": "0", "upper": "10"}
    opt_text = {"kind": "option", "inner": IR["TEXT"]}

    left_rec = IR["record_type"]([
        field("k1", IR["TEXT"]),
        field("k2", small),
        field("grp", small),
        field("tag", opt_text),
    ])
    right_rec = IR["record_type"]([
        field("rid", IR["TEXT"]),
        field("r_grp", small),
        field("r_tag", opt_text),
        field("score", small),
    ])
    out_rec = IR["record_type"]([
        field("out_a", small),
        field("out_b", IR["TEXT"]),
        field("score", small),
    ])
    left_tbl = identify("table-type", {"record_type": left_rec["id"], "primary_key": ["k1", "k2"], "capacity": "5"})
    right_tbl = identify("table-type", {"record_type": right_rec["id"], "primary_key": ["rid"], "capacity": "5"})
    # 故意重命名并交换复合主键顺序：(k1, k2) -> (out_a=k2, out_b=k1)
    out_tbl = identify("table-type", {"record_type": out_rec["id"], "primary_key": ["out_a", "out_b"], "capacity": "5"})

    l_node = identify("node", {"kind": "input", "port": "left_in", "table_type": left_tbl["id"]})
    r_node = identify("node", {"kind": "input", "port": "right_in", "table_type": right_tbl["id"]})
    join_node = identify("node", normal({
        "kind": "lookup_join",
        "left": l_node["id"],
        "right": r_node["id"],
        "pairs": [
            {"left": "grp", "right": "r_grp"},
            {"left": "tag", "right": "r_tag"},
        ],
        "table_type": out_tbl["id"],
        "fields": [
            {"name": "out_a", "expression": access("k2", "0")},
            {"name": "out_b", "expression": access("k1", "0")},
            {"name": "score", "expression": access("score", "1")},
        ],
    }))
    guarantee = identify("contract", normal({
        "kind": "formula",
        "role": "guarantee",
        "expression": IR["YES"],
    }))
    doc = build_doc(
        [],
        [left_rec, right_rec, out_rec],
        [left_tbl, right_tbl, out_tbl],
        [l_node, r_node, join_node],
        [{"name": "joined", "node": join_node["id"]}],
        [guarantee],
    )

    cases = [
        ("composite-unique", {
            "left_in": active([
                {"k1": "a", "k2": 2, "grp": 1, "tag": None},
                {"k1": "b", "k2": 1, "grp": 1, "tag": {"some": "x"}},
            ]),
            "right_in": active([
                {"rid": "R1", "r_grp": 1, "r_tag": None, "score": 7},
                {"rid": "R2", "r_grp": 1, "r_tag": {"some": "x"}, "score": 9},
            ]),
        }),
        ("composite-none-multi", {
            "left_in": active([{"k1": "a", "k2": 1, "grp": 1, "tag": None}]),
            "right_in": active([
                {"rid": "R1", "r_grp": 1, "r_tag": None, "score": 4},
                {"rid": "R2", "r_grp": 1, "r_tag": None, "score": 8},
            ]),
        }),
        ("composite-some-zero", {
            "left_in": active([{"k1": "a", "k2": 1, "grp": 1, "tag": {"some": "x"}}]),
            "right_in": active([{"rid": "R1", "r_grp": 1, "r_tag": None, "score": 4}]),
        }),
        ("composite-empty-right", {
            "left_in": active([{"k1": "a", "k2": 1, "grp": 1, "tag": None}]),
            "right_in": [],
        }),
    ]
    for name, world in cases:
        write_case(dest, name, doc, world)
        names.append(name)


def join_arithmetic_cases(dest, names):
    """lookup_join.fields 内算术越界与 D2 逐行可达性。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    field, access = IR["field"], IR["access"]
    small = {"kind": "int", "lower": "0", "upper": "10"}

    left_rec = IR["record_type"]([field("id", IR["TEXT"]), field("jk", IR["TEXT"]), field("lv", small)])
    right_rec = IR["record_type"]([field("rid", IR["TEXT"]), field("jk", IR["TEXT"]), field("rv", small)])
    out_rec = IR["record_type"]([field("id", IR["TEXT"]), field("total", small)])
    left_tbl = identify("table-type", {"record_type": left_rec["id"], "primary_key": ["id"], "capacity": "5"})
    right_tbl = identify("table-type", {"record_type": right_rec["id"], "primary_key": ["rid"], "capacity": "5"})
    out_tbl = identify("table-type", {"record_type": out_rec["id"], "primary_key": ["id"], "capacity": "5"})

    l_node = identify("node", {"kind": "input", "port": "left_in", "table_type": left_tbl["id"]})
    r_node = identify("node", {"kind": "input", "port": "right_in", "table_type": right_tbl["id"]})
    sum_expr = Q["arithmetic"]("int_add", access("lv", "0"), access("rv", "1"), small)
    join_node = identify("node", normal({
        "kind": "lookup_join",
        "left": l_node["id"],
        "right": r_node["id"],
        "pairs": [{"left": "jk", "right": "jk"}],
        "table_type": out_tbl["id"],
        "fields": [
            {"name": "id", "expression": access("id", "0")},
            {"name": "total", "expression": sum_expr},
        ],
    }))
    guarantee = identify("contract", normal({
        "kind": "formula",
        "role": "guarantee",
        "expression": IR["YES"],
    }))
    doc = build_doc(
        [],
        [left_rec, right_rec, out_rec],
        [left_tbl, right_tbl, out_tbl],
        [l_node, r_node, join_node],
        [{"name": "summed", "node": join_node["id"]}],
        [guarantee],
    )

    cases = [
        # 全部唯一匹配但第 1 行算术越界：6 + 6 = 12 > 10
        ("join-arith-overflow", {
            "left_in": active([{"id": "L1", "jk": "k1", "lv": 6}]),
            "right_in": active([{"rid": "R1", "jk": "k1", "rv": 6}]),
        }),
        # D2：L1 唯一匹配且越界，L2 零匹配 -> totality 首因为 L1 的 range，instances == 1
        ("join-arith-before-zero", {
            "left_in": active([
                {"id": "L1", "jk": "k1", "lv": 6},
                {"id": "L2", "jk": "missing", "lv": 1},
            ]),
            "right_in": active([{"rid": "R1", "jk": "k1", "rv": 6}]),
        }),
        # D2：L1 多匹配，L2 唯一匹配且越界 -> totality 首因为 L1 的 join-match，但 numeric-range 仍观测到 L2 越界（instances == 1）
        ("join-multi-before-arith", {
            "left_in": active([
                {"id": "L1", "jk": "dup", "lv": 1},
                {"id": "L2", "jk": "k2", "lv": 8},
            ]),
            "right_in": active([
                {"rid": "R1", "jk": "dup", "rv": 1},
                {"rid": "R2", "jk": "dup", "rv": 2},
                {"rid": "R3", "jk": "k2", "rv": 5},
            ]),
        }),
    ]
    for name, world in cases:
        write_case(dest, name, doc, world)
        names.append(name)


def dual_upstream_dependency_cases(dest, names):
    """D3：left / right 上游各自或同时故障时的确定性先序（先 left 后 right）。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    field, access = IR["field"], IR["access"]
    small = {"kind": "int", "lower": "0", "upper": "10"}

    left_rec = IR["record_type"]([field("id", IR["TEXT"]), field("jk", IR["TEXT"]), field("lv", small)])
    right_rec = IR["record_type"]([field("rid", IR["TEXT"]), field("jk", IR["TEXT"]), field("rv", small)])
    out_rec = IR["record_type"]([field("id", IR["TEXT"]), field("rv", small)])
    left_tbl = identify("table-type", {"record_type": left_rec["id"], "primary_key": ["id"], "capacity": "5"})
    right_tbl = identify("table-type", {"record_type": right_rec["id"], "primary_key": ["rid"], "capacity": "5"})
    out_tbl = identify("table-type", {"record_type": out_rec["id"], "primary_key": ["id"], "capacity": "5"})

    l_in = identify("node", {"kind": "input", "port": "left_in", "table_type": left_tbl["id"]})
    r_in = identify("node", {"kind": "input", "port": "right_in", "table_type": right_tbl["id"]})
    # 上游 map 对 lv/rv 各自 + 1：值为 10 时触发各自上游的 range 故障
    l_map = identify("node", normal({
        "kind": "map",
        "source": l_in["id"],
        "table_type": left_tbl["id"],
        "fields": [
            {"name": "id", "expression": access("id")},
            {"name": "jk", "expression": access("jk")},
            {"name": "lv", "expression": Q["arithmetic"]("int_add", access("lv"), Q["literal"](1, small), small)},
        ],
    }))
    r_map = identify("node", normal({
        "kind": "map",
        "source": r_in["id"],
        "table_type": right_tbl["id"],
        "fields": sorted([
            {"name": "rid", "expression": access("rid")},
            {"name": "jk", "expression": access("jk")},
            {"name": "rv", "expression": Q["arithmetic"]("int_add", access("rv"), Q["literal"](1, small), small)},
        ], key=lambda item: item["name"]),
    }))
    join_node = identify("node", normal({
        "kind": "lookup_join",
        "left": l_map["id"],
        "right": r_map["id"],
        "pairs": [{"left": "jk", "right": "jk"}],
        "table_type": out_tbl["id"],
        "fields": [
            {"name": "id", "expression": access("id", "0")},
            {"name": "rv", "expression": access("rv", "1")},
        ],
    }))
    guarantee = identify("contract", normal({
        "kind": "formula",
        "role": "guarantee",
        "expression": IR["YES"],
    }))
    doc = build_doc(
        [],
        [left_rec, right_rec, out_rec],
        [left_tbl, right_tbl, out_tbl],
        [l_in, r_in, l_map, r_map, join_node],
        [{"name": "joined", "node": join_node["id"]}],
        [guarantee],
    )

    cases = [
        ("join-dep-left-only", {
            "left_in": active([{"id": "L1", "jk": "k1", "lv": 10}]),
            "right_in": active([{"rid": "R1", "jk": "k1", "rv": 2}]),
        }),
        ("join-dep-right-only", {
            "left_in": active([{"id": "L1", "jk": "k1", "lv": 2}]),
            "right_in": active([{"rid": "R1", "jk": "k1", "rv": 10}]),
        }),
        ("join-dep-both-fail", {
            "left_in": active([{"id": "L1", "jk": "k1", "lv": 10}]),
            "right_in": active([{"rid": "R1", "jk": "k1", "rv": 10}]),
        }),
    ]
    for name, world in cases:
        write_case(dest, name, doc, world)
        names.append(name)


def diagnosis_edge_cases(dest, names):
    """嵌套查找诊断边界：输出缺行、无外键 assume 时缺关联输入、敏感字段屏蔽。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    access = IR["access"]
    base_customers = [
        {"customer_id": "C1", "region": "north", "tier": 0},
        {"customer_id": "C2", "region": "north", "tier": 1},
    ]
    o1 = {"order_id": "O1", "customer_id": "C1", "region": "north"}
    ox_missing = {"order_id": "OX", "customer_id": "C404", "region": "north"}

    # 1. lookup_join 后接 filter 排除 O1 -> 嵌套保证在 inner none 报 MissingRow。
    correct = json.loads(
        (ROOT / "crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-correct.jcs").read_bytes()
    )
    join_node = next(n for n in correct["nodes"] if n["definition"]["kind"] == "lookup_join")
    drop_o1 = identify("node", normal({
        "kind": "filter",
        "source": join_node["id"],
        "table_type": join_node["definition"]["table_type"],
        "predicate": Q["compare"]("eq", access("order_id"), {"op": "literal_text", "value": "O2"}),
    }))
    drop_doc = build_doc(
        correct["enum_types"],
        correct["record_types"],
        correct["table_types"],
        [*correct["nodes"], drop_o1],
        [{"name": "order_tiers", "node": drop_o1["id"]}],
        correct["contracts"],
    )
    write_case(dest, "ax-b02-drop-o1", drop_doc, {
        "orders": active([o1]),
        "customers": active(base_customers),
    })
    names.append("ax-b02-drop-o1")

    # 2. 去掉外键 assume，用按 region 唯一命中的 wrong-region-join 使 ProgramOK 成立，
    #    但 guarantee 按 customer_id 查 C404 为 None -> outer none 报 MissingReferenceRow。
    wrong_region = json.loads(
        (ROOT / "crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-wrong-region-join.jcs").read_bytes()
    )
    only_guar = [c for c in wrong_region["contracts"] if c["definition"]["role"] == "guarantee"]
    no_assume_doc = build_doc(
        wrong_region["enum_types"],
        wrong_region["record_types"],
        wrong_region["table_types"],
        wrong_region["nodes"],
        wrong_region["outputs"],
        only_guar,
    )
    write_case(dest, "ax-b02-no-assume-missing-ref", no_assume_doc, {
        "orders": active([ox_missing]),
        "customers": active([base_customers[0]]),
    })
    names.append("ax-b02-no-assume-missing-ref")

    # 3. 含敏感声明的 wrong-constant-tier -> 诊断必须返回 Unavailable，不泄漏枚举值。
    wrong_tier = json.loads(
        (ROOT / "crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-wrong-constant-tier.jcs").read_bytes()
    )
    sens_records = []
    rec_remap = {}
    for rec in wrong_tier["record_types"]:
        fields = []
        for f in rec["definition"]["fields"]:
            label = "sensitive" if f["name"] == "region" else f["label"]
            fields.append({**f, "label": label})
        new_rec = IR["record_type"](fields)
        rec_remap[rec["id"]] = new_rec["id"]
        sens_records.append(new_rec)
    sens_tables = []
    tbl_remap = {}
    for tbl in wrong_tier["table_types"]:
        new_tbl = identify("table-type", {
            **tbl["definition"],
            "record_type": rec_remap[tbl["definition"]["record_type"]],
        })
        tbl_remap[tbl["id"]] = new_tbl["id"]
        sens_tables.append(new_tbl)
    node_remap = {}
    sens_nodes = []
    for n in wrong_tier["nodes"]:
        if n["definition"]["kind"] == "input":
            new_n = identify("node", {
                **n["definition"],
                "table_type": tbl_remap[n["definition"]["table_type"]],
            })
            node_remap[n["id"]] = new_n["id"]
            sens_nodes.append(new_n)
    for n in wrong_tier["nodes"]:
        if n["definition"]["kind"] == "lookup_join":
            new_n = identify("node", {
                **n["definition"],
                "left": node_remap[n["definition"]["left"]],
                "right": node_remap[n["definition"]["right"]],
                "table_type": tbl_remap[n["definition"]["table_type"]],
            })
            node_remap[n["id"]] = new_n["id"]
            sens_nodes.append(new_n)
    sens_outputs = [{"name": o["name"], "node": node_remap[o["node"]]} for o in wrong_tier["outputs"]]
    sens_doc = build_doc(
        wrong_tier["enum_types"],
        sens_records,
        sens_tables,
        sens_nodes,
        sens_outputs,
        wrong_tier["contracts"],
    )
    write_case(dest, "ax-b02-sensitive-wrong-tier", sens_doc, {
        "orders": active([o1]),
        "customers": active(base_customers),
    })
    names.append("ax-b02-sensitive-wrong-tier")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    dest = args.directory
    dest.mkdir(parents=True, exist_ok=True)
    names = []
    ax_b02_cases(dest, names)
    composite_option_join_cases(dest, names)
    join_arithmetic_cases(dest, names)
    dual_upstream_dependency_cases(dest, names)
    diagnosis_edge_cases(dest, names)
    (dest / "names.jcs").write_bytes(canonical(names))


if __name__ == "__main__":
    main()

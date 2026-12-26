#!/usr/bin/env python3
"""P4-B v0.3 group / group-conservation / 聚合表达式独立有限验收材料；只写调用方指定目录。"""
import argparse
import json
from pathlib import Path
import runpy
from p4b_replay_semantics import canonical, observe, world_bytes

ROOT = Path(__file__).resolve().parents[1]
IR = runpy.run_path(str(ROOT / "scripts/generate-ir-v02-vectors.py"))
Q = runpy.run_path(str(ROOT / "scripts/generate-p3-query-vectors.py"))
P2 = runpy.run_path(str(ROOT / "scripts/generate-p2-profile-review.py"))
KINDS = {
    "numeric-range",
    "totality",
    "key-cardinality",
    "row-coverage",
    "group-conservation",
    "contract-guarantee",
}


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


def ax_b03_cases(dest, names):
    """AX-B03 三候选 × 原五组输入及四组来源对照。"""
    worlds = [
        ("base", {"usage_events": active([
            {"event_id": "E1", "account_id": "A1", "units": 4},
            {"event_id": "E2", "account_id": "A1", "units": 6},
            {"event_id": "E3", "account_id": "A2", "units": 3},
        ])}),
        ("unit-one-only", {"usage_events": active([
            {"event_id": "E1", "account_id": "A1", "units": 1},
            {"event_id": "E2", "account_id": "A1", "units": 1},
        ])}),
        ("zero-unit-event", {"usage_events": active([
            {"event_id": "E1", "account_id": "A1", "units": 0},
        ])}),
        ("boundary", {"usage_events": []}),
        ("invalid", {"usage_events": active([
            {"event_id": "EX", "account_id": "A1", "units": 1},
            {"event_id": "EX", "account_id": "A2", "units": 2},
        ])}),
    ]
    # 固定事件键。同组抵消、跨组抵消、首个见证行未改、所有账户原本就是 ALL。
    for scenario, first, second, units in [
        ("balanced", "A1", "A1", (0, 2)),
        ("split-balanced", "A1", "A2", (0, 2)),
        ("second-only", "A1", "A1", (1, 4)),
        ("already-all", "ALL", "ALL", (4, 6)),
    ]:
        worlds.append((scenario, {"usage_events": active([
            {"event_id": "E1", "account_id": first, "units": units[0]},
            {"event_id": "E2", "account_id": second, "units": units[1]},
        ])}))
    for variant in ["correct", "wrong-single-group", "wrong-unit-sum"]:
        doc = json.loads(
            (ROOT / f"crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b03-{variant}.jcs").read_bytes()
        )
        for scenario, world in worlds:
            name = f"ax-b03-{variant}-{scenario}"
            write_case(dest, name, doc, world)
            names.append(name)


def aggregate_overflow_and_fixed_cases(dest, names):
    """group.aggregates 的 count / Int sum / Fixed sum 越界、兄弟严格可达性与空 aggregates。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    field = IR["field"]
    units_ty = {"kind": "int", "lower": "0", "upper": "10"}
    fixed_ty = {"kind": "fixed", "lower": "0", "upper": "10", "scale": "2"}
    count_ty = {"kind": "int", "lower": "0", "upper": "5"}
    tight_sum = {"kind": "int", "lower": "0", "upper": "5"}
    tight_fixed = {"kind": "fixed", "lower": "0", "upper": "5", "scale": "2"}

    in_rec = IR["record_type"]([
        field("id", IR["TEXT"]),
        field("acct", IR["TEXT"]),
        field("units", units_ty),
        field("fee", fixed_ty),
    ])
    out_rec = IR["record_type"]([
        field("acct", IR["TEXT"]),
        field("cnt", count_ty),
        field("total", tight_sum),
        field("total_fee", tight_fixed),
    ])
    in_tbl = identify("table-type", {"record_type": in_rec["id"], "primary_key": ["id"], "capacity": "5"})
    out_tbl = identify("table-type", {"record_type": out_rec["id"], "primary_key": ["acct"], "capacity": "5"})
    in_node = identify("node", {"kind": "input", "port": "events", "table_type": in_tbl["id"]})
    grp_node = identify("node", {
        "kind": "group",
        "source": in_node["id"],
        "keys": [{"name": "acct", "source_field": "acct"}],
        "aggregates": [
            {"kind": "count", "name": "cnt"},
            {"field": "units", "kind": "sum", "name": "total"},
            {"field": "fee", "kind": "sum", "name": "total_fee"},
        ],
        "table_type": out_tbl["id"],
    })
    guar = identify("contract", normal({"kind": "formula", "role": "guarantee", "expression": IR["YES"]}))
    doc = build_doc(
        [],
        [in_rec, out_rec],
        [in_tbl, out_tbl],
        [in_node, grp_node],
        [{"name": "summary", "node": grp_node["id"]}],
        [guar],
    )
    # A1 有 2 条记录 (units 4+4=8 > 5, fee 3+4=7 > 5, cnt 2 > 1)：三个兄弟聚合全部到达并各自越界。
    write_case(dest, "group-agg-overflow-all-siblings", doc, {
        "events": active([
            {"id": "E1", "acct": "A1", "units": 4, "fee": 3},
            {"id": "E2", "acct": "A1", "units": 4, "fee": 4},
        ]),
    })
    names.append("group-agg-overflow-all-siblings")

    # 空 aggregates：group-conservation 为空合取成立，row-coverage 核对去重键。
    empty_out_rec = IR["record_type"]([field("acct", IR["TEXT"])])
    empty_out_tbl = identify("table-type", {"record_type": empty_out_rec["id"], "primary_key": ["acct"], "capacity": "5"})
    empty_grp = identify("node", {
        "kind": "group",
        "source": in_node["id"],
        "keys": [{"name": "acct", "source_field": "acct"}],
        "aggregates": [],
        "table_type": empty_out_tbl["id"],
    })
    empty_doc = build_doc(
        [],
        [in_rec, empty_out_rec],
        [in_tbl, empty_out_tbl],
        [in_node, empty_grp],
        [{"name": "distinct_accts", "node": empty_grp["id"]}],
        [guar],
    )
    write_case(dest, "group-empty-aggregates", empty_doc, {
        "events": active([
            {"id": "E1", "acct": "A1", "units": 1, "fee": 1},
            {"id": "E2", "acct": "A1", "units": 2, "fee": 2},
            {"id": "E3", "acct": "A2", "units": 3, "fee": 3},
        ]),
    })
    names.append("group-empty-aggregates")


def sum_where_conditional_and_overflow_cases(dest, names):
    """G3: sum_where 条件可达性（未选中行算术不触发故障）以及 count_where / sum_where 范围越界。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    field, access = IR["field"], IR["access"]
    small = {"kind": "int", "lower": "0", "upper": "5"}
    tight = {"kind": "int", "lower": "0", "upper": "1"}

    in_rec = IR["record_type"]([field("id", IR["TEXT"]), field("v", small)])
    in_tbl = identify("table-type", {"record_type": in_rec["id"], "primary_key": ["id"], "capacity": "5"})
    in_node = identify("node", {"kind": "input", "port": "items", "table_type": in_tbl["id"]})
    # guarantee: sum_where(items, v > 0, v - 1) <= 1 AND count_where(items, v >= 0) <= 1
    # 当有 v=0 的行时，v - 1 若被求值会越界 (< 0)；按 G3 条件可达性，v=0 未被 predicate 选中，绝不故障！
    sum_expr = {
        "op": "sum_where",
        "table": {"kind": "input", "name": "items"},
        "predicate": Q["compare"]("gt", access("v"), Q["literal"](0, small)),
        "value": Q["arithmetic"]("int_sub", access("v"), Q["literal"](1, small), small),
        "result_type": tight,
    }
    cnt_expr = {
        "op": "count_where",
        "table": {"kind": "input", "name": "items"},
        "predicate": Q["compare"]("ge", access("v"), Q["literal"](0, small)),
        "result_type": tight,
    }
    guar = identify("contract", normal({
        "kind": "formula",
        "role": "guarantee",
        "expression": {
            "op": "and",
            "values": [
                Q["compare"]("le", sum_expr, Q["literal"](1, tight)),
                Q["compare"]("le", cnt_expr, Q["literal"](1, tight)),
            ],
        },
    }))
    doc = build_doc(
        [],
        [in_rec],
        [in_tbl],
        [in_node],
        [{"name": "out", "node": in_node["id"]}],
        [guar],
    )
    # 仅一条 v=0 行：sum_where 跳过 v-1 得到 0（在 [0,1] 内），count_where 得 1（在 [0,1] 内），全部成立！
    write_case(dest, "sum-where-unselected-skips-fault", doc, {
        "items": active([{"id": "I1", "v": 0}]),
    })
    names.append("sum-where-unselected-skips-fault")
    # 两条行 (v=0, v=4)：sum_where 跳过 v=0，对 v=4 求 4-1=3 > 1 越界；count_where 得 2 > 1 越界！
    write_case(dest, "agg-expr-both-overflow", doc, {
        "items": active([{"id": "I1", "v": 0}, {"id": "I2", "v": 4}]),
    })
    names.append("agg-expr-both-overflow")


def composite_key_capacity_and_dep_cases(dest, names):
    """复合双列分组键 (Text, Enum)、group 容量超限及上游 map 依赖传播。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    field, access = IR["field"], IR["access"]
    small = {"kind": "int", "lower": "0", "upper": "10"}
    kind_enum = identify("enum-type", {"name": "EventKind", "members": ["read", "write"]})
    kind_ty = {"kind": "enum", "enum_type": kind_enum["id"]}

    in_rec = IR["record_type"]([
        field("id", IR["TEXT"]),
        field("acct", IR["TEXT"]),
        field("kind", kind_ty),
        field("units", small),
    ])
    out_rec = IR["record_type"]([
        field("acct", IR["TEXT"]),
        field("kind", kind_ty),
        field("total", small),
    ])
    in_tbl = identify("table-type", {"record_type": in_rec["id"], "primary_key": ["id"], "capacity": "5"})
    # 容量故意设为 1：出现 2 个不同复合组时触发 capacity（totality / key-cardinality 违例，coverage / conservation 成立）。
    out_tbl = identify("table-type", {"record_type": out_rec["id"], "primary_key": ["acct", "kind"], "capacity": "1"})
    in_node = identify("node", {"kind": "input", "port": "events", "table_type": in_tbl["id"]})
    # 上游 map 对 units + 1，units=10 时触发上游故障并传播给 group。
    up_map = identify("node", normal({
        "kind": "map",
        "source": in_node["id"],
        "table_type": in_tbl["id"],
        "fields": sorted([
            {"name": "id", "expression": access("id")},
            {"name": "acct", "expression": access("acct")},
            {"name": "kind", "expression": access("kind")},
            {"name": "units", "expression": Q["arithmetic"]("int_add", access("units"), Q["literal"](1, small), small)},
        ], key=lambda item: item["name"]),
    }))
    grp = identify("node", {
        "kind": "group",
        "source": up_map["id"],
        "keys": [
            {"name": "acct", "source_field": "acct"},
            {"name": "kind", "source_field": "kind"},
        ],
        "aggregates": [{"field": "units", "kind": "sum", "name": "total"}],
        "table_type": out_tbl["id"],
    })
    guar = identify("contract", normal({"kind": "formula", "role": "guarantee", "expression": IR["YES"]}))
    doc = build_doc(
        [kind_enum],
        [in_rec, out_rec],
        [in_tbl, out_tbl],
        [in_node, up_map, grp],
        [{"name": "grouped", "node": grp["id"]}],
        [guar],
    )
    write_case(dest, "group-composite-capacity-exceeded", doc, {
        "events": active([
            {"id": "E1", "acct": "A1", "kind": 0, "units": 1},
            {"id": "E2", "acct": "A1", "kind": 1, "units": 2},
        ]),
    })
    names.append("group-composite-capacity-exceeded")
    write_case(dest, "group-upstream-dep-fault", doc, {
        "events": active([
            {"id": "E1", "acct": "A1", "kind": 0, "units": 10},
        ]),
    })
    names.append("group-upstream-dep-fault")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    dest = args.directory
    dest.mkdir(parents=True, exist_ok=True)
    names = []
    ax_b03_cases(dest, names)
    aggregate_overflow_and_fixed_cases(dest, names)
    sum_where_conditional_and_overflow_cases(dest, names)
    composite_key_capacity_and_dep_cases(dest, names)
    (dest / "names.jcs").write_bytes(canonical(names))


if __name__ == "__main__":
    main()

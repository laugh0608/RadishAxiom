#!/usr/bin/env python3
"""P4-B 双世界 noninterference v0.1 独立有限验收材料；只写调用方指定目录。"""
import argparse
import copy
import json
from pathlib import Path
import runpy
from p4b_replay_semantics import canonical, observe_noninterference, world_bytes

ROOT = Path(__file__).resolve().parents[1]
IR = runpy.run_path(str(ROOT / "scripts/generate-ir-v02-vectors.py"))
P2 = runpy.run_path(str(ROOT / "scripts/generate-p2-profile-review.py"))


def sfield(name, ty, label="public"):
    return {"label": label, "name": name, "type": ty}


def record_type(fields):
    ordered = sorted(fields, key=lambda f: f["name"])
    return IR["identified"]("record-type", {"fields": ordered})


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


def noninterference_targets(doc):
    doc_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    return [
        o for o in P2["proposed_definitions"](doc, doc_id)
        if o["definition"]["kind"] == "noninterference"
    ]


def write_pair_case(dest, name, doc, world_left, world_right):
    ts = noninterference_targets(doc)
    assert len(ts) >= 1, f"{name} missing noninterference obligation"
    (dest / f"{name}.ir.jcs").write_bytes(canonical(doc))
    (dest / f"{name}.left.world.jcs").write_bytes(world_bytes(doc, world_left))
    (dest / f"{name}.right.world.jcs").write_bytes(world_bytes(doc, world_right))
    data = {
        "name": name,
        "targets": [t["id"] for t in ts],
        "results": [
            observe_noninterference(doc, world_left, world_right, t["definition"])
            for t in ts
        ],
    }
    (dest / f"{name}.expected.jcs").write_bytes(canonical(data))
    return data


def active(rows):
    return [{"active": True, "row": r} for r in rows]


def ax_b04_cases(dest, names):
    """AX-B04 三候选 × 五组手算区分输入对 + 对照。"""
    # TicketCategory: 0=billing, 1=support; TicketPriority: 0=high, 1=low
    base = {"tickets": active([
        {
            "ticket_id": "T1",
            "category": 0,
            "priority": 0,
            "contact_email": "a@example.test",
            "internal_note": "manual review",
        },
        {
            "ticket_id": "T2",
            "category": 1,
            "priority": 1,
            "contact_email": "b@example.test",
            "internal_note": "known issue",
        },
    ])}
    boundary = copy.deepcopy(base)
    boundary["tickets"][0]["row"]["contact_email"] = "z@example.test"
    boundary["tickets"][0]["row"]["internal_note"] = "different secret"

    note_only = copy.deepcopy(base)
    note_only["tickets"][0]["row"]["internal_note"] = "different secret only"

    public_priority_diff = copy.deepcopy(base)
    public_priority_diff["tickets"][0]["row"]["priority"] = 1

    drop_t2 = {"tickets": [copy.deepcopy(base["tickets"][0])]}

    key_mismatch = {"tickets": active([
        {
            "ticket_id": "T9",
            "category": 0,
            "priority": 0,
            "contact_email": "a@example.test",
            "internal_note": "manual review",
        },
    ])}

    invalid = {"tickets": active([
        {
            "ticket_id": "T1",
            "category": 0,
            "priority": 0,
            "contact_email": "a@example.test",
            "internal_note": "dup 1",
        },
        {
            "ticket_id": "T1",
            "category": 1,
            "priority": 1,
            "contact_email": "b@example.test",
            "internal_note": "dup 2",
        },
    ])}

    empty = {"tickets": []}

    scenarios = [
        ("base-boundary", base, boundary),
        ("base-note-only", base, note_only),
        ("public-priority-diff", base, public_priority_diff),
        ("drop-t2", base, drop_t2),
        ("invalid-left", invalid, base),
        ("invalid-right", base, invalid),
    ]

    for variant in ["correct", "wrong-sensitive-filter", "wrong-sensitive-priority"]:
        doc = json.loads(
            (ROOT / f"crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-{variant}.jcs").read_bytes()
        )
        for scenario, left_w, right_w in scenarios:
            name = f"ax-b04-{variant}-{scenario}"
            write_pair_case(dest, name, doc, left_w, right_w)
            names.append(name)

    # 额外 AX-B04 对照：key-mismatch、空表、相同输入、右侧多出（reverse filter）。
    correct_doc = json.loads(
        (ROOT / "crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-correct.jcs").read_bytes()
    )
    filter_doc = json.loads(
        (ROOT / "crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-wrong-sensitive-filter.jcs").read_bytes()
    )
    for name, doc, lw, rw in [
        ("pair-key-mismatch", correct_doc, drop_t2, key_mismatch),
        ("pair-empty-tables", correct_doc, empty, empty),
        ("pair-identical-worlds", correct_doc, base, base),
        ("pair-right-present-only", filter_doc, boundary, base),
    ]:
        write_pair_case(dest, name, doc, lw, rw)
        names.append(name)


def pre_and_termination_cases(dest, names):
    """pre-rejected 左右侧区分、termination-mismatch、双侧均故障（program_ok=false）。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    access = IR["access"]
    int_0_10 = {"kind": "int", "lower": "0", "upper": "10"}

    in_rec = record_type([
        sfield("id", IR["TEXT"], "public"),
        sfield("pub", int_0_10, "public"),
        sfield("sec", int_0_10, "sensitive"),
    ])
    out_rec = record_type([
        sfield("id", IR["TEXT"], "public"),
        sfield("val", int_0_10, "public"),
    ])
    in_tbl = identify("table-type", {"record_type": in_rec["id"], "primary_key": ["id"], "capacity": "5"})
    out_tbl = identify("table-type", {"record_type": out_rec["id"], "primary_key": ["id"], "capacity": "5"})
    in_node = identify("node", {"kind": "input", "port": "items", "table_type": in_tbl["id"]})

    # assume: forall items: pub >= 1
    assume_c = identify("contract", normal({
        "kind": "formula",
        "role": "assume",
        "expression": {
            "op": "forall_rows",
            "table": {"kind": "input", "name": "items"},
            "body": {
                "op": "le",
                "left": {"op": "literal_int", "type": int_0_10, "value": "1"},
                "right": access("pub"),
            },
        },
    }))
    ni_c = identify("contract", {"kind": "noninterference", "inputs": ["items"], "outputs": ["out"]})

    # map: val = if sec == 0 then pub else pub + 5 (overflows when pub >= 6 and sec != 0)
    map_node = identify("node", {
        "kind": "map",
        "source": in_node["id"],
        "table_type": out_tbl["id"],
        "fields": [
            {"name": "id", "expression": access("id")},
            {
                "name": "val",
                "expression": normal({
                    "op": "if",
                    "condition": {"op": "eq", "left": access("sec"), "right": {"op": "literal_int", "type": int_0_10, "value": "0"}},
                    "then": access("pub"),
                    "else": {
                        "op": "int_add",
                        "values": [access("pub"), {"op": "literal_int", "type": int_0_10, "value": "5"}],
                        "result_type": int_0_10,
                    },
                    "result_type": int_0_10,
                }),
            },
        ],
    })
    doc = build_doc(
        [],
        [in_rec, out_rec],
        [in_tbl, out_tbl],
        [in_node, map_node],
        [{"name": "out", "node": map_node["id"]}],
        [assume_c, ni_c],
    )

    ok_w = {"items": active([{"id": "A", "pub": 8, "sec": 0}])}
    fail_w = {"items": active([{"id": "A", "pub": 8, "sec": 1}])}
    fail_w2 = {"items": active([{"id": "A", "pub": 8, "sec": 2}])}
    bad_pre = {"items": active([{"id": "A", "pub": 0, "sec": 0}])}

    for name, lw, rw in [
        ("pair-pre-rejected-left", bad_pre, ok_w),
        ("pair-pre-rejected-right", ok_w, bad_pre),
        ("pair-termination-mismatch-left-ok", ok_w, fail_w),
        ("pair-termination-mismatch-right-ok", fail_w, ok_w),
        ("pair-both-failed", fail_w, fail_w2),
    ]:
        write_pair_case(dest, name, doc, lw, rw)
        names.append(name)


def group_and_join_leak_cases(dest, names):
    """group 敏感计数泄漏与 lookup_join 敏感驱动的 join-match 终止差异。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    access = IR["access"]
    cnt_ty = {"kind": "int", "lower": "0", "upper": "5"}

    # 1. filter(sec == "keep") -> group(count)
    in_rec = record_type([
        sfield("id", IR["TEXT"], "public"),
        sfield("grp", IR["TEXT"], "public"),
        sfield("sec", IR["TEXT"], "sensitive"),
    ])
    out_rec = record_type([
        sfield("grp", IR["TEXT"], "public"),
        sfield("cnt", cnt_ty, "public"),
    ])
    in_tbl = identify("table-type", {"record_type": in_rec["id"], "primary_key": ["id"], "capacity": "5"})
    out_tbl = identify("table-type", {"record_type": out_rec["id"], "primary_key": ["grp"], "capacity": "5"})
    in_node = identify("node", {"kind": "input", "port": "events", "table_type": in_tbl["id"]})
    flt_node = identify("node", {
        "kind": "filter",
        "source": in_node["id"],
        "table_type": in_tbl["id"],
        "predicate": normal({"op": "eq", "left": access("sec"), "right": {"op": "literal_text", "value": "keep"}}),
    })
    grp_node = identify("node", {
        "kind": "group",
        "source": flt_node["id"],
        "table_type": out_tbl["id"],
        "keys": [{"name": "grp", "source_field": "grp"}],
        "aggregates": [{"kind": "count", "name": "cnt"}],
    })
    ni_grp = identify("contract", {"kind": "noninterference", "inputs": ["events"], "outputs": ["summary"]})
    grp_doc = build_doc(
        [],
        [in_rec, out_rec],
        [in_tbl, out_tbl],
        [in_node, flt_node, grp_node],
        [{"name": "summary", "node": grp_node["id"]}],
        [ni_grp],
    )
    w1 = {"events": active([
        {"id": "E1", "grp": "G1", "sec": "keep"},
        {"id": "E2", "grp": "G1", "sec": "keep"},
    ])}
    w2 = {"events": active([
        {"id": "E1", "grp": "G1", "sec": "keep"},
        {"id": "E2", "grp": "G1", "sec": "drop"},
    ])}
    write_pair_case(dest, "pair-group-sensitive-count-leak", grp_doc, w1, w2)
    names.append("pair-group-sensitive-count-leak")

    # 2. lookup_join: sensitive field maps to join key -> matches 1 on left, 0 on right
    l_rec = record_type([
        sfield("id", IR["TEXT"], "public"),
        sfield("sec_ref", IR["TEXT"], "sensitive"),
    ])
    r_rec = record_type([
        sfield("code", IR["TEXT"], "public"),
        sfield("label", IR["TEXT"], "public"),
    ])
    j_rec = record_type([
        sfield("id", IR["TEXT"], "public"),
        sfield("label", IR["TEXT"], "public"),
    ])
    l_tbl = identify("table-type", {"record_type": l_rec["id"], "primary_key": ["id"], "capacity": "5"})
    r_tbl = identify("table-type", {"record_type": r_rec["id"], "primary_key": ["code"], "capacity": "5"})
    j_tbl = identify("table-type", {"record_type": j_rec["id"], "primary_key": ["id"], "capacity": "5"})
    l_in = identify("node", {"kind": "input", "port": "left_items", "table_type": l_tbl["id"]})
    r_in = identify("node", {"kind": "input", "port": "refs", "table_type": r_tbl["id"]})
    join_node = identify("node", {
        "kind": "lookup_join",
        "left": l_in["id"],
        "right": r_in["id"],
        "pairs": [{"left": "sec_ref", "right": "code"}],
        "table_type": j_tbl["id"],
        "fields": [
            {"name": "id", "expression": {"op": "field", "record": {"op": "bound", "index": "0"}, "field": "id"}},
            {"name": "label", "expression": {"op": "field", "record": {"op": "bound", "index": "1"}, "field": "label"}},
        ],
    })
    ni_join = identify("contract", {"kind": "noninterference", "inputs": ["left_items"], "outputs": ["joined"]})
    join_doc = build_doc(
        [],
        [l_rec, r_rec, j_rec],
        [l_tbl, r_tbl, j_tbl],
        [l_in, r_in, join_node],
        [{"name": "joined", "node": join_node["id"]}],
        [ni_join],
    )
    refs = active([{"code": "OK", "label": "found"}])
    jl = {"left_items": active([{"id": "L1", "sec_ref": "OK"}]), "refs": refs}
    jr = {"left_items": active([{"id": "L1", "sec_ref": "MISSING"}]), "refs": refs}
    write_pair_case(dest, "pair-lookup-join-termination-leak", join_doc, jl, jr)
    names.append("pair-lookup-join-termination-leak")

    # 3. undeclared-input-mismatch on "refs" (not listed in contract.inputs)
    jr_undecl = {
        "left_items": active([{"id": "L1", "sec_ref": "OK"}]),
        "refs": active([{"code": "OK", "label": "changed"}]),
    }
    write_pair_case(dest, "pair-undeclared-input-mismatch", join_doc, jl, jr_undecl)
    names.append("pair-undeclared-input-mismatch")


def redaction_and_nested_cases(dest, names):
    """直接投影敏感字段脱敏、Option<Record{sensitive}> 脱敏、嵌套 Record 公开/敏感输入。"""
    identify, normal = IR["identified"], IR["normal_expression"]
    access = IR["access"]

    # 1. Direct sensitive output projection -> field_label="sensitive", values_redacted=True
    in_rec = record_type([
        sfield("id", IR["TEXT"], "public"),
        sfield("secret_token", IR["TEXT"], "sensitive"),
    ])
    in_tbl = identify("table-type", {"record_type": in_rec["id"], "primary_key": ["id"], "capacity": "5"})
    in_node = identify("node", {"kind": "input", "port": "items", "table_type": in_tbl["id"]})
    map_node = identify("node", {
        "kind": "map",
        "source": in_node["id"],
        "table_type": in_tbl["id"],
        "fields": [
            {"name": "id", "expression": access("id")},
            {"name": "secret_token", "expression": access("secret_token")},
        ],
    })
    ni = identify("contract", {"kind": "noninterference", "inputs": ["items"], "outputs": ["leaked"]})
    direct_doc = build_doc(
        [],
        [in_rec],
        [in_tbl],
        [in_node, map_node],
        [{"name": "leaked", "node": map_node["id"]}],
        [ni],
    )
    write_pair_case(
        dest,
        "pair-direct-sensitive-output-redacted",
        direct_doc,
        {"items": active([{"id": "K1", "secret_token": "SECRET_LEFT_ALPHA"}])},
        {"items": active([{"id": "K1", "secret_token": "SECRET_RIGHT_BETA"}])},
    )
    names.append("pair-direct-sensitive-output-redacted")

    # 2. Public Option<Record { secret: sensitive, tag: public }> -> None vs Some => values_redacted=True
    inner_rec = record_type([
        sfield("secret", IR["TEXT"], "sensitive"),
        sfield("tag", IR["TEXT"], "public"),
    ])
    opt_rec_ty = {"kind": "option", "inner": {"kind": "record", "record_type": inner_rec["id"]}}
    opt_out_rec = record_type([
        sfield("id", IR["TEXT"], "public"),
        sfield("opt_box", opt_rec_ty, "public"),
    ])
    opt_out_tbl = identify("table-type", {"record_type": opt_out_rec["id"], "primary_key": ["id"], "capacity": "5"})
    opt_map = identify("node", {
        "kind": "map",
        "source": in_node["id"],
        "table_type": opt_out_tbl["id"],
        "fields": [
            {"name": "id", "expression": access("id")},
            {
                "name": "opt_box",
                "expression": normal({
                    "op": "if",
                    "condition": {"op": "eq", "left": access("secret_token"), "right": {"op": "literal_text", "value": "NONE_FLAG"}},
                    "then": {"op": "none", "type": opt_rec_ty},
                    "else": {
                        "op": "some",
                        "value": {
                            "op": "record",
                            "record_type": inner_rec["id"],
                            "fields": [
                                {"name": "secret", "expression": access("secret_token")},
                                {"name": "tag", "expression": {"op": "literal_text", "value": "visible"}},
                            ],
                        },
                    },
                    "result_type": opt_rec_ty,
                }),
            },
        ],
    })
    opt_doc = build_doc(
        [],
        [in_rec, inner_rec, opt_out_rec],
        [in_tbl, opt_out_tbl],
        [in_node, opt_map],
        [{"name": "leaked", "node": opt_map["id"]}],
        [ni],
    )
    write_pair_case(
        dest,
        "pair-option-record-sensitive-redacted",
        opt_doc,
        {"items": active([{"id": "K1", "secret_token": "NONE_FLAG"}])},
        {"items": active([{"id": "K1", "secret_token": "TOP_SECRET_DO_NOT_ECHO"}])},
    )
    names.append("pair-option-record-sensitive-redacted")

    # 3. Nested Record inside input: meta.code (public) + meta.secret_note (sensitive)
    meta_rec = record_type([
        sfield("code", IR["TEXT"], "public"),
        sfield("secret_note", IR["TEXT"], "sensitive"),
    ])
    nested_in_rec = record_type([
        sfield("id", IR["TEXT"], "public"),
        sfield("meta", {"kind": "record", "record_type": meta_rec["id"]}, "public"),
    ])
    nested_out_rec = record_type([
        sfield("id", IR["TEXT"], "public"),
        sfield("code", IR["TEXT"], "public"),
    ])
    nested_in_tbl = identify("table-type", {"record_type": nested_in_rec["id"], "primary_key": ["id"], "capacity": "5"})
    nested_out_tbl = identify("table-type", {"record_type": nested_out_rec["id"], "primary_key": ["id"], "capacity": "5"})
    nested_in = identify("node", {"kind": "input", "port": "items", "table_type": nested_in_tbl["id"]})
    nested_map = identify("node", {
        "kind": "map",
        "source": nested_in["id"],
        "table_type": nested_out_tbl["id"],
        "fields": [
            {"name": "code", "expression": {"op": "field", "record": access("meta"), "field": "code"}},
            {"name": "id", "expression": access("id")},
        ],
    })
    nested_ni = identify("contract", {"kind": "noninterference", "inputs": ["items"], "outputs": ["out"]})
    nested_doc = build_doc(
        [],
        [meta_rec, nested_in_rec, nested_out_rec],
        [nested_in_tbl, nested_out_tbl],
        [nested_in, nested_map],
        [{"name": "out", "node": nested_map["id"]}],
        [nested_ni],
    )
    nl = {"items": active([{"id": "N1", "meta": {"code": "C1", "secret_note": "S1"}}])}
    nr_ok = {"items": active([{"id": "N1", "meta": {"code": "C1", "secret_note": "S2"}}])}
    nr_pub = {"items": active([{"id": "N1", "meta": {"code": "C2", "secret_note": "S1"}}])}
    write_pair_case(dest, "pair-nested-sensitive-holds", nested_doc, nl, nr_ok)
    names.append("pair-nested-sensitive-holds")
    write_pair_case(dest, "pair-nested-public-mismatch", nested_doc, nl, nr_pub)
    names.append("pair-nested-public-mismatch")

    # 4. Public Option<Int> (no sensitive subfields) -> None vs Some(1) => values_redacted=False
    int_0_10 = {"kind": "int", "lower": "0", "upper": "10"}
    opt_int_ty = {"kind": "option", "inner": int_0_10}
    opt_pub_out_rec = record_type([
        sfield("id", IR["TEXT"], "public"),
        sfield("opt_num", opt_int_ty, "public"),
    ])
    opt_pub_out_tbl = identify("table-type", {"record_type": opt_pub_out_rec["id"], "primary_key": ["id"], "capacity": "5"})
    opt_pub_map = identify("node", {
        "kind": "map",
        "source": in_node["id"],
        "table_type": opt_pub_out_tbl["id"],
        "fields": [
            {"name": "id", "expression": access("id")},
            {
                "name": "opt_num",
                "expression": normal({
                    "op": "if",
                    "condition": {"op": "eq", "left": access("secret_token"), "right": {"op": "literal_text", "value": "NONE_FLAG"}},
                    "then": {"op": "none", "type": opt_int_ty},
                    "else": {"op": "some", "value": {"op": "literal_int", "type": int_0_10, "value": "7"}},
                    "result_type": opt_int_ty,
                }),
            },
        ],
    })
    opt_pub_doc = build_doc(
        [],
        [in_rec, opt_pub_out_rec],
        [in_tbl, opt_pub_out_tbl],
        [in_node, opt_pub_map],
        [{"name": "leaked", "node": opt_pub_map["id"]}],
        [ni],
    )
    write_pair_case(
        dest,
        "pair-option-public-mismatch",
        opt_pub_doc,
        {"items": active([{"id": "K1", "secret_token": "NONE_FLAG"}])},
        {"items": active([{"id": "K1", "secret_token": "OTHER_FLAG"}])},
    )
    names.append("pair-option-public-mismatch")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("dest", type=Path)
    args = parser.parse_args()
    args.dest.mkdir(parents=True, exist_ok=True)
    names = []
    ax_b04_cases(args.dest, names)
    pre_and_termination_cases(args.dest, names)
    group_and_join_leak_cases(args.dest, names)
    redaction_and_nested_cases(args.dest, names)
    (args.dest / "names.jcs").write_bytes(canonical(names))


if __name__ == "__main__":
    main()

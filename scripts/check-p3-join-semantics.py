#!/usr/bin/env python3
"""P3 lookup_join 紧凑查询独立有限语义验收：直接解释原 IR 与实际 SMT 文本，不调用 solver。"""
import argparse
import copy
import json
from pathlib import Path
import re
import runpy

from p3_query_semantics import FAULT, Interpreter

ROOT = Path(__file__).resolve().parents[1]
IR = runpy.run_path(str(ROOT / "scripts/generate-ir-v02-vectors.py"))
P2 = runpy.run_path(str(ROOT / "scripts/generate-p2-profile-review.py"))

DYNAMIC_KINDS = {
    "numeric-range",
    "totality",
    "key-cardinality",
    "row-coverage",
    "contract-guarantee",
}


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def parse_sexp(text):
    tokens = re.findall(r"[()]|[^()\s]+", text)
    stack, result = [], None
    for token in tokens:
        if token == "(":
            stack.append([])
        elif token == ")":
            assert stack, "unmatched close"
            value = stack.pop()
            if stack:
                stack[-1].append(value)
            else:
                assert result is None, "multiple forms per line"
                result = value
        else:
            assert stack, "atom outside form"
            stack[-1].append(token)
    assert not stack and result is not None, "unclosed form"
    return result


class CompactSmt:
    """独立解析并求值 v0.5 / map-filter-join-v0.1 紧凑 SMT-LIB2 文本。"""

    def __init__(self, data):
        assert data.isascii() and data.endswith(b"\n") and not data.endswith(b"\n\n")
        assert b"\r" not in data and b";" not in data
        lines = data.decode("ascii").splitlines()
        assert lines[:2] == ["(set-logic QF_UFLIA)", "(declare-sort Text 0)"]
        assert lines[-1] == "(check-sat)"
        self.instructions, self.symbols, self.names = [], {}, {}
        for line in lines[2:-2]:
            form = parse_sexp(line)
            assert form[0] in {"declare-const", "define-fun"}, f"unexpected command {form[0]}"
            name = form[1]
            assert name not in self.names, f"duplicate name {name}"
            if form[0] == "declare-const":
                assert re.fullmatch(r"s[0-9]+", name), f"bad compact free symbol {name}"
                assert len(form) == 3 and form[2] in {"Bool", "Int", "Text"}
                idx = self.add(form[2], "input", name)
                self.symbols[name] = form[2]
            else:
                assert re.fullmatch(r"d[0-9]+", name), f"bad compact define name {name}"
                assert len(form) == 5 and form[2] == [] and form[3] in {"Bool", "Int", "Text"}
                idx = self.compile(form[4])
                assert self.instructions[idx][0] == form[3], f"sort mismatch on {name}"
            self.names[name] = idx
        assertion = parse_sexp(lines[-2])
        assert len(assertion) == 2 and assertion[0] == "assert"
        self.assertion = self.compile(assertion[1])
        assert self.instructions[self.assertion][0] == "Bool"

    def add(self, sort, op, args):
        self.instructions.append((sort, op, args))
        return len(self.instructions) - 1

    def compile(self, expression):
        if isinstance(expression, str):
            if expression in self.names:
                return self.names[expression]
            if expression in {"true", "false"}:
                return self.add("Bool", "literal", expression == "true")
            assert re.fullmatch(r"0|[1-9][0-9]*", expression), f"invalid atom {expression}"
            return self.add("Int", "literal", int(expression))
        op, *operands = expression
        args = [self.compile(e) for e in operands]
        sorts = [self.instructions[i][0] for i in args]
        if op == "not":
            assert sorts == ["Bool"]
            sort = "Bool"
        elif op in {"and", "or"}:
            assert len(sorts) >= 2 and set(sorts) == {"Bool"}
            sort = "Bool"
        elif op == "=":
            assert len(sorts) == 2 and sorts[0] == sorts[1]
            sort = "Bool"
        elif op in {"<", "<=", ">", ">="}:
            assert sorts == ["Int", "Int"]
            sort = "Bool"
        elif op in {"+", "-"}:
            assert sorts == ["Int", "Int"] or (op == "-" and sorts == ["Int"])
            sort = "Int"
        elif op == "ite":
            assert len(sorts) == 3 and sorts[0] == "Bool" and sorts[1] == sorts[2]
            sort = sorts[1]
        else:
            raise AssertionError("unexpected SMT operator " + op)
        return self.add(sort, op, args)

    def evaluate(self, assignment):
        assert set(assignment) == set(self.symbols), "symbol coverage differs"
        for name, sort in self.symbols.items():
            assert type(assignment[name]) is {"Bool": bool, "Int": int, "Text": str}[sort]
        values = []
        for _, op, args in self.instructions:
            if op == "literal":
                value = args
            elif op == "input":
                value = assignment[args]
            elif op == "not":
                value = not values[args[0]]
            elif op == "and":
                value = all(values[i] for i in args)
            elif op == "or":
                value = any(values[i] for i in args)
            elif op == "ite":
                value = values[args[1] if values[args[0]] else args[2]]
            elif op == "+":
                value = values[args[0]] + values[args[1]]
            elif op == "-":
                value = -values[args[0]] if len(args) == 1 else values[args[0]] - values[args[1]]
            elif op == "=":
                value = values[args[0]] == values[args[1]]
            elif op == "<":
                value = values[args[0]] < values[args[1]]
            elif op == "<=":
                value = values[args[0]] <= values[args[1]]
            elif op == ">":
                value = values[args[0]] > values[args[1]]
            elif op == ">=":
                value = values[args[0]] >= values[args[1]]
            else:
                raise AssertionError(op)
            values.append(value)
        return values[self.assertion]


class JoinInterpreter(Interpreter):
    """在既有独立具体解释器上增加 lookup_join 节点语义（不读任何 Rust 输出）。"""

    def __init__(self, document, world):
        super().__init__(document, world)
        self.ready = {}
        self.selected_rows = {}
        self.prepared_rows = {}

    def node(self, ident):
        if ident in self.computed:
            return self.computed[ident]
        node = self.nodes[ident]
        kind = node["kind"]
        if kind == "input":
            rows = [s["row"] for s in self.world[node["port"]] if s["active"]]
            self.ready[ident] = True
            self.prepared_rows[ident] = rows
            self.selected_rows[ident] = rows
            self.computed[ident] = rows
            return rows
        if kind == "lookup_join":
            left_rows = self.node(node["left"])
            right_rows = self.node(node["right"])
            if left_rows is FAULT or right_rows is FAULT:
                self.ready[ident] = False
                self.computed[ident] = FAULT
                return FAULT
            out_rows = []
            match_failed = False
            field_failed = False
            for lr in left_rows:
                matched = [
                    rr for rr in right_rows
                    if all(lr[p["left"]] == rr[p["right"]] for p in node["pairs"])
                ]
                if len(matched) != 1:
                    match_failed = True
                    continue
                rr = matched[0]
                values = {
                    f["name"]: self.expr(f["expression"], [lr, rr], ident, ("fields", str(i), "expression"))
                    for i, f in enumerate(node["fields"])
                }
                if any(v is FAULT for v in values.values()):
                    field_failed = True
                else:
                    out_rows.append(values)
            if match_failed or field_failed:
                self.ready[ident] = False
                self.computed[ident] = FAULT
                return FAULT
            self.ready[ident] = True
            self.prepared_rows[ident] = out_rows
            self.selected_rows[ident] = left_rows
            cap = int(self.tables[node["table_type"]]["capacity"])
            self.computed[ident] = FAULT if len(out_rows) > cap else out_rows
            return self.computed[ident]

        source = self.node(node["source"])
        if source is FAULT:
            self.ready[ident] = False
            self.computed[ident] = FAULT
            return FAULT
        if kind == "filter":
            preds = [self.expr(node["predicate"], [r], ident, ("predicate",)) for r in source]
            if any(p is FAULT for p in preds):
                self.ready[ident] = False
                self.computed[ident] = FAULT
                return FAULT
            out_rows = [r for r, p in zip(source, preds) if p]
            self.ready[ident] = True
            self.prepared_rows[ident] = out_rows
            self.selected_rows[ident] = out_rows
        elif kind == "map":
            out_rows = [
                {
                    f["name"]: self.expr(f["expression"], [r], ident, ("fields", str(i), "expression"))
                    for i, f in enumerate(node["fields"])
                }
                for r in source
            ]
            if any(v is FAULT for r in out_rows for v in r.values()):
                self.ready[ident] = False
                self.computed[ident] = FAULT
                return FAULT
            self.ready[ident] = True
            self.prepared_rows[ident] = out_rows
            self.selected_rows[ident] = source
        else:
            raise ValueError("unsupported node " + kind)
        cap = int(self.tables[node["table_type"]]["capacity"])
        self.computed[ident] = FAULT if len(out_rows) > cap else out_rows
        return self.computed[ident]

    def target_violated(self, target_def):
        if not self.wf():
            return False
        for ident in self.nodes:
            self.node(ident)
        program_ok = all(self.computed[ident] is not FAULT for ident in self.nodes)
        pre = []
        guarantee_holds = {}
        for c in self.ir["contracts"]:
            d = c["definition"]
            if d["kind"] != "formula":
                continue
            if d["role"] == "assume":
                v = self.expr(d["expression"], [], c["id"], ("expression",))
                pre.append(v is True)
            elif program_ok:
                v = self.expr(d["expression"], [], c["id"], ("expression",))
                guarantee_holds[c["id"]] = (v is True)
            else:
                guarantee_holds[c["id"]] = False
        if not all(pre):
            return False

        kind = target_def["kind"]
        subj = target_def["subject"]
        if kind == "numeric-range":
            return (subj["id"], tuple(subj["path"])) in self.overflow
        if kind == "contract-guarantee":
            return not guarantee_holds[subj["id"]]
        if kind == "totality":
            return self.computed[subj["id"]] is FAULT
        if kind == "key-cardinality":
            nid = subj["id"]
            if not self.ready.get(nid, False):
                return False
            rows = self.prepared_rows[nid]
            ty = self.tables[self.nodes[nid]["table_type"]]
            keys = [tuple(r[k] for k in ty["primary_key"]) for r in rows]
            return len(keys) != len(set(keys)) or len(rows) > int(ty["capacity"])
        if kind == "row-coverage":
            nid = subj["id"]
            if not self.ready.get(nid, False):
                return False
            node = self.nodes[nid]
            ty = self.tables[node["table_type"]]
            out_keys = [tuple(r[k] for k in ty["primary_key"]) for r in self.prepared_rows[nid]]
            if node["kind"] == "filter":
                src_keys = [tuple(r[k] for k in ty["primary_key"]) for r in self.selected_rows[nid]]
            else:
                mapping = {
                    f["name"]: f["expression"]["field"]
                    for f in node["fields"]
                    if f["name"] in ty["primary_key"]
                }
                src_keys = [tuple(r[mapping[k]] for k in ty["primary_key"]) for r in self.selected_rows[nid]]
            return not (
                all(out_keys.count(k) == 1 for k in src_keys)
                and all(src_keys.count(k) == 1 for k in out_keys)
            )
        raise ValueError("unsupported target " + kind)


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


def dynamic_targets(doc):
    doc_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    return [
        o for o in P2["proposed_definitions"](doc, doc_id)
        if o["definition"]["kind"] in DYNAMIC_KINDS
    ]


def rescale_ax_b02(variant, cap="2"):
    """按原 AX-B02 逻辑精确重建小容量 IR（重算全部表/节点/契约 ID）。"""
    orig = json.loads(
        (ROOT / f"crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-{variant}.jcs").read_bytes()
    )
    id_map = {}
    new_tables = []
    for t in orig["table_types"]:
        d = copy.deepcopy(t["definition"])
        d["capacity"] = cap
        nt = IR["identified"]("table-type", d)
        id_map[t["id"]] = nt["id"]
        new_tables.append(nt)

    # 先重算 input 节点，再重算 lookup_join 节点。
    node_map = {}
    new_nodes = []
    for n in orig["nodes"]:
        if n["definition"]["kind"] == "input":
            d = copy.deepcopy(n["definition"])
            d["table_type"] = id_map[d["table_type"]]
            nn = IR["identified"]("node", d)
            node_map[n["id"]] = nn["id"]
            new_nodes.append(nn)
    for n in orig["nodes"]:
        if n["definition"]["kind"] != "input":
            d = copy.deepcopy(n["definition"])
            d["table_type"] = id_map[d["table_type"]]
            d["left"] = node_map[d["left"]]
            d["right"] = node_map[d["right"]]
            nn = IR["identified"]("node", d)
            node_map[n["id"]] = nn["id"]
            new_nodes.append(nn)
    new_outputs = [{"name": o["name"], "node": node_map[o["node"]]} for o in orig["outputs"]]
    return build_doc(
        orig["enum_types"],
        orig["record_types"],
        new_tables,
        new_nodes,
        new_outputs,
        orig["contracts"],
    )


def pad_slots(rows, cap, default_row):
    slots = [{"active": True, "row": r} for r in rows]
    while len(slots) < cap:
        slots.append({"active": False, "row": copy.deepcopy(default_row)})
    return slots


def generate(dest: Path):
    dest.mkdir(parents=True, exist_ok=True)
    identify, normal, field = IR["identified"], IR["normal_expression"], IR["field"]
    cases = []

    def add_case(name, doc, worlds):
        ts = dynamic_targets(doc)
        ir_path = f"{name}.ir.jcs"
        (dest / ir_path).write_bytes(canonical(doc))
        expected = []
        for w in worlds:
            row_exp = []
            for t in ts:
                interp = JoinInterpreter(doc, w)
                row_exp.append(interp.target_violated(t["definition"]))
            expected.append(row_exp)
        cases.append({
            "name": name,
            "ir": ir_path,
            "targets": ts,
            "worlds": worlds,
            "expected": expected,
        })

    # 1. AX-B02 三候选缩容版（cap = 2）
    def_cust = {"customer_id": "C0", "region": "NA", "tier": 0}
    def_ord = {"order_id": "O0", "customer_id": "C0", "region": "NA"}
    ax_b02_worlds = [
        # 空世界
        {"customers": pad_slots([], 2, def_cust), "orders": pad_slots([], 2, def_ord)},
        # 单行合法 gold（wrong-constant-tier 违例；wrong-region-join 合法）
        {
            "customers": pad_slots([{"customer_id": "C1", "region": "NA", "tier": 0}], 2, def_cust),
            "orders": pad_slots([{"order_id": "O1", "customer_id": "C1", "region": "NA"}], 2, def_ord),
        },
        # 单行合法 silver（三候选在此单行上均合法）
        {
            "customers": pad_slots([{"customer_id": "C1", "region": "NA", "tier": 1}], 2, def_cust),
            "orders": pad_slots([{"order_id": "O1", "customer_id": "C1", "region": "NA"}], 2, def_ord),
        },
        # 同 region 两个客户（wrong-region-join 触发 multi-match totality 违例！）
        {
            "customers": pad_slots([
                {"customer_id": "C1", "region": "NA", "tier": 0},
                {"customer_id": "C2", "region": "NA", "tier": 1},
            ], 2, def_cust),
            "orders": pad_slots([{"order_id": "O1", "customer_id": "C1", "region": "NA"}], 2, def_ord),
        },
        # 订单 region 与客户 region 不一致（wrong-region-join 触发 zero-match totality 违例！）
        {
            "customers": pad_slots([{"customer_id": "C1", "region": "NA", "tier": 1}], 2, def_cust),
            "orders": pad_slots([{"order_id": "O1", "customer_id": "C1", "region": "EU"}], 2, def_ord),
        },
        # 缺失客户外键（assume 为假，全部目标均应为 False）
        {
            "customers": pad_slots([{"customer_id": "C1", "region": "NA", "tier": 0}], 2, def_cust),
            "orders": pad_slots([{"order_id": "O1", "customer_id": "C9", "region": "NA"}], 2, def_ord),
        },
        # 重复主键（WF 为假，全部目标均应为 False）
        {
            "customers": pad_slots([
                {"customer_id": "C1", "region": "NA", "tier": 0},
                {"customer_id": "C1", "region": "EU", "tier": 1},
            ], 2, def_cust),
            "orders": pad_slots([{"order_id": "O1", "customer_id": "C1", "region": "NA"}], 2, def_ord),
        },
        # 非连续槽位（slot 0 inactive, slot 1 active）
        {
            "customers": [
                {"active": False, "row": {"customer_id": "C1", "region": "NA", "tier": 1}},
                {"active": True, "row": {"customer_id": "C1", "region": "NA", "tier": 0}},
            ],
            "orders": [
                {"active": False, "row": {"order_id": "O1", "customer_id": "C9", "region": "EU"}},
                {"active": True, "row": {"order_id": "O1", "customer_id": "C1", "region": "NA"}},
            ],
        },
    ]
    for variant in ["correct", "wrong-constant-tier", "wrong-region-join"]:
        add_case(f"ax-b02-{variant}-cap2", rescale_ax_b02(variant, "2"), ax_b02_worlds)

    # 2. D2 可达性与 fields 算术越界（无 assume；测试 0 匹配、多匹配、唯一匹配越界与正常）
    i5 = {"kind": "int", "lower": "0", "upper": "5"}
    l_rec = IR["record_type"]([field("id", IR["TEXT"]), field("k", IR["TEXT"]), field("x", i5)])
    r_rec = IR["record_type"]([field("rid", IR["TEXT"]), field("k", IR["TEXT"]), field("y", i5)])
    o_rec = IR["record_type"]([field("id", IR["TEXT"]), field("z", i5)])
    l_tbl = identify("table-type", {"record_type": l_rec["id"], "primary_key": ["id"], "capacity": "2"})
    r_tbl = identify("table-type", {"record_type": r_rec["id"], "primary_key": ["rid"], "capacity": "2"})
    o_tbl = identify("table-type", {"record_type": o_rec["id"], "primary_key": ["id"], "capacity": "2"})
    l_in = identify("node", {"kind": "input", "port": "left_t", "table_type": l_tbl["id"]})
    r_in = identify("node", {"kind": "input", "port": "right_t", "table_type": r_tbl["id"]})
    jn = identify("node", {
        "kind": "lookup_join",
        "left": l_in["id"],
        "right": r_in["id"],
        "pairs": [{"left": "k", "right": "k"}],
        "table_type": o_tbl["id"],
        "fields": [
            {"name": "id", "expression": {"op": "field", "record": {"op": "bound", "index": "0"}, "field": "id"}},
            {
                "name": "z",
                "expression": normal({
                    "op": "int_add",
                    "values": [
                        {"op": "field", "record": {"op": "bound", "index": "0"}, "field": "x"},
                        {"op": "field", "record": {"op": "bound", "index": "1"}, "field": "y"},
                    ],
                    "result_type": i5,
                }),
            },
        ],
    })
    d2_doc = build_doc([], [l_rec, r_rec, o_rec], [l_tbl, r_tbl, o_tbl], [l_in, r_in, jn], [{"name": "out", "node": jn["id"]}], [])
    dl = {"id": "L0", "k": "A", "x": 0}
    dr = {"rid": "R0", "k": "A", "y": 0}
    add_case("join-d2-reachability", d2_doc, [
        # 零匹配（x=5 若被求值会越界；但 D2 要求 numeric-range 为 False，totality 为 True）
        {"left_t": pad_slots([{"id": "L1", "k": "MISS", "x": 5}], 2, dl), "right_t": pad_slots([{"rid": "R1", "k": "A", "y": 5}], 2, dr)},
        # 多匹配（两右行 y=5；numeric-range 仍必须为 False，totality 为 True）
        {"left_t": pad_slots([{"id": "L1", "k": "A", "x": 5}], 2, dl), "right_t": pad_slots([{"rid": "R1", "k": "A", "y": 5}, {"rid": "R2", "k": "A", "y": 5}], 2, dr)},
        # 唯一匹配但算术越界（3+4=7 > 5 -> numeric-range True, totality True, card/cov False）
        {"left_t": pad_slots([{"id": "L1", "k": "A", "x": 3}], 2, dl), "right_t": pad_slots([{"rid": "R1", "k": "A", "y": 4}], 2, dr)},
        # 唯一匹配且合法（2+3=5 <= 5 -> 全部 False）
        {"left_t": pad_slots([{"id": "L1", "k": "A", "x": 2}], 2, dl), "right_t": pad_slots([{"rid": "R1", "k": "A", "y": 3}], 2, dr)},
        # 行 1 唯一匹配越界 + 行 2 零匹配（同时发生：numeric-range True, totality True）
        {
            "left_t": pad_slots([{"id": "L1", "k": "A", "x": 4}, {"id": "L2", "k": "MISS", "x": 1}], 2, dl),
            "right_t": pad_slots([{"rid": "R1", "k": "A", "y": 3}], 2, dr),
        },
    ])

    # 3. 双上游故障（left map + right map 各自可能越界，然后接入 lookup_join）
    lm = identify("node", {
        "kind": "map",
        "source": l_in["id"],
        "table_type": l_tbl["id"],
        "fields": [
            {"name": "id", "expression": IR["access"]("id")},
            {"name": "k", "expression": IR["access"]("k")},
            {"name": "x", "expression": normal({"op": "int_add", "values": [IR["access"]("x"), {"op": "literal_int", "type": i5, "value": "1"}], "result_type": i5})},
        ],
    })
    rm = identify("node", {
        "kind": "map",
        "source": r_in["id"],
        "table_type": r_tbl["id"],
        "fields": [
            {"name": "k", "expression": IR["access"]("k")},
            {"name": "rid", "expression": IR["access"]("rid")},
            {"name": "y", "expression": normal({"op": "int_add", "values": [IR["access"]("y"), {"op": "literal_int", "type": i5, "value": "1"}], "result_type": i5})},
        ],
    })
    jn_up = identify("node", {
        "kind": "lookup_join",
        "left": lm["id"],
        "right": rm["id"],
        "pairs": [{"left": "k", "right": "k"}],
        "table_type": o_tbl["id"],
        "fields": [
            {"name": "id", "expression": {"op": "field", "record": {"op": "bound", "index": "0"}, "field": "id"}},
            {"name": "z", "expression": {"op": "field", "record": {"op": "bound", "index": "1"}, "field": "y"}},
        ],
    })
    up_doc = build_doc([], [l_rec, r_rec, o_rec], [l_tbl, r_tbl, o_tbl], [l_in, r_in, lm, rm, jn_up], [{"name": "out", "node": jn_up["id"]}], [])
    add_case("join-dual-upstream-fault", up_doc, [
        # 左上游越界（x=5 -> 6）
        {"left_t": pad_slots([{"id": "L1", "k": "A", "x": 5}], 2, dl), "right_t": pad_slots([{"rid": "R1", "k": "A", "y": 1}], 2, dr)},
        # 右上游越界（y=5 -> 6）
        {"left_t": pad_slots([{"id": "L1", "k": "A", "x": 1}], 2, dl), "right_t": pad_slots([{"rid": "R1", "k": "A", "y": 5}], 2, dr)},
        # 双上游正常且匹配
        {"left_t": pad_slots([{"id": "L1", "k": "A", "x": 2}], 2, dl), "right_t": pad_slots([{"rid": "R1", "k": "A", "y": 2}], 2, dr)},
    ])

    # 4. 复合键 + Option<Int> 连接键（None == None 匹配，None != Some(1)）
    opt_i5 = {"kind": "option", "inner": i5}
    cl_rec = IR["record_type"]([field("id", IR["TEXT"]), field("k1", IR["TEXT"]), field("k2", opt_i5)])
    cr_rec = IR["record_type"]([field("rid", IR["TEXT"]), field("k1", IR["TEXT"]), field("k2", opt_i5), field("v", i5)])
    co_rec = IR["record_type"]([field("id", IR["TEXT"]), field("v", i5)])
    cl_tbl = identify("table-type", {"record_type": cl_rec["id"], "primary_key": ["id"], "capacity": "2"})
    cr_tbl = identify("table-type", {"record_type": cr_rec["id"], "primary_key": ["rid"], "capacity": "2"})
    co_tbl = identify("table-type", {"record_type": co_rec["id"], "primary_key": ["id"], "capacity": "2"})
    cl_in = identify("node", {"kind": "input", "port": "cl", "table_type": cl_tbl["id"]})
    cr_in = identify("node", {"kind": "input", "port": "cr", "table_type": cr_tbl["id"]})
    cjn = identify("node", {
        "kind": "lookup_join",
        "left": cl_in["id"],
        "right": cr_in["id"],
        "pairs": [{"left": "k1", "right": "k1"}, {"left": "k2", "right": "k2"}],
        "table_type": co_tbl["id"],
        "fields": [
            {"name": "id", "expression": {"op": "field", "record": {"op": "bound", "index": "0"}, "field": "id"}},
            {"name": "v", "expression": {"op": "field", "record": {"op": "bound", "index": "1"}, "field": "v"}},
        ],
    })
    c_doc = build_doc([], [cl_rec, cr_rec, co_rec], [cl_tbl, cr_tbl, co_tbl], [cl_in, cr_in, cjn], [{"name": "out", "node": cjn["id"]}], [])
    dcl = {"id": "L0", "k1": "A", "k2": None}
    dcr = {"rid": "R0", "k1": "A", "k2": None, "v": 0}
    add_case("join-composite-option-keys", c_doc, [
        # None == None 唯一匹配 -> 全部 False
        {"cl": pad_slots([{"id": "L1", "k1": "A", "k2": None}], 2, dcl), "cr": pad_slots([{"rid": "R1", "k1": "A", "k2": None, "v": 3}, {"rid": "R2", "k1": "A", "k2": {"some": 1}, "v": 4}], 2, dcr)},
        # Some(1) == Some(1) 唯一匹配 -> 全部 False
        {"cl": pad_slots([{"id": "L1", "k1": "A", "k2": {"some": 1}}], 2, dcl), "cr": pad_slots([{"rid": "R1", "k1": "A", "k2": None, "v": 3}, {"rid": "R2", "k1": "A", "k2": {"some": 1}, "v": 4}], 2, dcr)},
        # None vs Some(2) 不匹配 -> totality True
        {"cl": pad_slots([{"id": "L1", "k1": "A", "k2": None}], 2, dcl), "cr": pad_slots([{"rid": "R1", "k1": "A", "k2": {"some": 2}, "v": 4}], 2, dcr)},
        # 两个 None 冲突 -> multi-match totality True
        {"cl": pad_slots([{"id": "L1", "k1": "A", "k2": None}], 2, dcl), "cr": pad_slots([{"rid": "R1", "k1": "A", "k2": None, "v": 1}, {"rid": "R2", "k1": "A", "k2": None, "v": 2}], 2, dcr)},
    ])

    (dest / "cases.json").write_bytes(json.dumps({"cases": cases}, sort_keys=True).encode())


def verify(dest: Path):
    cases = json.loads((dest / "cases.json").read_bytes())["cases"]
    comparisons = 0
    queries = 0
    seen_true = 0
    seen_false = 0
    for case in cases:
        doc = json.loads((dest / case["ir"]).read_bytes())
        for t_idx, target in enumerate(case["targets"]):
            stem = dest / f"{case['name']}-{t_idx}"
            smt_bytes = stem.with_suffix(".smt2").read_bytes()
            symbols = json.loads(stem.with_suffix(".json").read_bytes())
            smt = CompactSmt(smt_bytes)
            assert {s["name"]: s["sort"] for s in symbols} == smt.symbols, case["name"]
            queries += 1
            for w_idx, world in enumerate(case["worlds"]):
                expected = case["expected"][w_idx][t_idx]
                interp = JoinInterpreter(doc, world)
                recomputed = interp.target_violated(target["definition"])
                assert expected == recomputed, f"oracle self-check drift on {case['name']}"
                got = smt.evaluate(interp.assignment(symbols))
                assert got == expected, (
                    case["name"],
                    target["definition"],
                    w_idx,
                    world,
                    expected,
                    got,
                )
                comparisons += 1
                if got:
                    seen_true += 1
                else:
                    seen_false += 1
    assert queries >= 20, f"expected >=20 queries, got {queries}"
    assert seen_true > 0 and seen_false > 0
    print(f"p3-join-semantics ok: queries={queries} comparisons={comparisons} true={seen_true} false={seen_false}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["generate", "verify"])
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    if args.mode == "generate":
        generate(args.directory)
    else:
        verify(args.directory)


if __name__ == "__main__":
    main()

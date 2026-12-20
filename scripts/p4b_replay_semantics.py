"""P4-B 独立有限观察：复用 P3 的 Python 值语义，增加动态位置与目标归因。"""
import copy
import json
from p3_query_semantics import FAULT, Interpreter

def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def typed(interpreter, ty, value):
    kind = ty["kind"]
    if kind in {"bool", "text"}:
        return {"kind": kind, "value": value}
    if kind == "int":
        return {"kind": kind, "value": str(value)}
    if kind == "fixed":
        return {"kind": kind, "coefficient": str(value), "scale": ty["scale"]}
    if kind == "enum":
        members = interpreter.enums[ty["enum_type"]]
        return {"kind": kind, "enum_type": ty["enum_type"], "member": members[value] if 0 <= value < len(members) else "invalid-enum-member"}
    if kind == "option":
        return {"kind": "none"} if value is None else {"kind": "some", "value": typed(interpreter, ty["inner"], value["some"])}
    return {"kind": "record", "record_type": ty["record_type"], "fields": [
        {"name": f["name"], "value": typed(interpreter, f["type"], value[f["name"]])}
        for f in interpreter.records[ty["record_type"]]["fields"]]}


def world_bytes(document, world):
    interpreter = Interpreter(document, world)
    entries = []
    for node in interpreter.nodes.values():
        if node["kind"] != "input":
            continue
        ty = interpreter.tables[node["table_type"]]
        rows = [s["row"] for s in world[node["port"]] if s["active"]]
        rows.sort(key=lambda r: tuple(r[k] for k in ty["primary_key"]))
        entries.append({"interface": node["port"], "table_type": node["table_type"], "rows": [
            typed(interpreter, {"kind": "record", "record_type": ty["record_type"]}, row) for row in rows]})
    return canonical(sorted(entries, key=lambda e: e["interface"]))



class Trace(Interpreter):
    def __init__(self, document, world):
        super().__init__(document, world)
        self.context, self.faults, self.ranges, self.instances = [], [], {}, {}
        self.causes, self.prepared, self.selected = {}, {}, {}
        self.depths = {}
        pending = set(self.nodes)
        while pending:
            def preds(n):
                node = self.nodes[n]
                if node["kind"] == "input":
                    return ()
                if node["kind"] == "lookup_join":
                    return (node["left"], node["right"])
                return (node["source"],)

            ready = sorted(n for n in pending if all(p in self.depths for p in preds(n)))
            assert ready
            for n in ready:
                ps = preds(n)
                self.depths[n] = 0 if not ps else max(self.depths[p] for p in ps) + 1
                pending.remove(n)
        self.order = sorted(self.nodes, key=lambda n: (self.depths[n], n))

    def key(self, node, row):
        table = self.tables[self.nodes[node]["table_type"]]
        types = {f["name"]: f["type"] for f in self.records[table["record_type"]]["fields"]}
        return [typed(self, types[k], row[k]) for k in table["primary_key"]]

    def location(self, anchor, path):
        return {"anchor": anchor, "path": list(path), "context": copy.deepcopy(self.context)}

    def expr(self, e, env, anchor, path):
        op = e["op"]
        if op in {"int_add", "int_sub", "fixed_add", "fixed_sub"}:
            key = (anchor, path)
            self.instances[key] = self.instances.get(key, 0) + 1
            if op.endswith("add"):
                a, b = [self.expr(v, env, anchor, (*path, "values", str(i))) for i, v in enumerate(e["values"])]
            else:
                a, b = [self.expr(e[k], env, anchor, (*path, k)) for k in ["left", "right"]]
            if a is FAULT or b is FAULT:
                return FAULT
            n = a + b if op.endswith("add") else a - b
            ty = e["result_type"]
            if not int(ty["lower"]) <= n <= int(ty["upper"]):
                location = self.location(anchor, path)
                self.faults.append(location)
                self.ranges.setdefault(key, {"kind": "numeric-range", "location": location,
                    "operands": [typed(self, ty, a), typed(self, ty, b)],
                    "mathematical_value": typed(self, ty, n), "result_type": ty})
                return FAULT
            return n
        if op in {"count_where", "sum_where"}:
            key = (anchor, path)
            self.instances[key] = self.instances.get(key, 0) + 1
            node = self.interfaces[(e["table"]["kind"], e["table"]["name"])]
            table = self.node(node)
            if table is FAULT:
                return FAULT
            matched, total, sub_fault = 0, 0, False
            for row in table:
                self.context.append({"node": node, "key": self.key(node, row)})
                pred = self.expr(e["predicate"], [row, *env], anchor, (*path, "predicate"))
                if pred is FAULT:
                    sub_fault = True
                elif pred is True:
                    matched += 1
                    if op == "sum_where":
                        val = self.expr(e["value"], [row, *env], anchor, (*path, "value"))
                        if val is FAULT:
                            sub_fault = True
                        else:
                            total += val
                self.context.pop()
            if sub_fault:
                return FAULT
            n = matched if op == "count_where" else total
            ty = e["result_type"]
            if not int(ty["lower"]) <= n <= int(ty["upper"]):
                location = self.location(anchor, path)
                self.faults.append(location)
                self.ranges.setdefault(key, {
                    "kind": "numeric-range",
                    "location": location,
                    "matched_rows": str(matched),
                    "mathematical_value": typed(self, ty, n),
                    "result_type": ty,
                })
                return FAULT
            return n
        if op == "forall_rows":
            node = self.interfaces[(e["table"]["kind"], e["table"]["name"])]
            table = self.node(node)
            if table is FAULT:
                return FAULT
            values = []
            for row in table:
                self.context.append({"node": node, "key": self.key(node, row)})
                values.append(self.expr(e["body"], [row, *env], anchor, (*path, "body")))
                self.context.pop()
            return FAULT if any(v is FAULT for v in values) else all(values)
        return super().expr(e, env, anchor, path)

    def node(self, ident):
        if ident in self.computed:
            return self.computed[ident]
        node = self.nodes[ident]
        if node["kind"] == "input":
            rows = [s["row"] for s in self.world[node["port"]] if s["active"]]
        elif node["kind"] == "lookup_join":
            left_id, right_id = node["left"], node["right"]
            left_rows = self.node(left_id)
            right_rows = self.node(right_id)
            if left_rows is FAULT:
                self.causes[ident] = {"kind": "dependency", "node": ident, "source": left_id, "cause": self.causes[left_id]}
                self.computed[ident] = FAULT
                return FAULT
            if right_rows is FAULT:
                self.causes[ident] = {"kind": "dependency", "node": ident, "source": right_id, "cause": self.causes[right_id]}
                self.computed[ident] = FAULT
                return FAULT
            rows, first_cause = [], None
            for left_row in left_rows:
                matched = [
                    r for r in right_rows
                    if all(left_row[p["left"]] == r[p["right"]] for p in node["pairs"])
                ]
                if len(matched) != 1:
                    if first_cause is None:
                        first_cause = {
                            "kind": "join-match",
                            "node": ident,
                            "left_key": self.key(left_id, left_row),
                            "matches": str(len(matched)),
                            "right_keys": [self.key(right_id, r) for r in matched],
                        }
                    continue
                right_row = matched[0]
                self.context.append({"node": left_id, "key": self.key(left_id, left_row)})
                self.context.append({"node": right_id, "key": self.key(right_id, right_row)})
                fault_at = len(self.faults)
                values = {
                    f["name"]: self.expr(f["expression"], [left_row, right_row], ident, ("fields", str(i), "expression"))
                    for i, f in enumerate(node["fields"])
                }
                self.context.pop()
                self.context.pop()
                if len(self.faults) > fault_at:
                    if first_cause is None:
                        first_cause = {"kind": "range", "location": self.faults[fault_at]}
                else:
                    rows.append(values)
            if first_cause is not None:
                self.causes[ident] = first_cause
                self.computed[ident] = FAULT
                return FAULT
            self.prepared[ident], self.selected[ident] = rows, left_rows
        elif node["kind"] == "group":
            source = self.node(node["source"])
            if source is FAULT:
                self.causes[ident] = {"kind": "dependency", "node": ident, "source": node["source"], "cause": self.causes[node["source"]]}
                self.computed[ident] = FAULT
                return FAULT
            out_table = self.tables[node["table_type"]]
            out_fields = {f["name"]: f["type"] for f in self.records[out_table["record_type"]]["fields"]}
            buckets = {}
            for row in source:
                gk = tuple(row[k["source_field"]] for k in node["keys"])
                buckets.setdefault(gk, []).append(row)
            rows, first_cause = [], None
            for gk in sorted(buckets):
                group_rows = buckets[gk]
                typed_key = [typed(self, out_fields[k["name"]], group_rows[0][k["source_field"]]) for k in node["keys"]]
                self.context.append({"node": ident, "key": typed_key})
                out_row = {k["name"]: group_rows[0][k["source_field"]] for k in node["keys"]}
                group_failed = False
                for agg_idx, agg in enumerate(node["aggregates"]):
                    path = ("aggregates", str(agg_idx))
                    rkey = (ident, path)
                    self.instances[rkey] = self.instances.get(rkey, 0) + 1
                    n = len(group_rows) if agg["kind"] == "count" else sum(r[agg["field"]] for r in group_rows)
                    ty = out_fields[agg["name"]]
                    if not int(ty["lower"]) <= n <= int(ty["upper"]):
                        location = self.location(ident, path)
                        self.faults.append(location)
                        self.ranges.setdefault(rkey, {
                            "kind": "numeric-range",
                            "location": location,
                            "matched_rows": str(len(group_rows)),
                            "mathematical_value": typed(self, ty, n),
                            "result_type": ty,
                        })
                        if first_cause is None:
                            first_cause = {"kind": "range", "location": location}
                        group_failed = True
                    else:
                        out_row[agg["name"]] = n
                self.context.pop()
                if not group_failed:
                    rows.append(out_row)
            if first_cause is not None:
                self.causes[ident] = first_cause
                self.computed[ident] = FAULT
                return FAULT
            self.prepared[ident], self.selected[ident] = rows, source
        else:
            source = self.node(node["source"])
            if source is FAULT:
                self.causes[ident] = {"kind": "dependency", "node": ident, "source": node["source"], "cause": self.causes[node["source"]]}
                self.computed[ident] = FAULT
                return FAULT
            rows, chosen, fault_at = [], [], len(self.faults)
            for row in source:
                self.context.append({"node": node["source"], "key": self.key(node["source"], row)})
                if node["kind"] == "filter":
                    keep = self.expr(node["predicate"], [row], ident, ("predicate",))
                    if keep is True:
                        rows.append(row)
                        chosen.append(row)
                else:
                    values = {f["name"]: self.expr(f["expression"], [row], ident, ("fields", str(i), "expression")) for i, f in enumerate(node["fields"])}
                    rows.append(values)
                    chosen.append(row)
                self.context.pop()
            if len(self.faults) > fault_at:
                self.causes[ident] = {"kind": "range", "location": self.faults[fault_at]}
                self.computed[ident] = FAULT
                return FAULT
            self.prepared[ident], self.selected[ident] = rows, chosen
        table = self.tables[node["table_type"]]
        rows.sort(key=lambda r: tuple(r[k] for k in table["primary_key"]))
        if len(rows) > int(table["capacity"]):
            self.causes[ident] = {"kind": "capacity", "node": ident, "actual_rows": str(len(rows)), "declared_capacity": table["capacity"]}
            self.computed[ident] = FAULT
        else:
            self.computed[ident] = rows
        return self.computed[ident]


def invalid_value(i, ty, value, path=()):
    kind = ty["kind"]
    if kind in {"int", "fixed"} and not int(ty["lower"]) <= value <= int(ty["upper"]):
        return list(path), "range"
    if kind == "enum" and not 0 <= value < len(i.enums[ty["enum_type"]]):
        return list(path), "enum-member"
    if kind == "option" and value is not None:
        return invalid_value(i, ty["inner"], value["some"], path)
    if kind == "record":
        for f in i.records[ty["record_type"]]["fields"]:
            bad = invalid_value(i, f["type"], value[f["name"]], (*path, f["name"]))
            if bad:
                return bad
    return None


def observe(document, world, target):
    i = Trace(document, world)
    for node in sorted((n for n in i.nodes.values() if n["kind"] == "input"), key=lambda n: n["port"]):
        rows = [s["row"] for s in world[node["port"]] if s["active"]]
        table = i.tables[node["table_type"]]
        rows.sort(key=lambda r: tuple(r[k] for k in table["primary_key"]))
        bad_rows, path, reason = [], [], None
        for index, row in enumerate(rows):
            bad = invalid_value(i, {"kind": "record", "record_type": table["record_type"]}, row)
            if bad:
                path, reason = bad
                bad_rows = [str(index)]
                break
        if reason is None and len(rows) > int(table["capacity"]):
            reason = "capacity"
        if reason is None:
            keys = [tuple(r[k] for k in table["primary_key"]) for r in rows]
            for n in range(1, len(keys)):
                if keys[n - 1] == keys[n]:
                    bad_rows, reason = [str(n - 1), str(n)], "duplicate-key"
                    break
        if reason:
            return {"kind": "input-rejected", "interface": node["port"], "rows": bad_rows, "path": path, "reason": reason}
    first = None
    for c in document["contracts"]:
        if c["definition"].get("role") == "assume":
            start = len(i.faults)
            value = i.expr(c["definition"]["expression"], [], c["id"], ("expression",))
            if value is not True and first is None:
                first = {"kind": "pre-rejected", "contract": c["id"], "reason": "fault" if value is FAULT else "false",
                         "location": i.faults[start] if value is FAULT else i.location(c["id"], ("expression",))}
    if first:
        return first
    for node in i.order:
        i.node(node)
    kind, subject = target["kind"], target["subject"]["id"]
    witness = None
    if kind in {"numeric-range", "contract-guarantee"}:
        contract = next((c for c in document["contracts"] if c["id"] == subject), None)
        program_ok = all(v is not FAULT for v in i.computed.values())
        start = len(i.faults)
        value = i.expr(contract["definition"]["expression"], [], subject, ("expression",)) if contract and contract["definition"].get("role") == "guarantee" and program_ok else None
        if kind == "numeric-range":
            key = (subject, tuple(target["subject"]["path"]))
            witness = i.ranges.get(key)
            detail = {"kind": kind, "instances": str(i.instances.get(key, 0))}
        else:
            detail = {"kind": kind, "contract": subject, "program_ok": True, "formula_ok": True, "value": True}
            if not program_ok:
                witness = {"kind": kind, "contract": subject, "reason": "program-fault", "cause": next(i.causes[n] for n in i.order if n in i.causes)}
            elif value is not True:
                witness = {"kind": kind, "contract": subject, "reason": "formula-fault" if value is FAULT else "false",
                           "cause": i.faults[start] if value is FAULT else i.location(subject, ("expression",))}
    elif kind == "totality":
        detail = {"kind": kind, "node": subject, "ok": True}
        if i.computed[subject] is FAULT:
            witness = {"kind": kind, "node": subject, "cause": i.causes[subject]}
    else:
        detail = {"kind": kind, "node": subject, "ready": subject in i.prepared}
        if subject not in i.prepared:
            detail["cause"] = i.causes[subject]
        else:
            node = i.nodes[subject]
            table = i.tables[node["table_type"]]
            rows = i.prepared[subject]
            keys = [tuple(r[k] for k in table["primary_key"]) for r in rows]
            if kind == "key-cardinality":
                detail.update(unique=True, capacity=True)
                for n in range(1, len(keys)):
                    if keys[n - 1] == keys[n]:
                        witness = {"kind": kind, "node": subject, "reason": "duplicate-key", "rows": [str(n - 1), str(n)], "key": i.key(subject, rows[n])}
                        break
                if witness is None and len(rows) > int(table["capacity"]):
                    witness = {"kind": kind, "node": subject, "reason": "capacity", "actual_rows": str(len(rows)), "declared_capacity": table["capacity"]}
            elif kind == "group-conservation":
                detail.update(per_group=True, global_ok=True)
                detail["global"] = detail.pop("global_ok")
                # 独立复算逐组与全局守恒。
                buckets = {}
                for row in i.selected[subject]:
                    gk = tuple(row[k["source_field"]] for k in node["keys"])
                    buckets.setdefault(gk, []).append(row)
                for out_row in rows:
                    gk = tuple(out_row[k["name"]] for k in node["keys"])
                    group_rows = buckets.get(gk, [])
                    for agg in node["aggregates"]:
                        exp = len(group_rows) if agg["kind"] == "count" else sum(r[agg["field"]] for r in group_rows)
                        assert out_row[agg["name"]] == exp
                for agg in node["aggregates"]:
                    exp = len(i.selected[subject]) if agg["kind"] == "count" else sum(r[agg["field"]] for r in i.selected[subject])
                    assert sum(r[agg["name"]] for r in rows) == exp
            else:
                detail.update(forward=True, backward=True)
                if node["kind"] == "group":
                    expected = sorted(set(tuple(r[k["source_field"]] for k in node["keys"]) for r in i.selected[subject]))
                else:
                    mapping = {f["name"]: f["expression"]["field"] for f in node.get("fields", []) if f["name"] in table["primary_key"]}
                    expected = [tuple(r[mapping.get(k, k)] for k in table["primary_key"]) for r in i.selected[subject]]
                # Full legal inputs preserve these keys; local injected relations are tested separately.
                assert all(keys.count(k) == 1 for k in expected) and all(expected.count(k) == 1 for k in keys)
    return {"kind": "target-violated", "witness": witness} if witness else {"kind": "target-not-violated", "observation": detail}


def _check_wf(trace, world):
    for node in sorted((n for n in trace.nodes.values() if n["kind"] == "input"), key=lambda n: n["port"]):
        rows = [s["row"] for s in world[node["port"]] if s["active"]]
        table = trace.tables[node["table_type"]]
        rows.sort(key=lambda r: tuple(r[k] for k in table["primary_key"]))
        bad_rows, path, reason = [], [], None
        for index, row in enumerate(rows):
            bad = invalid_value(trace, {"kind": "record", "record_type": table["record_type"]}, row)
            if bad:
                path, reason = bad
                bad_rows = [str(index)]
                break
        if reason is None and len(rows) > int(table["capacity"]):
            reason = "capacity"
        if reason is None:
            keys = [tuple(r[k] for k in table["primary_key"]) for r in rows]
            for n in range(1, len(keys)):
                if keys[n - 1] == keys[n]:
                    bad_rows, reason = [str(n - 1), str(n)], "duplicate-key"
                    break
        if reason:
            return {"kind": "input-rejected", "interface": node["port"], "rows": bad_rows, "path": path, "reason": reason}
    return None


def _check_pre(trace, document):
    first = None
    for c in document["contracts"]:
        if c["definition"].get("role") == "assume":
            start = len(trace.faults)
            value = trace.expr(c["definition"]["expression"], [], c["id"], ("expression",))
            if value is not True and first is None:
                first = {
                    "kind": "pre-rejected",
                    "contract": c["id"],
                    "reason": "fault" if value is FAULT else "false",
                    "location": trace.faults[start] if value is FAULT else trace.location(c["id"], ("expression",)),
                }
    return first


def _type_contains_sensitive(trace, ty):
    if ty["kind"] == "option":
        return _type_contains_sensitive(trace, ty["inner"])
    if ty["kind"] == "record":
        for f in trace.records[ty["record_type"]]["fields"]:
            if f["label"] == "sensitive" or _type_contains_sensitive(trace, f["type"]):
                return True
    return False


def _first_raw_diff(trace, ty, lv, rv, path=()):
    kind = ty["kind"]
    if kind == "record":
        for f in trace.records[ty["record_type"]]["fields"]:
            d = _first_raw_diff(trace, f["type"], lv[f["name"]], rv[f["name"]], (*path, f["name"]))
            if d is not None:
                return d
        return None
    if kind == "option":
        if lv is None and rv is None:
            return None
        if lv is None or rv is None:
            return list(path)
        return _first_raw_diff(trace, ty["inner"], lv["some"], rv["some"], path)
    return None if lv == rv else list(path)


def _compare_input_public(trace, rty, lv, rv, port, key_json, changed, path=()):
    for f in trace.records[rty]["fields"]:
        fpath = (*path, f["name"])
        lf, rf = lv[f["name"]], rv[f["name"]]
        if f["label"] == "sensitive":
            if lf != rf:
                changed.append({"interface": port, "key": key_json, "path": list(fpath)})
            continue
        err = _compare_public_value(trace, f["type"], lf, rf, port, key_json, changed, fpath)
        if err is not None:
            return err
    return None


def _compare_public_value(trace, ty, lv, rv, port, key_json, changed, path):
    kind = ty["kind"]
    if kind == "record":
        return _compare_input_public(trace, ty["record_type"], lv, rv, port, key_json, changed, path)
    if kind == "option":
        if lv is None and rv is None:
            return None
        if lv is None or rv is None:
            return {"kind": "pair-not-public-equivalent", "interface": port, "reason": "public-field-mismatch", "key": key_json, "path": list(path)}
        return _compare_public_value(trace, ty["inner"], lv["some"], rv["some"], port, key_json, changed, path)
    if lv != rv:
        return {"kind": "pair-not-public-equivalent", "interface": port, "reason": "public-field-mismatch", "key": key_json, "path": list(path)}
    return None


def _compare_output_record(left, right, rty, lv, rv, contract_id, output_name, key_json, path=()):
    for f in left.records[rty]["fields"]:
        fpath = (*path, f["name"])
        lf, rf = lv[f["name"]], rv[f["name"]]
        if f["label"] == "sensitive":
            if lf != rf:
                return {
                    "kind": "noninterference",
                    "contract": contract_id,
                    "reason": "field-value-mismatch",
                    "output": output_name,
                    "key": key_json,
                    "path": list(fpath),
                    "field_label": "sensitive",
                    "values_redacted": True,
                }
            continue
        err = _compare_output_public_value(left, right, f["type"], lf, rf, contract_id, output_name, key_json, fpath)
        if err is not None:
            return err
    return None


def _compare_output_public_value(left, right, ty, lv, rv, contract_id, output_name, key_json, path):
    kind = ty["kind"]
    if kind == "record":
        return _compare_output_record(left, right, ty["record_type"], lv, rv, contract_id, output_name, key_json, path)
    if kind == "option":
        if lv is None and rv is None:
            return None
        if lv is None or rv is None:
            redacted = _type_contains_sensitive(left, ty)
            w = {
                "kind": "noninterference",
                "contract": contract_id,
                "reason": "field-value-mismatch",
                "output": output_name,
                "key": key_json,
                "path": list(path),
                "field_label": "public",
                "values_redacted": redacted,
            }
            if not redacted:
                w["left_value"] = typed(left, ty, lv)
                w["right_value"] = typed(right, ty, rv)
            return w
        return _compare_output_public_value(left, right, ty["inner"], lv["some"], rv["some"], contract_id, output_name, key_json, path)
    if lv != rv:
        return {
            "kind": "noninterference",
            "contract": contract_id,
            "reason": "field-value-mismatch",
            "output": output_name,
            "key": key_json,
            "path": list(path),
            "field_label": "public",
            "values_redacted": False,
            "left_value": typed(left, ty, lv),
            "right_value": typed(right, ty, rv),
        }
    return None


def observe_noninterference(document, world_left, world_right, target):
    assert target["kind"] == "noninterference"
    contract_id = target["subject"]["id"]
    contract = next(c["definition"] for c in document["contracts"] if c["id"] == contract_id)
    contract_inputs = set(contract["inputs"])
    contract_outputs = list(contract["outputs"])

    left = Trace(document, world_left)
    right = Trace(document, world_right)

    rej = _check_wf(left, world_left)
    if rej is not None:
        rej["side"] = "left"
        return rej
    rej = _check_wf(right, world_right)
    if rej is not None:
        rej["side"] = "right"
        return rej

    pre = _check_pre(left, document)
    if pre is not None:
        pre["side"] = "left"
        return pre
    pre = _check_pre(right, document)
    if pre is not None:
        pre["side"] = "right"
        return pre

    changed_sensitive = []
    for port, node_id in sorted((n["port"], nid) for nid, n in left.nodes.items() if n["kind"] == "input"):
        in_scope = port in contract_inputs
        table = left.tables[left.nodes[node_id]["table_type"]]
        lrows = left.node(node_id)
        rrows = right.node(node_id)
        if len(lrows) != len(rrows):
            return {
                "kind": "pair-not-public-equivalent",
                "interface": port,
                "reason": "row-count" if in_scope else "undeclared-input-mismatch",
                "key": [],
                "path": [],
            }
        for lr, rr in zip(lrows, rrows):
            lk_raw = tuple(lr[k] for k in table["primary_key"])
            rk_raw = tuple(rr[k] for k in table["primary_key"])
            lk_json = left.key(node_id, lr)
            if lk_raw != rk_raw:
                return {
                    "kind": "pair-not-public-equivalent",
                    "interface": port,
                    "reason": "key-mismatch" if in_scope else "undeclared-input-mismatch",
                    "key": lk_json,
                    "path": [],
                }
            if not in_scope:
                diff = _first_raw_diff(left, {"kind": "record", "record_type": table["record_type"]}, lr, rr)
                if diff is not None:
                    return {
                        "kind": "pair-not-public-equivalent",
                        "interface": port,
                        "reason": "undeclared-input-mismatch",
                        "key": lk_json,
                        "path": diff,
                    }
            else:
                err = _compare_input_public(left, table["record_type"], lr, rr, port, lk_json, changed_sensitive)
                if err is not None:
                    return err

    for node in left.order:
        left.node(node)
    for node in right.order:
        right.node(node)

    left_fault = next((left.causes[n] for n in left.order if n in left.causes), None)
    right_fault = next((right.causes[n] for n in right.order if n in right.causes), None)
    if (left_fault is None) != (right_fault is None):
        return {
            "kind": "target-violated",
            "witness": {
                "kind": "noninterference",
                "contract": contract_id,
                "reason": "termination-mismatch",
                "left_ok": left_fault is None,
                "right_ok": right_fault is None,
                "cause": left_fault if left_fault is not None else right_fault,
            },
        }
    if left_fault is not None and right_fault is not None:
        return {
            "kind": "target-not-violated",
            "observation": {
                "kind": "noninterference",
                "contract": contract_id,
                "program_ok": False,
                "left_cause": left_fault,
                "right_cause": right_fault,
                "changed_sensitive_locations": changed_sensitive,
            },
        }

    for output_name in contract_outputs:
        node_id = left.interfaces[("output", output_name)]
        table = left.tables[left.nodes[node_id]["table_type"]]
        lrows = left.computed[node_id]
        rrows = right.computed[node_id]
        li, ri = 0, 0
        while li < len(lrows) and ri < len(rrows):
            lk = tuple(lrows[li][k] for k in table["primary_key"])
            rk = tuple(rrows[ri][k] for k in table["primary_key"])
            if lk < rk:
                return {
                    "kind": "target-violated",
                    "witness": {
                        "kind": "noninterference",
                        "contract": contract_id,
                        "reason": "row-presence-mismatch",
                        "output": output_name,
                        "key": left.key(node_id, lrows[li]),
                        "left_present": True,
                        "right_present": False,
                    },
                }
            if lk > rk:
                return {
                    "kind": "target-violated",
                    "witness": {
                        "kind": "noninterference",
                        "contract": contract_id,
                        "reason": "row-presence-mismatch",
                        "output": output_name,
                        "key": right.key(node_id, rrows[ri]),
                        "left_present": False,
                        "right_present": True,
                    },
                }
            li += 1
            ri += 1
        if li < len(lrows):
            return {
                "kind": "target-violated",
                "witness": {
                    "kind": "noninterference",
                    "contract": contract_id,
                    "reason": "row-presence-mismatch",
                    "output": output_name,
                    "key": left.key(node_id, lrows[li]),
                    "left_present": True,
                    "right_present": False,
                },
            }
        if ri < len(rrows):
            return {
                "kind": "target-violated",
                "witness": {
                    "kind": "noninterference",
                    "contract": contract_id,
                    "reason": "row-presence-mismatch",
                    "output": output_name,
                    "key": right.key(node_id, rrows[ri]),
                    "left_present": False,
                    "right_present": True,
                },
            }
        for lr, rr in zip(lrows, rrows):
            key_json = left.key(node_id, lr)
            witness = _compare_output_record(left, right, table["record_type"], lr, rr, contract_id, output_name, key_json)
            if witness is not None:
                return {"kind": "target-violated", "witness": witness}

    return {
        "kind": "target-not-violated",
        "observation": {
            "kind": "noninterference",
            "contract": contract_id,
            "program_ok": True,
            "outputs_checked": contract_outputs,
            "changed_sensitive_locations": changed_sensitive,
        },
    }

#!/usr/bin/env python3
"""离线核对 v0.6 实际查询、绑定、短名、可达图与具体赋值。无需 solver 或导出目录。"""
from collections import Counter
import io
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tomllib

from p3_query_semantics import FAULT, Interpreter
from select_slot_semantics import _examples, independent_smt

if not __debug__:
    raise RuntimeError("请启用断言")

ROOT = Path(__file__).resolve().parents[1]
REVIEW = runpy.run_path(str(ROOT / "scripts/review-select-slots.py"))
P2 = runpy.run_path(str(ROOT / "scripts/generate-p2-profile-review.py"))
digest = P2["raw_digest"]
canonical = P2["canonical"]
LABELS = ("guarantee", "revisit", "protected_count")
RULES = "sha256:cd5b0c915f345e903879382c2a1ab52179a28a5fccf8723544f0b46826eedf7c"
CORRECT = {
    "guarantee": "sha256:12074353ff4709c5822c6dbf9c3ebdb196b2bdb78d268372d814636766f10df8",
    "revisit": "sha256:5addc5e1d8b53e0537c5e1d576315c8190e173a1ad831a54ca983c505ba5a1b0",
    "protected_count": "sha256:caaea8c11a1fcea379499991794fd40422ccacf437f159591d84d80732a3e0ab",
}


def sources():
    # 只复用手写变体，不执行旧试算的临时插桩。
    cases = dict(REVIEW["variants"]())
    assert len(cases) == 8
    replace = REVIEW["replace_once"]
    extra = replace(cases["correct"], "calls: public Count", "probe: public Text, calls: public Count")
    full = replace(extra, "lookup(g.bucket)", "lookup(g.probe)")
    assert full.count("capacity(100)") == 2
    return {**cases, "probe_full": full, "probe": full.replace("capacity(100)", "capacity(2)")}


def field(key, level=0):
    return {"op": "field", "record": {"op": "bound", "index": str(level)}, "field": key}


def positions(doc, name):
    """按本组原件的类型、绑定与规范树确定两个查找和三个目标位置。"""
    probe = name in {"probe", "probe_full"}
    assert REVIEW["eligible"](doc) is (not probe)
    ir = Interpreter(doc, {})
    port, = doc["outputs"]
    mapped = ir.nodes[port["node"]]
    filtered = ir.nodes[mapped["source"]]
    source = ir.nodes[filtered["source"]]
    assert len(ir.nodes) == 3 and [n["kind"] for n in (source, filtered, mapped)] == ["input", "filter", "map"]
    assert (source["port"], port["name"]) == ("summary", "review")
    assert source["table_type"] == filtered["table_type"]
    capacity = 2 if name == "probe" else 100
    count = {"kind": "int", "lower": "0", "upper": "100"}

    def fields(node, names):
        table = ir.tables[node["table_type"]]
        assert table["primary_key"] == ["bucket"] and int(table["capacity"]) == capacity
        types = {f["name"]: f["type"] for f in ir.records[table["record_type"]]["fields"]}
        assert list(types) == names
        for key, ty in types.items():
            assert ty == ({"kind": "text"} if key in {"bucket", "probe"} else count)
        return [ty["kind"].title() for ty in types.values()]

    sorts = fields(source, ["bucket", "calls", "first", "minimum", "normal"] + (["probe"] if probe else []))
    fields(mapped, ["bucket", "protected_count", "revisit"])
    assert {f["name"]: f["expression"] for f in mapped["fields"]}["bucket"] == field("bucket")
    guarantee, = [c for c in doc["contracts"] if c["definition"]["role"] == "guarantee"]
    expr = guarantee["definition"]["expression"]
    assert expr["op"] == "forall_rows" and expr["table"] == {"kind": "input", "name": source["port"]}
    ops = REVIEW["operations"]
    assert len(list(ops(doc, "lookup"))) == len(list(ops(expr, "match_option"))) == 2
    assert len(list(ops(expr, "forall_rows"))) == 1
    body = expr["body"]
    assert body["op"] == "if"
    for branch in ("then", "else"):
        key = "probe" if probe and branch == "then" else "bucket"
        arm = body[branch]
        assert arm["op"] == "match_option"
        assert arm["subject"] == {"op": "lookup", "keys": [field(key)],
                                  "table": {"kind": "output", "name": port["name"]}}
        assert arm["none"] == {"op": "literal_bool", "value": branch == "else"}
    assert body["else"]["some"] == {"op": "literal_bool", "value": False}
    checks = body["then"]["some"]
    assert checks["op"] == "and" and len(checks["values"]) == 2
    paths = {"guarantee": ()}
    for i, check in enumerate(checks["values"]):
        key = check["left"]["field"]
        assert check["op"] == "eq" and check["left"] == field(key)
        sub = check["right"]
        assert sub["op"] == "int_sub" and sub["result_type"] == count
        for side in ("left", "right"):
            assert sub[side] == field(sub[side]["field"], 1)
        paths[key] = ("expression", "body", "then", "some", "values", str(i), "right")
    assert set(paths) == set(LABELS)
    if name == "strict":
        assert paths["protected_count"][-2] == "0"
    return guarantee["id"], paths, expected_symbols(capacity, sorts)


def expected_symbols(capacity, sorts):
    # 原构造最初是 false、true、唯一空串。每行在活动位和各列之后，
    # 每个有界整数有 2 常量、2 比较、1 合取及 2 蕴含项，再有整行合取及活动蕴含。
    free = {"2": ("Text", {"kind": "text", "value": ""})}
    stride = 1 + len(sorts) + 7 * sorts.count("Int") + 3
    for i in range(capacity):
        for j, sort in enumerate(["Bool", *sorts]):
            origin = {"kind": "input", "interface": "summary", "slot": str(i),
                      "component": str(j - 1) if j else "active"}
            free[str(3 + stride * i + j)] = sort, origin
    width = len(str(len(free) - 1))
    return [{"name": f"s{i:0{width}}", "sort": free[k][0], "origin": free[k][1]}
            for i, k in enumerate(sorted(free))]


def materials(name, ir, manifest):
    doc = json.loads(ir)
    assert canonical(doc).encode() == ir
    document_id = P2["identity"]("axiom-ir-v0.2:document", doc)
    definitions = P2["proposed_definitions"](doc, document_id)
    case = dict(ir=doc, ir_artifact=digest(ir), ir_document_digest=document_id, definitions=definitions)
    assert canonical(P2["obligation_set"](case)).encode() == manifest
    assert len(definitions) == (15 if name == "strict" else 16)
    ident, paths, symbols = positions(doc, name)
    by_path = {tuple(s.get("path", [])): item for item in definitions
               if (s := item["definition"]["subject"]).get("id") == ident}
    assert set(by_path) == set(paths.values())
    targets = [by_path[paths[k]] for k in LABELS]
    assert [t["definition"]["kind"] for t in targets] == ["contract-guarantee", "numeric-range", "numeric-range"]
    if name == "correct":
        assert digest(manifest) == "sha256:0f98913f7e547dcb80fcbe1af55518091e8507ccc37dddd799f8b2f5bb1281bd"
        assert [t["id"] for t in targets] == ["sha256:" + h for h in REVIEW["IDS"]]
    binding = {
        "ir_artifact": digest(ir), "ir_document_digest": document_id,
        "obligation_set_artifact": digest(manifest),
        "semantics_digest": digest((ROOT / "docs/semantics/keyed-finite-table-semantics-v0.2.md").read_bytes()),
        "generator": digest((ROOT / "crates/axiom-ir/examples/offline_review/main.rs").read_bytes()),
        "encoding_profile": "axiom-p3-map-filter-query-v0.6",
        "artifact_type": "axiom-smtlib2-qf-uflia-query0.4", "dialect": "SMT-LIB-2.6/QF_UFLIA",
        "query_rules": digest((ROOT / "docs/query/map-filter-query-v0.6.md").read_bytes()),
    }
    assert "sha256:" + doc["semantics"]["sha256"] == binding["semantics_digest"]
    assert binding["query_rules"] == RULES
    return doc, targets, symbols, binding


class Observed(Interpreter):
    """在独立逐行解释时记录实际分支、命中和保证内的范围可达性。"""
    def __init__(self, doc, rows):
        super().__init__(doc, {"summary": rows})
        self.formulas = {}
        self.events = Counter()

    def expr(self, e, env, anchor, path):
        result = super().expr(e, env, anchor, path)
        if e["op"] == "forall_rows":
            self.formulas[anchor] = result
        elif e["op"] == "lookup":
            self.events[path[-2], result is not None] += 1
        elif e["op"] == "int_sub" and path[0] == "expression":
            self.events[path] += 1
        elif e["op"] == "eq" and result is False:
            self.events["false", e["left"]["field"]] += 1
        return result


def examples(variant):
    if variant == "probe":
        for label, normal, active, fail in [("cross-hit", 2, True, False), ("cross-value", 3, True, True),
                                            ("inactive-target", 2, False, True)]:
            rows = [{"active": flag, "row": dict(bucket=k, probe="B", calls=3, normal=n, first=1, minimum=2)}
                    for k, n, flag in [("A", normal, True), ("B", 2, active)]]
            yield label, rows, [fail, False, False]
        return
    for label, rows, violations in _examples():
        failed = variant in violations
        revisit = variant == "contract_fault" or (
            variant == "strict" and label not in {"first-equal", "inactive-alias"})
        yield label, rows, [failed, failed and revisit, failed and variant == "protected_fault"]


def concrete_cases(variant, doc, targets, symbols):
    assume, = [c["id"] for c in doc["contracts"] if c["definition"]["role"] == "assume"]
    guarantee, *ranges = [t["definition"]["subject"] for t in targets]
    status = {True: "true", False: "false", FAULT: "fault", None: "skip"}
    for label, rows, expected in examples(variant):
        ir = Observed(doc, rows)
        actual = ir.results(targets)
        assert actual == expected, (variant, label, rows, actual, expected)
        wf, pre = ir.wf(), ir.formulas.get(assume)
        ok = all(v is not FAULT for v in ir.computed.values()) if wf else None
        result = ir.formulas.get(guarantee["id"])
        assert wf == (label not in {"duplicate-active", "outside-domain"})
        assert pre is ((label != "pre-false") if wf else None)
        # Pre 为假仍记录严格解释结果。calls=1、normal=2 在映射中越界；
        # strict 的映射直接取 calls，故两项保证内减法都能到达且越界。
        map_fault = variant == "map_fault" and expected[0]
        assert (ok is False) == (map_fault or (pre is False and variant != "strict"))
        assert (result is FAULT) == (any(expected[1:]) or (pre is False and variant == "strict"))
        hits = [ir.events[b, hit] for b in ("then", "else") for hit in (True, False)]
        reached = [ir.events[tuple(t["path"])] for t in ranges]
        assert reached == [hits[0], hits[0]]
        if variant == "strict" and label == "hit-A":
            assert ir.events["false", "protected_count"] == 1 and expected[1]
        if variant == "probe":
            assert hits == ([0, 1, 0, 0] if label == "inactive-target" else [2, 0, 0, 0])
        print(f"{variant}/{label} WF={wf} Pre={status[pre]} ProgramOK={status[ok]} G={status[result]} "
              f"then_hit_miss={hits[:2]} else_hit_miss={hits[2:]} reached={reached} violations={actual}")
        yield label, ir.assignment(symbols), expected


def graph(smt, capacity):
    # 从最终断言反查实际指令。按类型、操作和有序子项合并内联副本，不计闲置自由声明。
    pending, seen = [smt.assertion], set()
    while pending:
        i = pending.pop()
        if i not in seen:
            seen.add(i)
            _, op, args = smt.instructions[i]
            if op not in {"literal", "input"}:
                pending.extend(args)
    ids, unique = {}, {}
    for i in sorted(seen):
        sort, op, args = smt.instructions[i]
        if op not in {"literal", "input"}:
            args = tuple(ids[a] for a in args)
        ids[i] = unique.setdefault((sort, op, args), len(unique))
    uses = 1 + sum(len(args) for _, op, args in unique if op not in {"literal", "input"})
    # 这组程序只有容量检查用整数 1/0 选择，另两处 if/match 的结果是布尔。
    # 过滤与投影共享同一活动位，每槽应只留下一个计数选择。
    counts = (unique["Int", "literal", 1], unique["Int", "literal", 0])
    choices = [args[1:] for sort, op, args in unique if sort == "Int" and op == "ite"]
    assert choices.count(counts) == capacity
    return len(unique), uses, len(choices) - capacity


def query(name, index, meta, body, symbols, cases):
    assert digest(body) == meta["digest"] and len(body) == int(meta["bytes"]) <= 1 << 20
    declarations = re.findall(r"^\(declare-const (\w+) (\w+)\)$", body.decode("ascii"), re.M)
    assert declarations == [(s["name"], s["sort"]) for s in symbols]
    defs = re.findall(rb"^\(define-fun (d[0-9]+) ", body, re.M)
    assert defs == [f"d{i}".encode() for i in range(int(meta["definitions"]))]
    names = re.findall(rb"\bd[0-9]+\b", body)
    refs, ref_bytes = len(names) - len(defs), sum(map(len, names)) - sum(map(len, defs))
    smt, alpha = independent_smt(body)
    assert smt.symbols == {alpha[s["name"]]: s["sort"] for s in symbols}
    reached, uses, choices = graph(smt, 2 if name == "probe" else 100)
    assert (reached, uses, choices) == tuple(int(meta[k]) for k in ("reached", "uses", "int_ite")), (
        name, index, reached, uses, choices, meta)
    if name == "correct":
        assert digest(body) == CORRECT[LABELS[index]]
        trial = ((329093, 619, 1921, 7574, 30265, 55662, 200) if index == 0 else
                 (306624, 325, 1025, 3990, 29459, 53357, 0))
        assert (len(body), len(defs), refs, ref_bytes, reached, uses, choices) == trial
    target = meta["binding"]["obligation"]
    print(f"{name}/{LABELS[index]} {target} bytes={len(body)} digest={digest(body)} "
          f"definitions={len(defs)} refs={refs} ref_bytes={ref_bytes} reached={reached} uses={uses} int_ite={choices}")
    for label, assignment, expected in cases:
        actual = smt.evaluate({alpha[k]: v for k, v in assignment.items()})
        assert actual is expected[index], (name, label, target, assignment, actual, expected[index])


def verify(batch):
    comparisons = Counter()
    for name in sources():
        assert batch.readline() == (name + "\n").encode()
        ir, p2 = (batch.readline().removesuffix(b"\n") for _ in range(2))
        doc, targets, symbols, binding = materials(name, ir, p2)
        if name == "probe_full":
            assert batch.readline().decode().strip() == targets[0]["id"]
            print(name, targets[0]["id"], "v0.5/v0.6 Normalization/NormalizedEdges")
            continue
        cases = list(concrete_cases(name, doc, targets, symbols))
        free = json.dumps(symbols, separators=(",", ":")).encode()
        if name != "probe":
            assert digest(free) == "sha256:ff16ea4c84affb085275945bd84ddd1d49171bdbb6f57e4d8ed4b5c625b624f2"
        print(name, f"free={digest(free)}", canonical(binding))
        indexes = {t["id"]: i for i, t in enumerate(targets)}
        for _ in targets:
            meta = json.loads(batch.readline())
            target = meta["binding"]["obligation"]
            index = indexes.pop(target)
            assert meta["binding"] == {**binding, "obligation": target}
            assert batch.readline() == free + b"\n", (name, target, "symbols")
            body = batch.read(int(meta["bytes"]))
            query(name, index, meta, body, symbols, cases)
            comparisons[name] += len(cases)
        assert not indexes
    assert not batch.read()
    assert comparisons.pop("probe") == 9
    assert len(comparisons) == 8 and set(comparisons.values()) == {36}
    print("8 variants, 96 worlds, 288 comparisons; 9 additional non-key comparisons")


def main():
    if sys.argv[1:] == ["--sources"]:
        print(json.dumps([dict(name=k, source=v) for k, v in sources().items()], ensure_ascii=False))
    elif sys.argv[1:] == ["--verify"]:
        verify(io.BytesIO(sys.stdin.buffer.read()))
    elif len(sys.argv) == 1:
        test = "query::tests::slot_export::independent_select_queries"
        version = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        run = subprocess.run(["rustup", "run", version, "cargo", "test", "-p", "radishaxiom-ir",
                              "--locked", "--offline", "--lib", "--", "--exact", test, "--show-output"],
                             cwd=ROOT, stdout=subprocess.PIPE, text=True)
        print(run.stdout, end="")
        assert run.returncode == 0 and "1 passed; 0 failed" in run.stdout and "288 comparisons" in run.stdout
    else:
        raise SystemExit("usage: python3 -B scripts/check-select-slots.py")


if __name__ == "__main__":
    main()

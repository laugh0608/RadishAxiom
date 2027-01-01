#!/usr/bin/env python3
"""独立复算 select.rax 一次完整 P4-A 计划的请求、符号、布局和计费。不运行 solver。"""
from collections import Counter
import io
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tomllib

from select_slot_semantics import independent_smt

if not __debug__:
    raise RuntimeError("请启用断言")

ROOT = Path(__file__).resolve().parents[1]
P3 = runpy.run_path(str(ROOT / "scripts/check-select-slots.py"))
canonical, digest = P3["canonical"], P3["digest"]
PROFILE = "axiom-p4-cvc5-1.3.4-query0.4-model-v0.1"
EXECUTION = "cvc5-1.3.4-qf-uflia-v0.1"
MIB = 1 << 20
STRUCTURAL = {"ir-structure", "effect-empty", "field-origin"}
ARTIFACTS = ("query", "request", "symbols", "layout")
# 首次独立核对后的回归值。键为完整 P2 顺位，结构义务没有请求。
REQUESTS = {
    1: "sha256:0b6c42a775f499bdf9f1e89120ecb1b209dac4884cb2b49f17735ec29b1e3662",
    2: "sha256:3d818c899bddaf9d66bc41cd02c62cf1249848291e559034fedc75c8b634349d",
    3: "sha256:e5026fc81b479699825dabcd4aed73ad548a25fff5a8628b028631fbd731ba08",
    5: "sha256:6c93733976b35176d7888f8f9642f27d131a00652c33feb8aa431abce39f3d2a",
    7: "sha256:6789c14b48070dd9015ea2b6242db5b0e39b4c7ac42be5b986f2657f57d4ce69",
    9: "sha256:acc22c2560dc458309d97f240ab912990e95244deb352ba36077c5a29d161aeb",
    10: "sha256:4055e076da34b69c6eb1ff8509be1e36ace6349888cf5fbd170b436fdc972d33",
    11: "sha256:f7039eccba8d688d1c8bc453c20b13bdc9a1d8cc122343003f102562ae949d13",
    12: "sha256:edc30b26790ba26f66dc34e7626a9e8e72c2d31a1f79d4409b8c7fdba702a39e",
    15: "sha256:8c6d46b09e18448a5c36d006b198f34a1db1e1fa08789f488d224fb28a3c6e51",
    16: "sha256:62ff2eb71937ea27483499e4e3b4d7f2f840c91b638ed5f6ecb84a31c8881acb",
}
TOTALS = {"ir": 5_836, "p2": 5_987, "ir-structure": 0, "effect-empty": 17_903, "field-origin": 62_393,
          "query": 4_640_714, "request": 34_947, "symbols": 937_132, "layout": 12_364}


def decimals(**values):
    return {k: str(v) for k, v in values.items()}


def limits():
    """手列 PLAN 与协议执行上限，不读取请求提供的限值。"""
    base = decimals(max_input_slots=100, max_value_cells=100_000, max_expression_instances=10_000,
                    max_slot_comparisons=50_000, max_smt_nodes=1_000_000, max_output_bytes=MIB)
    base["ir_json"] = decimals(max_input_bytes=MIB, max_values=100_000, max_nesting=128)
    compact = decimals(max_normalized_nodes=100_000, max_normalized_edges=250_000,
                       max_scratch_cells=5_000_000, max_work_steps=40_000_000,
                       max_temporary_bytes=4 * MIB, max_integer_digits=1_000, max_dag_depth=128)
    component = decimals(request_bytes=100_000, response_bytes=4 * MIB, symbol_bytes=2 * MIB,
                         layout_bytes=2 * MIB, tokens=1_000_000, token_bytes=4 * MIB, syntax_nodes=2_000_000,
                         syntax_depth=128, integer_digits=1_000, definitions=100_000, alias_edges=100_000,
                         layout_items=1_000_000, input_slots=100, value_cells=1_000_000, decode_steps=1_000_000,
                         text_bytes=2 * MIB, world_bytes=MIB, candidate_bytes=2 * MIB)
    component["query"] = {"base": base, "compact": compact}
    return {
        "component": component,
        "tool_internal": decimals(semantic_steps=1_000_000, wall_clock_ms=5_000),
        "process_outer": decimals(stdin_bytes=MIB, stdout_bytes=4 * MIB, stderr_bytes=65_536,
                                  wall_clock_ms=6_000, working_memory_bytes=128 * MIB),
    }


def adapter():
    path = ROOT / f"contracts/execution-profiles/v0.1/fixtures/positive/{EXECUTION}.jcs"
    raw = path.read_bytes()
    assert digest(raw) == "sha256:68f3b1fdbc987583b0b82b6b7cddb6eb235bb78aed5f537811851af5459742fe"
    profile = json.loads(raw)
    assert profile["id"] == EXECUTION
    tokens = []
    internal = {"semantic-steps": "1000000", "wall-clock": "5000"}
    for arg in profile["invocation"]["argument_tokens"]:
        if arg["kind"] == "literal":
            tokens.append(arg["value"])
        else:
            assert arg["kind"] == "limit-option" and arg["limit_set"] == profile["internal_limit_set"]
            tokens.append(arg["prefix"] + internal.pop(arg["limit"]))
    assert not internal and len(tokens) == 12
    return {"status": "planned-not-calibrated", "base_execution_profile": EXECUTION,
            "base_execution_profile_digest": digest(raw), "argument_tokens": tokens,
            "stdin": "query-bytes-then-eof"}


def request_template(protocol):
    return {
        "format": "axiom-p4-solver-request", "version": "0.3", "profile": PROFILE,
        "protocol_rules": protocol, "adapter": adapter(), "limits": limits(),
        "tool": {"name": "cvc5-cli", "version": "1.3.4", "platform": "macos-arm64",
                 "payload_digest": "sha256:" + "b" * 64, "acceptance_record_digest": "sha256:" + "c" * 64},
    }


def input_layout(doc, binding):
    """按真实表和记录重建本例的五个标量分量。输入中没有 Option 或嵌套记录。"""
    tables = {t["id"]: t["definition"] for t in doc["table_types"]}
    records = {r["id"]: r["definition"] for r in doc["record_types"]}
    source, = [n for n in doc["nodes"] if n["definition"]["kind"] == "input"]
    node = source["definition"]
    table = tables[node["table_type"]]
    fields = records[table["record_type"]]["fields"]
    assert table["capacity"] == "100" and len(fields) == 5
    components = []
    for i, f in enumerate(fields):
        sort = {"int": "Int", "text": "Text"}[f["type"]["kind"]]
        components.append({"index": str(i), "path": [f["name"]], "role": "value",
                           "sort": sort, "value_type": f["type"]})
    entry = {"interface": node["port"], "node": source["id"], "table_type": node["table_type"],
             "record_type": table["record_type"], "primary_key": table["primary_key"],
             "capacity": table["capacity"], "components": components}
    return {"format": "axiom-p4-input-layout", "version": "0.1",
            "ir_artifact": binding["ir_artifact"], "inputs": [entry]}


def catalogue(query, free):
    # 解析整个断言，核对排序、定义类型与引用。alpha 只是一一重命名。
    smt, alpha = independent_smt(query)
    inverse = {value: key for key, value in alpha.items()}
    declared = [(inverse[key], sort) for key, sort in smt.symbols.items()]
    assert declared == [(s["name"], s["sort"]) for s in free]
    symbols = []
    for symbol in free:
        origin = symbol["origin"]
        if origin["kind"] == "text":
            origin = {"kind": "text-literal", "value": origin["value"]}
        symbols.append({**symbol, "origin": origin})
    derived = [{"name": inverse[key], "sort": smt.instructions[i][0]}
               for key, i in smt.names.items() if key not in smt.symbols]
    assert [d["name"] for d in derived] == [f"d{i}" for i in range(len(derived))]
    return {"format": "axiom-p4-query-symbols", "version": "0.1", "query_raw_digest": digest(query),
            "symbols": symbols, "derived": sorted(derived, key=lambda d: d["name"])}


def costs(doc, layout, symbols):
    """用本例两个扁平记录、实际列与名称长度复算请求阶段的额外项目。"""
    port, = layout["inputs"]
    slots, components = int(port["capacity"]), port["components"]
    records = doc["record_types"]
    fields = [f for r in records for f in r["definition"]["fields"]]
    free, derived = symbols["symbols"], symbols["derived"]
    # 类型表与记录、字段两次扫描、叶描述与形状，再加端口、键和路径栈的入栈与出栈。
    items = 2 * len(records) + 4 * len(fields) + 1 + len(port["primary_key"])
    items += 2 * (1 + 3 * len(components)) + len(free) + len(derived)

    # 本例名称均为 ASCII。记录、界和符号名各复制两次。输入活动位计入槽宽。
    cells = 2 * sum(len(r["id"]) for r in records) + sum(len(f["name"]) for f in fields)
    cells += 2 * sum(len(f["type"][k]) for f in fields if f["type"]["kind"] == "int" for k in ("lower", "upper"))
    cells += sum(len(port[k]) for k in ("interface", "node", "record_type", "table_type"))
    cells += slots * (1 + len(components)) + sum(2 + len(c["path"][0]) for c in components)
    cells += 2 * sum(len(s["name"]) for s in free + derived)
    cells += sum(len(o["interface"] if o["kind"] == "input" else o["value"]) for o in (s["origin"] for s in free))
    return slots, items, cells, 0, len(port["capacity"])


def validate_request(parts, template, doc, layout, free, binding, usage):
    query, request, symbols, raw_layout = parts
    ident = binding["obligation"]
    assert 0 < len(query) <= MIB
    assert 0 < len(request) <= 100_000
    assert 0 < len(symbols) <= 2 * MIB and 0 < len(raw_layout) <= 2 * MIB
    expected_symbols = catalogue(query, free)
    assert costs(doc, layout, expected_symbols) == usage, (ident, "usage", usage, costs(doc, layout, expected_symbols))
    assert canonical(expected_symbols).encode() == symbols, (ident, "symbols")
    assert canonical({**layout, "query_raw_digest": digest(query)}).encode() == raw_layout, (ident, "layout")
    fields = dict(binding)
    metadata = {key: fields.pop(key) for key in ("artifact_type", "dialect", "encoding_profile", "query_rules")}
    fields["generator_source"] = fields.pop("generator")
    expected = {
        **template, "binding": fields, "symbols": digest(symbols), "layout": digest(raw_layout),
        "query": {**metadata, "raw_digest": digest(query), "byte_length": str(len(query))},
    }
    assert canonical(expected).encode() == request, (ident, "request")
    return len(expected_symbols["derived"])


def structural(record, binding, target, doc):
    kind = target["kind"]
    if kind == "ir-structure":
        assert not record  # 复用本批 IR
        return
    item = json.loads(record)
    assert canonical(item).encode() == record and len(record) <= 2 * MIB
    fields = {k: binding[k] for k in ("generator", "ir_artifact", "ir_document_digest",
                                      "obligation_set_artifact", "obligation")}
    assert item["binding"] == {**fields, "ir_version": "0.2", "semantics": binding["semantics_digest"]}
    assert item["format_version"] == "0.1"
    if kind == "effect-empty":
        assert item["format"] == "axiom-core-effect-derivation"
        assert item["rule_profile"] == "axiom-core-empty-effects-v0.1"
    else:
        assert item["format"] == "axiom-core-field-origin-derivation"
        assert item["rule_profile"] == "axiom-core-field-origin-v0.1"
        port, = doc["outputs"]
        table = next(n["definition"]["table_type"] for n in doc["nodes"] if n["id"] == port["node"])
        record_id = next(t["definition"]["record_type"] for t in doc["table_types"] if t["id"] == table)
        assert item["target"] == {"interface": port["name"], "node": port["node"],
                                  "name": target["subject"]["name"], "record_type": record_id}


def frame(batch):
    size = int(batch.readline())
    assert 0 <= size <= 2 * MIB
    raw = batch.read(size)
    assert len(raw) == size
    return raw


def verify(batch):
    charged = int(batch.readline())
    ir, p2 = frame(batch), frame(batch)
    doc, targets, free, common = P3["materials"]("correct", ir, p2)
    assert len(free) == 601
    pins = {t["id"]: P3["CORRECT"][k] for t, k in zip(targets, P3["LABELS"], strict=True)}
    layout = input_layout(doc, common)
    protocol = digest((ROOT / "docs/query/p4-request-response-model-v0.3.md").read_bytes())
    assert protocol == "sha256:a18295d3e2b09dd3e65ab3ae64170fcca1dd1ad8bb9644643f349a4d2050dad8"
    template = request_template(protocol)
    totals = Counter(ir=len(ir), p2=len(p2))
    print(f"protocol={protocol} adapter={template['adapter']['base_execution_profile_digest']}")
    print("common", canonical(common))
    requests = {}
    for i, item in enumerate(json.loads(p2)["obligations"], 1):
        ident = item["id"]
        assert batch.readline() == (ident + "\n").encode()
        binding = {**common, "obligation": ident}
        kind = item["definition"]["kind"]
        if kind in STRUCTURAL:
            record = frame(batch)
            structural(record, binding, item["definition"], doc)
            totals[kind] += len(record)
            print(i, ident, kind, len(record), digest(record) if record else "reused-ir")
            continue
        parts = [frame(batch) for _ in ARTIFACTS]
        usage = tuple(map(int, batch.readline().split()))
        definitions = validate_request(parts, template, doc, layout, free, binding, usage)
        if ident in pins:
            assert digest(parts[0]) == pins.pop(ident)
        requests[i] = digest(parts[1])
        details = []
        for label, raw in zip(ARTIFACTS, parts, strict=True):
            totals[label] += len(raw)
            details.append(f"{label}={len(raw)} {digest(raw)}")
        print(i, ident, kind, f"definitions={definitions} slots={usage[0]} layout_items={usage[1]} "
              f"cells={usage[2]} text_bytes={usage[3]} integer_digits={usage[4]}", *details)
    assert not batch.read() and not pins
    assert requests == REQUESTS and len(set(requests.values())) == 11
    total = sum(totals.values())
    assert dict(totals) == TOTALS
    assert total == charged <= 16 * MIB
    print("totals", dict(totals), f"charged={total} remaining={16 * MIB - total}")
    print("16 steps, 5 structural, 11 requests")


def main():
    if sys.argv[1:] == ["--verify"]:
        verify(io.BytesIO(sys.stdin.buffer.read()))
    elif len(sys.argv) == 1:
        test = "verification::tests::slot_export::independent_select_requests"
        version = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        run = subprocess.run(["rustup", "run", version, "cargo", "test", "-p", "radishaxiom-ir",
                              "--locked", "--offline", "--lib", "--", "--exact", test, "--show-output"],
                             cwd=ROOT, stdout=subprocess.PIPE, text=True)
        print(run.stdout, end="")
        assert run.returncode == 0 and "1 passed; 0 failed" in run.stdout and "11 requests" in run.stdout
    else:
        raise SystemExit("usage: python3 -B scripts/check-select-requests.py")


if __name__ == "__main__":
    main()

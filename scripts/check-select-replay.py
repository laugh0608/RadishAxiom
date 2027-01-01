#!/usr/bin/env python3
"""从 IR、完整 P2 和手列世界复建合成响应与来源，独立逐行解释具体目标。"""
from collections import Counter, defaultdict
import io
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tomllib

from p3_query_semantics import FAULT

if not __debug__:
    raise RuntimeError("请启用断言")

ROOT = Path(__file__).resolve().parents[1]
P4 = runpy.run_path(str(ROOT / "scripts/check-select-requests.py"))
P3 = P4["P3"]
frame, canonical, digest = P4["frame"], P4["canonical"], P4["digest"]
VARIANTS = dict(P3["REVIEW"]["variants"]())
GENERATOR = "sha256:" + "a" * 64  # 独立声明的合成重放器身份
REPLAY_RULES = digest((ROOT / "docs/query/p4-concrete-target-replay-v0.1.md").read_bytes())
PROTOCOL = digest((ROOT / "docs/query/p4-request-response-model-v0.3.md").read_bytes())
assert PROTOCOL == "sha256:a18295d3e2b09dd3e65ab3ae64170fcca1dd1ad8bb9644643f349a4d2050dad8"


def raw(obj):
    return canonical(obj).encode()


def scalar(v):
    return {"kind": "text" if isinstance(v, str) else "int", "value": str(v)}


def materials(doc, symbols, port, slots):
    """每个自由项显式赋值。新文本按类内最小自由名排序，包含未活动同键槽。"""
    values = P3["Observed"](doc, slots).assignment(symbols)
    groups, used = defaultdict(list), set()
    atoms = {"": "@Text_0"}
    lines = ["sat", "("]
    for sym in symbols:
        name, sort, origin = sym["name"], sym["sort"], sym["origin"]
        v = values[name]
        if sort == "Text":
            if v:
                groups[v].append(name)
                if slots[int(origin["slot"])]["active"]:
                    used.add(name)
            value = atoms.setdefault(v, f"@Text_{len(atoms)}")
        else:
            value = str(v).lower()
        lines.append(f"(define-fun {name} () {sort} {value})")
    assert len(lines) == 603
    stdout = ("\n".join([*lines, ")", ""])).encode()
    keys = sorted(groups, key=lambda k: min(groups[k]))
    texts = {k: f"@axiom-text:{i}:0" for i, k in enumerate(keys)}
    classes = [{"text": texts[k], "symbols": sorted(used.intersection(groups[k]))}
               for k in keys if used.intersection(groups[k])]
    rows = [{**s["row"], "bucket": texts.get(s["row"]["bucket"], "")} for s in slots if s["active"]]
    rows.sort(key=lambda r: r["bucket"])
    records = [{"kind": "record", "record_type": port["record_type"],
                "fields": [{"name": k, "value": scalar(row[k])} for k in sorted(row)]} for row in rows]
    world = [{"interface": "summary", "table_type": port["table_type"], "rows": records}]
    return stdout, classes, world, rows


class Trace(P3["Observed"]):
    """从原 IR 捕获实际到达的减法，按规范世界行序保留首个越界见证。"""
    def __init__(self, doc, rows):
        super().__init__(doc, [{"active": True, "row": r} for r in rows])
        self.faults = {}

    def expr(self, e, env, anchor, path):
        value = super().expr(e, env, anchor, path)
        if e["op"] == "int_sub" and value is FAULT:
            node = self.nodes[anchor]["source"] if anchor in self.nodes else self.interfaces["input", "summary"]
            key = scalar(env[-1]["bucket"])
            loc = dict(anchor=anchor, path=list(path), context=[dict(node=node, key=[key])])
            a, b = (env[-1][e[side]["field"]] for side in ("left", "right"))
            assert a - b < 0
            self.faults.setdefault((anchor, path), dict(location=loc, operands=[scalar(a), scalar(b)],
                                                       mathematical_value=scalar(a - b), result_type=e["result_type"]))
        return value


def expected(doc, targets, rows, label, violations):
    """手算的违反向量须和扫描解释相符。先区分 WF、Pre，再检查实例、故障根因和路径。"""
    trace = Trace(doc, rows)
    assert trace.results(targets) == violations, label
    if not trace.wf():
        assert label in {"duplicate-active", "outside-domain"}
        dup = label == "duplicate-active"
        return [dict(kind="input-rejected", interface="summary", rows=["0", "1"] if dup else ["0"],
                     path=[] if dup else ["calls"], reason="duplicate-key" if dup else "range")] * 3
    pre = [c["id"] for c in doc["contracts"] if c["definition"]["role"] == "assume"]
    assert len(pre) == 1
    if not all(trace.formulas[k] is True for k in pre):
        assert label == "pre-false" and trace.formulas[pre[0]] is False
        return [dict(kind="pre-rejected", contract=pre[0], reason="false",
                     location=dict(anchor=pre[0], path=["expression"], context=[]))] * 3
    results = []
    for item, failed in zip(targets, violations, strict=True):
        definition = item["definition"]
        subject, kind = definition["subject"], definition["kind"]
        anchor = subject["id"]
        if kind == "numeric-range":
            path = tuple(subject["path"])
            detail = trace.faults[anchor, path] if failed else dict(instances=str(trace.events[path]))
        elif not failed:
            detail = dict(contract=anchor, program_ok=True, formula_ok=True, value=True)
        elif any(v is FAULT for v in trace.computed.values()):
            cause = next(iter(trace.faults.values()))["location"]
            detail = dict(contract=anchor, reason="program-fault", cause=dict(kind="range", location=cause))
        elif trace.formulas[anchor] is FAULT:
            detail = dict(contract=anchor, reason="formula-fault", cause=next(iter(trace.faults.values()))["location"])
        else:
            assert trace.formulas[anchor] is False
            detail = dict(contract=anchor, reason="false", cause=dict(anchor=anchor, path=["expression"], context=[]))
        if failed:
            results.append(dict(kind="target-violated", witness=dict(kind=kind, **detail)))
        else:
            results.append(dict(kind="target-not-violated", observation=dict(kind=kind, **detail)))
    return results


def cases(name, doc, targets, free, layout):
    for label, slots, violations in P3["examples"](name):
        stdout, classes, world, rows = materials(doc, free, layout["inputs"][0], slots)
        yield label, stdout, classes, world, expected(doc, targets, rows, label, violations)


def prepare(batch):
    doc, targets, free, common = P3["materials"]("correct", frame(batch), frame(batch))
    assert not batch.read()
    layout = P4["input_layout"](doc, common)
    # 八版保持输入模式。先由原始行构造直接世界与 stdout，两者互不读取对方的结果。
    inputs = [dict(label=k, stdout=s.decode(), world=canonical(w))
              for k, s, _, w, _ in cases("correct", doc, targets, free, layout)]
    assert len(inputs) == 12
    print(canonical(dict(sources=[dict(name=k, source=v) for k, v in VARIANTS.items()], inputs=inputs)))


def response(req, stdout):
    def stream(data):
        return dict(raw_digest=digest(data), byte_length=str(len(data)), complete=True)
    return raw(dict(format="axiom-p4-solver-response-observation", version="0.1", request=digest(req),
                    stdout=stream(stdout), stderr=stream(b""), exit=dict(kind="exited", code="0"),
                    outer_termination="none"))


def assertion(smt, alpha, free, stdout):
    """本脚本只产生原子常量。把同一份 stdout 的值代入这次请求的完整断言。"""
    lines = stdout.decode("ascii").splitlines()
    assert lines[:2] == ["sat", "("] and lines[-1] == ")"
    assignment = {}
    for symbol, line in zip(free, lines[2:-1], strict=True):
        name, sort = symbol["name"], symbol["sort"]
        prefix = f"(define-fun {name} () {sort} "
        assert line.startswith(prefix) and line.endswith(")")
        atom = line[len(prefix):-1]
        if sort == "Bool":
            assert atom in ("true", "false")
            value = atom == "true"
        elif sort == "Int":
            value = int(atom)
        else:
            assert sort == "Text" and atom.startswith("@Text_")
            value = atom
        assignment[alpha[name]] = value
    return smt.evaluate(assignment)


def observation(data, common, target, source, world, result, peak):
    item = json.loads(data)
    binding = {key: common[key] for key in ("ir_artifact", "ir_document_digest", "obligation_set_artifact",
                                            "semantics_digest")}
    binding.update(obligation=target, generator=GENERATOR)
    mib = 1 << 20
    limits = P4["decimals"](world_bytes=mib, world_nodes=100_000, world_depth=128, type_items=100_000,
                            rows=10_000, value_cells=1_000_000, evaluation_steps=1_000_000, comparisons=1_000_000,
                            integer_digits=1_000, digit_work=10_000_000, text_bytes=4 * mib, path_bytes=4 * mib,
                            output_bytes=2 * mib)
    usage = item["usage"]
    assert usage.keys() == limits.keys()
    for k, v in usage.items():
        assert str(int(v)) == v and 0 <= int(v) <= int(limits[k])
        peak[k] = max(peak[k], int(v))
    limits["ir_json"] = P4["limits"]()["component"]["query"]["base"]["ir_json"]
    assert usage["world_bytes"] == str(len(raw(world))) and usage["output_bytes"] == str(len(data))
    assert item["result"] == result, (target, result, item["result"])
    assert data == raw(dict(format="axiom-p4-target-replay-observation", version="0.1",
                            profile="axiom-p4-map-filter-replay-v0.1", rule_digest=REPLAY_RULES,
                            binding=binding, source=source, world_raw_digest=digest(raw(world)),
                            result=result, usage=usage, limits=limits))


def verify(batch):
    totals = Counter()
    peak, seen = Counter(), set()
    for name in VARIANTS:
        assert batch.readline() == (name + "\n").encode()
        doc, targets, free, common = P3["materials"](name, frame(batch), frame(batch))
        layout = P4["input_layout"](doc, common)
        prepared = list(cases(name, doc, targets, free, layout))
        assert len(prepared) == 12
        ids = [t["id"] for t in targets]
        remaining = set(ids)
        local = Counter()
        for _ in targets:
            ident = batch.readline().decode().strip()
            remaining.remove(ident)
            index = ids.index(ident)
            parts = [frame(batch) for _ in P4["ARTIFACTS"]]
            usage = tuple(map(int, batch.readline().split()))
            binding = dict(common, obligation=ident)
            P4["validate_request"](parts, P4["request_template"](PROTOCOL), doc, layout, free, binding, usage)
            query, req = parts[:2]
            smt, alpha = P4["independent_smt"](query)
            if name == "correct":
                assert digest(req) == P4["REQUESTS"][[10, 11, 9][index]]
            for label, stdout, classes, world, results in prepared:
                assert batch.readline() == (label + "\n").encode()
                res, direct, candidate, observed = [frame(batch) for _ in range(4)]
                assert response(req, stdout) == res
                result = results[index]
                assert assertion(smt, alpha, free, stdout) is (result["kind"] == "target-violated"), (name, ident, label)
                for key, blob in [("stdout", stdout), ("response", res), ("candidate", candidate)]:
                    peak[key] = max(peak[key], len(blob))
                observation(direct, common, ident, dict(kind="provided-world"), world, result, peak)
                local["provided"] += 1
                if result["kind"] == "input-rejected":
                    assert not candidate and not observed
                    local["invalid"] += 1
                    continue
                assert candidate == raw(dict(format="axiom-p4-model-world-candidate", version="0.1",
                                             request=digest(req), response=digest(res), world=world, text_classes=classes))
                source = dict(kind="model-candidate", request=digest(req), response=digest(res),
                              candidate=digest(candidate), query=digest(query), query_profile=common["encoding_profile"],
                              query_generator=common["generator"])
                observation(observed, common, ident, source, world, result, peak)
                assert direct != observed
                for blob in (res, candidate, observed):
                    assert digest(blob) not in seen
                    seen.add(digest(blob))
                local[result["kind"]] += 1
                if name in {"correct", "misbound"} and label == "hit-B" and index == 0:
                    print(name, "hit-B", *(digest(b) for b in (stdout, res, raw(world), candidate, direct, observed)))
        assert not remaining
        totals.update(local)
        print(name, dict(local))
    assert not batch.read()
    assert totals == {"provided": 288, "invalid": 48, "pre-rejected": 24,
                      "target-violated": 41, "target-not-violated": 175}
    assert len(seen) == 3 * 240
    print("peak", dict(peak))
    print("288 provided, 240 candidates", dict(totals))


def main():
    if sys.argv[1:] == ["--prepare"]:
        prepare(io.BytesIO(sys.stdin.buffer.read()))
    elif sys.argv[1:] == ["--verify"]:
        verify(io.BytesIO(sys.stdin.buffer.read()))
    elif len(sys.argv) == 1:
        test = "replay::tests::slot_export::independent_slot_replay"
        version = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        run = subprocess.run(["rustup", "run", version, "cargo", "test", "-p", "radishaxiom-ir",
                              "--locked", "--offline", "--lib", "--", "--exact", test, "--show-output"],
                             cwd=ROOT, stdout=subprocess.PIPE, text=True)
        print(run.stdout, end="")
        assert run.returncode == 0 and "1 passed; 0 failed" in run.stdout and "288 provided, 240 candidates" in run.stdout
    else:
        raise SystemExit("usage: python3 -B scripts/check-select-replay.py")


if __name__ == "__main__":
    main()

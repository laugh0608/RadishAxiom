#!/usr/bin/env python3
"""AX-B02 三候选容量 3 的限定二值赋值复核。仅在临时源码副本导出。"""
import argparse
import copy
import csv
import hashlib
import io
import json
import runpy
import sys

from p3_review_workspace import ROOT, export_join, workspace

if not __debug__:
    raise RuntimeError("assertions must be enabled")

sys.dont_write_bytecode = True
RECORD = ROOT / "docs/records/2026-12-21-p3-join-cap3.tsv"
M = runpy.run_path(str(ROOT / "scripts/check-p3-join-assignments.py"))
SEM = M["CAP2"]["impl"]
VARIANTS = ("correct", "wrong-constant-tier", "wrong-region-join")


def export(tmp):
    # 只改变三候选导出的容量和文件名。原 Rust 测试、断言和其余三个场景保持原样。
    generator = tmp / "scripts/check-p3-join-semantics.py"
    original = 'f"ax-b02-{variant}-cap2", rescale_ax_b02(variant, "2")'
    changed = 'f"ax-b02-{variant}-cap3", rescale_ax_b02(variant, "3")'
    source = generator.read_text(encoding="utf-8")
    assert source.count(original) == 1
    generator.write_text(source.replace(original, changed), encoding="utf-8")
    return export_join(tmp)


KINDS = {"totality", "key-cardinality", "row-coverage", "contract-guarantee"}
POSITIVE = {
    "correct": set(),
    "wrong-constant-tier": {"contract-guarantee"},
    "wrong-region-join": {"contract-guarantee", "totality"},
}
MUTATIONS = {
    "correct": ("totality", "(and s06 (= s10 s14))", "(= s10 s14)"),
    "wrong-constant-tier": ("contract-guarantee", "(ite (and s17 (= s15 s19)) 1 (ite s13 1 0))",
                            "(ite (and s17 (= s15 s19)) 1 (ite s13 0 0))"),
    "wrong-region-join": ("totality", "(= 1 (+", "(<= 1 (+"),
}
SIZE = 1 << 24


def merge_invalid(doc, ports):
    """WF 是各输入表检查的合取。每个失败表保留原像总集，共用一个拒绝样本。"""
    empty = {p: groups[0][0] for p, (_, groups, _) in ports.items()}
    assert all(not s["active"] for rows in empty.values() for s in rows)
    reduced = {}
    for port, (choices, groups, width) in ports.items():
        assert len(groups) == 9**3 and width == 16**3
        good, rejected = [], []
        for rows, codes, mask in groups:
            wf = M["JoinInterpreter"](doc, {**empty, port: rows}).wf()
            keys = [r["row"][{"customers": "customer_id", "orders": "order_id"}[port]]
                    for r in rows if r["active"]]
            assert wf == (len(keys) == len(set(keys)))
            (good if wf else rejected).append((rows, codes, mask))
        # 0 / 1 / 2 个活动槽，两个键值不能容纳 3 个活动行。
        assert len(good) == 1 + 3 * 8 + 3 * 8 * 4
        bad = (rejected[0][0], [i for _, codes, _ in rejected for i in codes],
               sum(mask for _, _, mask in rejected))
        assert bad[2].bit_count() == len(bad[1])
        reduced[port] = choices, good + [bad], width
    return reduced


def evaluate(smt, bindings):
    """逐块固定最高四位（orders 的第三槽）。每块完整运行原指令序列。"""
    width = 1 << 20
    full = (1 << width) - 1
    table = bytearray()
    for high in range(16):
        block = copy.copy(smt)
        block.instructions = smt.instructions.copy()
        for i, (sort, op, key) in enumerate(smt.instructions):
            if op == "input":
                bit, domain = bindings[key]
                if bit is not None and bit >= 20:
                    value = domain[(high >> (bit - 20)) & 1]
                    block.instructions[i] = (sort, "literal", value)
        result = M["evaluate"](block, bindings, full, width)
        table.extend(result.to_bytes(width // 8, "little"))
    assert len(table) * 8 == SIZE
    return int.from_bytes(table, "little")


def check_full_tables(doc, variant, target, smt, symbols):
    """另测满表合法主键，逐条核对手算、原 IR 解释与标量 SMT。独立于二值位图。"""
    guarantee = {"contract-guarantee"}
    samples = (
        ("aligned", "ABC", "ABC", ("A", "B", "C"), set()),
        ("multiple", "AAC", "AAC", ("A", "B", "C"), {"totality", *guarantee}),
        ("swapped", "ABC", "BAC", ("A", "B", "C"), guarantee),
        ("missing", "ABC", "ABC", ("A", "B", ""), set()),
    )
    for label, regions, order_regions, foreign_keys, wrong_region in samples:
        world = {
            "customers": [{"active": True, "row": {
                "customer_id": key, "region": region, "tier": tier,
            }} for key, region, tier in zip("ABC", regions, (0, 1, 0))],
            "orders": [{"active": True, "row": {
                "order_id": key, "customer_id": fk, "region": region,
            }} for key, fk, region in zip("ABC", foreign_keys, order_regions)],
        }
        oracle = M["JoinInterpreter"](doc, world)
        assert oracle.wf()
        assumes = [c for c in doc["contracts"] if c["definition"]["role"] == "assume"]
        assert assumes and all(oracle.expr(c["definition"]["expression"], [], c["id"], ("expression",))
                               is True for c in assumes) == (label != "missing")
        violations = {"correct": set(), "wrong-constant-tier": guarantee if label != "missing" else set(),
                      "wrong-region-join": wrong_region}[variant]
        expected = target["kind"] in violations
        assert oracle.target_violated(target) is expected, (variant, label, target["kind"], "IR")
        assert smt.evaluate(oracle.assignment(symbols)) is expected, (variant, label, target["kind"], "SMT")


def verify_case(directory, variant, case):
    name = f"ax-b02-{variant}-cap3"
    assert case["ir"] == name + ".ir.jcs"
    doc = SEM["rescale_ax_b02"](variant, "3")
    assert (directory / case["ir"]).read_bytes() == SEM["canonical"](doc)
    targets = SEM["dynamic_targets"](doc)
    M["check_targets"](case["targets"], targets, 4)
    assert {t["definition"]["kind"] for t in targets} == KINDS
    ports, axes = M["layout"](doc, 3)
    assert sorted(ports) == ["customers", "orders"]
    masks, counts, _ = M["expected"](doc, targets, merge_invalid(doc, ports))
    assert sum(counts.values()) == SIZE
    # 第 3 槽活动，分别覆盖常量错、区域零匹配、重复键与区域多匹配。
    witnesses = {
        0x100100: {"contract-guarantee"} if variant == "wrong-constant-tier" else set(),
        0x100D00: POSITIVE[variant] if variant == "wrong-region-join" else set(),
        0x100901: set(),  # 两个客户键相同，WF 拒绝
        0x100903: POSITIVE[variant] if variant == "wrong-region-join" else set(),
    }
    rows = []
    for i, t in enumerate(targets):
        kind = t["definition"]["kind"]
        stem = directory / f"{name}-{i}"
        raw = stem.with_suffix(".smt2").read_bytes()
        data = stem.with_suffix(".json").read_bytes()
        symbols = json.loads(data)
        bindings = M["bind_symbols"](symbols, axes)
        smt = M["CompactSmt"](raw)
        assert {s["name"]: s["sort"] for s in symbols} == smt.symbols
        check_full_tables(doc, variant, t["definition"], smt, symbols)
        got = evaluate(smt, bindings)
        assert got == masks[i], (name, kind, M["first"](got ^ masks[i]))
        assert bool(got) == (kind in POSITIVE[variant]) and got.bit_count() < SIZE
        probes = {0, SIZE - 1, M["first"](got), *witnesses} - {None}
        for bit in range(24):
            probes.update((1 << bit, (SIZE - 1) ^ (1 << bit)))
        for code in probes:
            truth = smt.evaluate(M["assignment"](bindings, code))
            assert truth == bool((got >> code) & 1), (name, kind, code)
            if code in witnesses:
                assert truth == (kind in witnesses[code]), (name, kind, code)
        mut_kind, old, new = MUTATIONS[variant]
        diff = 0
        if kind == mut_kind:
            assert old.encode() in raw
            mutant = M["CompactSmt"](raw.replace(old.encode(), new.encode(), 1))
            diff = got ^ evaluate(mutant, bindings)
            assert diff
            point = M["assignment"](bindings, M["first"](diff))
            assert smt.evaluate(point) != mutant.evaluate(point)
        rows.append((name, i, t["id"], kind, SIZE, counts["invalid"], counts["failed_pre"],
                     counts["admissible"], got.bit_count(), SIZE - got.bit_count(), M["first"](got),
                     len(probes), diff.bit_count(), M["first"](diff),
                     hashlib.sha256(raw).hexdigest(), hashlib.sha256(data).hexdigest()))
    return rows


def verify(directory):
    cases = [c for c in json.loads((directory / "cases.json").read_bytes())["cases"]
             if c["name"].startswith("ax-b02-")]
    assert [c["name"] for c in cases] == [f"ax-b02-{v}-cap3" for v in VARIANTS]
    assert {f.stem for f in directory.glob("ax-b02-*.smt2")} == {
        f"{c['name']}-{i}" for c in cases for i in range(4)
    }
    rows = [row for v, c in zip(VARIANTS, cases) for row in verify_case(directory, v, c)]
    assert len(rows) == 12 and sum(row[4] for row in rows) == 201326592
    output = io.StringIO()
    writer = csv.writer(output, delimiter="\t", lineterminator="\n")
    writer.writerow(("group", "query", "target", "kind", "assignments", "invalid", "failed_pre",
                     "admissible", "true", "false", "first_true", "probes", "mutation_differences",
                     "first_difference", "query_sha256", "symbols_sha256"))
    writer.writerows(rows)
    return output.getvalue().encode("utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="与留档的逐目标结果逐字节比较")
    args = parser.parse_args()
    with workspace() as tmp:
        data = verify(export(tmp))
    if args.check:
        assert data == RECORD.read_bytes(), "cap=3 per-target record drift"
        print("AX-B02 cap=3: 12 queries, 201326592 binary assignments, 48 separate full-table checks passed")
    else:
        sys.stdout.buffer.write(data)


if __name__ == "__main__":
    main()

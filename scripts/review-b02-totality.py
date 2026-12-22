#!/usr/bin/env python3
"""仅离线核对 AX-B02 三个 totality 目标的双端点索引，输出可复验的 TSV。"""
import argparse
import csv
from dataclasses import asdict
import io
import json
from pathlib import Path
import runpy

from ax_b02_compare import BITMAP, examples, oracle
from ax_b02_eliminate import bitmap, check_totality_goal, eliminate, wiring
from ax_b02_encode import LIMITS, MAX_COUNT, Writer, product
from ax_b02_sources import CASES, ROOT, VARIANTS, canonical, digest, sources
from ax_b02_totality import encode
from ax_b02_witness import evaluate_totality, signatures, witness_checks

RECORD = ROOT / "docs/records/2026-12-22-b02-totality.tsv"
BASE = runpy.run_path(str(ROOT / "scripts/review-b02-index.py"))


def budget_checks(src, n, v, result):
    raw, used, functions, _ = result
    assert used == BASE["measure"](raw, src["symbols"], functions)
    assert encode(src, n, v, used) == result
    for key, cost in used.items():
        assert cost > 0
        BASE["reject_limit"](key, encode, src, n, v, used | {key: cost - 1})
    return len(used)


def trial(src, n, v, result):
    files = ("ax_b02_totality.py", "ax_b02_encode.py", "ax_b02_sources.py", "review-b02-sources.rs",
             "p4_uf_review.py")
    meta = BASE["trial"](src, n, v, result)
    meta["generator"] = {f: digest((ROOT / "scripts" / f).read_bytes()) for f in files}
    meta["old_rules_sha256"] = digest((ROOT / "docs/query/map-filter-join-query-v0.1.md").read_bytes())
    return meta


def binding_checks(src, n, v, raw, meta, neighbors):
    """完整清单从原件重建。正文相同的两案也要逐目标互换测试。"""
    rebuilt = encode(src, n, v)
    reference = rebuilt[0], canonical(trial(src, n, v, rebuilt))
    check = BASE["check_binding"]
    check(reference, raw, canonical(meta))
    rejected = 0

    def reject(reason, operation, *args):
        nonlocal rejected
        try:
            operation(*args)
        except ValueError as error:
            assert error.args == (reason,), error
            rejected += 1
            return
        raise AssertionError((n, v, "accepted wrong binding", reason))

    def alter(**changes):
        reject("inventory", check, reference, raw, canonical(meta | changes))

    for body, other in neighbors:
        # 同正文无法按字节区分。清单的候选、义务、P2 及 IR 仍各自独立。
        if body != raw:
            reject("stdin", check, reference, body, canonical(other))
        reject("inventory", check, reference, raw, canonical(other))
        for field in ("target", "p2", "document", "ir_sha256"):
            alter(**{field: other[field]})
        if other["old_sha256"] != meta["old_sha256"]:
            alter(old_sha256=other["old_sha256"])
        reject("target", encode, src | dict(target=other["target"]), n, v)
    p2 = json.loads(src["p2"])
    guarantee, = (o for o in p2["obligations"] if o["definition"]["kind"] == "contract-guarantee")
    alter(target=guarantee)
    reject("target", encode, src | dict(target=guarantee), n, v)
    p2["obligations"].remove(guarantee)
    partial = canonical(p2)
    reject("p2", encode, src | dict(p2=partial, p2_digest="sha256:" + digest(partial)), n, v)
    for i in (2, 6):
        fns = meta["functions"].copy()
        lo, hi = fns[i:i+2]
        fns[i:i+2] = [lo | dict(origin=hi["origin"]), hi | dict(origin=lo["origin"])]
        alter(functions=fns)
    unused = next(s for s in meta["inputs"] if s["origin"]["kind"] == "text-literal")
    alter(inputs=[s for s in meta["inputs"] if s != unused])
    alter(limits=LIMITS | dict(output_bytes=1048577))
    alter(derived={})
    alter(generator={})
    alter(old_rules_sha256="")
    altered = raw.replace(b"(< (u002 ", b"(<= (u002 ", 1)
    proposal = meta | dict(stdin_sha256=digest(altered), usage=meta["usage"] | dict(output_bytes=len(altered)))
    reject("stdin", check, reference, altered, canonical(proposal))
    reject("stdin", check, reference, raw[:-1], canonical(meta))
    return rejected


def controls(src, n, v, raw, samples, bindings, original):
    """结构负例与判定负例分开验证。所有变异只作用于内存副本。"""
    symbols = src["symbols"]
    counts = dict(structural_controls=0, semantic_controls=0, hit_only_missing="")

    def refuse(check, body):
        assert body != raw
        try:
            check(body, symbols, n, v)
        except AssertionError:
            counts["structural_controls"] += 1
            return
        raise AssertionError((n, v, "undetected mutation"))

    def layout(body, symbols, n, v):
        eliminate(body, symbols, n, v, totality=True)

    for old, new in (
        (b"(< (u002 ", b"(<= (u002 "), (b"(<= 0 (u003 ", b"(<= 1 (u003 "),
        (b"(<= (u002 ", b"(< (u002 "), (b"(u004 (u003 ", b"(u008 (u003 "),
        (b"(= (u005 0)", b"(= (u005 1)"), (b"(u000 ", b"(u001 "),
        (b"(and d0 (= (u002 ", b"(or d0 (= (u002 "),
    ):
        refuse(layout, raw.replace(old, new, 1))

    pins, _ = wiring(symbols, n, v)
    active = [a for a, _ in pins[0]]
    pre = "(and " + " ".join(f"(=> {a} d{3*j+2})" for j, a in enumerate(active)) + ")"
    j = n // 2
    one = f"(=> {active[j]} d{3*j+1})"
    hit = f"(=> {active[j]} d{3*j})"

    def change(old, new):
        assert raw.count(old.encode()) == 1, old
        bad = raw.replace(old.encode(), new.encode())
        refuse(check_totality_goal, bad)
        return bad

    # 对每个候选移除原外键前提都会误报。区域连接把 One 当作 Hit 则会漏报。
    cases = [(change(pre, "true"), "orders-only")]
    if v == "wrong-region-join":
        cases.append((change(one, hit), "middle-multi"))
    for bad, label in cases:
        if n < 100:
            smt = eliminate(bad, symbols, n, v, totality=True)
            changed = bitmap(smt, bindings, n)
            if label == "orders-only":
                assert changed & ~original and not original & ~changed
            else:
                missing = original & ~changed
                assert missing and not changed & ~original
                counts["hit_only_missing"] = missing.bit_count()
        else:
            (_, assignment, expected), = (s for s in samples if s[0] == label)
            assert evaluate_totality(symbols, n, v, raw, assignment) is expected
            assert evaluate_totality(symbols, n, v, bad, assignment) is not expected
        counts["semantic_controls"] += 1
    return counts


def review(inputs, destination=None):
    assert tuple(inputs) == CASES
    w = Writer(LIMITS)
    w.charge("terms")
    BASE["reject_limit"]("overflow", w.charge, "terms", MAX_COUNT)
    BASE["reject_limit"]("overflow", product, MAX_COUNT, 2)
    prepared = {key: encode(src, *key) for key, src in inputs.items()}
    materials = {key: (result[0], trial(inputs[key], *key, result)) for key, result in prepared.items()}
    for n in (2, 3, 100):
        for bodies in ([inputs[n, v]["query"] for v in VARIANTS], [materials[n, v][0] for v in VARIANTS]):
            assert bodies[0] == bodies[1] != bodies[2]
    rows = []
    for (n, v), src in inputs.items():
        raw, meta = materials[n, v]
        assert meta["functions"] == [asdict(f) for f in signatures(v, True)]
        used = meta["usage"]
        limits = budget_checks(src, n, v, prepared[n, v])
        neighbors = [materials[n, other] for other in VARIANTS if other != v]
        neighbors.append(materials[3 if n == 2 else 2, v])
        rejected = binding_checks(src, n, v, raw, meta, neighbors)
        check_totality_goal(raw, src["symbols"], n, v)
        smt = eliminate(raw, src["symbols"], n, v, totality=True)
        samples = list(examples(src, n, v, "totality"))
        witness = witness_checks(src, n, v, raw, samples, totality=True)
        assert witness.pop("assertions") == used["assertions"]
        assert witness["tamper_rejections"] == used["functions"] == 10
        checks = dict(assignments="", violations="", missing="", spurious="", mask_sha256="")
        bindings = original = None
        if n in (2, 3):
            bindings, original = oracle(src, n, v, "totality")
            indexed = bitmap(smt, bindings, n)
            missing, spurious = original & ~indexed, indexed & ~original
            assert not missing and not spurious, (n, v, BITMAP["first"](missing), BITMAP["first"](spurious))
            for label, assignment, expected in samples:
                assert smt.evaluate(assignment) is expected, (n, v, label)
            size = 1 << (8 * n)
            checks.update(assignments=size, violations=original.bit_count(), missing=missing.bit_count(),
                          spurious=spurious.bit_count(), mask_sha256=digest(indexed.to_bytes(size // 8, "little")))
        else:
            assert smt is None
        negative = controls(src, n, v, raw, samples, bindings, original)
        buf = canonical(meta)
        if destination:
            directory = destination / str(n) / v
            directory.mkdir(parents=True)
            (directory / "stdin.smt2").write_bytes(raw)
            (directory / "trial.json").write_bytes(buf)
        rows.append(dict(capacity=n, variant=v, target=src["target"]["id"], p2=src["p2_digest"],
                         original_sha256=meta["old_sha256"], stdin_sha256=digest(raw), trial_sha256=digest(buf),
                         **{"old_" + k: x for k, x in src["usage"].items()}, **used, **checks, **witness,
                         **negative, budget_rejections=limits, binding_rejections=rejected))
    for field in ("target", "trial_sha256", "p2"):
        assert len({row[field] for row in rows}) == len(CASES)
    data = io.StringIO()
    writer = csv.DictWriter(data, rows[0].keys(), delimiter="\t", lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    return data.getvalue().encode("ascii")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="逐字节核对仓内 TSV")
    parser.add_argument("--export", type=Path, help="另存九份完整正文和本地清单到新目录")
    args = parser.parse_args()
    if args.export:
        args.export.mkdir()
    data = review(sources("totality"), args.export)
    if args.check:
        if data != RECORD.read_bytes():
            raise ValueError("different B02 totality record")
        print(f"AX-B02 indexed totality OK: {len(CASES)} queries, {digest(data)}")
    else:
        print(data.decode("ascii"), end="")


if __name__ == "__main__":
    main()

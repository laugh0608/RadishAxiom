#!/usr/bin/env python3
"""复跑 AX-B04 单世界保证索引试验，仅使用离线构建和合成输入。"""
import argparse
import csv
import io
from pathlib import Path

from ax_b02_encode import Writer, LIMITS, MAX_COUNT, product
from ax_b02_sources import digest
from ax_b04_compare import BITMAP, EMAIL, evaluate, examples, oracle
from ax_b04_controls import BASE, binding_checks, budget_checks, controls, inventory
from ax_b04_eliminate import eliminate
from ax_b04_encode import encode
from ax_b04_sources import CASES, ROOT, VARIANTS, canonical, sources
from ax_b04_witness import witness_checks

RECORD = ROOT / "docs/records/2026-12-21-b04-index.tsv"


def compare(source, n, variant, raw, samples, masks):
    smt = eliminate(raw, source["symbols"], n, variant)
    counts = dict(assignments="", violations="", missing="", spurious="", mask_sha256="",
                  only_this_error="", both_errors="")
    if n == 100:
        assert smt is None
        return counts
    bindings, original = oracle(source, n, variant)
    indexed = evaluate(smt, bindings, n)
    missing, spurious = original & ~indexed, indexed & ~original
    assert not missing and not spurious, (n, variant, BITMAP["first"](missing), BITMAP["first"](spurious))
    for label, assignment, expected in samples:
        assert smt.evaluate(assignment) is expected, (n, variant, label)
    if variant != "correct":
        empty, = (k for k, binding in bindings.items() if binding == (None, ("",)))
        assert evaluate(smt, bindings | {empty: (None, (EMAIL,))}, n) == 0
    size = 1 << (6 * n)
    masks[n, variant] = indexed
    counts.update(assignments=size, violations=indexed.bit_count(), missing=missing.bit_count(),
                  spurious=spurious.bit_count(), mask_sha256=digest(indexed.to_bytes(size // 8, "little")))
    return counts


def review(inputs):
    assert tuple(inputs) == CASES
    writer = Writer(LIMITS)
    writer.charge("terms")
    BASE["reject_limit"]("overflow", writer.charge, "terms", MAX_COUNT)
    BASE["reject_limit"]("overflow", product, MAX_COUNT, 2)
    results = {key: encode(src, *key) for key, src in inputs.items()}
    materials = {key: (result[0], inventory(inputs[key], *key, result)) for key, result in results.items()}
    rows, masks = {}, {}
    for (n, v), src in inputs.items():
        key = n, v
        raw, meta = materials[key]
        costs = results[key][1]
        limits = budget_checks(src, n, v, results[key])
        # 两个错误候选自由符号数量相同，仍须相互拒绝。另试同候选的其他容量。
        neighbors = [materials[n, other] for other in VARIANTS if other != v]
        neighbors.append(materials[3 if n == 2 else 2, v])
        rejected = binding_checks(src, n, v, raw, meta, neighbors)
        samples = list(examples(src, n, v))
        checks = compare(src, n, v, raw, samples, masks)
        witness = witness_checks(src, n, v, raw, samples)
        assert witness.pop("assertions") == costs["assertions"]
        negatives = controls(src, n, v, raw, samples)
        rows[key] = dict(capacity=n, variant=v, target=src["target"]["id"], p2=src["p2_digest"],
                         original_sha256=meta["old_sha256"], stdin_sha256=digest(raw),
                         trial_sha256=digest(canonical(meta)),
                         **{"old_" + k: x for k, x in src["usage"].items()}, **costs, **checks,
                         **witness, **negatives, budget_rejections=limits, binding_rejections=rejected)
    for n in (2, 3):
        # 赋值编号按输入字段位置统一。两个错误在本域内数量相同，违反集合必须不同。
        a, b = VARIANTS[1:]
        for v, other in ((a, b), (b, a)):
            x, y = masks[n, v], masks[n, other]
            assert x.bit_count() == y.bit_count() and x & ~y and x & y
            rows[n, v].update(only_this_error=(x & ~y).bit_count(), both_errors=(x & y).bit_count())
    for key in ("target", "stdin_sha256", "trial_sha256"):
        assert len({row[key] for row in rows.values()}) == len(CASES)
    data = io.StringIO()
    table = csv.DictWriter(data, rows[CASES[0]].keys(), delimiter="\t", lineterminator="\n")
    table.writeheader()
    table.writerows(rows.values())
    return data.getvalue().encode("ascii"), materials


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="逐字节核对冻结 TSV")
    parser.add_argument("--export", type=Path, help="通过检查后在一个新目录保留完整试验正文和清单")
    args = parser.parse_args()
    if args.export and (args.export.exists() or args.export.is_symlink() or not args.export.parent.is_dir()):
        parser.error("--export must name a new directory under an existing parent")
    data, materials = review(sources())
    if args.check and data != RECORD.read_bytes():
        raise ValueError("different B04 review record")
    if args.export:
        args.export.mkdir()
        for (n, v), (raw, meta) in materials.items():
            directory = args.export / str(n) / v
            directory.mkdir(parents=True)
            (directory / "stdin.smt2").write_bytes(raw)
            (directory / "trial.json").write_bytes(canonical(meta))
    if args.check:
        print(f"AX-B04 single-world guarantees OK: {len(CASES)} queries, {digest(data)}")
    else:
        print(data.decode("ascii"), end="")


if __name__ == "__main__":
    main()

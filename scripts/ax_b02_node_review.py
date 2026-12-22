"""共用 AX-B02 节点目标的绑定、预算和逐赋值复核。各自独立生成和核对目标。"""
import argparse
import csv
from dataclasses import asdict
import io
import json
from pathlib import Path
import runpy

from ax_b02_compare import BITMAP, observations, oracle, ready_bitmap
from ax_b02_eliminate import bitmap, check_cardinality_goal, check_coverage_goal, check_totality_goal, eliminate
from ax_b02_encode import LIMITS, MAX_COUNT, Writer, product
from ax_b02_sources import CASES, ROOT, VARIANTS, canonical, digest
from ax_b02_witness import signatures, witness_checks

BASE = runpy.run_path(str(ROOT / "scripts/review-b02-index.py"))
LABELS = {"totality": "totality", "key-cardinality": "cardinality", "row-coverage": "coverage"}
GOALS = {"totality": check_totality_goal, "key-cardinality": check_cardinality_goal,
         "row-coverage": check_coverage_goal}


def budget_checks(src, n, v, result, encode):
    raw, used, functions, _ = result
    assert used == BASE["measure"](raw, src["symbols"], functions)
    assert encode(src, n, v, used) == result
    for key, cost in used.items():
        assert cost > 0
        BASE["reject_limit"](key, encode, src, n, v, used | {key: cost - 1})
    return len(used)


def trial(src, n, v, result):
    kind = src["target"]["definition"]["kind"]
    generator = f"ax_b02_{LABELS[kind]}.py"
    files = (generator, "ax_b02_encode.py", "ax_b02_sources.py", "review-b02-sources.rs",
             "p4_uf_review.py")
    if kind == "row-coverage":
        files += ("ax_b02_cardinality.py",)
    meta = BASE["trial"](src, n, v, result)
    meta["generator"] = {f: digest((ROOT / "scripts" / f).read_bytes()) for f in files}
    meta["old_rules_sha256"] = digest((ROOT / "docs/query/map-filter-join-query-v0.1.md").read_bytes())
    return meta


def binding_checks(src, n, v, raw, meta, neighbors, encode):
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
    kind = src["target"]["definition"]["kind"]
    previous = {"totality": (), "key-cardinality": ("totality",),
                "row-coverage": ("totality", "key-cardinality")}
    for wrong_kind in previous[kind]:
        other, = (o for o in p2["obligations"] if o["definition"]["kind"] == wrong_kind)
        alter(target=other)
        reject("target", encode, src | dict(target=other), n, v)
    p2["obligations"].remove(guarantee)
    partial = canonical(p2)
    reject("p2", encode, src | dict(p2=partial, p2_digest="sha256:" + digest(partial)), n, v)
    for i in range(2, len(meta["functions"]), 4):
        fns = meta["functions"].copy()
        lo, hi = fns[i:i+2]
        fns[i:i+2] = [lo | dict(origin=hi["origin"]), hi | dict(origin=lo["origin"])]
        alter(functions=fns)
    if kind == "row-coverage":
        # 两侧签名一致，交换参考选择和实际输出的来源仍须拒绝。
        fns = meta["functions"].copy()
        for i in range(10, 14):
            left, right = fns[i], fns[i + 4]
            fns[i] = left | dict(origin=right["origin"])
            fns[i + 4] = right | dict(origin=left["origin"])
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


def review(inputs, destination, kind, encode, controls):
    assert kind in GOALS
    guarded = kind in ("key-cardinality", "row-coverage")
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
        assert meta["functions"] == [asdict(f) for f in signatures(v, kind)]
        used = meta["usage"]
        limits = budget_checks(src, n, v, prepared[n, v], encode)
        neighbors = [materials[n, other] for other in VARIANTS if other != v]
        neighbors.append(materials[3 if n == 2 else 2, v])
        rejected = binding_checks(src, n, v, raw, meta, neighbors, encode)
        guard = GOALS[kind](raw, src["symbols"], n, v)
        smt = eliminate(raw, src["symbols"], n, v, kind=kind)
        directed = list(observations(src, n, v, kind))
        samples = [(label, values, hit) for label, values, hit, _ in directed]
        guards = {label: value for label, _, _, value in directed}
        assert len(guards) == len(samples)
        witness = witness_checks(src, n, v, raw, samples, kind=kind, guard=guard, guard_values=guards)
        assert witness.pop("assertions") == used["assertions"]
        assert witness["tamper_rejections"] == used["functions"] == {
            "totality": 10, "key-cardinality": 14, "row-coverage": 18,
        }[kind]
        checks = dict(assignments="", violations="", missing="", spurious="", mask_sha256="")
        if guarded:
            checks.update(ready="", ready_missing="", ready_spurious="", ready_sha256="")
        bindings = original = ready_mask = None
        if n in (2, 3):
            bindings, original = oracle(src, n, v, kind)
            indexed = bitmap(smt, bindings, n)
            missing, spurious = original & ~indexed, indexed & ~original
            assert not missing and not spurious, (n, v, BITMAP["first"](missing), BITMAP["first"](spurious))
            for label, assignment, expected in samples:
                assert smt.evaluate(assignment) is expected, (n, v, label)
            size = 1 << (8 * n)
            checks.update(assignments=size, violations=original.bit_count(), missing=missing.bit_count(),
                          spurious=spurious.bit_count(), mask_sha256=digest(indexed.to_bytes(size // 8, "little")))
            if guarded:
                # 原目标在这六组都没有反例。独立核对守卫的整个输入集合。
                projected = eliminate(guard, src["symbols"], n, v, kind=kind)
                actual = bitmap(projected, bindings, n)
                ready_mask = ready_bitmap(src, n, v, kind)
                missing, spurious = ready_mask & ~actual, actual & ~ready_mask
                assert not missing and not spurious, (n, v, "Ready", BITMAP["first"](missing ^ spurious))
                checks.update(ready=actual.bit_count(), ready_missing=missing.bit_count(),
                              ready_spurious=spurious.bit_count(),
                              ready_sha256=digest(actual.to_bytes(size // 8, "little")))
        else:
            assert smt is None
        negative = controls(src, n, v, raw, samples, bindings, ready_mask if guarded else original)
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


def main(description, kind, sources, encode, controls):
    label = LABELS[kind]
    record = ROOT / f"docs/records/2026-12-22-b02-{label}.tsv"
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--check", action="store_true", help="逐字节核对仓内 TSV")
    parser.add_argument("--export", type=Path, help="另存九份完整正文和本地清单到新目录")
    args = parser.parse_args()
    if args.export:
        args.export.mkdir()
    data = review(sources(), args.export, kind, encode, controls)
    if args.check:
        if data != record.read_bytes():
            raise ValueError(f"different B02 {kind} record")
        print(f"AX-B02 indexed {kind} OK: {len(CASES)} queries, {digest(data)}")
    else:
        print(data.decode("ascii"), end="")

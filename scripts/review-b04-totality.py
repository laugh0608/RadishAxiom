#!/usr/bin/env python3
"""离线对照 AX-B04 三个候选的四个单世界总性目标，另验筛选容量故障传播。"""
import argparse
import csv
import io
import json
from pathlib import Path

from ax_b02_encode import LIMITS, MAX_COUNT, Writer, product
from ax_b02_sources import ROOT, canonical, digest, workspace
from ax_b04_compare import _original, totality_examples
from ax_b04_controls import BASE, inventory
from ax_b04_node_sources import CASES, sources
from ax_b04_totality import encode
from ax_b04_totality_boundary import check_boundary
from ax_b04_totality_check import Projection, compare, controls, witness_checks
from ax_b04_witness import FILTER, TicketQuery, _interpretation

RECORD = ROOT / "docs/records/2026-12-22-b04-totality.tsv"


def trial(source, key, result):
    n, variant, stage = key
    meta = inventory(source, n, variant, result)
    meta.update(stage=stage, node=source["target"]["definition"]["subject"]["id"])
    for script in ("ax_b04_totality.py", "ax_b04_node_sources.py", "ax_b02_sources.py",
                   "review-b04-sources.rs", "p4_uf_review.py"):
        meta["generator"][script] = digest((ROOT / "scripts" / script).read_bytes())
    return meta


def budget_checks(source, key, result):
    raw, costs, functions, _ = result
    assert costs == BASE["measure"](raw, source["symbols"], functions)
    assert encode(source, *key, costs) == result
    unused = {k for k, v in costs.items() if v == 0}
    assert unused == {"pins", "endpoints", "probes"}
    for name, cost in costs.items():
        lowered = costs | {name: cost - 1}
        if cost:
            BASE["reject_limit"](name, encode, source, *key, lowered)
        else:
            # 恰限已经验证这三项为零，负上限由配置校验拒绝，不能算成用量超限。
            try:
                encode(source, *key, lowered)
            except ValueError as error:
                assert error.args == ("limits",)
            else:
                raise AssertionError(("negative limit accepted", name))
    return dict(budget_rejections=len(costs) - len(unused), negative_limits=len(unused))


def binding_checks(source, key, materials):
    n, variant, stage = key
    raw, meta = materials[key]
    rebuilt = encode(source, *key)
    reference = rebuilt[0], canonical(trial(source, key, rebuilt))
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
        raise AssertionError((key, "accepted wrong binding", reason))

    def alter(**changes):
        assert any(meta[k] != value for k, value in changes.items())
        reject("inventory", check, reference, raw, canonical(meta | changes))

    neighbors = [k for k in CASES if k[0] == n and k != key]
    neighbors.append((3 if n == 2 else 2, variant, stage))
    for other_key in neighbors:
        body, other = materials[other_key]
        assert body != raw
        reject("stdin", check, reference, body, canonical(other))
        reject("inventory", check, reference, raw, canonical(other))
        for field in ("target", "node", "stage", "p2", "document", "ir_sha256", "old_sha256"):
            if meta[field] != other[field]:
                alter(**{field: other[field]})
        reject("target", encode, source | dict(target=other["target"]), *key)
        if other_key[:2] == key[:2]:
            # 相同候选的 filter 和 map 共享原正文、上下文和 P2，不能用它们识别节点。
            assert variant == FILTER and other["old_sha256"] == meta["old_sha256"]
            assert other["p2"] == meta["p2"] and other["node"] != meta["node"]
            reject("target", encode, source, *other_key)
            alter(stage=other["stage"], node=other["node"], target=other["target"])

    p2 = json.loads(source["p2"])
    for kind in ("contract-guarantee", "noninterference"):
        wrong, = (o for o in p2["obligations"] if o["definition"]["kind"] == kind)
        alter(target=wrong)
        reject("target", encode, source | dict(target=wrong), *key)
    pair, = (o for o in p2["obligations"] if o["definition"]["kind"] == "noninterference")
    p2["obligations"].remove(pair)
    partial = canonical(p2)
    reject("p2", encode, source | dict(p2=partial, p2_digest="sha256:" + digest(partial)), *key)
    unused = next(s for s in meta["inputs"] if s["origin"].get("component") == "2")
    alter(inputs=[s for s in meta["inputs"] if s != unused])
    alter(functions=[meta["functions"][0] | dict(origin="export.ticket_id.inverse")])
    alter(derived={})
    alter(generator={})
    alter(limits=LIMITS | dict(output_bytes=1048577))
    alter(old_rules_sha256="")
    reject("stdin", check, reference, raw[:-1], canonical(meta))
    bad = raw.replace(b"(<= d", b"(< d", 1)
    assert bad != raw
    proposal = meta | dict(stdin_sha256=digest(bad), usage=meta["usage"] | dict(output_bytes=len(bad)))
    reject("stdin", check, reference, bad, canonical(proposal))
    return rejected


def paired_checks(inputs, projections, n):
    """分别让上游或下游的容量项失败。只有上游失败会同时影响两个目标。"""
    stages = ("filter", "map")
    pair = {stage: projections[n, FILTER, stage] for stage in stages}
    first, second = (inputs[n, FILTER, stage] for stage in stages)
    assert first["p2"] == second["p2"] and first["query"] == second["query"]
    assert first["target"]["id"] != second["target"]["id"]
    assert first["symbols"] == second["symbols"] and pair["filter"].active == pair["map"].active
    values, = (a for label, a, *_ in totality_examples(first, n, FILTER, "filter") if label == "full")
    symbols = first["symbols"]
    tables, inverse_ok, _ = _interpretation(symbols, n, FILTER, values, 0)
    assert all(inverse_ok)
    for failed, expected in (("filter", [True, True]), ("map", [False, True])):
        hits = []
        for stage in stages:
            p = pair[stage]
            body = p.with_bounds(p.raw, {failed: n - 1} if failed in p.bounds else {})
            results = TicketQuery(symbols, n, FILTER, body, totality=True).evaluate(values, {"u000": tables["u000"]})
            assert results[:-1] == inverse_ok
            hits.append(results[-1])
        assert hits == expected


def review(tmp):
    inputs = sources(tmp)
    assert tuple(inputs) == CASES
    w = Writer(LIMITS)
    w.charge("terms")
    BASE["reject_limit"]("overflow", w.charge, "terms", MAX_COUNT)
    BASE["reject_limit"]("overflow", product, MAX_COUNT, 2)
    results = {key: encode(src, *key) for key, src in inputs.items()}
    materials = {k: (r[0], trial(inputs[k], k, r)) for k, r in results.items()}
    projections = {k: Projection(raw, inputs[k]["symbols"], *k) for k, (raw, _) in materials.items()}
    for n in (2, 3, 100):
        paired_checks(inputs, projections, n)
    bindings = _original(inputs[3, FILTER, "filter"], 3, FILTER, "filter")[-1]
    boundary = check_boundary(tmp, bindings, {s: projections[3, FILTER, s] for s in ("filter", "map")})
    rows = []
    for key, src in inputs.items():
        n, v, stage = key
        raw, meta = materials[key]
        assert meta["functions"] == [dict(name="u000", role="uf", origin="tickets.ticket_id.inverse",
                                          argument="Text", result="Int")]
        limits = budget_checks(src, key, results[key])
        rejected = binding_checks(src, key, materials)
        samples = list(totality_examples(src, *key))
        projection = projections[key]
        checks = compare(src, *key, projection, samples)
        witness = witness_checks(src, *key, projection, samples)
        negative = controls(src, *key, projection, samples)
        extra = dict.fromkeys(boundary["filter"], "")
        if (n, v) == (3, FILTER):
            extra.update(boundary[stage])
            assert extra["boundary_target"] != src["target"]["id"]
        rows.append(dict(capacity=n, variant=v, stage=stage, node=meta["node"],
                         target=src["target"]["id"], p2=src["p2_digest"],
                         original_sha256=meta["old_sha256"], stdin_sha256=digest(raw),
                         trial_sha256=digest(canonical(meta)),
                         **{"old_" + k: x for k, x in src["usage"].items()}, **meta["usage"],
                         **checks, **extra, **witness, **negative, **limits, binding_rejections=rejected))
    for field in ("target", "trial_sha256"):
        assert len({row[field] for row in rows}) == len(CASES)
    assert len({row["p2"] for row in rows}) == 9
    data = io.StringIO()
    writer = csv.DictWriter(data, rows[0].keys(), delimiter="\t", lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    return data.getvalue().encode("ascii"), materials


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="逐字节核对仓内 TSV")
    parser.add_argument("--export", type=Path, help="将十二份完整正文与清单保存到新目录")
    args = parser.parse_args()
    if args.export and (args.export.exists() or args.export.is_symlink() or not args.export.parent.is_dir()):
        parser.error("--export must name a new directory under an existing parent")
    with workspace() as tmp:
        data, materials = review(tmp)
    if args.check and data != RECORD.read_bytes():
        raise ValueError("different B04 totality record")
    if args.export:
        args.export.mkdir()
        for (n, v, stage), (raw, meta) in materials.items():
            directory = args.export / str(n) / v / stage
            directory.mkdir(parents=True)
            (directory / "stdin.smt2").write_bytes(raw)
            (directory / "trial.json").write_bytes(canonical(meta))
    if args.check:
        print(f"AX-B04 indexed totality OK: {len(CASES)} queries, {digest(data)}")
    else:
        print(data.decode("ascii"), end="")


if __name__ == "__main__":
    main()

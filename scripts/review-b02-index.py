#!/usr/bin/env python3
"""仅复跑 AX-B02 三份保证的离线索引试验。无求解器、请求或生产 profile。"""
import argparse
import csv
import io
import json
from pathlib import Path

from ax_b02_sources import CASES, ROOT, SEM, VARIANTS, canonical, digest, sources
from ax_b02_encode import LIMITS, MAX_COUNT, Limit, Writer, encode, product
from ax_b02_compare import BITMAP, examples, oracle
from ax_b02_eliminate import bitmap, check_goal, eliminate
from ax_b02_witness import witness_checks

RECORD = ROOT / "docs/records/2026-12-21-b02-index.tsv"


def measure(raw, symbols, functions):
    """从写出的文字独立重计。每个表达式根独立计深度，不内联 d。"""
    lines = raw.decode("ascii").splitlines(keepends=True)
    costs = dict.fromkeys(LIMITS, 0)
    costs.update(output_bytes=len(raw))
    entries = [*symbols, *functions]

    def term(expr, depth):
        costs["terms"] += 1
        costs["depth"] = max(costs["depth"], depth)
        if isinstance(expr, str):
            costs["fragment_bytes"] = max(costs["fragment_bytes"], len(expr))
            if expr.isdecimal():
                costs["integer_digits"] = max(costs["integer_digits"], len(expr))
            return 1
        op, *args = expr
        costs["fragment_bytes"] = max(costs["fragment_bytes"], 1 + len(op))
        costs["applications"] += op.startswith("u")
        costs["edges"] += len(args)
        return 2 + len(args) + sum(term(arg, depth + 1) for arg in args)

    for line in lines:
        cmd, *args = SEM["parse_sexp"](line)
        if cmd not in ("assert", "define-fun"):
            costs["render_steps"] += 1
            costs["fragment_bytes"] = max(costs["fragment_bytes"], len(line))
            costs["symbols"] += cmd == "declare-const"
            costs["functions"] += cmd == "declare-fun"
            continue
        expr = args[-1]
        if cmd == "assert":
            costs["fragment_bytes"] = max(costs["fragment_bytes"], len("(assert "))
            costs["assertions"] += 1
            costs["slots"] += expr[0] == "=>" and expr[2][0] == "="
            costs["pins"] += expr[0] == "="
            costs["endpoints"] += expr[0] == "=>" and expr[2][0] == "and"
        else:
            name, _, sort, _ = args
            costs["fragment_bytes"] = max(costs["fragment_bytes"], len(f"(define-fun {name} () {sort} "))
            entries.append(dict(name=name, sort=sort))
            costs["definitions"] += 1
            costs["probes"] += expr[0] == "and" and expr[1][0] == "<="
        costs["render_steps"] += 2 + term(expr, 1)
    costs["inventory_bytes"] = sum(len(canonical(entry)) for entry in entries)
    costs["render_steps"] += costs["terms"] + costs["edges"]
    return costs


def reject_limit(expected, operation, *args):
    try:
        operation(*args)
    except Limit as error:
        assert error.args == (expected,), error
        return
    raise AssertionError(("missed limit", expected))


def budget_checks(source, n, variant, result):
    raw, used, functions, _ = result
    assert used == measure(raw, source["symbols"], functions)
    assert encode(source, n, variant, used) == result
    for key, cost in used.items():
        assert cost > 0
        reject_limit(key, encode, source, n, variant, used | {key: cost - 1})
    return len(used)


def trial(source, n, variant, result):
    raw, used, functions, derived = result
    p2 = json.loads(source["p2"])
    files = ("ax_b02_encode.py", "review-p4-uf-pairing.py")
    # 审阅清单是本地比对材料。重建端从原输入重做，不从待检清单反取预算、目标或签名。
    return dict(capacity=n, variant=variant, ir_sha256=digest(source["ir"]),
                document=p2["ir_document_digest"], semantics=p2["semantics"],
                p2=source["p2_digest"], target=source["target"],
                old_sha256=digest(source["query"]), old_usage=source["usage"],
                generator={f: digest((ROOT / "scripts" / f).read_bytes()) for f in files},
                inputs=source["symbols"], functions=functions, derived=derived,
                limits=LIMITS, usage=used, stdin_sha256=digest(raw))


def check_binding(expected, raw, inventory):
    original, rebuilt = expected
    if raw != original:
        raise ValueError("stdin")
    if inventory != rebuilt:
        raise ValueError("inventory")


def binding_checks(source, n, variant, result, neighbor, other_size):
    raw, *_ = result
    meta = trial(source, n, variant, result)
    fresh = encode(source, n, variant)
    reference = fresh[0], canonical(trial(source, n, variant, fresh))
    buf = canonical(meta)
    check_binding(reference, raw, buf)
    attempted = 0

    def reject(kind, body, proposed):
        nonlocal attempted
        try:
            check_binding(reference, body, canonical(proposed))
        except ValueError as err:
            assert err.args == (kind,)
            attempted += 1
            return
        raise AssertionError(("binding accepted", kind))

    for candidate in (neighbor, other_size):
        other, other_meta = candidate
        reject("stdin", other, other_meta)
        reject("inventory", raw, other_meta)
        for field in ("target", "p2", "document", "ir_sha256", "old_sha256"):
            reject("inventory", raw, meta | {field: other_meta[field]})
    functions = meta["functions"].copy()
    lo, hi = functions[2:4]
    functions[2:4] = [lo | dict(origin=hi["origin"]), hi | dict(origin=lo["origin"])]
    altered = raw.replace(b"(< (u002 ", b"(<= (u002 ", 1)
    reject("stdin", altered, meta | dict(stdin_sha256=digest(altered),
                                        usage=meta["usage"] | dict(output_bytes=len(altered))))
    reject("stdin", raw[:-1], meta)
    reject("inventory", raw, meta | dict(functions=functions))
    reject("inventory", raw, meta | dict(inputs=source["symbols"][:-1]))
    reject("inventory", raw, meta | dict(derived={}))
    reject("inventory", raw, meta | dict(generator={}))
    reject("inventory", raw, meta | dict(semantics={}))
    reject("inventory", raw, meta | dict(limits=LIMITS | dict(output_bytes=1048577)))
    return attempted


def structural_controls(raw, symbols, variant):
    mutations = (
        (b"(= (u015 1) s10)", b"(= (u015 1) s11)"),  # 同槽同类型错列
        (b"(= (u021 1) s01)", b"(= (u021 1) s14)"),  # 同列跨槽
        (b"(< (u002 ", b"(<= (u002 "),               # 闭上界
        (b"(<= 0 (u003 ", b"(<= 1 (u003 "),           # 排除首槽
        (b"(<= (u002 ", b"(< (u002 "),                # 不允许夹住自身
        (b"(u004 (u003 ", b"(u010 (u003 "),           # 跨视图活动位
        (b"(u005 (u003 ", b"(u006 (u003 "),           # 键与同类型载荷互换
        (b"(= (u007 0)", b"(= (u007 1)"),             # 丢失载荷绑定
        (b"(u017 (u013 ", b"(u007 (u013 "),           # 读错表
        (b"(and d0 (= (u002 ", b"(or d0 (= (u002 "),  # 唯一性守卫
        (b"(u000 ", b"(u001 "),                       # 两个主键共用逆映射
        (b"(not (and d16 d17))", b"(not (and d16 (= (u007 0) 0)))"),
    )
    for old, new in mutations:
        assert old in raw
        try:
            eliminate(raw.replace(old, new, 1), symbols, 2, variant)
        except AssertionError:
            continue
        raise AssertionError(("unexpected UF accepted", old))
    return len(mutations)


def semantic_controls(raw, symbols, bindings, variant, expected):
    # 语法和类型仍合法，必须靠位图分辨。对照漏判和误判，不加入样本分母。
    mutations = [(b"(not (and d16 d17))", b"(and d16 d17)"),
                 (b"(and (=> s08 d3) (=> s16 d7))", b"true")]
    if variant == "wrong-region-join":
        mutations.append((b"(=> s08 d1)", b"(=> s08 d0)"))
    elif variant == "wrong-constant-tier":
        mutations.append((b"(= d9 d11)", b"(= d9 d9)"))
    for old, new in mutations:
        assert raw.count(old) == 1
        smt = eliminate(raw.replace(old, new), symbols, 2, variant)
        changed = bitmap(smt, bindings, 2)
        assert changed != expected, (variant, old)
        if new == b"true":
            assert changed & ~expected
        elif old != mutations[0][0]:
            assert expected & ~changed
    return len(mutations)



def review(inputs, destination=None):
    assert tuple(inputs) == CASES
    w = Writer(LIMITS)
    w.charge("terms")
    reject_limit("overflow", w.charge, "terms", MAX_COUNT)
    reject_limit("overflow", product, MAX_COUNT, 2)
    prepared = {key: encode(src, *key) for key, src in inputs.items()}

    def pair(key):
        return prepared[key][0], trial(inputs[key], *key, prepared[key])

    rows = []
    for (n, v), src in inputs.items():
        key = (n, v)
        result = prepared[key]
        raw, meta = pair(key)
        symbols = src["symbols"]
        limits = budget_checks(src, n, v, result)
        neighbor = VARIANTS[(VARIANTS.index(v) - 1) % len(VARIANTS)]
        rejected = binding_checks(src, n, v, result, pair((n, neighbor)), pair((3 if n == 2 else 2, v)))
        check_goal(raw, symbols, n, v)
        smt = eliminate(raw, symbols, n, v)
        samples = list(examples(src, n, v))
        witness = witness_checks(src, n, v, raw, samples)
        assert witness["assertions"] == result[1]["assertions"]
        assert witness["tamper_rejections"] == (0 if v == "correct" else 23)
        checks = dict(assignments="", violations="", missing="", spurious="", mask_sha256="",
                      structural_controls=0, semantic_controls=0)
        if n in (2, 3):
            bindings, old = oracle(src, n, v)
            indexed = bitmap(smt, bindings, n)
            missing, spurious = old & ~indexed, indexed & ~old
            assert not missing and not spurious, (key, BITMAP["first"](missing), BITMAP["first"](spurious))
            for label, assignment, expected in samples:
                assert smt.evaluate(assignment) is expected, (key, label, "eliminated")
            size = 1 << (8 * n)
            checks.update(assignments=size, violations=old.bit_count(), missing=missing.bit_count(),
                          spurious=spurious.bit_count(), mask_sha256=digest(indexed.to_bytes(size // 8, "little")))
            if n == 2:
                checks.update(structural_controls=structural_controls(raw, symbols, v),
                              semantic_controls=semantic_controls(raw, symbols, bindings, v, old))
        else:
            assert smt is None
            # 将第 50 槽的比较误写成自等。结构审计和单错满表必须分别检出。
            bad = raw.replace(b"(= d601 d603)", b"(= d601 d601)")
            assert bad != raw
            try:
                check_goal(bad, symbols, n, v)
            except AssertionError:
                checks["structural_controls"] = 1
            else:
                raise AssertionError("middle comparison missing")
            if v != "correct":
                example, = [item for item in samples if item[0] == "middle-only"]
                try:
                    witness_checks(src, n, v, bad, [example])
                except AssertionError as error:
                    assert error.args == ((n, v, "middle-only", 0, 1),), error
                    checks["semantic_controls"] = 1
                else:
                    raise AssertionError("middle violation missing")
        buf = canonical(meta)
        if destination:
            directory = destination / str(n) / v
            directory.mkdir(parents=True)
            (directory / "stdin.smt2").write_bytes(raw)
            (directory / "trial.json").write_bytes(buf)
        rows.append(dict(capacity=n, variant=v, target=src["target"]["id"], p2=src["p2_digest"],
                         original_sha256=meta["old_sha256"], stdin_sha256=digest(raw), trial_sha256=digest(buf),
                         **{"old_" + k: x for k, x in src["usage"].items()}, **result[1],
                         **checks, **{k: x for k, x in witness.items() if k != "assertions"},
                         budget_rejections=limits, binding_rejections=rejected))
    for field in ("target", "stdin_sha256", "trial_sha256"):
        assert len({row[field] for row in rows}) == len(CASES)
    data = io.StringIO()
    writer = csv.DictWriter(data, rows[0].keys(), delimiter="\t", lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    return data.getvalue().encode("ascii")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="逐字节核对仓内 TSV")
    parser.add_argument("--export", type=Path, help="另存九份完整试验正文和本地清单，目录必须不存在")
    args = parser.parse_args()
    if args.export:
        args.export.mkdir()
    data = review(sources(), args.export)
    if args.check:
        if data != RECORD.read_bytes():
            raise ValueError("different B02 review record")
        print(f"AX-B02 indexed guarantees OK: {len(CASES)} queries, {digest(data)}")
    else:
        print(data.decode("ascii"), end="")


if __name__ == "__main__":
    main()

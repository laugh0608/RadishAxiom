"""B04 隔离试验的资源、身份和判定负例。所有变异只作用于内存副本。"""
import json
import runpy

from ax_b02_eliminate import render
from ax_b02_sources import digest
from ax_b04_compare import EMAIL, SEM
from ax_b04_eliminate import eliminate, positions
from ax_b04_encode import LIMITS, encode
from ax_b04_sources import ROOT, canonical
from ax_b04_witness import evaluate_example

# 复用上批按表达式树、ASCII 写出片段和签名条目计数的独立复算器。
BASE = runpy.run_path(str(ROOT / "scripts/review-b02-index.py"))


def budget_checks(source, n, variant, result):
    raw, costs, functions, _ = result
    assert costs == BASE["measure"](raw, source["symbols"], functions)
    assert encode(source, n, variant, costs) == result
    for k, cost in costs.items():
        assert cost > 0
        BASE["reject_limit"](k, encode, source, n, variant, costs | {k: cost - 1})
    return len(costs)


def inventory(source, n, variant, result):
    raw, used, functions, derived = result
    p2 = json.loads(source["p2"])
    files = ("ax_b04_encode.py", "ax_b04_sources.py", "ax_b02_encode.py", "review-p4-uf-pairing.py")
    return dict(variant=variant, capacity=n, ir_sha256=digest(source["ir"]),
                document=p2["ir_document_digest"], semantics=p2["semantics"],
                p2=source["p2_digest"], target=source["target"],
                old_rules_sha256=digest((ROOT / "docs/query/map-filter-query-v0.5.md").read_bytes()),
                old_sha256=digest(source["query"]), old_usage=source["usage"],
                generator={f: digest((ROOT / "scripts" / f).read_bytes()) for f in files},
                inputs=source["symbols"], functions=functions, derived=derived,
                limits=LIMITS, usage=used, stdin_sha256=digest(raw))


def binding_checks(source, n, variant, raw, meta, neighbors):
    """从已复核的原件重建全部材料。比对双方都不能只凭候选自报的摘要。"""
    fresh = encode(source, n, variant)
    expected = fresh[0], canonical(inventory(source, n, variant, fresh))
    check = BASE["check_binding"]
    check(expected, raw, canonical(meta))
    rejected = 0

    def reject(kind, operation, *args):
        nonlocal rejected
        try:
            operation(*args)
        except ValueError as error:
            assert error.args == (kind,), error
            rejected += 1
            return
        raise AssertionError(("binding accepted", kind))

    def altered(**edits):
        reject("inventory", check, expected, raw, canonical(meta | edits))

    for body, other in neighbors:
        reject("stdin", check, expected, body, canonical(other))
        reject("inventory", check, expected, raw, canonical(other))
        for field in ("target", "p2", "ir_sha256", "document", "old_sha256"):
            altered(**{field: other[field]})
    p2 = json.loads(source["p2"])
    pair, = (o for o in p2["obligations"] if o["definition"]["kind"] == "noninterference")
    altered(target=pair)
    reject("target", encode, source | dict(target=pair), n, variant)
    # 即使移除单世界查询不会读的义务后重新计算摘要，仍须拒绝残缺 P2。
    p2["obligations"].remove(pair)
    partial = canonical(p2)
    reject("p2", encode, source | dict(p2=partial, p2_digest="sha256:" + digest(partial)), n, variant)
    for i, j in ((1, 2), (5, 6)):
        functions = meta["functions"].copy()
        a, b = functions[i], functions[j]
        functions[i], functions[j] = a | dict(origin=b["origin"]), b | dict(origin=a["origin"])
        altered(functions=functions)
    unused = next(s for s in meta["inputs"] if s["origin"].get("component") == "2")
    altered(inputs=[s for s in meta["inputs"] if s != unused])
    altered(derived={})
    altered(generator={})
    altered(semantics={})
    altered(limits=LIMITS | dict(output_bytes=1048577))
    reject("stdin", check, expected, raw[:-1], canonical(meta))
    changed = raw.replace(b"(< (u002 ", b"(<= (u002 ", 1)
    proposed = meta | dict(stdin_sha256=digest(changed), usage=meta["usage"] | dict(output_bytes=len(changed)))
    reject("stdin", check, expected, changed, canonical(proposed))
    return rejected


def controls(source, n, variant, raw, samples):
    """结构检查与具体赋值分别识别缺陷。不能用原违反总数代替逐目标结果。"""
    symbols = source["symbols"]
    rows, literals = positions(symbols, n, variant)
    cases = {label: (assignment, expected) for label, assignment, expected in samples}
    counts = dict(structural_controls=0, semantic_controls=0, literal_rejections=0)

    def refuse(body):
        assert raw != body
        try:
            eliminate(body, symbols, n, variant)
        except AssertionError:
            counts["structural_controls"] += 1
            return
        raise AssertionError("undetected alteration")

    for old, new in (
        ("(< (u001 ", "(<= (u001 "), ("(<= 0 (u002 ", "(<= 1 (u002 "),
        ("(<= (u001 ", "(< (u001 "), ("(u003 (u001 ", "(u003 (u002 "),
        ("(u005 0)", "(u005 1)"), ("(u005 (u002 ", "(u006 (u002 "),
        ("(u000 ", "(u001 "), (f"(u004 0) {rows[0][-1]}", f"(u004 0) {rows[1][-1]}"),
    ):
        refuse(raw.replace(old.encode(), new.encode(), 1))

    def distinguish(body, label, outside=0, assignment=None):
        refuse(body)
        if assignment is None:
            assignment = cases[label][0]
        before = evaluate_example(source, n, variant, raw, assignment, outside)
        after = evaluate_example(source, n, variant, body, assignment, outside)
        assert before != after, (label, n, variant)
        counts["semantic_controls"] += 1

    lines = raw.decode("ascii").splitlines()

    def replace(index, form):
        mutated = lines.copy()
        mutated[index] = render(form)
        return ("\n".join(mutated) + "\n").encode("ascii")

    parse = SEM["parse_sexp"]
    mid = n // 2
    holds = parse(lines[-3])
    clause = holds[-1][mid + 1]
    if variant == "correct":
        clause[2][3] = ["not", clause[2][3]]
        distinguish(replace(-3, holds), "full")
    elif variant == "wrong-sensitive-filter":
        # 若用已筛选的活动位作量化守卫，被删除的中间行会逃过保证。
        clause[1] = f"d{mid}"
        distinguish(replace(-3, holds), "filter-middle")
        holds = parse(lines[-3])
        holds[-1][1][2][1] = "true"
        distinguish(replace(-3, holds), "missing-default")
        # 让不存在的键落到越界的假匹配。改动第一行探测的上界。
        index = -3 - 4 * n
        probe = parse(lines[index])
        assert probe[-1][2][0] == "<"
        probe[-1][2][0] = "<="
        distinguish(replace(index, probe), "filter-only", outside=n)
    else:
        clause[2][3][2] = clause[2][3][1]
        distinguish(replace(-3, holds), "priority-middle")

    if EMAIL in literals:
        # 合并两个 literal，保持谓词使用的邮箱锚点不变。缺少 WF 互异条件就会重新违反。
        label = "filter-middle" if variant == "wrong-sensitive-filter" else "priority-middle"
        assignment = cases[label][0] | {literals[""]: EMAIL}
        assert not evaluate_example(source, n, variant, raw, assignment)
        goal = parse(lines[-2])
        assert goal[1][1].pop(1) == ["not", ["=", literals[""], literals[EMAIL]]]
        distinguish(replace(-2, goal), label, assignment=assignment)
        counts["literal_rejections"] = 1
    return counts

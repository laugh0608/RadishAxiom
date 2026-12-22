#!/usr/bin/env python3
"""离线核对 AX-B02 三个 key-cardinality 目标的索引正文、守卫和合成负例。"""
import re

from ax_b02_cardinality import encode, sources
from ax_b02_compare import BITMAP
from ax_b02_eliminate import bitmap, check_cardinality_goal, eliminate, wiring
from ax_b02_node_review import main
from ax_b02_witness import evaluate_node

KIND = "key-cardinality"


def controls(src, n, v, raw, samples, bindings, ready_mask):
    """只改内存中的正文副本。降低容量或改写输出键不产生合法的新 join IR。"""
    symbols = src["symbols"]
    pins, _ = wiring(symbols, n, v)
    orders = pins[0]
    cases = {label: values for label, values, _ in samples}
    counts = dict(structural_controls=0, synthetic_checks=0, synthetic_hits=0, synthetic_over_one="")

    def layout(body, symbols, n, v):
        eliminate(body, symbols, n, v, kind=KIND)

    def refuse(body, check=check_cardinality_goal):
        assert body != raw
        try:
            check(body, symbols, n, v)
        except AssertionError:
            counts["structural_controls"] += 1
            return body
        raise AssertionError((n, v, "undetected mutation"))

    def observe(body, label, expected, *, duplicate=False):
        # 先检查两个输入逆映射及所有辅助断言，再核对末项。
        value = evaluate_node(symbols, n, v, body, cases[label], kind=KIND, duplicate=duplicate)
        assert value is expected, (n, v, label, duplicate, expected)
        counts["synthetic_checks"] += 1
        counts["synthetic_hits"] += value

    def change(body, old, new):
        assert body.count(old.encode()) == 1, old
        return body.replace(old.encode(), new.encode())

    for old, new in (
        (b"(< (u010 ", b"(<= (u010 "), (b"(<= 0 (u011 ", b"(<= 1 (u011 "),
        (b"(<= (u010 ", b"(< (u010 "), (b"(u012 (u011 ", b"(u004 (u011 "),
        (b"(= (u013 0)", b"(= (u013 1)"), (b"(u000 ", b"(u001 "),
        (b"(and d3 (= (u010 ", b"(or d3 (= (u010 "),
    ):
        refuse(raw.replace(old, new, 1), layout)

    ready, unique, within = (f"d{5*n+i}" for i in range(3))
    failure = f"(or (not {unique}) (not {within}))"
    violation = f"(and {ready} {failure})"
    masked = f"(and {ready} {within} {failure})"
    refuse(change(raw, violation, masked))
    refuse(change(raw, violation, failure))
    refuse(change(raw, failure, f"(not {within})"))
    refuse(change(raw, f"(ite {orders[-1][0]} 1 0)", "(ite false 1 0)"))
    refuse(change(raw, f"(=> {orders[0][0]} d2)", "true"))

    def lower(bound):
        line = raw.splitlines()[-3].decode("ascii")
        assert line.startswith(f"(define-fun {within} ") and line.endswith(f" {n}))")
        return refuse(change(raw, line, line.removesuffix(f" {n}))") + f" {bound}))"))

    # 保留所有继承槽。满表超过边界一行，末槽单独活动仍合法。OK 会吞掉超限。
    overflow = lower(n - 1)
    observe(overflow, "full", True)
    observe(overflow, "last-slot", False)
    observe(change(overflow, violation, masked), "full", False)
    zero = lower(0)
    observe(zero, "empty", False)
    observe(zero, "inactive-noise", True)
    observe(zero, "invalid-tier", False)
    observe(zero, "orders-only", False)
    if v == "wrong-region-join":
        for label in (["middle-zero", "middle-multi"] if n == 100 else ["zero-match", "multi-match"]):
            observe(zero, label, False)
            observe(change(zero, violation, failure), label, True)
        j = n // 2 if n == 100 else 0
        old = f"(=> {orders[j][0]} d{5*j+1})"
        hit = f"(=> {orders[j][0]} d{5*j})"
        refuse(change(raw, old, hit))
        observe(change(zero, old, hit), "middle-multi" if n == 100 else "multi-match", True)

    # 仅在输出视图的绑定、夹逼、Hit 和 One 中令第二个键等于首键。
    # 两行活动时应暴露重复。仅首行活动时不能误报，输入逆映射始终合法。
    first, second = orders[0][1], orders[1][1]
    lines = raw.decode("ascii").splitlines(keepends=True)
    changed = [re.sub(rf"\b{second}\b", first, line) if "(u01" in line else line for line in lines]
    assert sum(a != b for a, b in zip(lines, changed, strict=True)) == 4
    duplicate = refuse("".join(changed).encode("ascii"), layout)
    observe(duplicate, "full", True, duplicate=True)
    observe(duplicate, "wrong-tier", False, duplicate=True)
    hit_only = duplicate
    for j in (0, 1):
        active = orders[j][0]
        hit_only = change(hit_only, f"(=> {active} d{5*j+4})", f"(=> {active} d{5*j+3})")
    refuse(hit_only)
    observe(hit_only, "full", False, duplicate=True)

    if n < 100:
        # 独立按活动列组合求出至少两笔订单的集合，不读取正文中的加法。
        one_or_more = two_or_more = 0
        for active, _ in orders:
            bit, domain = bindings[active]
            assert tuple(domain) == (False, True)
            column = BITMAP["column"](bit, 1 << (8 * n))
            two_or_more |= one_or_more & column
            one_or_more |= column
        bound_one = overflow if n == 2 else lower(1)
        for body, selected in ((zero, one_or_more), (bound_one, two_or_more)):
            observed = bitmap(eliminate(body, symbols, n, v, kind=KIND), bindings, n)
            assert observed and observed == ready_mask & selected, (n, v, "activity")
        counts["synthetic_over_one"] = observed.bit_count()
    return counts


if __name__ == "__main__":
    main(__doc__, KIND, sources, encode, controls)

#!/usr/bin/env python3
"""离线核对 AX-B02 三个 row-coverage 目标、参考选择和容量前输出。"""
import re

from ax_b02_compare import coverage_counts
from ax_b02_coverage import KIND, encode, sources
from ax_b02_eliminate import bitmap, check_coverage_goal, eliminate, wiring
from ax_b02_node_review import main
from ax_b02_sources import digest
from ax_b02_witness import ScalarQuery, signatures, slot_tables, tables_for


def change(body, old, new):
    assert body.count(old.encode()) == 1, old
    return body.replace(old.encode(), new.encode())


def controls(src, n, v, raw, samples, bindings, ready_mask):
    """保持输入逆映射不变。分别扰动参考选择、输出或判定，只在内存副本中执行。"""
    symbols = src["symbols"]
    pins, probes = wiring(symbols, n, v)
    orders = pins[0]
    cases = {label: values for label, values, _ in samples}
    functions = signatures(v, KIND)
    ready, forward, backward = (f"d{9*n+i}" for i in range(3))
    relation = f"(and {forward} {backward})"
    violation = f"(and {ready} (not {relation}))"
    counts = dict(structural_controls=0, synthetic_checks=0, synthetic_hits=0,
                  forward_only_missed=0, backward_only_missed=0)
    rejected = set()

    def refuse(body, *, goal=False):
        assert body != raw
        try:
            if goal:
                check_coverage_goal(body, symbols, n, v)
            else:
                eliminate(body, symbols, n, v, kind=KIND)
        except AssertionError:
            rejected.add(digest(body))
            return body
        raise AssertionError((n, v, "undetected mutation"))

    # 输出和参考视图签名相同，必须核对槽位、探测方向和端点的来源。
    for old, new in (
        ("(< (u014 ", "(<= (u014 "), ("(<= 0 (u011 ", "(<= 1 (u011 "),
        ("(<= (u010 ", "(< (u010 "), ("(u016 (u015 ", "(u012 (u015 "),
        ("(= (u013 0)", "(= (u013 1)"), ("(= (u017 0) d1)", f"(= (u017 0) {orders[0][1]})"),
        ("(u011 d1)", "(u015 d1)"), (f"(u015 {orders[0][1]})", f"(u011 {orders[0][1]})"),
    ):
        refuse(raw.replace(old.encode(), new.encode(), 1))

    def output(changes):
        # 改写指定派生项，保留原有全部槽、逐槽约束与两侧探测。
        body = raw
        for i, value in changes.items():
            j, part = divmod(i, 2)
            prefix = f"(define-fun d{i} () {('Bool', 'Text')[part]} "
            body = change(body, prefix + orders[j][part] + ")", prefix + value + ")")
        return refuse(body)

    def observe(body, label, directions, hit, *, ready_value=True, actual=None, reference=None,
                mutated_directions=None, assignment=None):
        values = cases[label] if assignment is None else assignment
        original = [(values[a], values[key]) for a, key in orders]
        selected, produced = original.copy(), original.copy()
        for side, changes in ((selected, reference), (produced, actual)):
            for i, row in (changes or {}).items():
                side[i] = row
        keys = [[key for active, key in side if active] for side in (selected, produced)]
        matches = coverage_counts(*keys)
        assert tuple(all(c == 1 for c in side) for side in matches) == directions, label
        tables, misses, inverse_ok = slot_tables(symbols, values, n, v, kind=KIND,
                                                coverage_rows=(selected, produced))
        assert all(inverse_ok)
        trace = dict.fromkeys((ready, forward, backward))
        query = ScalarQuery(body, symbols, functions, kind=KIND)
        for outside in (0, -1, n):
            results = query.evaluate(values, tables_for(functions, tables, misses, outside), observe=trace)
            assert all(results[:-1]), (n, v, label, outside, "index")
            assert trace[ready] is ready_value
            assert (trace[forward], trace[backward]) == (mutated_directions or directions)
            assert results[-1] is hit, (n, v, label, outside, "violation")
        counts["synthetic_checks"] += 1
        counts["synthetic_hits"] += hit

    full = [(True, cases["full"][key]) for _, key in orders]
    j = n // 2
    missing = output({2*j: "false"})
    removed = {j: (False, full[j][1])}
    observe(missing, "full", (False, True), True, actual=removed)
    extra = output({2: "true"})
    added = {1: (True, "")}
    observe(extra, "wrong-tier", (True, False), True, actual=added)

    # 分别只保留一个方向。删行不能靠反向发现，额外行不能靠正向发现。
    for side in (forward, backward):
        refuse(change(raw, relation, side), goal=True)
    observe(change(missing, relation, backward), "full", (False, True), False, actual=removed)
    counts["backward_only_missed"] += 1
    observe(change(extra, relation, forward), "wrong-tier", (True, False), False, actual=added)
    counts["forward_only_missed"] += 1

    # 错把实际活动位当作参考选择也会吞掉删行。
    k = 2*n + 7*j
    source = f"(=> {orders[j][0]} d{k+4})"
    circular = f"(=> d{2*j} d{k+4})"
    refuse(change(raw, source, circular), goal=True)
    observe(change(missing, source, circular), "full", (False, True), False,
            actual=removed, mutated_directions=(True, True))

    # 第一笔订单 O 的客户为 A。同一行数、不同键会使两个方向同时失败。
    wrong_key = output({1: probes[8][0]})
    observe(wrong_key, "wrong-tier", (False, False), True, actual={0: (True, "A")})
    swap = output({1: orders[-1][1], 2*n-1: orders[0][1]})
    observe(swap, "full", (True, True), False, actual={0: full[-1], n-1: full[0]})
    # 末槽移到首槽，保留所有槽的载荷。第一槽原来未活动。
    sparse = output({0: orders[-1][0], 1: orders[-1][1],
                     2*n-2: orders[0][0], 2*n-1: orders[0][1]})
    observe(sparse, "last-slot", (True, True), False, actual={0: (True, "O"), n-1: (False, "")})
    observe(output({3: orders[0][1]}), "wrong-tier", (True, True), False, actual={1: (False, "O")})

    # 仅一侧有两个同键活动行。分别把相反方向的 One 改成 Hit 才会漏报。
    duplicate = output({2: "true", 3: orders[0][1]})
    repeated = {1: (True, "O")}
    observe(duplicate, "wrong-tier", (False, True), True, actual=repeated)
    one = f"(=> {orders[0][0]} d{2*n+4})"
    hit = f"(=> {orders[0][0]} d{2*n+3})"
    refuse(change(raw, one, hit), goal=True)
    observe(change(duplicate, one, hit), "wrong-tier", (False, True), False,
            actual=repeated, mutated_directions=(True, True))

    # 参考侧重键与原输入 WF 隔离。修改第二个参考键的绑定、夹逼与正向探测，
    # 输出第二槽关闭，其余行保持。每个参考键命中一次，首个输出却有两个来源。
    lines = raw.decode("ascii").splitlines(keepends=True)
    altered = [re.sub(rf"\b{orders[1][1]}\b", orders[0][1], line) if "(u01" in line else line
               for line in lines]
    assert sum(a != b for a, b in zip(lines, altered, strict=True)) == 4
    repeated_source = refuse("".join(altered).encode("ascii"))
    mirror = change(repeated_source, f"(define-fun d2 () Bool {orders[1][0]})", "(define-fun d2 () Bool false)")
    edited = dict(reference={1: full[0]}, actual={1: (False, full[1][1])})
    observe(mirror, "full", (True, False), True, **edited)
    one, hit = f"(=> d0 d{2*n+6})", f"(=> d0 d{2*n+5})"
    refuse(change(raw, one, hit), goal=True)
    observe(change(mirror, one, hit), "full", (True, False), False, **edited, mutated_directions=(True, True))

    # 区域错连失败时，合成删行也不可报告行覆盖违反。
    unguarded = f"(not {relation})"
    refuse(change(raw, violation, unguarded), goal=True)
    if v == "wrong-region-join":
        slot = j if n == 100 else 0
        dropped = missing if n == 100 else output({0: "false"})
        for label in (["middle-zero", "middle-multi"] if n == 100 else ["zero-match", "multi-match"]):
            deleted = {slot: (False, cases[label][orders[slot][1]])}
            observe(dropped, label, (False, True), False, ready_value=False, actual=deleted)
            observe(change(dropped, violation, unguarded), label, (False, True), True,
                    ready_value=False, actual=deleted)
        # 客户主键前提不随区域连接改变。连接成功时，缺外键仍排除该输入。
        no_fk = cases["wrong-tier"] | {probes[8][0]: "absent"}
        observe(extra, "wrong-tier", (True, False), False, actual=added, assignment=no_fk)
        pre = f"(=> {orders[0][0]} d{2*n+2})"
        refuse(change(raw, pre, "true"), goal=True)
        observe(change(extra, pre, "true"), "wrong-tier", (True, False), True, actual=added, assignment=no_fk)

    if n < 100:
        # 独立观察两个方向，保留原 WF、外键和 Ready。各方向都须覆盖全部就绪赋值。
        for side in (forward, backward):
            diagnostic = change(raw, violation, f"(and {ready} {side})")
            checked = eliminate(diagnostic, symbols, n, v, kind=KIND)
            assert bitmap(checked, bindings, n) == ready_mask
    counts["structural_controls"] = len(rejected)
    return counts


if __name__ == "__main__":
    main(__doc__, KIND, sources, encode, controls)

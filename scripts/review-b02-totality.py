#!/usr/bin/env python3
"""仅离线核对 AX-B02 三个 totality 目标的双端点索引，输出可复验的 TSV。"""
from ax_b02_eliminate import bitmap, check_totality_goal, eliminate, wiring
from ax_b02_node_review import main
from ax_b02_sources import sources
from ax_b02_totality import encode
from ax_b02_witness import evaluate_node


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
        eliminate(body, symbols, n, v, kind="totality")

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
            smt = eliminate(bad, symbols, n, v, kind="totality")
            changed = bitmap(smt, bindings, n)
            if label == "orders-only":
                assert changed & ~original and not original & ~changed
            else:
                missing = original & ~changed
                assert missing and not changed & ~original
                counts["hit_only_missing"] = missing.bit_count()
        else:
            (_, assignment, expected), = (s for s in samples if s[0] == label)
            assert evaluate_node(symbols, n, v, raw, assignment) is expected
            assert evaluate_node(symbols, n, v, bad, assignment) is not expected
        counts["semantic_controls"] += 1
    return counts


if __name__ == "__main__":
    main(__doc__, "totality", lambda: sources("totality"), encode, controls)

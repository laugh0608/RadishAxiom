"""从实际 B04 总性试验正文检查目标、消去输入逆映射并观察节点活动位。"""
from itertools import combinations

from ax_b02_eliminate import render, scalar
from ax_b04_compare import BITMAP, CompactSmt, EMAIL, SEM, evaluate, totality_oracle
from ax_b04_eliminate import leaves, positions
from ax_b04_witness import FILTER, TicketQuery, _interpretation
from ax_b02_sources import digest


class Projection:
    """只接受固定的三种输入和四个节点。两个阶段各自保留容量条件。"""

    def __init__(self, raw, symbols, n, v, stage):
        assert n in (2, 3, 100) and stage in (("filter", "map") if v == FILTER else ("map",))
        assert raw.isascii() and raw.endswith(b"\n") and b"\r" not in raw and b";" not in raw
        self.raw, self.n = raw, n
        self.rows, self.literals = positions(symbols, n, v)
        lines = raw.decode("ascii").splitlines()
        forms = map(SEM["parse_sexp"], lines)
        assert next(forms) == ["set-logic", "QF_UFLIA"]
        assert next(forms) == ["declare-sort", "Text", "0"]
        for s in symbols:
            assert next(forms) == ["declare-const", s["name"], s["sort"]]
        assert next(forms) == ["declare-fun", "u000", ["Text"], "Int"]
        wf = ["and"]
        if EMAIL in self.literals:
            wf.append(["not", ["=", self.literals[""], self.literals[EMAIL]]])
        for i, (active, category, _, _, priority, key) in enumerate(self.rows):
            assert next(forms) == ["assert", ["=>", active, ["=", ["u000", key], str(i)]]]
            ranges = [["and", ["<=", "0", field], ["<", field, "2"]] for field in (category, priority)]
            wf.append(["=>", active, ["and", *ranges]])

        self.prefix = lines[:2 + len(symbols)]
        serial = 0

        def definition(sort):
            nonlocal serial
            cmd, name, args, actual, expr = next(forms)
            assert (cmd, name, args, actual) == ("define-fun", f"d{serial}", [], sort)
            self.prefix.append(render([cmd, name, args, actual, scalar(expr)]))
            serial += 1
            return name, expr

        self.valid, body = definition("Bool")
        assert body == wf
        self.active = []
        for active, _, contact, *_ in self.rows:
            if v == FILTER:
                selected, expr = definition("Bool")
                assert expr == ["and", active, ["=", contact, self.literals[EMAIL]]]
                active = selected
            self.active.append(active)
        self.count, total = definition("Int")
        assert list(leaves(total)) == [["ite", a, "1", "0"] for a in self.active]
        self.bounds = {}
        stages = ("filter", "map") if v == FILTER and stage == "map" else (stage,)
        for node in stages:
            within, expr = definition("Bool")
            assert expr == ["<=", self.count, str(n)]
            self.bounds[node] = within
        ok = ["and", *self.bounds.values()] if len(stages) > 1 else self.bounds[stage]
        cmd, self.goal = next(forms)
        assert cmd == "assert" and self.goal == ["and", self.valid, ["not", ok]]
        assert next(forms) == ["check-sat"] and next(forms, None) is None

    def reduced(self, observation=None, *, bounds=None):
        """小域内逆映射可扩展当且仅当活动输入主键两两不同。诊断副本另计。"""
        assert self.n in (2, 3)
        constraints = [["not", ["and", a[0], b[0], ["=", a[-1], b[-1]]]]
                       for a, b in combinations(self.rows, 2)]
        tail = self.goal if observation is None else ["and", self.valid, observation]
        lines = self.prefix + [render(["assert", ["and", *constraints, tail]]), "(check-sat)"]
        body = ("\n".join(lines) + "\n").encode("ascii")
        return CompactSmt(self.with_bounds(body, bounds or {}))

    def with_bounds(self, body, bounds):
        """仅供负例。只改指定节点的比较上限，不改变来源槽位、计数或另一个节点。"""
        for stage, bound in bounds.items():
            assert 0 <= bound < self.n
            head = f"(define-fun {self.bounds[stage]} () Bool (<= {self.count} "
            original = f"{head}{self.n}))".encode()
            assert body.count(original) == 1
            body = body.replace(original, f"{head}{bound}))".encode())
        return body


def compare(src, n, v, stage, projection, examples):
    checks = dict(assignments="", violations="", missing="", spurious="", mask_sha256="",
                  wf="", wf_sha256="", activity_sha256="", over_one="", upstream_over_one="")
    if n == 100:
        return checks
    bindings, original, wf, selected = totality_oracle(src, n, v, stage)
    smt = projection.reduced()
    indexed = evaluate(smt, bindings, n)
    missing, spurious = original & ~indexed, indexed & ~original
    assert not missing and not spurious, (n, v, stage, BITMAP["first"](missing), BITMAP["first"](spurious))
    for label, assignment, hit, *_ in examples:
        assert smt.evaluate(assignment) is hit, (n, v, stage, label)
    size = 1 << (6 * n)

    def packed(bits):
        return bits.to_bytes(size // 8, "little")

    assert evaluate(projection.reduced("true"), bindings, n) == wf
    actual = tuple(evaluate(projection.reduced(a), bindings, n) for a in projection.active)
    assert len(selected) == n and actual == selected
    # 独立从逐槽 IR 位图计算超过一行的集合，与只改一处容量的诊断副本比对。
    any_row = multiple = 0
    for column in selected:
        multiple |= any_row & column
        any_row |= column
    assert multiple and multiple != any_row and any_row != wf
    for node in projection.bounds:
        for bound, expected in ((0, any_row), (1, multiple)):
            altered = projection.reduced(bounds={node: bound})
            assert evaluate(altered, bindings, n) == expected, (n, v, stage, node, bound)
    if len(projection.bounds) > 1:
        checks["upstream_over_one"] = multiple.bit_count()
    checks.update(assignments=size, violations=original.bit_count(), missing=missing.bit_count(),
                  spurious=spurious.bit_count(), mask_sha256=digest(packed(indexed)),
                  wf=wf.bit_count(), wf_sha256=digest(packed(wf)),
                  activity_sha256=digest(b"".join(map(packed, actual))), over_one=multiple.bit_count())
    return checks


def witness_checks(src, n, v, stage, projection, examples):
    symbols = src["symbols"]
    query = TicketQuery(symbols, n, v, projection.raw, totality=True)
    counts = dict(examples=0, admissible_examples=0, interpretations=0, tamper_rejections=0)
    for label, values, expected, wf, active in examples:
        counts["examples"] += 1
        counts["admissible_examples"] += wf
        for outside in (0, -1, n):
            tables, inverse_ok, _ = _interpretation(symbols, n, v, values, outside)
            tables = {"u000": tables["u000"]}
            observed = dict.fromkeys((projection.valid, *projection.active, projection.count))
            results = query.evaluate(values, tables, observe=observed)
            assert results[:-1] == inverse_ok, (v, stage, label, "inverse")
            assert (all(inverse_ok) and observed[projection.valid]) is wf
            if wf:
                assert tuple(observed[a] for a in projection.active) == active, (v, stage, label)
                assert observed[projection.count] == sum(active)
            assert all(results) is expected
            counts["interpretations"] += 1
        if label == "full":
            inverse, default = tables["u000"]
            assert len(inverse) == n
            key = values[projection.rows[n // 2][-1]]
            changed = {"u000": (inverse | {key: n}, default)}
            rejected = query.evaluate(values, changed)[:-1]
            assert rejected.count(False) == 1 and not rejected[n // 2]
            counts["tamper_rejections"] += 1
    assert counts["examples"] and counts["tamper_rejections"] == 1
    return counts


def controls(src, n, v, stage, projection, examples):
    """负例仅改动内存副本。用独立函数解释确认变异前后实际断言真假。"""
    symbols, raw = src["symbols"], projection.raw
    cases = {label: assignment for label, assignment, *_ in examples}
    counts = dict(structural_controls=0, synthetic_checks=0, synthetic_hits=0,
                  literal_rejections=0, propagation_checks=0)

    def refuse(body):
        assert body != raw
        try:
            Projection(body, symbols, n, v, stage)
        except AssertionError:
            counts["structural_controls"] += 1
            return body
        raise AssertionError((n, v, stage, "accepted mutation"))

    def change(old, new):
        left, right = render(old).encode(), render(new).encode()
        assert raw.count(left) == 1
        return refuse(raw.replace(left, right))

    def observe(body, label, hit, *, collapse=False):
        values = cases[label]
        if collapse:
            values = values | {projection.literals[""]: EMAIL}
        tables, inverse_ok, _ = _interpretation(symbols, n, v, values, -1)
        query = TicketQuery(symbols, n, v, body, totality=True)
        results = query.evaluate(values, {"u000": tables["u000"]})
        assert results[:-1] == inverse_ok and all(results) is hit, (n, v, stage, label, hit)
        counts["synthetic_checks"] += 1
        counts["synthetic_hits"] += hit

    rows = projection.rows
    refuse(raw.replace(b"(=> " + rows[0][0].encode() + b" (= (u000 ",
                       b"(=> " + rows[1][0].encode() + b" (= (u000 ", 1))
    refuse(raw.replace(b"(< ", b"(<= ", 1))
    last = projection.active[-1]
    change(["ite", last, "1", "0"], ["ite", projection.active[0], "1", "0"])
    change(projection.goal, ["and", projection.valid, "false"])
    lower = refuse(projection.with_bounds(raw, {stage: n - 1}))
    zero = refuse(projection.with_bounds(raw, {stage: 0}))
    observe(lower, "full", True)
    observe(lower, "filter-middle", v != FILTER)
    observe(zero, "empty", False)
    observe(zero, "inactive-noise", v != FILTER)
    observe(zero, "literal-key", v != FILTER)
    for label in ("duplicate-key", "invalid-category", "invalid-priority"):
        observe(zero, label, False)
    if EMAIL in projection.literals:
        # 相同的合成值破坏两个不同的 Text 锚点。即使当前目标为假也必须先检查 WF。
        observe(zero, "full", True)
        observe(zero, "full", False, collapse=True)
        counts["literal_rejections"] += 1
        change(["not", ["=", projection.literals[""], projection.literals[EMAIL]]], "true")
    if v == FILTER:
        j = n // 2
        selected = ["and", rows[j][0], ["=", rows[j][2], projection.literals[EMAIL]]]
        unfiltered = change(selected, rows[j][0])
        observe(projection.with_bounds(unfiltered, {stage: n - 1}), "filter-middle", True)
        change(selected, ["and", rows[j][0], ["=", rows[j][3], projection.literals[EMAIL]]])
    if len(projection.bounds) == 2:
        # 上游失败必须传播到 map。删除来源或把来源成功当作前提均造成漏报。
        upstream, local = projection.bounds.values()
        upstream_failure = refuse(projection.with_bounds(raw, {"filter": n - 1}))
        observe(upstream_failure, "full", True)
        observe(upstream_failure, "filter-middle", False)
        for bad in (["and", projection.valid, ["not", local]],
                    ["and", projection.valid, upstream, ["not", local]]):
            dropped = change(projection.goal, bad)
            observe(projection.with_bounds(dropped, {"filter": n - 1}), "full", False)
            counts["propagation_checks"] += 1
        local_ignored = change(projection.goal, ["and", projection.valid, ["not", upstream]])
        observe(projection.with_bounds(local_ignored, {"map": n - 1}), "full", False)
    return counts

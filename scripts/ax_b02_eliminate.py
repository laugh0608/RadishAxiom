"""从实际查询文本消去受限 UF。仅支持本试验的固定文法，不导入编码器。"""
from itertools import combinations

from ax_b02_compare import BITMAP, CAP3, SEM


def render(term):
    if isinstance(term, str):
        return term
    return "(" + " ".join(map(render, term)) + ")"


def scalar(expr, *, disjunction=False):
    """尾部只允许标量。把蕴含换成旧求值器支持的布尔运算。"""
    if isinstance(expr, str):
        assert not expr.startswith("u")
        return expr
    op, *args = expr
    assert op in ("=>", "and", "not", "=", "<=", "<", "+", "ite") or (disjunction and op == "or")
    args = [scalar(a, disjunction=disjunction) for a in args]
    if op == "=>":
        a, b = args
        return ["or", ["not", a], b]
    return [op, *args]


def symbol(i):
    return f"u{i:03}"


def valid(base, key, endpoint, capacity):
    t = [symbol(base + endpoint), key]
    return ["and", ["<=", "0", t], ["<", t, str(capacity)],
            [symbol(base + 2), t], ["=", [symbol(base + 3), t], key]]


def wiring(symbols, n, variant):
    """按固定的 B02 字段位置对照每个槽。不能从待检 UF 推导预期来源。"""
    slots = {(o["interface"], int(o["slot"]), o["component"]): s["name"]
             for s in symbols if (o := s["origin"])["kind"] == "input"}
    assert len(slots) == 8 * n
    pins = {i: [] for i in (0, 1, 2, 8, 12, 18)}
    probes = {i: [] for i in (2, 8, 12, 18)}
    region = variant == "wrong-region-join"
    for j in range(n):
        components = ("active", "0", "1", "2")
        a, customer, order, area = (slots["orders", j, c] for c in components)
        b, key, place, tier = (slots["customers", j, c] for c in components)
        pins[0].append((a, order))
        pins[1].append((b, key))
        pins[2].append([b, place, key, tier] if region else [b, key, place, tier])
        pins[8].append([b, key])
        pins[12].append([b, key, place, tier])
        pins[18].append([a, order, "1" if variant == "wrong-constant-tier" else f"d{4*j+2}"])
        probes[2].append(area if region else customer)
        probes[8].append(customer)
        probes[12].append(customer)
        probes[18].append(order)
    return pins, probes


def leaves(expr):
    if expr[0] == "+":
        _, left, right = expr
        yield from leaves(left)
        yield from leaves(right)
    else:
        yield expr


def check_goal(raw, symbols, n, variant):
    """逐槽核对程序、保证和顶层守卫。容量加法只核对叶顺序，不要求特定结合方式。"""
    pins, _ = wiring(symbols, n, variant)
    program, holds, goal = map(SEM["parse_sexp"], raw.decode("ascii").splitlines()[-4:-1])
    assert program[:4] == ["define-fun", f"d{8*n}", [], "Bool"]
    assert holds[:4] == ["define-fun", f"d{8*n+1}", [], "Bool"]
    assert program[4][0] == "and" and len(program[4]) == n + 2
    assert holds[4][0] == "and" and len(holds[4]) == n + 1
    wf, pre = ["and"], ["and"]
    for j in range(n):
        order = pins[0][j][0]
        active, _, _, tier = pins[12][j]
        wf.append(["=>", active, ["and", ["<=", "0", tier], ["<", tier, "2"]]])
        pre.append(["=>", order, f"d{4*j+3}"])
        assert program[4][j+1] == ["=>", order, f"d{4*j+1}"]
        k = 4 * (n + j)
        assert holds[4][j+1] == ["=>", order, ["and", f"d{k}", f"d{k+2}", ["=", f"d{k+1}", f"d{k+3}"]]]

    op, total, bound = program[4][-1]
    assert op == "<=" and bound == str(n)
    assert list(leaves(total)) == [["ite", a, "1", "0"] for a, _ in pins[0]]
    assert goal == ["assert", ["and", wf, pre, ["not", ["and", program[1], holds[1]]]]]


def check_totality_goal(raw, symbols, n, variant):
    """独立核对目标。总性只看指定连接的成功条件，不读取输出值。"""
    pins, _ = wiring(symbols, n, variant)
    program, goal = map(SEM["parse_sexp"], raw.decode("ascii").splitlines()[-3:-1])
    wf, pre, ok = ["and"], ["and"], ["and"]
    for j, (active, _) in enumerate(pins[0]):
        customer, _, _, tier = pins[12][j]
        wf.append(["=>", customer, ["and", ["<=", "0", tier], ["<", tier, "2"]]])
        pre.append(["=>", active, f"d{3*j+2}"])
        ok.append(["=>", active, f"d{3*j+1}"])
    assert program[:4] == ["define-fun", f"d{3*n}", [], "Bool"]
    assert program[4][:-1] == ok
    op, total, bound = program[4][-1]
    assert op == "<=" and bound == str(n)
    assert list(leaves(total)) == [["ite", a, "1", "0"] for a, _ in pins[0]]
    assert goal == ["assert", ["and", wf, pre, ["not", program[1]]]]


def check_cardinality_goal(raw, symbols, n, variant):
    """直接检查实际尾部，另返回仅观察 WF ∧ Pre ∧ Ready 的诊断副本。"""
    pins, _ = wiring(symbols, n, variant)
    lines = raw.decode("ascii").splitlines()
    ready, unique, within, goal = map(SEM["parse_sexp"], lines[-5:-1])
    wf, pre, joins, keys = ["and"], ["and"], ["and"], ["and"]
    for j, (active, _) in enumerate(pins[0]):
        customer, _, _, tier = pins[12][j]
        wf.append(["=>", customer, ["and", ["<=", "0", tier], ["<", tier, "2"]]])
        pre.append(["=>", active, f"d{5*j+2}"])
        joins.append(["=>", active, f"d{5*j+1}"])
        keys.append(["=>", active, f"d{5*j+4}"])
    assert ready == ["define-fun", f"d{5*n}", [], "Bool", joins]
    assert unique == ["define-fun", f"d{5*n+1}", [], "Bool", keys]
    assert len(within) == 5 and within[:4] == ["define-fun", f"d{5*n+2}", [], "Bool"]
    op, total, bound = within[4]
    assert op == "<=" and bound == str(n)
    assert list(leaves(total)) == [["ite", a, "1", "0"] for a, _ in pins[0]]
    violation = ["and", ready[1], ["or", ["not", unique[1]], ["not", within[1]]]]
    assert goal == ["assert", ["and", wf, pre, violation]]
    goal[1][-1] = ready[1]
    lines[-2] = render(goal)
    return ("\n".join(lines) + "\n").encode("ascii")


def check_coverage_goal(raw, symbols, n, variant):
    """正向从左表选择查输出，反向从容量前输出查左表。另导出守卫诊断。"""
    pins, _ = wiring(symbols, n, variant)
    lines = raw.decode("ascii").splitlines()
    ready, forward, backward, goal = map(SEM["parse_sexp"], lines[-5:-1])
    wf, pre, joins = ["and"], ["and"], ["and"]
    selected, produced = ["and"], ["and"]
    for j, (active, _) in enumerate(pins[0]):
        k = 2 * n + 7 * j
        customer, _, _, tier = pins[12][j]
        wf.append(["=>", customer, ["and", ["<=", "0", tier], ["<", tier, "2"]]])
        pre.append(["=>", active, f"d{k+2}"])
        joins.append(["=>", active, f"d{k+1}"])
        selected.append(["=>", active, f"d{k+4}"])
        produced.append(["=>", f"d{2*j}", f"d{k+6}"])
    assert ready == ["define-fun", f"d{9*n}", [], "Bool", joins]
    assert forward == ["define-fun", f"d{9*n+1}", [], "Bool", selected]
    assert backward == ["define-fun", f"d{9*n+2}", [], "Bool", produced]
    violation = ["and", ready[1], ["not", ["and", forward[1], backward[1]]]]
    assert goal == ["assert", ["and", wf, pre, violation]]
    goal[1][-1] = ready[1]
    lines[-2] = render(goal)
    return ("\n".join(lines) + "\n").encode("ascii")


def eliminate(raw, symbols, n, variant, *, kind="contract-guarantee"):
    """按依赖顺序消费视图。容量 100 仅检查结构，不物化二次展开的扫描。"""
    assert n in (2, 3, 100) and raw.isascii() and raw.endswith(b"\n")
    assert b"\r" not in raw and b";" not in raw
    lines = raw.decode("ascii").splitlines()
    forms = map(SEM["parse_sexp"], lines)
    assert next(forms) == ["set-logic", "QF_UFLIA"]
    assert next(forms) == ["declare-sort", "Text", "0"]
    result = lines[:2 + len(symbols)]
    sorts = {}
    for s in symbols:
        name, sort = s["name"], s["sort"]
        assert name not in sorts and next(forms) == ["declare-const", name, sort]
        sorts[name] = sort
    views = {2: ("Bool", "Text", "Text", "Int"), 8: ("Bool", "Text"),
             12: ("Bool", "Text", "Text", "Int"), 18: ("Bool", "Text", "Int")}
    assert kind in ("contract-guarantee", "totality", "key-cardinality", "row-coverage")
    node = kind != "contract-guarantee"
    cardinality = kind == "key-cardinality"
    coverage = kind == "row-coverage"
    if node:
        views = {2: ("Bool", "Text"), 6: ("Bool", "Text")}
    if cardinality or coverage:
        views[10] = ("Bool", "Text")
    if coverage:
        views[14] = ("Bool", "Text")
    signatures = [("Text", "Int")] * 2
    for base, fields in views.items():
        assert len(signatures) == base
        signatures.extend([("Text", "Int")] * 2)
        signatures.extend(("Int", sort) for sort in fields)
    for i, (arg, sort) in enumerate(signatures):
        assert next(forms) == ["declare-fun", symbol(i), [arg], sort]

    pins, probes = wiring(symbols, n, variant)
    if node:
        # 节点目标只投影活动位和键。外键仍按 customer_id，不能跟随错误的区域连接。
        pins[2] = [row[:2] for row in pins[2]]
        pins[6], probes[6] = pins[8], probes[8]
    if cardinality or coverage:
        pins[10] = [list(row) for row in pins[0]]
    if cardinality:
        probes[10] = [key for _, key in pins[0]]
    if coverage:
        # 视图 10 是左表的参考选择。视图 14 的来源和反向查找键必须指向输出定义。
        pins[14] = [[f"d{2*j}", f"d{2*j+1}"] for j in range(n)]
        probes[14] = [key for _, key in pins[0]]
        probes[10] = [key for _, key in pins[14]]
    small = n <= 3
    unique = []
    for i in range(2):
        keys = []
        for j in range(n):
            command, (op, active, (eq, (fn, key), index)) = next(forms)
            assert (command, op, eq, fn, index) == ("assert", "=>", "=", symbol(i), str(j))
            assert sorts[active] == "Bool" and sorts[key] == "Text"
            keys.append((active, key))
        assert keys == pins[i]
        # 同一活动键的逆映射不能指向两个下标。反向可任取未出现键的值。
        if small:
            unique.extend(["not", ["and", a, b, ["=", x, y]]] for (a, x), (b, y) in combinations(keys, 2))

    def bindings(base):
        rows = []
        for j in range(n):
            row = []
            for k, sort in enumerate(views[base], 2):
                cmd, (eq, (fn, index), ref) = next(forms)
                assert (cmd, eq, fn, index) == ("assert", "=", symbol(base + k), str(j))
                assert (sort == "Int" and ref == "1") or sorts[ref] == sort
                row.append(ref)
            assert row == pins[base][j]
            active, key = row[:2]
            # 逐槽绑定、端点命中并夹住每个活动下标，排除任意选择匹配行。
            assert next(forms) == ["assert", ["=>", active, ["and", valid(base, key, 0, n),
                valid(base, key, 1, n), ["<=", [symbol(base), key], str(j)],
                ["<=", str(j), [symbol(base + 1), key]]]]]
            rows.append(row)
        return rows

    def define(sort):
        cmd, name, params, actual, expr = next(forms)
        assert (cmd, name, params, actual) == ("define-fun", f"d{len(sorts) - len(symbols)}", [], sort)
        assert name not in sorts
        sorts[name] = sort
        return name, expr

    def emit(name, expr):
        result.append(f"(define-fun {name} () {sorts[name]} {render(expr)})")

    def probe(base, j):
        hit, expr = define("Bool")
        key = expr[-1][-1]
        assert key == probes[base][j]
        assert sorts[key] == "Text" and expr == valid(base, key, 1, n)
        hi = [symbol(base + 1), key]
        if small:
            matches = [["and", a, ["=", k, key]] for a, k, *_ in rows[base]]
            emit(hit, ["or", *matches])
        if base in (2, 10, 14):
            one, expr = define("Bool")
            assert expr == ["and", hit, ["=", [symbol(base), key], hi]]
            if small:
                count = "0"
                for match in matches:
                    count = ["+", count, ["ite", match, "1", "0"]]
                emit(one, ["=", count, "1"])
        if not node and base != 8:
            data, expr = define("Int")
            assert expr == ["ite", hit, [symbol(base + 1 + len(views[base])), hi], "0"]
            if small:
                value = "0"
                for match, row in zip(matches, rows[base], strict=True):
                    value = ["ite", match, row[-1], value]
                emit(data, value)

    rows = {base: bindings(base) for base in views if base not in (14, 18)}
    if coverage:
        # 三案实际输出均保留左槽且直接投影订单号。逐项核对并保留别名，不合并两张表。
        for active, key in pins[0]:
            for sort, source in (("Bool", active), ("Text", key)):
                alias, expr = define(sort)
                assert expr == source and sorts[source] == sort
                if small:
                    emit(alias, expr)
        rows[14] = bindings(14)
    for j in range(n):
        probe(2, j)
        probe(6 if node else 8, j)
        if coverage:
            probe(14, j)
        if cardinality or coverage:
            probe(10, j)
    if not node:
        rows[18] = bindings(18)
        for j in range(n):
            probe(12, j)
            probe(18, j)
    for _ in range({"totality": 1, "contract-guarantee": 2, "key-cardinality": 3, "row-coverage": 3}[kind]):
        name, expr = define("Bool")
        emit(name, scalar(expr))
    cmd, goal = next(forms)
    assert cmd == "assert" and next(forms) == ["check-sat"] and next(forms, None) is None
    tail = scalar(goal, disjunction=cardinality)
    if small:
        result.extend((render(["assert", ["and", *unique, tail]]), "(check-sat)"))
        return BITMAP["CompactSmt"](("\n".join(result) + "\n").encode("ascii"))
    return None


def bitmap(smt, bindings, n):
    assert n in (2, 3) and smt.symbols.keys() == bindings.keys()
    if n == 3:
        return CAP3["evaluate"](smt, bindings)
    size = 1 << 16
    return BITMAP["evaluate"](smt, bindings, (1 << size) - 1, size)

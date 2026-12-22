"""从 B04 试验正文反向核对所有槽。只在小容量将已识别的 UF 消成原序扫描。"""
from itertools import combinations

from ax_b02_eliminate import render, scalar, symbol, valid
from ax_b04_compare import CompactSmt, EMAIL, SEM


def positions(symbols, n, variant):
    """以原符号来源还原槽号，不能拿导出表的 active 反推保证的量化范围。"""
    parts = ("active", "0", "1", "2", "3", "4")
    slots, literals = {}, {}
    for s in symbols:
        origin, name = s["origin"], s["name"]
        if origin["kind"] == "text-literal":
            assert s["sort"] == "Text" and origin["value"] not in literals
            literals[origin["value"]] = name
        else:
            assert origin["kind"] == "input" and origin["interface"] == "tickets"
            slot = (int(origin["slot"]), origin["component"])
            assert slot not in slots
            slots[slot] = name
    assert len(slots) == 6 * n
    assert literals.keys() == ({""} if variant == "correct" else {"", EMAIL})
    return [tuple(slots[i, p] for p in parts) for i in range(n)], literals


def leaves(expr):
    if expr[0] == "+":
        _, a, b = expr
        yield from leaves(a)
        yield from leaves(b)
    else:
        yield expr


def eliminate(raw, symbols, n, variant):
    assert n in (2, 3, 100) and variant in ("correct", "wrong-sensitive-filter", "wrong-sensitive-priority")
    assert raw.isascii() and raw.endswith(b"\n") and b";" not in raw and b"\r" not in raw
    lines = raw.decode("ascii").splitlines()
    forms = map(SEM["parse_sexp"], lines)
    assert next(forms) == ["set-logic", "QF_UFLIA"] and next(forms) == ["declare-sort", "Text", "0"]
    for s in symbols:
        assert next(forms) == ["declare-const", s["name"], s["sort"]]
    signatures = [("Text", "Int")] * 3 + [("Int", t) for t in ("Bool", "Text", "Int", "Int")]
    for i, (arg, result) in enumerate(signatures):
        assert next(forms) == ["declare-fun", symbol(i), [arg], result]

    small = n <= 3
    reduced = lines[:2 + len(symbols)]
    counter = 0

    def definition(sort):
        nonlocal counter
        cmd, name, args, actual, expr = next(forms)
        assert (cmd, name, args, actual) == ("define-fun", f"d{counter}", [], sort)
        counter += 1
        return name, expr

    def emit(name, sort, expr):
        if small:
            reduced.append(f"(define-fun {name} () {sort} {render(expr)})")

    rows, literals = positions(symbols, n, variant)
    wf = ["and"]
    if EMAIL in literals:
        wf.append(["not", ["=", literals[""], literals[EMAIL]]])
    exports = []
    for j, (active, category, contact, _, priority, key) in enumerate(rows):
        assert next(forms) == ["assert", ["=>", active, ["=", ["u000", key], str(j)]]]
        ranges = [["and", ["<=", "0", field], ["<", field, "2"]] for field in (category, priority)]
        wf.append(["=>", active, ["and", *ranges]])
        if variant == "wrong-sensitive-filter":
            selected, body = definition("Bool")
            assert body == ["and", active, ["=", contact, literals[EMAIL]]]
            emit(selected, "Bool", body)
            active = selected
        if variant == "wrong-sensitive-priority":
            priority, body = definition("Int")
            assert body == ["ite", ["=", contact, literals[EMAIL]], "0", "1"]
            emit(priority, "Int", body)
        exports.append((active, key, category, priority))

    program = []
    for _ in range(2 if variant == "wrong-sensitive-filter" else 1):
        ok, body = definition("Bool")
        op, count, limit = body
        assert (op, limit) == ("<=", str(n))
        assert list(leaves(count)) == [["ite", a, "1", "0"] for a, *_ in exports]
        program.append(ok)
        emit(ok, "Bool", body)

    # 每个槽都绑定完整活动位、键和两列。首尾必须命中且夹住全部活动匹配。
    for j, row in enumerate(exports):
        for i, ref in enumerate(row, 3):
            assert next(forms) == ["assert", ["=", [symbol(i), str(j)], ref]]
        active, key = row[:2]
        bounds = ["and", valid(1, key, 0, n), valid(1, key, 1, n),
                  ["<=", ["u001", key], str(j)], ["<=", str(j), ["u002", key]]]
        assert next(forms) == ["assert", ["=>", active, bounds]]

    clauses = []
    for active, category, _, _, priority, key in rows:
        hit, expr = definition("Bool")
        assert expr == valid(1, key, 1, n)
        if small:
            matches = [["and", a, ["=", k, key]] for a, k, *_ in exports]
            emit(hit, "Bool", ["or", *matches])
        equalities = []
        for field, slot, sort, default in ((category, 2, "Int", "0"), (priority, 3, "Int", "0"),
                                           (key, 1, "Text", literals[""])):
            value, expr = definition(sort)
            assert expr == ["ite", hit, [symbol(3 + slot), ["u002", key]], default]
            if small:
                scan = default
                for match, row in zip(matches, exports, strict=True):
                    scan = ["ite", match, row[slot], scan]
                emit(value, sort, scan)
            equalities.append(["=", field, value])
        clauses.append(["=>", active, ["and", hit, *equalities]])
    holds, body = definition("Bool")
    assert body == ["and", *clauses]
    emit(holds, "Bool", scalar(body))
    cmd, final = next(forms)
    assert cmd == "assert" and final == ["and", wf, ["not", ["and", *program, holds]]]
    assert next(forms) == ["check-sat"] and next(forms, None) is None

    if small:
        # 逆映射恰要求所有活动的输入键互异，不约束被筛掉之前的非活动载荷。
        unique = [["not", ["and", a[0], b[0], ["=", a[-1], b[-1]]]]
                  for a, b in combinations(rows, 2)]
        reduced.extend([render(["assert", ["and", *unique, scalar(final)]]), "(check-sat)"])
        return CompactSmt(("\n".join(reduced) + "\n").encode("ascii"))
    return None

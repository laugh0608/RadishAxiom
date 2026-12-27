"""合成班次的终端对照。手选首对及执行首错，从各份源码独立计算位置。"""
import json


TITLE = "规范冲突 · 本次输入的两条要求无法同时满足\n"
CALL = "times.lookup(t.service)"
GAP = "s.gate == t.depart - t.gap"
LEAD = "t.depart - t.lead == s.warn"
AND = "\n                and "


def _variants(source, shared):
    def swap(expr):
        return " == ".join(reversed(expr.split(" == ")))

    second = LEAD.replace("s.warn", "s.gate") if shared else LEAD
    for label, terms in [
        ("original", (GAP, second)),
        ("reverse", (second, GAP)),
        ("both-flipped", (swap(second), swap(GAP))),
        ("lead-flipped", (GAP, swap(second))),
        ("repeat-gap", (swap(GAP), second, GAP)),
        ("repeat-lead", (second, GAP, swap(second))),
        ("repeat-lookup", (GAP, second)),
    ]:
        src = source.replace(GAP + AND + LEAD, AND.join(terms))
        if label == "repeat-lookup":
            start = src.index("match " + CALL)
            end = src.index("}", start) + 1
            src = src[:end] + " and " + src[start:end] + src[end:]
        yield label, src


def _location(src, arg, field):
    # 只从保证中找原文字面片段，排除实现中的同名减法。
    guarantee = src[:src.index("return trips.map")]
    diff = "t.depart - t." + arg
    output = "s." + field
    if guarantee.count(CALL) != 1 or guarantee.count(diff) != 1:
        return None
    if diff + " == " + output in guarantee:
        eq, side = diff + " == " + output, "左"
    else:
        eq, side = output + " == " + diff, "右"
    start = guarantee.index(eq)

    def pos(i):
        return f"{src.count(chr(10), 0, i) + 1}:{i - src.rfind(chr(10), 0, i)}"

    return (f"查找 {pos(guarantee.index(CALL))} · 等式 {pos(start)} · "
            f"减法在{side} {pos(start + eq.index(diff))} · 字段 {pos(start + eq.index(output))}")


def _tail(src, rows, pair, field):
    lines = [TITLE]
    for index, clause, value in pair:
        row = rows[index]
        arg = ("gap", "lead")[clause]
        assert int(row["depart"]) - int(row[arg]) == value
        site = _location(src, arg, field) or "无唯一位置"
        key = json.dumps(row["id"], ensure_ascii=False)
        service = json.dumps(row["service"], ensure_ascii=False)
        lines.append(f"规范要求 · 行键 {key} · 子句 {clause} · service={service} · "
                     f"{field} = {value} · depart({row['depart']}) − {arg}({row[arg]}) · {site}\n")
    return "".join(lines).encode()


def cases(source):
    """生成名称、源码、行输入、退出码、预期附加字节和默认可见的首错字段。"""
    assert source.count(GAP + AND + LEAD) == 1
    a = dict(id="A", service="C", depart="72", gap="5", lead="5", buffer="1")
    b = dict(a, id="B", depart="70", gap="3", buffer="2")
    c = dict(b, id="C", gap="5", buffer="3")
    a7 = dict(a, lead="7")
    # 每侧按输入行下标、规范子句下标和手算要求值列出。首错可在另一字段。
    warn = ((0, 1, 67), (1, 1, 65))
    cross = ((0, 0, 67), (1, 1, 65))
    same = ((0, 0, 67), (0, 1, 65))
    for name, rows, pair, field, failure in [
        ("gate", [a, b, c], warn, "warn", "gate"),
        ("warn-a", [a, b, dict(c, gap="3")], warn, "warn", "warn"),
        ("warn-b", [a, b, dict(c, gap="3", lead="3")], warn, "warn", "warn"),
        ("miss", [a, b], warn, "warn", None),
        ("cross", [a, b, c], cross, "gate", "gate"),
        ("cross-miss", [a, b], cross, "gate", None),
        ("same", [a7, b, c], same, "gate", "gate"),
        ("same-miss", [a7], same, "gate", None),
    ]:
        for variant, src in _variants(source, field == "gate"):
            first = "hidden"
            if failure and _location(src, "gap" if failure == "gate" else "lead", failure):
                first = failure
            yield f"{name}-{variant}", src, rows, 1, _tail(src, rows, pair, field), first

    # A 缺 D，冲突双方却是 B、C，均要求 C 的检票时刻。
    mixed = [dict(a, service="D"), b, c]
    pair = ((1, 0, 67), (2, 0, 65))
    yield "mixed", source, mixed, 1, _tail(source, mixed, pair, "gate"), "hidden"
    key = "站🚏" * 128 + "\r"
    escaped = [dict(a, id='A\n"\\\t', service=key), dict(b, service=key)]
    yield "escaped", source, escaped, 1, _tail(source, escaped, warn, "warn"), "hidden"
    shifted = "// 班次🚏\r\n" + source.replace("\n", "\r\n")
    yield "crlf", shifted, [a, b, c], 1, _tail(shifted, [a, b, c], warn, "warn"), "gate"

    # 同样违反保证，也可能只有实现错误、仅未命中、结构不支持或算术越界。
    projection = source.replace("gate: t.depart - t.gap", "gate: t.depart")
    yield "wrong-only", projection, [dict(a, service="A")], 1, b"", "gate"
    yield "agree-miss", source, [a, dict(b, lead="3")], 1, b"", "hidden"
    yield "unsupported", source.replace(LEAD, "s.warn == t.depart"), [a, b, c], 1, b"", "hidden"
    yield "success", source, [dict(r, service=r["id"]) for r in (a, b, c)], 0, b"", "other"
    yield "pre-rejected", source, [a, b, dict(c, buffer="71")], 2, b"", "other"
    yield "input-rejected", source, [a, b, b], 2, b"", "other"
    relaxed = source.replace("t.gap <= t.depart and ", "")
    projected = projection.replace("t.gap <= t.depart and ", "")
    bad = dict(c, gap="71")
    yield "program-fault", relaxed, [a, b, bad], 1, b"", "other"
    yield "formula-fault", projected, [a, b, bad], 1, b"", "other"
    yield "late-range", projected, [dict(r, service="D") for r in (a, b, bad)], 1, b"", "hidden"

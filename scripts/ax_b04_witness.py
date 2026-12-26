"""AX-B04 单世界试验。按原槽位构造具体函数，逐条求值实际 SMT 字节。"""
from ax_b02_witness import ScalarQuery, parse_sexp, projections

if not __debug__:
    raise RuntimeError("assertions must be enabled")

FILTER = "wrong-sensitive-filter"
PRIORITY = "wrong-sensitive-priority"
EMAIL = "a@example.test"
FIELDS = ("category", "contact_email", "internal_note", "priority", "ticket_id")


class TicketQuery:
    """按目标核对声明与签名，仅复用标量项的类型检查、指令生成与求值。"""

    emit = ScalarQuery.emit
    compile = ScalarQuery.compile
    evaluate = ScalarQuery.evaluate

    def __init__(self, symbols, n, v, raw, *, totality=False):
        assert n in (2, 3, 100) and v in ("correct", FILTER, PRIORITY)
        assert raw.isascii() and b"\r" not in raw and b";" not in raw and raw.endswith(b"\n")
        lines = raw.decode("ascii").splitlines()
        assert lines[:2] == ["(set-logic QF_UFLIA)", "(declare-sort Text 0)"]
        assert lines[-1] == "(check-sat)"
        self.steps, self.names, self.assertions = [], {}, []
        self.free = {s["name"]: s["sort"] for s in symbols}
        assert len(self.free) == len(symbols) == 6 * n + (1 if v == "correct" else 2)
        functions = projections("ax-b04-" + v)
        assert [f.name for f in functions] == [f"u{i:03}" for i in range(7)]
        assert [f.origin for f in functions] == ["tickets.ticket_id.inverse"] + [
            "post.export.ticket_id." + field for field in ("lo", "hi", "active", "key", "category", "priority")
        ]
        if totality:
            functions = functions[:1]
        assertions = n + 1 if totality else 6 * n + 1
        self.functions = {f.name: (f.argument, f.result) for f in functions}
        assert len(lines) >= 2 + len(symbols) + len(functions) + assertions + 1
        commands = iter(lines[2:-1])
        for name, sort in self.free.items():
            assert parse_sexp(next(commands)) == ["declare-const", name, sort]
            self.names[name] = self.emit(sort, "input", name)
        for name, (argument, result) in self.functions.items():
            assert parse_sexp(next(commands)) == ["declare-fun", name, [argument], result]
        serial = 0
        for line in commands:
            form = parse_sexp(line)
            if form[0] == "assert":
                _, expr = form
                sort, at = self.compile(expr)
                assert sort == "Bool"
                self.assertions.append(at)
            else:
                op, name, params, sort, expr = form
                assert op == "define-fun" and name == f"d{serial}" and params == []
                term = self.compile(expr)
                assert term[0] == sort
                self.names[name] = term
                serial += 1
        assert len(self.assertions) == assertions


def _interpretation(symbols, n, v, assignment, outside):
    """保留空洞。逆映射只用活动输入，首尾端点只用实际选中的输出。"""
    slots, literals = [{} for _ in range(n)], {}
    for symbol in symbols:
        origin, value = symbol["origin"], assignment[symbol["name"]]
        if origin["kind"] == "text-literal":
            literals[origin["value"]] = value
        else:
            assert origin["kind"] == "input" and origin["interface"] == "tickets"
            part = origin["component"]
            field = "active" if part == "active" else FIELDS[int(part)]
            slots[int(origin["slot"])][field] = value
    assert literals.keys() == ({""} if v == "correct" else {"", EMAIL})
    assert all(len(slot) == 6 for slot in slots)
    active, keys, categories, priorities = {}, {}, {}, {}
    inverse, lo, hi = {}, {}, {}
    for j, slot in enumerate(slots):
        key = keys[j] = slot["ticket_id"]
        if slot["active"]:
            inverse[key] = j
        selected = slot["active"] and (v != FILTER or slot["contact_email"] == literals[EMAIL])
        active[j] = selected
        if selected:
            lo.setdefault(key, j)
            hi[key] = j
        categories[j] = slot["category"]
        # 敏感优先级候选在未活动槽也产生同一映射。high=0，low=1。
        priorities[j] = (int(slot["contact_email"] != literals[EMAIL]) if v == PRIORITY
                         else slot["priority"])

    # 主键重复时逆映射只保留末槽，较早同键槽的断言必须失败。
    inverse_ok = [not row["active"] or not any(r["active"] and r["ticket_id"] == row["ticket_id"]
                                               for r in slots[j + 1:]) for j, row in enumerate(slots)]
    # 越界值刻意伪装成被筛掉的行，检查漏写范围约束会不会导致假命中。
    miss = next((j for j in range(n) if slots[j]["active"] and keys[j] not in hi), 0)
    tables = {
        "u000": (inverse, outside), "u001": (lo, outside), "u002": (hi, outside),
        "u003": (active, outside != 0), "u004": (keys, keys[miss] if outside else keys[miss] + "!"),
        "u005": (categories, categories[miss] if outside else -1),
        "u006": (priorities, priorities[miss] if outside else -1),
    }
    full = (len(inverse) == n and bool(lo) and len(set(literals.values())) == len(literals)
            and all(r["category"] in (0, 1) and r["priority"] in (0, 1) for r in slots))
    return tables, inverse_ok, full


def _evaluate(query, symbols, n, v, assignment, outside):
    tables, inverse_ok, full = _interpretation(symbols, n, v, assignment, outside)
    results = query.evaluate(assignment, tables)
    assert results[:n] == inverse_ok, (n, v, outside, "inverse")
    assert all(results[n:-1]), (n, v, outside, "index")
    return all(results), tables, full


def evaluate_example(source, n, v, raw, assignment, outside=0):
    """单例复核入口，返回所有断言的合取。"""
    symbols = source["symbols"]
    query = TicketQuery(symbols, n, v, raw)
    return _evaluate(query, symbols, n, v, assignment, outside)[0]


def _tamper(query, assignment, tables, n):
    # 满表主键唯一。选择实际留存的行，七个函数各自只改变一个已绑定点。
    key, slot = next(iter(tables["u001"][0].items()))
    for name, (entries, default) in tables.items():
        point = key if query.functions[name][0] == "Text" else slot
        value = entries[point]
        changed = (not value if type(value) is bool else
                   value + 1 if type(value) is int else value + "!")
        broken = tables | {name: (entries | {point: changed}, default)}
        results = query.evaluate(assignment, broken)
        if name == "u000":
            assert not results[slot], (name, slot)
        else:
            start = n + 5 * slot
            pin = {"u003": 0, "u004": 1, "u005": 2, "u006": 3}.get(name, 4)
            assert not results[start + pin], (name, slot)
    return len(tables)


def witness_checks(source, n, v, raw, examples):
    """各取 0、-1 和 N 作未命中端点，每个候选在一个合法满表上独立检测七处篡改。"""
    symbols = source["symbols"]
    query = TicketQuery(symbols, n, v, raw)
    counts = dict(examples=0, hits=0, assertions=len(query.assertions), interpretations=0, tamper_rejections=0)
    for label, assignment, expected in examples:
        counts["examples"] += 1
        counts["hits"] += expected
        for outside in (0, -1, n):
            actual, tables, full = _evaluate(query, symbols, n, v, assignment, outside)
            assert actual is expected, (n, v, label, outside, expected, actual)
            counts["interpretations"] += 1
        if full and not counts["tamper_rejections"]:
            counts["tamper_rejections"] = _tamper(query, assignment, tables, n)
    assert counts["tamper_rejections"] == 7 and bool(counts["hits"]) == (v != "correct")
    return counts

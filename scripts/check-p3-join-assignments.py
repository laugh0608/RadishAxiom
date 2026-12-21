#!/usr/bin/env python3
"""P3 join cap=2 的限定二值赋值核对。读取既有导出或临时复建，把逐目标 TSV 写到标准输出。"""
import argparse
import csv
import hashlib
import io
import itertools
import json
import operator
from collections import Counter, defaultdict
from pathlib import Path
import runpy
import sys

from p3_review_workspace import export_join, workspace

if not __debug__:
    raise RuntimeError("assertions must be enabled")

HERE = Path(__file__).resolve().parent
CAP2 = runpy.run_path(str(HERE / "check-p3-join-cap2.py"))
CASES = CAP2["CASES"]
JoinInterpreter = CAP2["JoinInterpreter"]
CompactSmt = CAP2["CompactSmt"]
SAMPLE = HERE.parent / "docs/records/2026-12-21-join-sample.tsv"
RECORD = HERE.parent / "docs/records/2026-12-21-p3-join-assignments.tsv"
BOOL = (False, True)
DOMAINS = {"text": ("A", "B"), "enum": (0, 1), "int": (0, 5)}

# 手算区分输入。键为赋值编号，集合为预期违反的导出目标下标（从零起）。
WITNESSES = {
    "ax-b02-correct-cap2": {0x100: set(), 0x110: set()},  # 缺客户、仅第二槽活动
    "ax-b02-wrong-constant-tier-cap2": {0x101: {0}, 0x109: set()},
    "ax-b02-wrong-region-join-cap2": {0x105: {2, 3}, 0x113: {2, 3}},  # 零、多
    "join-d2-reachability": {
        0xB09: {0}, 0x9509: {0}, 0x909: {0, 2}, 0x979: {0, 2},  # 零、多、唯一越界、混合
    },
    "join-dual-upstream-fault": {
        0x109: {0, 2, 4}, 0x901: {2, 5, 9}, 0x909: {0, 2, 4, 5, 9},  # 左、右、双故障
    },
    "join-composite-option-keys": {
        0x411: set(), 0x1401: {2}, 0x1409: set(), 0x3409: {2}, 0xC01: {2}, 0x110401: {2},
    },
}


def port_domain(fields, capacity=2):
    """低位起依次是 active、IR 字段叶。保留脱活槽和 None 的每个原始编码。"""
    choices = [BOOL]
    for field in fields:
        ty = field["type"]
        if ty["kind"] == "option":
            choices.append(BOOL)
            ty = ty["inner"]
        choices.append(DOMAINS[ty["kind"]])

    radix = 1 << len(choices)
    slots = {}
    for code in range(radix):
        values = iter(pair[(code >> i) & 1] for i, pair in enumerate(choices))
        active = next(values)
        row = {}
        for field in fields:
            if field["type"]["kind"] == "option":
                tag, payload = next(values), next(values)
                value = {"some": payload} if tag else None
            else:
                value = next(values)
            row[field["name"]] = value
        # 同一非激活槽保留编号 0 的行。活动行的 None 载荷也投影到唯一规范行。
        slot = {"active": active, "row": row}
        key = json.dumps(row, sort_keys=True) if active else None
        slots.setdefault(key, (slot, []))[1].append(code)

    pairs = []
    union = 0
    for group in itertools.product(slots.values(), repeat=capacity):
        rows, encodings = zip(*group)
        codes = [sum(code * radix**slot for slot, code in enumerate(values))
                 for values in itertools.product(*encodings)]
        mask = sum(1 << i for i in codes)
        assert not union & mask and mask.bit_count() == len(codes)
        union |= mask
        pairs.append((list(rows), codes, mask))
    assert union == (1 << (radix**capacity)) - 1
    return choices, pairs, radix**capacity


def layout(doc, capacity=2):
    interp = JoinInterpreter(doc, {})
    assert capacity in (2, 3) and all(t["capacity"] == str(capacity) for t in interp.tables.values())
    ports = {}
    for n in interp.nodes.values():
        if n["kind"] == "input":
            record = interp.tables[n["table_type"]]["record_type"]
            ports[n["port"]] = port_domain(interp.records[record]["fields"], capacity)
    assert len(ports) == 2
    axes = {}
    for port in sorted(ports):
        for slot in map(str, range(capacity)):
            for index, pair in enumerate(ports[port][0]):
                component = "active" if index == 0 else str(index - 1)
                axes[port, slot, component] = (len(axes), pair)
    assert len(axes) in ((16, 22) if capacity == 2 else (24,))
    return ports, axes


def expected(doc, targets, ports):
    """独立解释每个规范世界。用原像的笛卡尔积填充按原始赋值编号排列的真值表。"""
    low, high = sorted(ports)
    _, left, width = ports[low]
    _, right, height = ports[high]
    stride = width // 8
    tables = [bytearray(stride * height) for _ in targets]
    counts = Counter()
    for rows_hi, indices, _ in right:
        block = [0] * len(targets)
        for rows_lo, _, mask in left:
            world = {low: rows_lo, high: rows_hi}
            multiplicity = len(indices) * mask.bit_count()
            view = JoinInterpreter(doc, world)
            if not view.wf():
                status = "invalid"
            elif not all(view.expr(c["definition"]["expression"], [], c["id"], ("expression",)) is True
                         for c in doc["contracts"] if c["definition"]["role"] == "assume"):
                status = "failed_pre"
            else:
                status = "admissible"
            counts[status] += multiplicity
            for i, target in enumerate(targets):
                if JoinInterpreter(doc, world).target_violated(target["definition"]):
                    assert status == "admissible"
                    block[i] |= mask
        for table, row in zip(tables, block):
            data = row.to_bytes(stride, "little")
            for j in indices:
                table[j * stride:(j + 1) * stride] = data
    assert sum(counts.values()) == width * height
    return [int.from_bytes(t, "little") for t in tables], counts, len(left) * len(right)


def bind_symbols(symbols, axes):
    """原点必须逐一覆盖 IR 输入叶和唯一的空文本字面量。"""
    assert len(symbols) == len(axes) + 1, "symbol count"
    result = {}
    for i, symbol in enumerate(symbols):
        origin = symbol["origin"]
        assert symbol["name"] == f"s{i:02}"
        if origin == {"kind": "text", "value": ""}:
            result[symbol["name"]] = (None, ("",))
        else:
            assert origin["kind"] == "input"
            result[symbol["name"]] = axes[origin["interface"], origin["slot"], origin["component"]]
        value = result[symbol["name"]][1][0]
        assert symbol["sort"] == {bool: "Bool", int: "Int", str: "Text"}[type(value)]
    assert set(result.values()) == set(axes.values()) | {(None, ("",))}, "origin coverage"
    return result


def column(bit, length):
    """赋值编号 j 的第 bit 位放在掩码第 j 位。"""
    if bit < 3:
        data = (b"\xaa", b"\xcc", b"\xf0")[bit] * (length // 8)
    else:
        run = 1 << (bit - 3)
        data = (bytes(run) + b"\xff" * run) * (length // (16 * run))
    return int.from_bytes(data, "little")


BINARY = {
    "=": operator.eq, "<": operator.lt, ">": operator.gt, "<=": operator.le,
    ">=": operator.ge, "+": operator.add, "-": operator.sub,
}


def operation(op, args, full):
    """每个中间量用 {具体值: 产生该值的赋值掩码} 表示。"""
    if op in ("and", "or", "not"):
        mask = full if op == "and" else 0
        for arg in args:
            hits = arg.get(True, 0)
            mask = mask & hits if op == "and" else mask | hits
        if op == "not":
            mask ^= full
        return {True: mask, False: full ^ mask}
    if op == "-" and len(args) == 1:
        return {-k: v for k, v in args[0].items()}
    result = defaultdict(int)
    if op == "ite":
        for cond, arm in ((True, args[1]), (False, args[2])):
            for value, mask in arm.items():
                result[value] |= mask & args[0].get(cond, 0)
    else:
        for a, x in args[0].items():
            for b, y in args[1].items():
                result[BINARY[op](a, b)] |= x & y
    return result


def evaluate(smt, bindings, full, size):
    """复用紧凑 SMT 文法与类型检查。求值过程按位并行，最后一次引用后释放掩码。"""
    uses = Counter(i for _, op, args in smt.instructions if op not in ("input", "literal") for i in args)
    values = []
    for _, op, args in smt.instructions:
        if op == "literal":
            result = {args: full}
        elif op == "input":
            bit, domain = bindings[args]
            if bit is None:
                result = {"": full}
            else:
                mask = column(bit, size)
                result = {domain[0]: full ^ mask, domain[1]: mask}
        else:
            result = operation(op, [values[i] for i in args], full)
            for i in args:
                uses[i] -= 1
                if not uses[i] and i != smt.assertion:
                    values[i] = None
        union = 0
        for mask in result.values():
            assert not union & mask
            union |= mask
        assert union == full
        values.append(result)
    return values[smt.assertion].get(True, 0)


def first(mask):
    return (mask & -mask).bit_length() - 1 if mask else None


def assignment(bindings, index):
    return {k: domain[0 if bit is None else (index >> bit) & 1] for k, (bit, domain) in bindings.items()}


def check_cases(cases):
    assert len(cases) == len(CASES) and {c["name"] for c in cases} == set(CASES), "group coverage"


def check_targets(actual, targets, n):
    assert actual == targets and len(targets) == len({t["id"] for t in targets}) == n, "target coverage"


def must_reject(check, message, *args):
    try:
        check(*args)
    except AssertionError as err:
        if str(err) == message:
            return
        raise
    raise AssertionError(f"missed negative control: {message}")


def verify_case(directory, case, hashes):
    name = case["name"]
    n, positive, mut_at, old, new = CASES[name]
    assert case["ir"] == name + ".ir.jcs"
    doc = json.loads((directory / case["ir"]).read_bytes())
    targets = CAP2["impl"]["dynamic_targets"](doc)
    check_targets(case["targets"], targets, n)
    must_reject(check_targets, "target coverage", targets[:-1], targets, n)
    must_reject(check_targets, "target coverage", targets[:-1] + targets[:1], targets, n)
    ports, axes = layout(doc)
    size = 1 << len(axes)
    full = (1 << size) - 1
    rows = []
    for i, target in enumerate(targets):
        stem = directory / f"{name}-{i}"
        raw = stem.with_suffix(".smt2").read_bytes()
        assert hashlib.sha256(raw).hexdigest() == hashes[name, target["id"]], (name, i, "query digest")
        symbol_data = stem.with_suffix(".json").read_bytes()
        symbols = json.loads(symbol_data)
        smt = CompactSmt(raw)
        assert {s["name"]: s["sort"] for s in symbols} == smt.symbols
        bindings = bind_symbols(symbols, axes)
        if i == 0:
            baseline = symbols
            must_reject(bind_symbols, "symbol count", symbols[:-1], axes)
            # 找到同 sort 的两个输入叶，伪造重复 origin，即使符号数量没变也必须拒绝。
            a, b = [j for j, s in enumerate(symbols)
                    if s["sort"] == "Text" and s["origin"]["kind"] == "input"][:2]
            duplicate = symbols.copy()
            duplicate[a] = dict(symbols[a], origin=symbols[b]["origin"])
            must_reject(bind_symbols, "origin coverage", duplicate, axes)
            masks, counts, canonical = expected(doc, targets, ports)
            assert canonical == (13**2 * 25**2 if len(axes) == 22 else 9**4)
            for code, indices in WITNESSES[name].items():
                assert {j for j, m in enumerate(masks) if (m >> code) & 1} == indices, (name, code)
        assert symbols == baseline
        got = evaluate(smt, bindings, full, size)
        assert got == masks[i], (name, i, "first mismatch", first(got ^ masks[i]))
        assert bool(got) == (i in positive) and got != full, (name, i, "truth coverage")
        # 逐位基向量、补集、首个真与假赋值另外交给原逐条 SMT 求值器复核。
        probes = {0, size - 1, first(got), first(full ^ got)} - {None}
        probes.update(WITNESSES[name])
        for j in range(len(axes)):
            probes.update((1 << j, (size - 1) ^ (1 << j)))
        for j in probes:
            assert smt.evaluate(assignment(bindings, j)) == bool((got >> j) & 1), (name, i, j)

        mutations = []
        if i == mut_at:
            mutations.append(("cap2", old, new))
        if name == "ax-b02-correct-cap2" and i == 1:
            mutations.append(("inactive", "(and s04 (= s13 s05))", "(= s13 s05)"))
        witnesses = []
        for label, before, after in mutations:
            assert before.encode() in raw
            mutant = CompactSmt(raw.replace(before.encode(), after.encode(), 1))
            diff = evaluate(mutant, bindings, full, size) ^ got
            assert diff, (name, label, "missed mutation")
            j = first(diff)
            point = assignment(bindings, j)
            assert mutant.evaluate(point) != smt.evaluate(point)
            witnesses.append(f"{label}/{diff.bit_count()}/{j}")
        rows.append((name, i, target["id"], target["definition"]["kind"], canonical, size,
                     counts["invalid"], counts["failed_pre"], counts["admissible"],
                     got.bit_count(), size - got.bit_count(), first(got), len(probes),
                     ",".join(witnesses) or "-", hashlib.sha256(symbol_data).hexdigest()))
    return rows


def verify(directory):
    with SAMPLE.open(encoding="utf-8", newline="") as source:
        reader = csv.reader(source, delimiter="\t")
        next(reader)
        hashes = {(r[0], r[2]): r[-1] for r in reader}
    cases = json.loads((directory / "cases.json").read_bytes())["cases"]
    check_cases(cases)
    must_reject(check_cases, "group coverage", cases[:-1])
    assert {p.stem for p in directory.glob("*.smt2")} == {
        f"{name}-{i}" for name, (n, *_) in CASES.items() for i in range(n)
    }, "query inventory"
    rows = [row for case in cases for row in verify_case(directory, case, hashes)]
    assert len(rows) == len(hashes) == 30
    assert tuple(sum(row[i] for row in rows) for i in range(4, 11)) == (
        494022, 14352384, 3363840, 258048, 10730496, 2173248, 12179136,
    )
    output = io.StringIO()
    writer = csv.writer(output, delimiter="\t", lineterminator="\n")
    writer.writerow(("group", "query", "target", "kind", "worlds", "assignments", "invalid",
                     "failed_pre", "admissible", "true", "false", "first_true", "probes",
                     "mutation/differences/first", "symbols_sha256"))
    writer.writerows(rows)
    data = output.getvalue().encode("utf-8")
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="核对已留存的逐目标 TSV，不覆盖文件")
    parser.add_argument("directory", type=Path, nargs="?", help="已有的 Rust 导出目录，省略时在临时副本复建")
    args = parser.parse_args()
    if args.directory is None:
        with workspace() as tmp:
            data = verify(export_join(tmp))
    else:
        data = verify(args.directory)
    if args.check:
        assert data == RECORD.read_bytes(), "per-target assignment record drift"
        print("P3 join cap=2: 30 queries, 14352384 bounded assignments, all rows match")
    else:
        sys.stdout.buffer.write(data)


if __name__ == "__main__":
    main()

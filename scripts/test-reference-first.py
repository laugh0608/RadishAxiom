#!/usr/bin/env python3
"""仅对固定的两份班次契约，比较首次出现矛盾时的两条要求。"""
from collections import Counter
from itertools import product
from pathlib import Path
import runpy
import sys
from tempfile import TemporaryDirectory
from typing import NamedTuple

from p4b_replay_semantics import canonical, world_bytes

REQ = runpy.run_path(str(Path(__file__).with_name("test-reference-requirements.py")))
BASE, PAIR = REQ["BASE"], REQ["PAIR"]
Trip, Witness, world = REQ["Trip"], REQ["Witness"], REQ["world"]
require, reject, Limit = BASE["require"], BASE["reject"], BASE["Limit"]


class Limits(NamedTuple):
    # 前两项按一次完整复核累计，后两项按任一次扫描的峰值。
    terms: int = 42
    comparisons: int = 42
    entries: int = 6
    key_bytes: int = 8192


def width(text):
    # 仅计保留的来源键、查询键和字段名的逻辑 UTF-8 长度，不编码候选正文。
    total = 0
    for ch in text:
        n = ord(ch)
        require(not 0xd800 <= n <= 0xdfff)
        total += 1 + (n > 0x7f) + (n > 0x7ff) + (n > 0xffff)
    return total


class Scan(REQ["Requirements"]):
    # 沿用固定 IR、完整 P2 与目标准入，以及每次试删前的次数、候选字节检查。
    def start(self, limits=Limits(), *, trace=False):
        self.limits = limits
        self.terms_read = self.comparisons = self.entries = self.key_bytes = 0
        self.trace = [] if trace else None

    def usage(self):
        return Limits(self.terms_read, self.comparisons, self.entries, self.key_bytes)

    def choose(self, rows):
        # 保证可以提前结束扫描，但输入与前提必须先全部通过。
        evaluator = self.eligible(rows)
        earliest = {}
        text = 0
        for row in rows:
            for index in range(len(self.terms)):
                if self.terms_read >= self.limits.terms:
                    raise Limit("terms")
                self.terms_read += 1
                item = self.read(evaluator, row._asdict(), index)
                key = item.service, item.field
                if key not in earliest:
                    if len(earliest) >= self.limits.entries:
                        raise Limit("entries")
                    text += width(item.origin.row) + width(item.service) + width(item.field)
                    if text > self.limits.key_bytes:
                        raise Limit("key_bytes")
                    earliest[key] = item
                    self.entries = max(self.entries, len(earliest))
                    self.key_bytes = max(self.key_bytes, text)
                    continue
                if self.comparisons >= self.limits.comparisons:
                    raise Limit("comparisons")
                self.comparisons += 1
                if earliest[key].value != item.value:
                    return Witness(earliest[key], item)
        return None

    def retained(self, rows, issue):
        current = self.choose(rows)
        if self.trace is not None:
            self.trace.append(current)
        return current is not None and canonical(current) == canonical(issue)


def ordered(issue):
    return issue.right.origin, issue.left.origin


def enumerate_first(rows, shared):
    # 手写业务计算独立生成全部见证。显式取最小值，不依赖枚举器原有的产出次序。
    return min(REQ["by_hand"](rows, shared), key=ordered, default=None)


def audit_deletions(rows, shared, reference, picked, counts):
    # 对每次试删从头枚举。删除原冲突的来源后可能仍有别的冲突。
    original = reference.selected.conflict
    assert len(picked) == len(reference.trials) + 2 and picked[0] == original
    for trial, actual in zip(reference.trials, picked[1:-1], strict=True):
        rest = tuple(r for r in rows if r.id != trial.removed)
        expected = enumerate_first(rest, shared)
        assert actual == expected and trial.keep is (expected == original)
        if trial.keep:
            rows = rest
            counts["kept"] += 1
        elif expected is None:
            counts["gone"] += 1
        else:
            counts["other"] += 1
    assert picked[-1] == enumerate_first(rows, shared) == original


def bounds(scan, operation):
    # 每个非零计量项单独减一，其他项保持恰限。超限不能变成“没发现冲突”。
    exact = scan.usage()
    scan.start(exact)
    operation()
    assert scan.usage() == exact
    for name, value in exact._asdict().items():
        if not value:
            continue
        scan.start(exact._replace(**{name: value - 1}))
        try:
            operation()
        except Limit as err:
            assert err.args == (name,), (err, exact)
        else:
            raise AssertionError((name, exact))


def check_record(scan, rows, shared, chosen, counts):
    # 记录来自原枚举，实际路径只接收外部选择与原输入，重新生成每一候选和末轮。
    expected = REQ["hand_record"](scan, rows, chosen, shared)
    pick = expected.selected
    attempts = len(expected.trials)
    size = sum(len(t.candidate) for t in expected.trials)

    def replay():
        encoder = PAIR["Encoder"](attempts)
        actual = scan.regenerate(rows, pick, encoder, attempts, size)
        assert actual == expected
        assert encoder.total == size and encoder.calls == attempts

    scan.start(trace=True)
    replay()
    audit_deletions(rows, shared, expected, scan.trace, counts)
    counts["bytes"] += size
    counts["replay_terms"] += scan.usage().terms
    counts["replay_comparisons"] += scan.usage().comparisons
    bounds(scan, replay)
    spent = 0
    for i, t in enumerate(expected.trials):
        scan.start()
        PAIR["blocked"](scan, rows, pick, i, spent, i, size, "attempts")
        scan.start()
        PAIR["blocked"](scan, rows, pick, i, spent, attempts, spent + len(t.candidate) - 1, "bytes")
        spent += len(t.candidate)
    return expected


def check_input(scan, rows, expected):
    def select():
        assert scan.choose(rows) == expected

    scan.start()
    select()
    usage = scan.usage()
    bounds(scan, select)
    return usage


def controls(scan, shared):
    a = Trip("A", "C", 72, 5, 5, 1)
    b = Trip("B", "C", 70, 3, 5, 2)
    c = Trip("C", "C", 70, 5, 5, 3)
    rows = (a, b, c)
    all_pairs = sorted(scan.all_conflicts(rows), key=ordered)
    assert len(all_pairs) == (9 if shared else 4)
    issue = all_pairs[0]
    assert ordered(issue) == (("B", 1), ("A", 0 if shared else 1))
    assert issue.left.field == ("gate" if shared else "warn")
    assert (issue.left.value, issue.right.value) == (67, 65)
    check_input(scan, rows, issue)
    check_input(scan, (a, b), issue)  # 两条要求仍在，执行却已缺 C。
    check_input(scan, (a,), None)
    assert check_input(scan, (), None) == Limits(0, 0, 0, 0)
    record = check_record(scan, rows, shared, issue, Counter())
    assert record.final == world_bytes(scan.doc, world((a, b)))
    # 首对还在时，不得接受另一对即使它也是有效冲突，且双方行键相同。
    for later in all_pairs[1:]:
        alternative = REQ["hand_record"](scan, rows, later, shared)
        scan.start()
        reject(lambda: scan.check(rows, alternative.selected, alternative))
    # 保持来源和值相同，改操作数，或把布尔值当作子句下标。
    old = record.selected
    for bad in (issue.left._replace(operands=(("depart", 73), ("gap", 6))),
                issue.left._replace(origin=issue.left.origin._replace(clause=bool(issue.left.origin.clause)))):
        fake = old._replace(conflict=Witness(bad, issue.right))
        scan.start()
        reject(lambda: scan.check(rows, fake, record._replace(selected=fake)))
    scan.start()
    reject(lambda: scan.check((a, b, c._replace(buffer=4)), old, record))
    for i, t in enumerate(record.trials):
        trials = (*record.trials[:i], t._replace(keep=not t.keep), *record.trials[i + 1:])
        scan.start()
        reject(lambda: scan.check(rows, old, record._replace(trials=trials)))
    scan.start()
    reject(lambda: scan.check(rows, old, record._replace(final=old.original)))

    # 最后一行不合格时，不能凭前两行就返回首对，也不能误报扫描耗尽。
    for invalid in ((b, a, c), (a, b, b), (a, b, c._replace(buffer=71)), (a, b, c._replace(gap=121)),
                    (a, b, c, c._replace(id="D"))):
        scan.start(Limits(0, 0, 0, 0))
        reject(lambda: scan.choose(invalid))
        assert scan.usage() == Limits(0, 0, 0, 0)

    # 同值保留最早来源。更晚的 B[0] 不能顶替 A[0]。
    repeated = (a, b._replace(lead=3), c)
    earliest = enumerate_first(repeated, shared)
    assert ordered(earliest) == (("C", 0), ("A", 0))
    check_input(scan, repeated, earliest)
    # 长键触发两种不同的预算：选择时保留的逻辑文本和累计候选正文。
    long_key = 'C"\\' + "班" * 256 + "🚏"
    wide = (a._replace(service=long_key), b._replace(service=long_key), c._replace(id=long_key, service=long_key))
    wide_issue = enumerate_first(wide, shared)
    usage = check_input(scan, wide, wide_issue)
    assert usage.key_bytes == (1 + len(long_key.encode()) + 4) * (1 if shared else 2)
    wide_record = check_record(scan, wide, shared, wide_issue, Counter())
    trial_bytes = sum(len(t.candidate) for t in wide_record.trials)
    assert trial_bytes > 8192
    scan.start()
    reject(lambda: scan.check(wide, wide_record.selected, wide_record), Limit)
    print("长键，峰值条目、键字段字节与累计候选字节", usage.entries, usage.key_bytes, trial_bytes)


def exhaustive(scan, shared):
    options = [None, *product("ABC", range(2), range(2))]
    counts = Counter()
    distribution = Counter()
    for slots in product(options, repeat=3):
        rows = tuple(Trip(k, v[0], 1, v[1], v[2], 0) for k, v in zip("ABC", slots, strict=True)
                     if v is not None)
        pairs = tuple(REQ["by_hand"](rows, shared))
        assert len(set(pairs)) == len(pairs) and set(pairs) == scan.all_conflicts(rows)
        first = min(pairs, key=ordered, default=None)
        work = check_input(scan, rows, first)
        counts["terms"] += work.terms
        counts["comparisons"] += work.comparisons
        counts["peak"] = max(counts["peak"], work.entries)
        counts["peak_bytes"] = max(counts["peak_bytes"], work.key_bytes)
        counts["full_terms"] += 2 * len(rows)
        counts["full_pairs"] += len(rows) * (2 * len(rows) - 1)
        # 同一查询键的 n 行，原保证分两组各 n 条，变体只有一组 2n 条。
        for n in Counter(r.service for r in rows).values():
            counts["group_pairs"] += n * ((2 * n if shared else n) - 1)
        counts["all_conflicts"] += len(pairs)
        if first is None:
            distribution["无冲突"] += 1
            continue
        distribution[first.category()] += 1
        # 负对照一：先最小化前来源。负对照二：在首次不一致时只记得最近的等值来源。
        left_first = min(pairs, key=lambda w: (w.left.origin, w.right.origin))
        overwrite = max((w for w in pairs if w.right.origin == first.right.origin),
                        key=lambda w: w.left.origin)
        counts["left_first"] += first != left_first
        counts["overwrite"] += first != overwrite
        check_record(scan, rows, shared, first, counts)

    assert (counts["full_terms"], counts["full_pairs"]) == (12168, 28548)
    if shared:
        assert distribution == {"同行异式": 1530, "异行同式": 288, "异行异式": 144, "无冲突": 235}
        assert (counts["left_first"], counts["overwrite"]) == (72, 432)
        assert (counts["kept"], counts["other"], counts["gone"]) == (3114, 1650, 3012)
        assert (counts["terms"], counts["peak"], counts["all_conflicts"]) == (6984, 3, 6786)
        assert (counts["comparisons"], counts["group_pairs"], counts["peak_bytes"]) == (3924, 13572, 18)
        assert (counts["replay_terms"], counts["replay_comparisons"], counts["bytes"]) == (24672, 13398, 4826628)
    else:
        assert distribution == {"异行同式": 1152, "无冲突": 1045}
        assert (counts["left_first"], counts["overwrite"]) == (24, 36)
        assert (counts["kept"], counts["other"], counts["gone"]) == (1044, 252, 4140)
        assert (counts["terms"], counts["peak"], counts["all_conflicts"]) == (10536, 6, 1872)
        assert (counts["comparisons"], counts["group_pairs"], counts["peak_bytes"]) == (2304, 3744, 36)
        assert (counts["replay_terms"], counts["replay_comparisons"], counts["bytes"]) == (23376, 5016, 3936456)
    print("同字段变体" if shared else "原契约", dict(distribution), dict(counts))


def main(rax):
    tools = BASE["TOOLS"]
    with TemporaryDirectory(prefix="axiom-first-") as folder:
        original = BASE["FIXTURE"].read_text(encoding="utf-8")
        for shared, code in enumerate((original, original.replace("s.warn", "s.gate"))):
            path = Path(folder) / f"case{shared}.rax"
            path.write_text(code, encoding="utf-8")
            ir, _, _, goal = tools["compile_source"](rax, path)
            scan = Scan(ir.read_bytes(), tools["output"](rax, "obligations", path), goal)
            assert scan.target[:2] == REQ["SHARED" if shared else "ORIGINAL"]
            controls(scan, shared)
            exhaustive(scan, shared)


if __name__ == "__main__":
    executable, = sys.argv[1:]
    main(Path(executable).resolve(strict=True))

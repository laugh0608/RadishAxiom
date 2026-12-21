"""Finite checks and byte accounting for the two-endpoint proposal only.

No production query, model, solver invocation or new profile is produced.
"""
import itertools
from collections import Counter


def valid(rows, key, index):
    return 0 <= index < len(rows) and rows[index] is not None and rows[index] == key


def constraints(rows, key, lo, hi, omit=None):
    for j, value in enumerate(rows):
        if value is not None and value == key:
            checks = {"lo": valid(rows, key, lo), "hi": valid(rows, key, hi),
                      "lower": lo <= j, "upper": j <= hi}
            if not all(v for k, v in checks.items() if k != omit):
                return False
    return True


def observe(rows, key, lo, hi):
    hit = valid(rows, key, hi)
    # Distinct payload per slot, including duplicate keys.
    return hit, hit and lo == hi, 100 + hi if hit else 0


def check_views():
    counts = Counter()
    views = []
    for n in range(5):
        for rows in itertools.product((None, 0, 1), repeat=n):
            active = [k for k in rows if k is not None]
            inverse = {}
            wf = all(inverse.setdefault(k, j) == j for j, k in enumerate(rows) if k is not None)
            assert wf == (len(active) == len(set(active)))
            one = {}
            for key in range(3):
                matches = [j for j, k in enumerate(rows) if k == key]
                expected = bool(matches), len(matches) == 1, 100 + matches[-1] if matches else 0
                legal = 0
                for lo, hi in itertools.product(range(-1, n + 1), repeat=2):
                    counts["pairs"] += 1
                    if not constraints(rows, key, lo, hi):
                        continue
                    legal += 1
                    actual = observe(rows, key, lo, hi)
                    assert actual == expected
                    if matches:
                        assert (lo, hi) == (min(matches), max(matches))
                    one[key] = actual[1]
                assert legal == (1 if matches else (n + 2) ** 2)
                counts["legal"] += legal
                counts["probes"] += 1
            assert all(one[k] for k in active) == wf
            views.append((active, one))

    for (left, left_one), (right, right_one) in itertools.product(views, repeat=2):
        forward = all(right_one[k] for k in left)
        backward = all(left_one[k] for k in right)
        reference = sorted(left) == sorted(right) and len(left) == len(set(left))
        assert (forward and backward) == reference
        counts["coverage"] += 1
        counts["forward_only"] += forward and not backward
    counts["views"] = len(views)
    return counts


def check_option():
    # Concrete Option<Option<Bool>> equality ignores all descendants of None.
    def concrete(bits):
        outer, inner, leaf = bits
        return ("some", ("some", leaf) if inner else None) if outer else None

    def project(bits):
        outer, inner, leaf = bits
        return outer, outer and inner, outer and inner and leaf

    values = list(itertools.product((False, True), repeat=3))
    collisions = 0
    for a, b in itertools.product(values, repeat=2):
        assert (project(a) == project(b)) == (concrete(a) == concrete(b))
        collisions += a != b and concrete(a) == concrete(b)
    return len(values) ** 2, collisions


def check_mutations():
    # Each missing condition admits a different Hit, One or payload.
    witnesses = [("lo", (None, 0), 0, 1), ("hi", (0, None), 0, 1),
                 ("lower", (0, 0), 1, 1), ("upper", (0, 0), 0, 0)]
    for clause, rows, lo, hi in witnesses:
        assert not constraints(rows, 0, lo, hi)
        assert constraints(rows, 0, lo, hi, omit=clause)
        hits = [i for i, value in enumerate(rows) if value == 0]
        assert observe(rows, 0, lo, hi) != (True, len(hits) == 1, 100 + hits[-1])

    # Absent key. Outside [0, n) the functions are unconstrained and can lie.
    for omit, index, active, key in (("range", -1, True, 0), ("range", 2, True, 0),
                                     ("active", 0, False, 0), ("key", 1, True, 1)):
        rows = (None, 1)
        assert constraints(rows, 0, index, index)
        checks = {"range": 0 <= index < len(rows), "active": active, "key": key == 0}
        assert not observe(rows, 0, index, index)[0]
        assert all(v for k, v in checks.items() if k != omit)
    # Existence is insufficient for join. A free payload can falsify a guarantee.
    hit, one, payload = observe((0, 0), 0, 0, 1)
    assert hit and not one and payload == 101
    hit, one, payload = observe((0,), 0, 0, 0)
    free_payload = 101
    assert hit and one and (payload == 100) != (free_payload == 100)
    # The same key may occur at different offsets in different views.
    assert constraints((0, None), 0, 0, 0) and constraints((None, 0), 0, 1, 1)
    assert not any(constraints((0, None), 0, lo, hi) and constraints((None, 0), 0, lo, hi)
                   for lo, hi in itertools.product(range(-1, 3), repeat=2))
    # Negating index constraints with an otherwise successful goal allows a spurious failure.
    indexed = constraints((0,), 0, -1, -1)
    ok = True
    assert (not (indexed and ok)) != (indexed and not ok)


def size(lines):
    return sum(len(line.encode("ascii")) + 1 for line in lines)


def inverse(n):
    yield "(declare-fun iv00 (Text) Int)"
    for j in range(n):
        yield f"(assert (=> a000{j:04} (= (iv00 k000{j:04}) {j})))"


def block(n, extra):
    # One Text key, also a returned lane for payload lookups. Fixed-size
    # placeholders for upstream scalar references. No cross-block sharing.
    for f in ("lo00", "hi00"):
        yield f"(declare-fun {f} (Text) Int)"
    lanes = [("a000", "Bool"), ("k000", "Text"), *extra]
    for f, sort in lanes:
        yield f"(declare-fun {f} (Int) {sort})"

    def valid_at(key, idx):
        return f"(and (<= 0 {idx}) (< {idx} {n}) (a000 {idx}) (= (k000 {idx}) {key}))"

    for j in range(n):
        for f, _ in lanes:
            yield f"(assert (= ({f} {j}) {f}{j:04}))"
        key = f"k000{j:04}"
        lo, hi = f"(lo00 {key})", f"(hi00 {key})"
        yield (f"(assert (=> a000{j:04} (and {valid_at(key, lo)} {valid_at(key, hi)} "
               f"(<= {lo} {j}) (<= {j} {hi}))))")
    for i in range(n):
        key = f"q000{i:04}"
        lo, hi, hit = f"(lo00 {key})", f"(hi00 {key})", f"h000{i:04}"
        yield f"(define-fun {hit} () Bool {valid_at(key, hi)})"
        yield f"(define-fun o000{i:04} () Bool (and {hit} (= {lo} {hi})))"
        if extra:
            for f, sort in lanes[1:]:
                yield f"(define-fun r{f}{i:04} () {sort} (ite {hit} ({f} {hi}) z{f}000))"


def report(n):
    wf = size(inverse(n))
    key = size(block(n, []))
    tiers = size(block(n, [("t000", "Int")]))
    cust = size(block(n, [("r000", "Text"), ("t000", "Int")]))
    export = size(block(n, [("c000", "Int"), ("p000", "Int")]))
    print(f"N={n} inverse={wf} keys={key} order_tiers={tiers} customers={cust} export={export}")
    for name, base, post in (("B02", 2 * wf + cust + key, cust + tiers), ("B04", wf, export)):
        # Pre looks up customers for existence only. Coverage needs both directions.
        for goal, add in (("totality", 0), ("cardinality", key), ("coverage", 2 * key),
                          ("guarantee", post)):
            print(name, goal, base + add, 1048576 - base - add)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions must be enabled")
    counts = check_views()
    assert dict(counts) == {"views": 121, "probes": 363, "pairs": 11298, "legal": 5670,
                            "coverage": 14641, "forward_only": 3808}
    options = check_option()
    assert options == (64, 14)
    print(dict(counts))
    print("option_pairs, ignored_payload_differences", options)
    check_mutations()
    print("negative controls detected")
    for extent in (50, 100, 200):
        report(extent)

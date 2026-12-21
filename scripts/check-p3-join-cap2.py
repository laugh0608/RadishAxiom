"""Offline cap=2, finite worlds only. Run from project root with a pre-exported directory."""
import argparse
import copy
import itertools
import json
import runpy
import sys
from collections import Counter
from pathlib import Path

if not __debug__:
    raise RuntimeError("assertions must be enabled")

sys.dont_write_bytecode = True
scripts = Path(__file__).resolve().parent
sys.path.insert(0, str(scripts))
impl = runpy.run_path(str(scripts / "check-p3-join-semantics.py"))
JoinInterpreter = impl["JoinInterpreter"]
CompactSmt = impl["CompactSmt"]

# Query order and substitutions are specific to these six existing exports.
# Each mutation must change a result, the first distinguishing world suffices.
CASES = {
    "ax-b02-correct-cap2": (4, set(), 1, "(and d2 d1 (not d0))", "(and d2 true (not d0))"),
    "ax-b02-wrong-constant-tier-cap2": (4, {0}, 0, "(ite (and s16 (= s14 s01)) 1 (ite s08 1 0))", "(ite (and s16 (= s14 s01)) 1 (ite s08 0 0))"),
    "ax-b02-wrong-region-join-cap2": (4, {2, 3}, 3, "(= 1 (+", "(<= 1 (+"),
    "join-d2-reachability": (4, {0, 2}, 2, "(= 1 (+", "(<= 1 (+"),
    "join-dual-upstream-fault": (11, {0, 2, 4, 5, 9}, 2, "(<= (+ s09 1) 5)", "(<= (+ s09 1) 6)"),
    "join-composite-option-keys": (3, {2}, 2, "(or (not s14) (= s12 s15))", "(= s12 s15)"),
}
TEXT = ("A", "B")
VALUE = (0, 5)
OPTION = (None, {"some": 0}, {"some": 5})


def slots(**domain):
    # One canonical inactive slot per input port. Payload independence is tested separately.
    rows = [dict(zip(domain, values)) for values in itertools.product(*domain.values())]
    return [{"active": False, "row": rows[0]}] + [{"active": True, "row": r} for r in rows]


def worlds(name):
    if name.startswith("ax-b02"):
        a, b = "customers", "orders"
        x = slots(customer_id=TEXT, region=TEXT, tier=(0, 1))
        y = slots(order_id=TEXT, customer_id=TEXT, region=TEXT)
    elif name == "join-composite-option-keys":
        a, b = "cl", "cr"
        x = slots(id=TEXT, k1=TEXT, k2=OPTION)
        y = slots(rid=TEXT, k1=TEXT, k2=OPTION, v=VALUE)
    else:
        a, b = "left_t", "right_t"
        x = slots(id=TEXT, k=TEXT, x=VALUE)
        y = slots(rid=TEXT, k=TEXT, y=VALUE)
    for l, r, s, t in itertools.product(x, x, y, y):
        yield {a: [l, r], b: [s, t]}


def perturb(world, symbols, assignment):
    # Exercise ignored payloads with a single extra deterministic assignment.
    # None payloads differ by side, even where both tags are false.
    changed = assignment.copy()
    for symbol in symbols:
        source, key = symbol["origin"], symbol["name"]
        if source["kind"] != "input" or source["component"] == "active":
            continue
        port, i = source["interface"], int(source["slot"])
        slot = world[port][i]
        if not slot["active"]:
            changed[key] = {"Int": 9, "Text": "B", "Bool": True}[symbol["sort"]]
        elif (port, source["component"]) in {("cl", "3"), ("cr", "2")} and slot["row"]["k2"] is None:
            assert symbol["sort"] == "Int" and assignment[key] == 0
            changed[key] = -2 if port == "cl" else 8
    return changed


def invalid_worlds(name):
    # One active slot on either side, one invalid enum/integer at a time.
    for world in worlds(name):
        if all([s["active"] for s in entries] == [False, True] for entries in world.values()):
            break
    for port, entries in world.items():
        for field in entries[1]["row"]:
            if field in {"tier", "x", "y", "k2", "v"}:
                for v in (-1, 2 if field == "tier" else 6):
                    bad = copy.deepcopy(world)
                    bad[port][1]["row"][field] = {"some": v} if field == "k2" else v
                    yield bad


def verify_case(directory, case):
    name = case["name"]
    n, positive, mut_at, old, new = CASES[name]
    assert case["ir"] == f"{name}.ir.jcs"
    doc = json.loads((directory / case["ir"]).read_bytes())
    assert all(t["definition"]["capacity"] == "2" for t in doc["table_types"])
    targets = impl["dynamic_targets"](doc)
    assert targets == case["targets"] and len(targets) == n
    models = []
    for i, t in enumerate(targets):
        stem = directory / f"{name}-{i}"
        raw = stem.with_suffix(".smt2").read_bytes()
        symbols = json.loads(stem.with_suffix(".json").read_bytes())
        smt = CompactSmt(raw)
        assert len(symbols) == len(smt.symbols)
        assert {s["name"]: s["sort"] for s in symbols} == smt.symbols
        models.append((t["definition"], smt, symbols))
        if i == mut_at:
            assert old.encode() in raw
            mutant = CompactSmt(raw.replace(old.encode(), new.encode(), 1))
    counts, true = Counter(), [0] * n
    witness = None
    for w, world in enumerate(worlds(name)):
        counts["worlds"] += 1
        view = JoinInterpreter(doc, world)
        wf = view.wf()
        if not wf:
            counts["duplicate_key_worlds"] += 1
        elif not all(view.expr(c["definition"]["expression"], [], c["id"], ("expression",)) is True
                     for c in doc["contracts"] if c["definition"]["role"] == "assume"):
            counts["failed_pre_worlds"] += 1
        else:
            counts["admissible_worlds"] += 1
        for i, (target, smt, symbols) in enumerate(models):
            oracle = JoinInterpreter(doc, world)
            expected = oracle.target_violated(target)
            assignment = oracle.assignment(symbols)
            got = smt.evaluate(assignment)
            assert got is expected, (name, i, w, world, expected, got)
            true[i] += got
            counts["comparisons"] += 1
            altered = perturb(world, symbols, assignment)
            if altered != assignment:
                assert smt.evaluate(altered) is expected, (name, i, w, "ignored payload", altered)
                counts["payload_checks"] += 1
                if name == "join-composite-option-keys" and any(
                    s["active"] and s["row"]["k2"] is None for entries in world.values() for s in entries
                ):
                    counts["active_none_checks"] += 1
            if witness is None and i == mut_at and mutant.evaluate(assignment) is not expected:
                witness = (w, "canonical")
            if witness is None and i == mut_at and altered != assignment and mutant.evaluate(altered) is not expected:
                witness = (w, "perturbed")
    assert counts["worlds"] == (13**2 * 25**2 if name == "join-composite-option-keys" else 9**4)
    assert counts["comparisons"] == n * counts["worlds"]
    assert {i for i, v in enumerate(true) if v} == positive, (name, true)
    assert all(v < counts["worlds"] for v in true)
    assert witness is not None, (name, "missed mutation")
    counts["mutations_detected"] = 1
    counts["true"] = sum(true)
    counts["false"] = counts["comparisons"] - counts["true"]
    for world in invalid_worlds(name):
        counts["out_of_range_worlds"] += 1
        for target, smt, symbols in models:
            interp = JoinInterpreter(doc, world)
            assert not interp.wf()
            assert interp.target_violated(target) is False and smt.evaluate(interp.assignment(symbols)) is False
            counts["out_of_range_checks"] += 1
    print(json.dumps(dict(name=name, true_by_query=true, mutation_witness=witness, **counts), sort_keys=True), flush=True)
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    directory = parser.parse_args().directory
    cases = json.loads((directory / "cases.json").read_bytes())["cases"]
    assert len(cases) == len(CASES) and {c["name"] for c in cases} == set(CASES)
    assert len(list(directory.glob("*.smt2"))) == sum(c[0] for c in CASES.values()) == 30
    totals = Counter()
    for case in cases:
        totals.update(verify_case(directory, case))
    # Regression counts for the fixed domain in the 2026-12-21 supplement.
    assert totals == Counter(
        worlds=138430, admissible_worlds=43014, duplicate_key_worlds=93736,
        failed_pre_worlds=1680, comparisons=494022, true=42000, false=452022,
        payload_checks=334278, active_none_checks=246648, out_of_range_worlds=20,
        out_of_range_checks=102, mutations_detected=6,
    ), totals
    print(json.dumps(dict(total=totals), sort_keys=True))


if __name__ == "__main__":
    main()

"""Attribute existing compact SMT bytes in an isolated copy of the two Rust audits.

Run with an installed pinned Cargo toolchain. No solver, network or worktree writes.
The first build exports the existing audit results, the second adds provenance tags.
"""
import argparse
import csv
import io
import sys

from p3_review_workspace import ROOT, TOOLCHAIN, run_tests, workspace

RECORDS = ROOT / "docs/records"
SIZES = RECORDS / "2026-12-21-query-sizes.tsv"
EXPECTED = RECORDS / "2026-12-21-p3-capacity.tsv"
OWNERS = ("other", "input_key", "join", "lookup_pre", "lookup_post", "output_key", "coverage")
TESTS = ("ax_b02_original_capacity_size_audit",
         "ax_b04_original_capacity_local_dual_preview_and_stdin_size_audit")


def patch(path, changes):
    source = path.read_text(encoding="utf-8")
    for needle, replacement in changes:
        if source.count(needle) != 1:
            raise ValueError(f"expected one match in {path.name}: {needle!r}")
        source = source.replace(needle, replacement)
    path.write_text(source, encoding="utf-8")


def log_queries(src):
    def report(target):
        return ('eprintln!("AUDIT\\t{}\\t{}\\t{}\\t{}\\t{}\\t{}", ' + target +
                '.id(), q.artifact_digest(), q.bytes().len(), q.usage().slot_comparisons, '
                'q.usage().smt_nodes, q.symbols().len());\n            ')

    b02 = "min_bytes = min_bytes.min(q.bytes().len());"
    b04 = "let bytes = q.bytes().len();"
    patch(src / "query/tests/join.rs", [(b02, report("ob") + b02)])
    patch(src / "verification/tests/dual_world.rs", [(b04, report("target") + b04)])


# One vector per normalized expression. Only inline children transmit their cost
# to their parents. References to shared definitions cost their emitted name.
TAG_EXPRESSION = r"""
        let mut tally = [0usize; 7];
        let mut own = length;
        for &child in node.args() {
            let costs = inline_bytes[child];
            own -= costs.iter().sum::<usize>();
            for (dest, value) in tally.iter_mut().zip(costs) {
                *dest += value;
            }
        }
        tally[owners[id]] += own;
        assert_eq!(tally.iter().sum::<usize>(), expression.len());
        if inline {
            inline_bytes[id] = tally;
        } else {
            wrappers += definition_len - length;
            for (dest, value) in charged.iter_mut().zip(tally) {
                *dest += value;
            }
        }
"""
REPORT = r"""
    for (dest, value) in charged.iter_mut().zip(inline_bytes[root]) {
        *dest += value;
    }
    let framing = prefix_bytes + 22 + reference.len() - inline_bytes[root].iter().sum::<usize>();
    assert_eq!(charged.iter().sum::<usize>() + framing + wrappers, total);
    eprintln!("PARTS\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
              arena.budget.obligation, arena.nodes.len(), n, reachable.iter().filter(|v| **v).count(),
              definitions, framing, wrappers, charged[0], charged[1], charged[2],
              charged[3], charged[4], charged[5], charged[6]);
"""


def tag_sources(src):
    query = src / "query"
    patch(query / "smt.rs", [
        ("pub(super) struct Arena {", """pub(super) struct Arena {
    pub(super) owner: usize,
    pub(super) lookup_context: usize,
    pub(super) owners: Vec<usize>,"""),
        ("let mut arena = Self {", "let mut arena = Self { owner: 0, lookup_context: 0, owners: Vec::new(),"),
        ("self.nodes.push(node);", "self.owners.push(self.owner); self.nodes.push(node);"),
        ("self.nodes.push(Node::App", "self.owners.push(self.owner); self.nodes.push(Node::App"),
    ])
    patch(query / "encode.rs", [
        ("for (i, left) in slots.iter().enumerate() {\n            for right",
         "self.arena.owner = 1;\n        for (i, left) in slots.iter().enumerate() {\n            for right"),
        ("let table = match text(node,", "encoder.arena.owner = 0;\n        let table = match text(node,"),
        ("let all_ok: Vec<_>", "encoder.arena.owner = 0;\n    let all_ok: Vec<_>"),
        ("let value = encoder.eval(", "encoder.arena.lookup_context = if assume {3} else {4};\n        let value = encoder.eval("),
        ("let holds = encoder.arena.and", "encoder.arena.lookup_context = 0;\n        let holds = encoder.arena.and"),
        ("let mut count = zero;\n            let mut matched_row",
         "self.arena.owner = 2;\n            let mut count = zero;\n            let mut matched_row"),
        ("success.push(match_ok);", "success.push(match_ok); self.arena.owner = 0;"),
        ("let unique = output_unique(", "self.arena.owner = 5;\n            let unique = output_unique("),
        ("let not_unique =", "self.arena.owner = 0;\n            let not_unique ="),
        ("let relation = super::coverage::relation(", "self.arena.owner = 6;\n            let relation = super::coverage::relation("),
        ("self.coverage_violation = Some(", "self.arena.owner = 0;\n            self.coverage_violation = Some("),
    ])
    # Use owner 3/4 only while constructing the actual table lookup, including
    # its payload selection. Key expressions outside that loop stay in "other".
    patch(query / "expressions.rs", [
        ("let mut matches = Vec::new();", """let prior = self.arena.owner;
        self.arena.owner = self.arena.lookup_context;
        let mut matches = Vec::new();"""),
        ("lanes.push(self.arena.or(&matches)?);",
         "lanes.push(self.arena.or(&matches)?); self.arena.owner = prior;"),
    ])
    patch(query / "compact.rs", [
        ("let mut mapping = Vec::with_capacity(n);", """assert_eq!(n, arena.owners.len());
    let mut owners = Vec::new();
    let mut mapping = Vec::with_capacity(n);"""),
        ("mapping.push(normalized);", "owners.resize(dag.nodes.len(), arena.owners[id]); mapping.push(normalized);"),
        ("&mapping, &mut arena)?", "&mapping, &owners, &mut arena)?"),
    ])
    patch(query / "compact_render.rs", [
        ("mapping: &[usize],", "mapping: &[usize], owners: &[usize],"),
        ("let mut definitions = 0;", """let prefix_bytes = total;
    let mut charged = [0usize; 7];
    let mut wrappers = 0usize;
    let mut inline_bytes = vec![[0usize; 7]; n];
    let mut definitions = 0;"""),
        ("        if inline {", TAG_EXPRESSION + "        if inline {"),
        ("    arena.budget.charge(QueryResource::OutputBytes, total)?;",
         REPORT + "    arena.budget.charge(QueryResource::OutputBytes, total)?;"),
    ])


def run(tmp, toolchain):
    result = run_tests(tmp, "--test-threads=1", "--nocapture", *TESTS,
                       toolchain=toolchain, capture=True, opt=1)
    if result.returncode or "2 passed; 0 failed" not in result.stdout:
        raise RuntimeError(result.stdout[-1200:] + result.stderr[-2400:])
    audits, tags = {}, {}
    for line in result.stderr.splitlines():
        fields = line.split("\t")
        if fields[0] == "AUDIT":
            _, oid, *values = fields
            if oid in audits:
                raise ValueError("duplicate audit")
            audits[oid] = values
        if fields[0] == "PARTS":
            # B04 previews can encode the same target before/after its size audit.
            # A completed second rendering of a given target must have identical costs.
            _, oid, *values = fields
            if tags.setdefault(oid, values) != values:
                raise ValueError("inconsistent attribution")
    return audits, tags


def measure(toolchain):
    with workspace() as tmp:
        src = tmp / "crates/axiom-ir/src"
        log_queries(src)
        original, _ = run(tmp, toolchain)
        tag_sources(src)
        tagged, costs = run(tmp, toolchain)

    with SIZES.open(encoding="utf-8") as src:
        rows = list(csv.reader(src, delimiter="\t"))[1:]
    ids = {r[2] for r in rows}
    if len(rows) != 27 or len(ids) != 27 or set(original) != ids or original != tagged or set(costs) != ids:
        raise ValueError("unexpected target set or changed artifact")
    out = io.StringIO()
    table = csv.writer(out, delimiter="\t", lineterminator="\n")
    table.writerow(["candidate", "kind", "obligation", "digest", "bytes", "slot_comparisons",
                    "smt_nodes", "symbols", "raw_terms", "normalized", "reachable", "definitions",
                    "framing", "wrappers", *OWNERS])
    for candidate, kind, oid, _, _, size, *_ in rows:
        if original[oid][1] != size or sum(map(int, costs[oid][4:])) != int(size):
            raise ValueError(f"byte mismatch for {oid}")
        table.writerow([candidate, kind, oid, *original[oid], *costs[oid]])
    return out.getvalue().encode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--toolchain", default=TOOLCHAIN)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    result = measure(args.toolchain)
    if args.check:
        if EXPECTED.read_bytes() != result:
            raise ValueError("capacity record differs")
        print("27 query digests, budgets and byte partitions match")
    else:
        sys.stdout.buffer.write(result)


if __name__ == "__main__":
    main()

"""保键查找离线测算。只编译临时副本，不调用 solver，不产生带绑定的试算查询。"""
import copy
import hashlib
import json
from pathlib import Path
import re
import shutil

from p3_review_workspace import ROOT, run_tests, workspace
from select_slot_semantics import check_worlds

if not __debug__:
    raise RuntimeError("请启用断言")

SOURCE = ROOT / "crates/axiom-ir/examples/rax/review/select.rax"
LINES = (19, 24, 25)
ORIGINAL_QUERIES = {
    24: "sha256:9d7ec24ecb56cd0eaff0428ac37fa2e637d43bc050297952c5c8adee439f0219",
    25: "sha256:0719a2324e742ac0de8859835dc90fc54c17d795d11059c7f3cfb5d6e53d3cba",
}
IDS = (
    "94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c",
    "9e2547c0e102be72822fba60deaf6a537cacd73c6cf34833b8ae83cdc6007e89",
    "8f2c5514a4b2dc272dbd03166c0355370e830e6b94a4711c765e2207195f9319",
)


def replace_once(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"期望唯一位置 {old!r}")
    return text.replace(old, new)


def patch(path, *changes):
    text = path.read_text()
    for old, new in changes:
        text = replace_once(text, old, new)
    path.write_text(text)


def variants():
    source = SOURCE.read_text()
    assert hashlib.sha256(source.encode()).hexdigest() == "6b86662e975c1e2c652cc6744944e3a77f0d63fb237313a52ac5eac6c40b95bc"
    yield "correct", source
    for name, old, new in [
        ("misbound", "revisit: g.normal - g.first", "revisit: g.calls - g.first"),
        ("map_fault", "revisit: g.normal - g.first", "revisit: g.first - g.normal"),
        ("contract_fault", "r.revisit == g.normal - g.first", "r.revisit == g.first - g.normal"),
        ("protected_fault", "r.protected_count == g.calls - g.normal", "r.protected_count == g.normal - g.calls"),
        ("extra", "summary.filter(g => g.minimum <= g.normal and ", "summary.filter(g => "),
        ("missing", "summary.filter(g => ", "summary.filter(g => g.calls <= g.normal and "),
    ]:
        yield name, replace_once(source, old, new)
    strict = replace_once(source, "protected_count: g.calls - g.normal", "protected_count: g.calls")
    yield "strict", replace_once(strict, "r.revisit == g.normal - g.first", "r.revisit == g.first - g.normal")


# 只在临时 crate 增加私有试算入口。复用原构造到 goal 为止，返回裸 DAG，不走制品封装。
def instrument(tmp):
    q = tmp / "crates/axiom-ir/src/query"
    shutil.copyfile(Path(__file__).with_suffix(".rs"), q / "tests/slots.rs")
    patch(q / "tests.rs", ("mod cardinality;", "mod slots;\nmod cardinality;"),
          ("fn symbol_list(", "pub(super) fn symbol_list("))
    patch(q / "encode.rs",
          ("pub arena: Arena,", "pub study: bool, pub pairs: usize, pub kept: usize,\n    pub arena: Arena,"),
          ("arena: Arena::new(budget)?,", "study: false, pairs: 0, kept: 0, arena: Arena::new(budget)?,"))
    src = (q / "encode.rs").read_text()
    start, stop = "pub(super) fn encode(", "let (bytes, symbols, usage, compact_usage) ="
    assert src.count(start) == src.count(stop) == 1
    build = src[src.index(start):src.index(stop)]
    for old, new in [
        (start, "pub(super) fn study("),
        ("binding: QueryBinding,", "id: &str,"),
        ("binding.obligation.clone()", "id.to_owned()"),
        ("Result<EncodedQuery>", "Result<(Arena, Term)>"),
        ("study: false", "study: true"),
    ]:
        build = replace_once(build, old, new)
    with (q / "encode.rs").open("a") as f:
        f.write("\n" + build + """assert_eq!((encoder.pairs, encoder.kept), (20_000, 200));
    Ok((encoder.arena, goal))
}
""")
    patch(q / "expressions.rs",
          ("let mut condition = vec![slot.active];",
           "let mut local = true;\n            let mut condition = vec![slot.active];"),
          ("""condition.push(self.layouts.equal(
                    &self.layouts.field(&slot.data, name),""",
           """let output = self.layouts.field(&slot.data, name);
                if self.study {
                    assert_eq!(table.keys.len(), 1);
                    local = self.same_slot(&output, key)?;
                }
                condition.push(self.layouts.equal(
                    &output,"""),
          ("matches.push(matched);", """let matched = if local { matched } else { self.arena.boolean(false) };
            matches.push(matched);"""))
    # 失败前只保留声明摘要和已接受行中派生引用的计数，未接受块不能计入。
    patch(q / "render_trace.rs",
          ("pub accepted: usize,", "pub free_digest: String, pub refs: usize, pub ref_bytes: usize, pub accepted: usize,"))
    patch(q / "compact_render.rs",
          ("let mut definitions = 0;", """crate::query::render_trace::record(arena, |t| {
        t.free(&symbols);
    });
    let mut definitions = 0;"""),
          ("|t| t.accept(*total)", "|t| { t.refs(&value); t.accept(*total); }"))
    with (q / "render_trace.rs").open("a") as f:
        f.write(r"""
impl Trace {
    pub(super) fn free(&mut self, symbols: &[super::QuerySymbol]) {
        self.report.free_digest = super::raw_digest(&super::tests::symbol_list(symbols));
    }
    pub(super) fn refs(&mut self, line: &str) {
        let mut head = line.starts_with("(define-fun ");
        for word in line.split(['(', ')', ' ', '\n']) {
            if let Some(n) = word.strip_prefix('d')
                && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
                if head { head = false; continue; }
                self.report.refs += 1;
                self.report.ref_bytes += word.len();
            }
        }
        assert!(!head);
    }
}
""")


def operations(node, op):
    if isinstance(node, list):
        for child in node:
            yield from operations(child, op)
    if isinstance(node, dict):
        if node.get("op") == op:
            yield node
        for child in node.values():
            yield from operations(child, op)


def eligible(doc):
    """仅接受已编译、单输入、保键、两个查找直接来自同一层输入 forall 的材料。"""
    nodes = {e["id"]: e["definition"] for e in doc["nodes"]}
    tables = {e["id"]: e["definition"] for e in doc["table_types"]}
    records = {e["id"]: e["definition"] for e in doc["record_types"]}
    if len(nodes) != 3 or len(doc["outputs"]) != 1:
        return False
    port, = doc["outputs"]
    mapped = nodes[port["node"]]
    if mapped["kind"] != "map" or nodes[mapped["source"]]["kind"] != "filter":
        return False
    source = nodes[nodes[mapped["source"]]["source"]]
    if source["kind"] != "input":
        return False
    src, dst = (tables[n["table_type"]] for n in (source, mapped))
    if len(src["primary_key"]) != 1 or src["primary_key"] != dst["primary_key"]:
        return False
    key, = src["primary_key"]
    fields = {f["name"]: f["type"] for f in records[src["record_type"]]["fields"]}
    direct = {"op": "field", "field": key, "record": {"op": "bound", "index": "0"}}
    projected = {f["name"]: f["expression"] for f in mapped["fields"]}
    if fields[key]["kind"] != "text" or projected[key] != direct:
        return False
    guarantees = [c["definition"]["expression"] for c in doc["contracts"]
                  if c["definition"].get("role") == "guarantee"]
    if len(guarantees) != 1 or guarantees[0]["op"] != "forall_rows":
        return False
    root = guarantees[0]
    if root["table"] != {"kind": "input", "name": source["port"]} or root["body"]["op"] != "if":
        return False
    body = root["body"]
    expected = {"op": "lookup", "table": {"kind": "output", "name": port["name"]}, "keys": [direct]}
    return (all(body[b]["op"] == "match_option" and body[b]["subject"] == expected
                for b in ("then", "else"))
            and len(list(operations(doc, "lookup"))) == 2)


def reject_unsafe(doc):
    # 改动单一结构条件测试筛选器，变造字典绝不送回编码器。
    for change in ("other_port", "foreign_key", "outer_binding", "extra_key", "projection", "nested"):
        d = copy.deepcopy(doc)
        lookup = next(operations(d, "lookup"))
        key = lookup["keys"][0]
        if change == "other_port":
            lookup["table"]["kind"] = "input"
        elif change == "foreign_key":
            key["field"] = "other"
        elif change == "outer_binding":
            key["record"]["index"] = "1"
        elif change == "extra_key":
            for table in d["table_types"]:
                table["definition"]["primary_key"].append("other")
        elif change == "projection":
            mapped = next(n["definition"] for n in d["nodes"] if n["definition"]["kind"] == "map")
            field = next(f for f in mapped["fields"] if f["name"] == "bucket")
            field["expression"] = {"op": "literal_text", "value": ""}
        else:
            branch = next(operations(d, "if"))["then"]
            branch["subject"] = {"op": "forall_rows", "body": branch["subject"]}
        assert not eligible(d), change

    # 未活动槽同键时，原始命中不能局部无条件替换。非主键查找甚至会改变活动行的结果。
    def hits(rows, i, probe):
        return [j for j, (active, key) in enumerate(rows) if active and key == probe], (
            [i] if rows[i] == (True, probe) else [])
    assert hits([(False, "x"), (True, "x")], 0, "x") == ([1], [])
    assert hits([(True, "a"), (True, "b")], 0, "b") == ([1], [])


def measure(tmp, test):
    name = "query::tests::slots::" + test
    run = run_tests(tmp, "--exact", name, "--show-output", capture=True)
    if run.returncode or "1 passed; 0 failed" not in run.stdout:
        raise RuntimeError(run.stderr + run.stdout)
    return {line.split()[0]: dict(x.split("=", 1) for x in line.split()[1:])
            for line in run.stdout.splitlines() if re.match(r"\w+/\d+ bytes=", line)}


def digest(data):
    return "sha256:" + hashlib.sha256(data).hexdigest()


def verify_bytes(body, row):
    assert int(row["bytes"]) == len(body) <= 1 << 20
    names = re.findall(rb"\bd[0-9]+\b", body)
    defs = re.findall(rb"^\(define-fun (d[0-9]+) ", body, re.M)
    assert len(defs) == int(row["definitions"])
    assert len(names) - len(defs) == int(row["refs"])
    assert sum(map(len, names)) - sum(map(len, defs)) == int(row["ref_bytes"])
    assert body.endswith(b"(check-sat)\n")


def check_totals(stats):
    # 首次测算后固定。原版第 19 行只列已接受的前缀，定义不含 d12650。
    for label, size, defs, refs, choices in [
        ("original/19", 1_048_528, 12_650, 61_403, 20_000),
        ("correct/19", 329_093, 619, 1_921, 200),
        ("original/24", 557_363, 519, 11_120, 0),
        ("original/25", 557_363, 519, 11_120, 0),
        ("correct/24", 306_624, 325, 1_025, 0),
        ("correct/25", 306_624, 325, 1_025, 0),
    ]:
        row = stats[label]
        assert tuple(int(row[f]) for f in ("bytes", "definitions", "refs", "int_ite")) == (
            size, defs, refs, choices), label


def main():
    with workspace() as tmp:
        instrument(tmp)
        trials = tmp / "trials"
        trials.mkdir()
        inputs = dict(variants())
        (trials / "names").write_text("\n".join(inputs))
        for name, source in inputs.items():
            folder = trials / name
            folder.mkdir()
            (folder / "select.rax").write_text(source)

        stats = measure(tmp, "export_originals")
        data = {}
        for name in inputs:
            folder = trials / name
            ir, p2 = ((folder / f).read_bytes() for f in ("ir", "p2"))
            doc, manifest = json.loads(ir), json.loads(p2)
            assert manifest["ir_artifact"] == digest(ir)
            targets = {t["id"]: t for t in manifest["obligations"]}
            ids = (folder / "ids").read_text().splitlines()
            if name == "correct":
                assert ids == ["sha256:" + h for h in IDS]
                assert digest(p2) == "sha256:0f98913f7e547dcb80fcbe1af55518091e8507ccc37dddd799f8b2f5bb1281bd"
                reject_unsafe(doc)
            assert eligible(doc), name
            (folder / "eligible.ir").write_bytes(ir)
            data[name] = doc, [targets[i] for i in ids]

        stats.update(measure(tmp, "render_candidates"))
        assert len(stats) == 3 * (1 + len(inputs))
        check_totals(stats)
        total = 0
        for name, (doc, obligations) in data.items():
            folder = trials / name
            symbols = (folder / "symbols").read_bytes()
            bodies = []
            for line in LINES:
                body = (folder / f"study-{line}").read_bytes()
                row = stats[f"{name}/{line}"]
                assert digest(symbols) == row["free"] == stats[f"original/{line}"]["free"]
                verify_bytes(body, row)
                bodies.append(body)
                if name == "correct" and line != 19:
                    original = (folder / f"original-{line}").read_bytes()
                    assert digest(original) == ORIGINAL_QUERIES[line]
                    verify_bytes(original, stats[f"original/{line}"])
            assert bodies[1] != bodies[2]
            total += check_worlds(name, doc, obligations, json.loads(symbols), bodies)
        assert total == 96
        for title, values in stats.items():
            if title.startswith(("original/", "correct/")):
                print(title, " ".join(f"{k}={v}" for k, v in values.items()))
        print(f"{len(data)} variants, {total} worlds, {total * len(LINES)} comparisons")


if __name__ == "__main__":
    main()

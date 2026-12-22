"""在合成模型上检验 UF 配对草案。所有输入来自本仓或固定手写样例。"""
import argparse
import csv
from dataclasses import asdict, replace
import hashlib
import io
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

from p4_uf_review import LIMITS, Reject, Signature, inspect_frame

if not __debug__:
    raise RuntimeError("请启用断言")

HERE = Path(__file__).resolve().parent
SCALAR = HERE / "review-p4-scalar-worlds.py"
RECORD = HERE.parent / "docs/records/2026-12-21-p4-uf-pairing.tsv"


def frame(defs, status="sat"):
    return (status + "\n(\n" + "\n".join(defs) + "\n)\n").encode()


def refuse(reason, *args, reported=None, **kwargs):
    try:
        inspect_frame(*args, **kwargs)
    except Reject as error:
        assert (error.reason, error.status) == (reason, reported), (reason, reported, error)
        return
    raise AssertionError("missed rejection: " + reason)


def exact_limits(spec, data):
    status, free, usage = inspect_frame(spec, spec, data, LIMITS)
    assert status == "sat" and free
    assert inspect_frame(spec, spec, data, usage) == (status, free, usage)
    tested = 0
    for key, cost in usage.items():
        if cost:
            try:
                inspect_frame(spec, spec, data, {**usage, key: cost - 1})
            except Reject as error:
                assert error.reason == key, (key, error)
                tested += 1
            else:
                raise AssertionError("missed budget: " + key)
    return tested, usage


def controls():
    spec = (
        Signature("s0", "free", "input.active", "Bool"),
        Signature("s1", "free", "input.key", "Text"),
        Signature("s2", "free", "input.value", "Int"),
        Signature("d0", "derived", "expression", "Int"),
        Signature("u0", "uf", "right.low", "Int", "Text"),
        Signature("u1", "uf", "right.key", "Text", "Int"),
    )
    defs = ["(define-fun s0 () Bool true)", "(define-fun s1 () Text @Text_7)",
            "(define-fun s2 () Int d0)", "(define-fun d0 () Int (- 13))",
            "(define-fun u0 ((k Text)) Int (ite (= k (as @Text_7 Text)) 2 (- 1)))",
            "(define-fun u1 ((x!0 Int)) Text (ite (= x!0 2) @Text_7 (as @Text_99 Text)))"]
    data = frame(defs)
    expected = {"s0": "true", "s1": "@Text_7", "s2": "(- 13)"}
    for value in (data, frame(reversed(defs)), b"; \xe6\xb5\x8b\xe8\xaf\x95\n" + data,
                  data.replace(b"@Text_99", b"@Text_98"),
                  data.replace(b"(ite (= k (as @Text_7 Text)) 2 (- 1))", b"0")):
        assert inspect_frame(spec, spec, value, LIMITS)[:2] == ("sat", expected)
    for value in (b"unknown", b"unknown ()", frame(defs[4:], "unknown"), frame(defs, "unknown"), b"unsat"):
        assert inspect_frame(spec, spec, value, LIMITS)[:2] == (value.split()[0].decode(), None)

    # 只更改一处，确保拒绝落在预计分支。覆盖未引用的坏定义及未命中的分支。
    mutations = (
        ("s1 ()", "s0 ()", "duplicate-definition"),
        ("s1 ()", "s9 ()", "unknown-name"),
        ("u1 (", "u0 (", "duplicate-definition"),
        ("u0 (", "u2 (", "unknown-name"),
        ("s2 ()", "s2 ((x Int))", "syntax"),
        ("((k Text))", "()", "syntax"),
        ("((k Text))", "((k Text) (i Int))", "syntax"),
        ("((k Text))", "((k Int))", "syntax"),
        ("((k Text)) Int", "((k Text)) Text", "syntax"),
        ("(k Text)", "(s0 Text)", "local-name"),
        ("= k ", "= x!0 ", "scope"),
        ("= k ", "= s1 ", "scope"),
        ("(as @Text_7 Text)", "2", "constant"),
        ("2 (- 1)", "true (- 1)", "constant"),
        ("2 (- 1)", "2 (u0 k)", "constant"),
        ("2 (- 1)", "2 (u1 1)", "constant"),
        ("2 (- 1)", "2 d0", "constant"),
        ("2 (- 1)", "2 (ite (= k @Text_7) 3 4)", "duplicate-key"),
        ("2 (- 1)", "2 (let ((i 1)) i)", "constant"),
        ("(- 1)", "(- 0)", "numeral"),
        ("(- 13)", "013", "numeral"),
        ("(- 13)", "d0", "alias-cycle"),
        ("(- 13)", "s2", "alias-cycle"),
        ("Int d0", "Int s1", "alias-sort"),
        ("Int d0", "Int u0", "alias-sort"),
        ("(as @Text_99 Text)", "(as @Text_99 Int)", "syntax"),
        ("@Text_99", "@Text_099", "numeral"),
        ("(- 13)", "1" * 1001, "integer_digits"),
        ("@Text_99", "@Text_" + "1" * 1001, "integer_digits"),
        ("(k Text)", "(" + "k" * 65 + " Text)", "identifier_bytes"),
    )
    for old, new, reason in mutations:
        assert data.count(old.encode()) == 1, old
        refuse(reason, spec, spec, data.replace(old.encode(), new.encode()), LIMITS, reported="sat")
    more = [
        ("missing-free", frame(defs[1:]), "sat"),
        ("missing-uf", frame(defs[:-1]), "sat"),
        ("alias-missing", frame(defs[:3] + defs[4:]), "sat"),
        ("trailing", data + b" (check-sat)", "sat"),
        ("trailing", b"unsat ()", "unsat"),
        ("scope", frame(defs, "unknown").replace(b"= k ", b"= x "), "unknown"),
        ("unclosed", b"unknown (", "unknown"),
        ("syntax", b"sat (model)", "sat"),
        ("control", b"sat\x00", None),
        ("utf8", b"\xff", None),
    ]
    for reason, bad, status in more:
        refuse(reason, spec, spec, bad, LIMITS, reported=status)
    for item in (replace(spec[4], origin="other.low"), replace(spec[4], origin="right.high"),
                 replace(spec[4], argument="Int"), replace(spec[4], result="Bool")):
        refuse("binding", spec, (*spec[:4], item, spec[-1]), data, LIMITS)
    refuse("binding", spec, spec, b"\xff", LIMITS, bound=False, complete=False)
    for flags in (dict(complete=False), dict(terminated=True), dict(exited_ok=False),
                  dict(stderr=b"x" * 65537)):
        refuse("transport", spec, spec, b"\xff", LIMITS, **flags)
    padded = data + b";" + b"x" * (4194304 - len(data) - 1)
    assert inspect_frame(spec, spec, padded, LIMITS, stderr=b"x" * 65536)[1] == expected
    refuse("transport", spec, spec, padded + b"x", LIMITS)
    # 别名循环即使与自由值无关仍须拒绝。已知派生项可省略。
    direct = defs.copy()
    direct[2] = "(define-fun s2 () Int (- 13))"
    direct.pop(3)
    assert inspect_frame(spec, spec, frame(direct), LIMITS)[1] == expected
    refuse("alias-cycle", spec, spec, frame(direct + ["(define-fun d0 () Int d0)"]), LIMITS, reported="sat")
    refuse("syntax", spec, spec, frame(direct + ["(define-fun d0 () Int 1 2)"]), LIMITS, reported="sat")
    refuse("alias-missing", spec, spec, frame([defs[2]], "unknown"), LIMITS, reported="unknown")
    refuse("duplicate-name", spec + spec, spec + spec, data, LIMITS)
    refuse("limits", spec, spec, data, {**LIMITS, "branches": 2**64})
    # 单函数 101 层与整帧深度分别触发，不能把 0 预算解释成无限。

    refuse("cases_per_function", spec, spec, frame(defs[:-1] + [function(spec[-1], 101)]),
           LIMITS, reported="sat")
    narrow = {**LIMITS, "syntax_depth": 6}
    refuse("syntax_depth", spec, spec, frame(defs[:-1] + [function(spec[-1], 10)]),
           narrow, reported="sat")
    tested, usage = exact_limits(spec, data)
    assert tested == len(LIMITS)
    print(f"controls: {len(mutations)} mutations, {len(more)} frame errors, {tested} budgets", file=sys.stderr)
    return usage


def function(spec, n):
    """固定 n 个不同测试键和一个默认值，刻意包含辅助函数专有的 Text 类。"""
    def constant(sort, index):
        return {"Int": str(index), "Text": "@Text_" + str(10000 + index),
                "Bool": ("false", "true")[index % 2]}[sort]

    param = "x!0"
    clauses = [f"(ite (= {param} {constant(spec.argument, i)}) {constant(spec.result, i)} "
               for i in range(n)]
    default = {"Int": "(- 1)", "Text": "(as @Text_99999 Text)", "Bool": "false"}[spec.result]
    body = "".join(clauses) + default + ")" * n
    return f"(define-fun {spec.name} (({param} {spec.argument})) {spec.result} {body})"


def projections(candidate):
    """只复现高容量保证的试算片段。标签用于身份区分，不假设生产生成器会如此命名。"""
    functions = []

    def add(origin, arg, result):
        functions.append(Signature(f"u{len(functions):03}", "uf", origin, result, arg))

    def view(label, *extra):
        add(label + ".lo", "Text", "Int")
        add(label + ".hi", "Text", "Int")
        add(label + ".active", "Int", "Bool")
        add(label + ".key", "Int", "Text")
        for field, sort in extra:
            add(label + "." + field, "Int", sort)

    if candidate.startswith("ax-b02-"):
        add("orders.order_id.inverse", "Text", "Int")
        add("customers.customer_id.inverse", "Text", "Int")
        key, other = ("region", "customer_id") if candidate.endswith("region-join") else ("customer_id", "region")
        view("join.customers." + key, (other, "Text"), ("tier", "Int"))
        view("pre.customers.customer_id")
        view("post.customers.customer_id", ("region", "Text"), ("tier", "Int"))
        view("post.order_tiers.order_id", ("tier", "Int"))
        assert len(functions) == 23
    else:
        add("tickets.ticket_id.inverse", "Text", "Int")
        view("post.export.ticket_id", ("category", "Int"), ("priority", "Int"))
        assert len(functions) == 7
    return tuple(functions)


def review_id(directory, target, specs):
    """仅区分离线试验输入，不能作请求、响应或候选身份。"""
    inputs = {name: hashlib.sha256((directory / name).read_bytes()).hexdigest()
              for name in ("ir.jcs", "layout.json", "symbols.json")}
    review = dict(label="offline-projection-test", inputs=inputs, old_query=target["digest"],
                  old_target=target["obligation"], limits=LIMITS, catalogue=[asdict(s) for s in specs])
    return hashlib.sha256(json.dumps(review, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def compare_world(directory, target, check_export):
    sparse = (directory / "sparse.stdout").read_bytes()
    symbols = json.loads((directory / "symbols.json").read_bytes())
    free = tuple(Signature(s["name"], "free", json.dumps(s["origin"], sort_keys=True), s["sort"])
                 for s in symbols)
    aux = projections(directory.name)
    specs = free + aux
    case_id = review_id(directory, target, specs)
    assert len(free) == int(target["symbols"])
    original = check_export(directory, sparse)
    _, values, _ = inspect_frame(free, free, sparse, LIMITS)
    scalar = [f"(define-fun {s.name} () {s.result} {values[s.name]})" for s in free]
    long = [function(s, 100) for s in aux]
    rows = []
    for count, functions in [(0, [function(s, 0) for s in aux]), (100, long)]:
        data = frame(scalar + functions)
        tested, usage = exact_limits(specs, data)
        assert tested == (11 if count else 9) and usage["alias_edges"] == 0
        assert usage["branches"] == count * len(aux)
        assert usage["definitions"] == len(specs)
        digest = hashlib.sha256(data).hexdigest()
        rows.append([directory.name, len(free), len(aux), count, *usage.values(), digest, case_id])
        # 只换同类型的 lo / hi 用途。响应仍然是同一串字节，重建清单必须拒绝。
        i = next(i for i, s in enumerate(specs) if s.origin.endswith(".lo"))
        changed = list(specs)
        changed[i] = replace(specs[i], origin=specs[i + 1].origin)
        changed[i + 1] = replace(specs[i + 1], origin=specs[i].origin)
        assert case_id != review_id(directory, target, changed)
        refuse("binding", specs, tuple(changed), data, LIMITS)
        # 重排、改写函数专有原子、改写默认值。原始帧必须各不相同。
        variants = [data, frame(reversed(scalar + functions)),
                    data.replace(b"@Text_99999", b"@Text_99998"), data.replace(b"(- 1)", b"(- 2)")]
        assert len(set(variants)) == len(variants)
        for raw in variants:
            status, got, _ = inspect_frame(specs, specs, raw, LIMITS)
            assert status == "sat" and got == values
            out = frame([f"(define-fun {s.name} () {s.result} {got[s.name]})" for s in free])
            assert check_export(directory, out) == original
        refuse("missing-uf", specs, specs, frame(scalar + functions[:-1]), LIMITS, reported="sat")
        refuse("missing-free", specs, specs, frame(scalar[1:] + functions), LIMITS, reported="sat")
    return rows


def exercise(directory):
    check_export = runpy.run_path(str(SCALAR))["check_export"]
    with (RECORD.parent / "2026-12-21-p3-capacity.tsv").open(encoding="utf-8") as source:
        targets = [r for r in csv.DictReader(source, delimiter="\t") if r["kind"] == "ContractGuarantee"]
    expected = {r["candidate"] for r in targets}
    assert len(targets) == len(expected) == 6 and expected == {p.name for p in directory.glob("ax-b0*") if p.is_dir()}
    output = io.StringIO()
    writer = csv.writer(output, delimiter="\t", lineterminator="\n")
    writer.writerow(["candidate", "scalars", "functions", "cases", *LIMITS,
                     "synthetic_stdout_sha256", "review_input_sha256"])
    rows = [row for t in sorted(targets, key=lambda t: t["candidate"])
            for row in compare_world(directory / t["candidate"], t, check_export)]
    assert len({r[-1] for r in rows}) == 6
    for cases in (0, 100):
        b02 = [r for r in rows if r[0].startswith("ax-b02") and r[3] == cases]
        assert len(b02) == 3 and len({r[-2] for r in b02}) == 1
    writer.writerows(rows)
    return output.getvalue().encode()


def stress():
    # 即使每个局部数字都在 1000 位内，分支总量也可能超过 stdout。
    aux = projections("ax-b02-correct")
    wide = []
    for s in aux:
        def big(sort, i):
            if sort == "Bool":
                return "false"
            return ("@Text_" if sort == "Text" else "") + "1" * 998 + f"{i:02}"

        body = "".join(f"(ite (= x {big(s.argument, i)}) {big(s.result, i)} " for i in range(100))
        wide.append(f"(define-fun {s.name} ((x {s.argument})) {s.result} {body}{big(s.result, 0)}{')'*100})")
        assert inspect_frame((s,), (s,), frame([wide[-1]]), LIMITS)[0] == "sat"
    data = frame(wide)
    assert len(data) > 4194304
    refuse("transport", aux, aux, data, LIMITS)
    print(f"wide UF-only frame rejected: {len(data)} bytes", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--controls", action="store_true", help="只检查手算、负例与预算，不编译 Rust")
    mode.add_argument("--check", action="store_true", help="逐字节复核留档的合成帧计数")
    parser.add_argument("--exported", type=Path, help="复用本次标量探针导出，省略时在临时目录重建")
    args = parser.parse_args()
    controls()
    stress()
    if args.controls:
        return
    if args.exported:
        data = exercise(args.exported)
    else:
        with tempfile.TemporaryDirectory(prefix="axiom-uf-pair-") as tmp:
            dest = Path(tmp) / "scalar"
            subprocess.run([sys.executable, "-B", str(SCALAR), "--export", str(dest)],
                           check=True, stdout=sys.stderr)
            data = exercise(dest)
    if args.check:
        assert data == RECORD.read_bytes(), "UF comparison record drift"
        print("6 catalogues, 12 model sizes, 48 projections match")
    else:
        sys.stdout.buffer.write(data)


if __name__ == "__main__":
    main()

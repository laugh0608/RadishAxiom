"""在独立构建目录核对 B02 / B04 原容量标量赋值与世界，不接受真实输入或调用 solver。"""
import argparse
import csv
import json
import os
import re
import runpy
import shutil
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

if not __debug__:
    raise RuntimeError("assertions must be enabled")

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from p3_review_workspace import ROOT, TOOLCHAIN, workspace

MODEL = runpy.run_path(str(ROOT / "scripts/check-p4a-model-world.py"))
canonical = MODEL["canonical"]
raw = MODEL["raw"]


def check_export(candidate_dir, stdout):
    """核对仅含标量自由定义的稀疏合成帧。返回 (world, text_classes)。"""
    ir = json.loads((candidate_dir / "ir.jcs").read_bytes())
    symbols = json.loads((candidate_dir / "symbols.json").read_bytes())
    result = MODEL["decode"](ir, symbols, [], stdout)
    for value, name in zip(result, ("world.json", "text-classes.json")):
        if canonical(value) != (candidate_dir / name).read_bytes():
            raise ValueError(name)
    return result


def compile_probe(tmp):
    env = dict(os.environ, TMPDIR=str(tmp), CARGO_TARGET_DIR=str(tmp / "target"),
               CARGO_PROFILE_DEV_OPT_LEVEL="1", CARGO_PROFILE_DEV_DEBUG_ASSERTIONS="true",
               CARGO_PROFILE_DEV_OVERFLOW_CHECKS="true")
    subprocess.run(["cargo", "+" + TOOLCHAIN, "build", "--locked", "--offline", "-p",
                    "radishaxiom-ir", "--lib"], cwd=tmp, env=env, check=True)
    binary = tmp / "scalar"
    library = tmp / "target/debug/libradishaxiom_ir.rlib"
    subprocess.run(["rustc", "+" + TOOLCHAIN, "--edition=2024", "-Dwarnings",
                    str(Path(__file__).resolve().with_suffix(".rs")), "--extern",
                    f"radishaxiom_ir={library}", "-L", f"dependency={library.parent / 'deps'}",
                    "-o", str(binary)], cwd=tmp, env=env, check=True)
    return binary


def export_origins(tmp):
    cases = defaultdict(list)
    with (tmp / "docs/records/2026-12-21-p3-capacity.tsv").open(encoding="utf-8") as table:
        for row in csv.DictReader(table, delimiter="\t"):
            cases[row["candidate"]].append(row)
    inputs = tmp / "crates/axiom-ir/tests/fixtures/v0.2/migrated"
    expected = {p.stem for p in inputs.glob("ax-b0[24]-*.jcs")}
    assert set(cases) == expected and len(cases) == 6
    assert len({r["obligation"] for rows in cases.values() for r in rows}) == 27
    for name in cases:
        directory = tmp / "probe" / name
        directory.mkdir(parents=True)
        shutil.copyfile(inputs / f"{name}.jcs", directory / "ir.jcs")
    binary = compile_probe(tmp)
    subprocess.run([binary, "export"], cwd=tmp, check=True)
    return binary, cases


def catalogue(directory, rows):
    """按真实 origin 读取 compact 名称。独立重建布局时按 IR 槽序提供原符号。"""
    ir = json.loads((directory / "ir.jcs").read_bytes())
    node_ids = {n["definition"]["port"]: n["id"] for n in ir["nodes"]
                if n["definition"]["kind"] == "input"}
    first, unused = None, set()
    for row in rows:
        target = directory / row["obligation"].split(":")[1]
        query = (target / "query.smt2").read_bytes()
        assert len(query) == int(row["bytes"]) and raw(query) == row["digest"]
        origins = (target / "origins.tsv").read_text().splitlines()
        declared = re.findall(r"^\(declare-const (s\d+) (Int|Text|Bool)\)$", query.decode("ascii"), re.M)
        assert len(declared) == int(row["symbols"]) == len(origins)
        assert declared == [tuple(line.split("\t")[:2]) for line in origins]
        if first is None:
            first = origins
            unused = {s for s, _ in declared}
        assert origins == first
        body = query[query.rindex(b"(declare-const"):].split(b"\n", 1)[1]
        unused.difference_update(re.findall(r"\bs\d+\b", body.decode("ascii")))

    symbols, by_slot = [], {}
    for line in first:
        name, sort, kind, *values = line.split("\t")
        if kind == "text-literal":
            literal, = values
            index = (0, literal)
            origin = {"kind": kind, "value": literal}
        else:
            assert kind == "input"
            port, slot, component = values
            index = (1, node_ids[port], int(slot), -1 if component == "active" else int(component))
            origin = dict(kind=kind, interface=port, slot=slot, component=component)
        assert index not in by_slot
        by_slot[index] = f"(declare-const {name} {sort})\n"
        symbols.append(dict(name=name, sort=sort, origin=origin))
    assert len(symbols) == len({s["name"] for s in symbols})
    ordered = "".join(by_slot[i] for i in sorted(by_slot)).encode()
    expected, _, layout = MODEL["reconstruct"](ir, ordered)
    assert expected == symbols and all(t["capacity"] == "100" for t in layout)
    (directory / "symbols.json").write_bytes(canonical(symbols))
    (directory / "layout.json").write_bytes(canonical(layout))
    return ir, symbols, layout, unused


def assignment(symbols, layout):
    names, values = {}, {}
    tables = {t["interface"]: t for t in layout}
    literals = {s["origin"]["value"]: s["name"] for s in symbols if s["origin"]["kind"] == "text-literal"}
    assert "" in literals and len(literals) in (1, 2)
    for sym in symbols:
        name, origin, sort = sym["name"], sym["origin"], sym["sort"]
        if origin["kind"] == "text-literal":
            values[name] = "@Text_0" if not origin["value"] else "@Text_1"
            continue
        port, slot, part = origin["interface"], int(origin["slot"]), origin["component"]
        active = slot in (2, 97)
        if part == "active":
            field = "active"
            value = str(active).lower()
        else:
            component = tables[port]["components"][int(part)]
            field, = component["path"]
            assert sort == component["sort"] and sort in ("Text", "Int")
            if not active:
                value = "99" if sort == "Int" else "@Text_90"
            elif sort == "Int":
                value = "0" if slot == 2 else "1"
            elif field in ("order_id", "customer_id", "ticket_id"):
                value = "@Text_7" if slot == 2 else "@Text_0"
            elif field == "contact_email":
                value = "@Text_1" if slot == 2 and len(literals) == 2 else "@Text_0"
            else:
                assert field in ("region", "internal_note")
                value = "@Text_8" if slot == 2 else "@Text_0"
        names[port, slot, field] = name
        values[name] = value
    return values, names, literals


def frame(symbols, values, *, skip=None, bad_sort=None, repeat=False):
    lines = []
    for s in symbols:
        name, sort = s["name"], s["sort"]
        if name == skip:
            continue
        if name == bad_sort:
            sort = "Bool"
        lines.append(f"(define-fun {name} () {sort} {values[name]})\n")
    return ("sat\n(\n" + "".join(lines) + (lines[0] if repeat else "") + ")\n").encode()


def prepare(directory, rows):
    ir, symbols, layout, unused = catalogue(directory, rows)
    values, names, literals = assignment(symbols, layout)
    tickets = "ax-b04-" in directory.name
    port, key, note = ("tickets", "ticket_id", "internal_note") if tickets else ("orders", "order_id", "region")
    leaf = names[port, 2, note]
    assert (leaf in unused) == (directory.name != "ax-b02-wrong-region-join")
    active_enum = names["tickets", 2, "category"] if tickets else names["customers", 2, "tier"]
    sparse = frame(symbols, values)
    positive = {
        "sparse": sparse,
        "reverse": frame(reversed(symbols), values),
        "renamed": frame(symbols, {k: "@Text_" + str(int(v[6:]) + 200) if v.startswith("@Text_") else v
                                   for k, v in values.items()}),
        "empty": frame(symbols, {k: "false" if v == "true" else v for k, v in values.items()}),
        "changed": frame(symbols, {**values, leaf: "@Text_0"}),
    }
    for label, stdout in positive.items():
        (directory / f"{label}.stdout").write_bytes(stdout)
        if label in ("reverse", "renamed"):
            check_export(directory, stdout)
            continue
        world, classes = MODEL["decode"](ir, symbols, [], stdout)
        prefix = "" if label == "sparse" else label + "-"
        for value, name in zip((world, classes), ("world.json", "text-classes.json")):
            (directory / (prefix + name)).write_bytes(canonical(value))
        if label == "empty":
            assert not classes and all(not t["rows"] for t in world)
            continue
        for table in world:
            primary = next(t["primary_key"][0] for t in layout if t["interface"] == table["interface"])
            a, b = [{f["name"]: f["value"] for f in r["fields"]} for r in table["rows"]]
            assert a[primary]["value"] == "" and b[primary]["value"].startswith("@axiom-text:")
            if table["interface"] == port:
                assert (b[note]["value"] == "") == (label == "changed")
                if tickets:
                    assert b["contact_email"]["value"] == max(literals)
        # 首个无 literal 类只包含未活动槽，不外部化，但仍占用编号 0。
        assert all(group["text"] != "@axiom-text:0:0" for group in classes)
        if label == "sparse":
            assert [g["text"] for g in classes] == ["@axiom-text:1:0", "@axiom-text:2:0"]
            key_members = {names[port, 2, key]}
            if not tickets:
                key_members.update((names["orders", 2, "customer_id"], names["customers", 2, "customer_id"]))
            notes = {leaf} if tickets else {leaf, names["customers", 2, "region"]}
            expected_classes = [notes, key_members] if tickets else [key_members, notes]
            assert [g["symbols"] for g in classes] == [sorted(group) for group in expected_classes]

    assert len(set(positive.values())) == 5
    assert (directory / "world.json").read_bytes() != (directory / "changed-world.json").read_bytes()
    check_export(directory, sparse)
    inactive = names[port, 0, note]
    negative = {
        "missing-empty": ("missing-free", "missing-free-symbol", frame(symbols, values, skip=literals[""])),
        "missing-active": ("missing-free", "missing-free-symbol", frame(symbols, values, skip=names[port, 2, "active"])),
        "missing-inactive": ("missing-free", "missing-free-symbol", frame(symbols, values, skip=inactive)),
        "wrong-sort": ("name-or-sort", "definition-sort-mismatch", frame(symbols, values, bad_sort=inactive)),
        "duplicate": ("name-or-sort", "duplicate-definition", frame(symbols, values, repeat=True)),
        "bad-enum": ("enum-index", "enum-index", frame(symbols, {**values, active_enum: "99"})),
        "bad-key": ("duplicate-key", "duplicate-key", frame(symbols, {**values, names[port, 2, key]: "@Text_0"})),
        "missing-key": ("missing-free", "missing-free-symbol", frame(symbols, values, skip=names[port, 2, key])),
    }
    if leaf in unused:
        negative["missing-unused"] = ("missing-free", "missing-free-symbol", frame(symbols, values, skip=leaf))
    if len(literals) == 2:
        symbol = literals[max(literals)]
        negative["missing-nonempty"] = ("missing-free", "missing-free-symbol", frame(symbols, values, skip=symbol))
        negative["merge"] = ("literal-conflict", "literal-conflict", frame(symbols, {**values, symbol: "@Text_0"}))
    with (directory / "negative.tsv").open("w", encoding="utf-8") as manifest:
        for label, (reason, rust_reason, stdout) in negative.items():
            try:
                MODEL["decode"](ir, symbols, [], stdout)
            except ValueError as e:
                assert str(e) == reason, (label, e)
            else:
                raise AssertionError(label)
            (directory / f"{label}.stdout").write_bytes(stdout)
            print(label, rust_reason, sep="\t", file=manifest)
    return len(unused), len(sparse), len(negative)


def check_bindings(directory, rows):
    """仅对有真实 P4-A 请求的目标核对请求布局与零参派生符号。"""
    symbols = json.loads((directory / "symbols.json").read_bytes())
    layout = json.loads((directory / "layout.json").read_bytes())
    manifest = []
    for row in rows:
        target = directory / row["obligation"].split(":")[1]
        allowed = directory.name.startswith("ax-b04-") and int(row["bytes"]) <= 1_048_576
        reason = "ProfileMismatch" if directory.name.startswith("ax-b02-") else "StdinBytes"
        manifest.append({"obligation": row["obligation"], "query": row["digest"],
                         "result": "planned" if allowed else reason})
        assert (target / "symbols.jcs").exists() == (target / "layout.jcs").exists() == allowed
        if not allowed:
            continue
        derived = [{"name": n, "sort": s} for n, s in sorted(re.findall(
            r"^\(define-fun (d\d+) \(\) (Bool|Text|Int) ", (target / "query.smt2").read_text(), re.M))]
        assert len(derived) == int(row["definitions"])
        assert (target / "symbols.jcs").read_bytes() == canonical({
            "format": "axiom-p4-query-symbols", "version": "0.1", "query_raw_digest": row["digest"],
            "symbols": symbols, "derived": derived,
        })
        assert (target / "layout.jcs").read_bytes() == canonical({
            "format": "axiom-p4-input-layout", "version": "0.1", "query_raw_digest": row["digest"],
            "ir_artifact": raw((directory / "ir.jcs").read_bytes()), "inputs": layout,
        })
    (directory / "manifest.json").write_bytes(canonical(manifest))
    return sum(r["result"] == "planned" for r in manifest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--export", type=Path, help="导出六案的合成稀疏帧与对照材料。须为尚不存在的新目录")
    out = parser.parse_args().export
    if out is not None and (out.exists() or out.is_symlink() or not out.parent.is_dir()):
        parser.error("--export must name a new directory under an existing parent")
    with workspace() as tmp:
        binary, cases = export_origins(tmp)
        results = {n: prepare(tmp / "probe" / n, rows) for n, rows in cases.items()}
        subprocess.run([binary, "verify"], cwd=tmp, check=True)
        total = Counter()
        for name, (unused, size, negative) in results.items():
            planned = check_bindings(tmp / "probe" / name, cases[name])
            total.update(python_positive=5, python_negative=negative,
                         rust_positive=planned * 5, rust_negative=planned * negative)
            print(f"{name} unused={unused} sparse_bytes={size} negative={negative} requests={planned}",
                  file=sys.stderr)
        assert dict(total) == dict(python_positive=30, python_negative=57,
                                   rust_positive=60, rust_negative=126), total
        print(dict(total), file=sys.stderr)
        if out is not None:
            out.mkdir()
            for name in cases:
                dest = out / name
                dest.mkdir()
                for filename in ("ir.jcs", "manifest.json", "symbols.json", "layout.json",
                                 "sparse.stdout", "world.json", "text-classes.json"):
                    shutil.copyfile(tmp / "probe" / name / filename, dest / filename)


if __name__ == "__main__":
    main()

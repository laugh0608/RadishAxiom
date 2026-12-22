#!/usr/bin/env python3
"""从临时工作目录运行已构建的 offline_review，核对冻结义务及合成修正。"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

if not __debug__:
    raise RuntimeError("assertions must be enabled")

ROOT = Path(__file__).resolve().parents[1]
CRATE = ROOT / "crates/axiom-ir"
IR = CRATE / "tests/fixtures/v0.2/migrated"
SETS = ROOT / "contracts/ir-derived-obligations-v0.2/sets"
WORLDS = CRATE / "examples/offline_review"
FULL = WORLDS / "orders.world.jcs"
ONLY_B = WORLDS / "orders-b.world.jcs"
CORRECT = IR / "ax-b01-correct.jcs"
ADD = IR / "ax-b01-wrong-add.jcs"
DROP = IR / "ax-b01-wrong-drop-zero.jcs"
MARKER = "synthetic-hidden-detail"


def digest(path):
    return "sha256:" + sha256(path.read_bytes()).hexdigest()


def write_json(path, value):
    path.write_bytes(json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode())
    return path


def location(doc, subject):
    """从冻结 P2 的主体反查规范 IR 中的实际位置，不依赖工具的行号或文件名。"""
    kind = subject["kind"]
    if kind in ("node", "node-path", "contract", "contract-path"):
        group = "contracts" if kind.startswith("contract") else "nodes"
        index, = (i for i, item in enumerate(doc[group]) if item["id"] == subject["id"])
        suffix = "".join("/" + part for part in subject.get("path", []))
        return f"/{group}/{index}/definition{suffix} " + subject["id"]
    if kind == "field":
        i, = (i for i, output in enumerate(doc["outputs"]) if output["name"] == subject["interface"])
        node, = (n["definition"] for n in doc["nodes"] if n["id"] == doc["outputs"][i]["node"])
        table, = (t["definition"] for t in doc["table_types"] if t["id"] == node["table_type"])
        j, = (j for j, r in enumerate(doc["record_types"]) if r["id"] == table["record_type"])
        fields = doc["record_types"][j]["definition"]["fields"]
        k, = (k for k, field in enumerate(fields) if field["name"] == subject["name"])
        return f"/outputs/{i} /record_types/{j}/definition/fields/{k}"
    return {"document": "文档根", "program": "程序 /effects"}[kind]


def inventory(run, tmp):
    cases = sorted(SETS.glob("ax-b0*.jcs"))
    counts = [13, 13, 13, 8, 8, 8, 14, 17, 17, 10, 13, 10]
    for frozen, count in zip(cases, counts, strict=True):
        ir = IR / frozen.name
        doc, manifest = json.loads(ir.read_bytes()), json.loads(frozen.read_bytes())
        report = run("inspect", ir)
        assert digest(ir) == manifest["ir_artifact"]
        assert report.splitlines()[:4] == [
            "IR 文档 ID  " + manifest["ir_document_digest"],
            "IR 原件摘要  " + digest(ir),
            "P2 原件摘要  " + digest(frozen),
            f"义务数量  {count}",
        ], frozen.name
        assert "清单不包含验证结果" in report
        lines = [line for line in report.splitlines() if re.match(r"^\d+\. ", line)]
        assert len(lines) == count == len(manifest["obligations"]), frozen.name
        for i, (line, target) in enumerate(zip(lines, manifest["obligations"], strict=True), 1):
            definition = target["definition"]
            assert line.split()[:3] == [f"{i}.", definition["kind"], target["id"]], line
            assert line.endswith(location(doc, definition["subject"])), line
            focused = run("inspect", ir, "--target", target["id"])
            assert focused.splitlines()[:4] == report.splitlines()[:4]
            assert [s for s in focused.splitlines() if re.match(r"^\d+\. ", s)] == [line]
            assert f'义务定位 · {definition["kind"]} {target["id"]}' in focused
            if ir.stem.startswith("ax-b04-"):
                assert not any(token in focused for token in (
                    "tickets", "export", "contact_email", "internal_note", "@example.test",
                    "ticket_id", "priority", "category", "/expression", "/predicate",
                ))
                if definition["kind"] == "noninterference":
                    assert "需要两个世界" in focused and "仅列结构位置" in focused
                    assert "/contracts/0/definition  noninterference" in focused
                    assert "/contracts/1/" not in focused
        renamed = tmp / "another-name"
        renamed.write_bytes(ir.read_bytes())
        assert report == run("inspect", renamed), frozen.name


def binding_contexts(run, tmp):
    def guarantee(path):
        entries = json.loads((SETS / path.name).read_bytes())["obligations"]
        item, = (o for o in entries if o["definition"]["kind"] == "contract-guarantee")
        return item["id"]

    order = guarantee(DROP)
    context = run("inspect", DROP, "--target", order)
    renamed = tmp / "same.ir"
    renamed.write_bytes(DROP.read_bytes())
    assert context == run("inspect", renamed, "--target", order)
    assert "then/none  literal_bool false" in context and "else/none  literal_bool true" in context
    assert "/nodes/2/definition/predicate/values/1  not" in context
    for wrong in (order[:15], guarantee(CORRECT), json.loads(DROP.read_bytes())["contracts"][1]["id"], MARKER):
        run("inspect", DROP, "--target", wrong, error="完整义务 ID")
    run("inspect", DROP, "--target", error="用法")

    join = IR / "ax-b02-wrong-region-join.jcs"
    report = run("inspect", join, "--target", guarantee(join))
    for line in (
        "/some/subject/keys/0/record  bound 1 ← /contracts/1/definition/expression/table",
        "/some/some/left/record  bound 0 ← /contracts/1/definition/expression/body/some/subject",
        "/some/some/right/record  bound 1 ← /contracts/1/definition/expression/body/subject",
        '/nodes/2/definition/pairs/0  left."region" = right."region"',
        "/nodes/2/definition/fields/0/expression/record  bound 0 ← /nodes/0",
        "/nodes/2/definition/fields/1/expression/record  bound 1 ← /nodes/1",
    ):
        assert line in report, line

    group = IR / "ax-b03-wrong-unit-sum.jcs"
    report = run("inspect", group, "--target", guarantee(group))
    for line in (
        "/some/values/0/right  count_where [0..=100]",
        "/some/values/1/right  sum_where [0..=100000]",
        "/predicate/right/record  bound 2 ← /contracts/0/definition/expression/table",
        "/value/record  bound 0 ← /contracts/0/definition/expression/body/some/values/1/right/table",
        '/nodes/2/definition/fields/2/expression  literal_int [0..=1000] "1"',
        '/nodes/0/definition/aggregates/1  "total_units" ← sum "units" [0..=100000]',
        "/record_types/0/definition/fields/2/type",
    ):
        assert line in report, line


def orders(run, tmp):
    for path in (ADD, DROP, CORRECT):
        assert (tmp / f"{path.stem}.world.jcs").read_bytes() == FULL.read_bytes()
    table, = json.loads(FULL.read_bytes())
    # 固定手算前提。缺行恢复时，a 对应的金额为 10 − 10。
    for row, expected in zip(table["rows"], [
        ("a", "settled", "10", "10"), ("b", "settled", "20", "5"), ("c", "pending", "8", "0")
    ], strict=True):
        fields = {f["name"]: f["value"] for f in row["fields"]}
        assert (fields["order_id"]["value"], fields["state"]["member"],
                fields["subtotal_cents"]["value"], fields["discount_cents"]["value"]) == expected
    b = table["rows"][1]
    selected = write_json(tmp / "only-b", [dict(table, rows=[b])])
    assert selected.read_bytes() == ONLY_B.read_bytes()
    for before, world, phrase in (
        (ADD, FULL, '"order_id" = "a" 的 "net_cents" 从 20 恢复为 0'),
        (ADD, ONLY_B, '"order_id" = "b" 的 "net_cents" 从 25 恢复为 15'),
        (DROP, FULL, '"order_id" = "a" 的行已恢复，且输出值符合原减法等式，"net_cents" 为 0。'),
        (DROP, ONLY_B, "原本未触发"),
    ):
        report = run("compare", before, CORRECT, world)
        assert report == run("compare", before, CORRECT, world)
        for path in (before, CORRECT, world, SETS / before.name, SETS / CORRECT.name, WORLDS / "main.rs"):
            assert digest(path) in report, path
        triggered = before == ADD or world == FULL
        assert phrase in report and ("实现修正" in report) == triggered
        assert ("归因未确定" in report) != triggered
        assert "漏标未确定" in report and "未执行求解器" in report
        assert "前提未变" in report and "保证未变" in report and "仅限本次输入" in report
        assert "节点或输出绑定有变化" in report and "未取得实际后端结果" in report
        assert report.count("9 项缺少实际后端结果") == 2
        assert report.count("独立规则或证书验证 0/12") == 2
        if before == DROP and world == FULL:
            assert "路径 expression/body/then/none" in report
            entries = json.loads((SETS / DROP.name).read_bytes())["obligations"]
            for item in entries:
                kind = item["definition"]["kind"]
                if kind in ("row-coverage", "contract-guarantee"):
                    outcome = "未违反" if kind == "row-coverage" else "违反"
                    assert f'{item["id"]} {kind}  本次输入{outcome}目标' in report
    duplicate = write_json(tmp / "duplicate", [dict(table, rows=[b, b])])
    report = run("compare", ADD, CORRECT, duplicate)
    assert "主键重复" in report and "实现修正" not in report
    overflow = tmp / "overflow"
    overflow.write_bytes(FULL.read_bytes().replace(b'"value":"20"', b'"value":"100000"'))
    report = run("compare", DROP, ADD, overflow)
    assert "归因未确定" in report and "实现修正" not in report
    assert "program-fault" in report and "候选仍有" in report


def contracts_and_privacy(run, tmp, ir):
    baseline = tmp / "stock-baseline.ir.jcs"
    world = tmp / "stock-baseline.world.jcs"
    for variant, phrase in (("narrow", "前提收窄"), ("weak", "保证削弱")):
        report = run("compare", baseline, tmp / f"stock-{variant}.ir.jcs", world)
        assert phrase in report and "实现修正" not in report
        assert ("输入未通过前置条件检查" in report) == (variant == "narrow")

    # 独立要求与实际标签分别检查。漏标时应在尝试读取世界文件前停止。
    require = ("compare", "--require-sensitive", "items", "stock")
    sensitive = tmp / "stock-sensitive.ir.jcs"
    hidden = tmp / "stock-sensitive.world.jcs"
    for left, right in ((baseline, sensitive), (sensitive, baseline)):
        run(*require, left, right, tmp / "absent", error="敏感字段漏标")
    assert "仅列结构差异" in run(*require, sensitive, sensitive, hidden)
    run("compare", "--require-sensitive", "items", MARKER, baseline, baseline, tmp / "absent", error="字段")
    run("compare", *(require[1:] * 33), sensitive, sensitive, hidden, error="外部字段要求超限")

    # 增加未使用的敏感声明，不改输入类型。无论哪一侧含非公开字段，都应保护两侧。
    doc = json.loads(CORRECT.read_bytes())
    extra = ir["identified"]("record-type", {"fields": [ir["field"](MARKER, ir["TEXT"], "sensitive")]})
    doc["record_types"].append(extra)
    restricted = write_json(tmp / "restricted", ir["ordered_document"](doc))
    masked = tmp / "masked"
    masked.write_bytes(ONLY_B.read_bytes().replace(b'"value":"b"', f'"value":"{MARKER}"'.encode()))
    assert MARKER.encode() in masked.read_bytes()
    restricted_list = run("inspect", restricted)
    target, = (s.split()[2] for s in restricted_list.splitlines() if " contract-guarantee " in s)
    protected = run("inspect", restricted, "--target", target)
    assert "仅列结构位置" in protected and "orders" not in protected and "int_sub" not in protected
    for left, right in ((ADD, restricted), (restricted, ADD)):
        report = run("compare", left, right, masked)
        assert "仅列结构差异" in report and "order_id" not in report and "实现修正" not in report
    masked.write_bytes(masked.read_bytes()[:-1])
    message = run("compare", ADD, restricted, masked, error="P4-B")
    first = json.loads((SETS / ADD.name).read_bytes())["obligations"][0]
    assert first["id"] in message and f"offset: {masked.stat().st_size}" in message


def rejections(run, tmp, ir):
    bad = tmp / "invalid"
    run("inspect", bad, error="文件")
    run("compare", ADD, CORRECT, tmp, error="文件")
    bad.write_bytes(CORRECT.read_bytes() + b"\n")
    run("inspect", bad, error="非规范")
    assert bad.read_bytes() == CORRECT.read_bytes() + b"\n"
    doc = json.loads(CORRECT.read_bytes())
    doc["nodes"][0]["definition"][MARKER + "/detail"] = MARKER
    assert "/nodes/0/definition" in run("inspect", write_json(bad, doc), error="P1")
    bad.write_bytes(CORRECT.read_bytes().replace(b'"label":"public"', b'"label":"bad"', 1))
    run("compare", CORRECT, bad, FULL, error="P1")
    bad.write_bytes(CORRECT.read_bytes().ljust(1_048_576))
    run("inspect", bad, error="非规范")
    bad.write_bytes(b"x" * (1_048_576 + 1))
    run("inspect", bad, error="超限")
    run("compare", ADD, CORRECT, bad, error="超限")
    bad.write_bytes(b"[" * 129 + b"]" * 129)
    assert "Nesting" in run("inspect", bad, error="P1")
    # 文件在限额内。长键耗尽重放预算，DEL 键的转义展开则在报告构造时超限。
    bad.write_bytes(ONLY_B.read_bytes().replace(b'"value":"b"', b'"value":"' + b'x' * 550_000 + b'"'))
    assert "ValueCells" in run("compare", ADD, CORRECT, bad, error="P4-B 预算超限")
    bad.write_bytes(ONLY_B.read_bytes().replace(b'"value":"b"', b'"value":"' + b'\x7f' * 120_000 + b'"'))
    run("compare", ADD, CORRECT, bad, error="报告预算超限")
    for path, feature in ((IR / "ax-b02-correct.jcs", "lookup_join"),
                          (IR / "ax-b03-correct.jcs", "group"),
                          (tmp / "unsupported.ir.jcs", "exists_rows")):
        assert feature in run("compare", CORRECT, path, FULL, error="不支持")
    # B04 前几项可能先重放单世界目标，使用对应的合法工单输入到达双世界拒绝。
    pairs = tmp / "pairs"
    subprocess.run([sys.executable, "-B", ROOT / "scripts/generate-p4b-noninterference-vectors.py", pairs],
                   check=True, timeout=60)
    for path in sorted(IR.glob("ax-b04-*.jcs")):
        world = pairs / f"{path.stem}-base-boundary.left.world.jcs"
        error = run("compare", path, path, world, error="不支持")
        ni, = (o for o in json.loads((SETS / path.name).read_bytes())["obligations"]
               if o["definition"]["kind"] == "noninterference")
        assert "Noninterference" in error and ni["id"] in error, error

    # AX-B01 原有 13 项。每个额外 filter 产生三项，最后一条常量保证再产生一项。
    doc = json.loads(CORRECT.read_bytes())
    node, = (n for n in doc["nodes"] if n["definition"]["kind"] == "filter")
    for _ in range(81):
        node = ir["identified"]("node", dict(node["definition"], source=node["id"]))
        doc["nodes"].append(node)
    output, = doc["outputs"]
    original, = (n for n in doc["nodes"] if n["id"] == output["node"])
    original.update(ir["identified"]("node", dict(original["definition"], source=node["id"])))
    output["node"] = original["id"]
    assert "义务数量  256" in run("inspect", write_json(bad, ir["ordered_document"](doc)))
    guarantee = {"kind": "formula", "role": "guarantee", "expression": ir["NO"]}
    doc["contracts"].append(ir["identified"]("contract", guarantee))
    run("inspect", write_json(bad, ir["ordered_document"](doc)), error="P2")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    exe = parser.parse_args().binary.resolve(strict=True)
    with TemporaryDirectory(prefix="axiom-offline-review-") as directory:
        tmp = Path(directory)
        work = tmp / "empty"
        work.mkdir()
        subprocess.run([sys.executable, "-B", ROOT / "scripts/generate-p4b-hand-vectors.py", tmp],
                       check=True, timeout=60)

        def run(*args, error=None):
            proc = subprocess.run([exe, *args], capture_output=True, cwd=work, timeout=15,
                                  encoding="utf-8", stdin=subprocess.DEVNULL)
            assert MARKER not in proc.stdout + proc.stderr
            assert "panicked" not in proc.stderr
            if error is not None:
                assert proc.returncode > 0 and not proc.stdout and error in proc.stderr, (error, proc.stderr)
                return proc.stderr
            assert proc.returncode == 0 and not proc.stderr and proc.stdout, proc.stderr
            return proc.stdout

        usage = run("--help")
        assert all(s in usage for s in ("VerificationV0_2", "MapFilterV0_1", digest(WORLDS / "main.rs")))
        run("compare", ADD, CORRECT, error="用法")
        inventory(run, tmp)
        binding_contexts(run, tmp)
        orders(run, tmp)
        ir = runpy.run_path(str(ROOT / "scripts/generate-ir-v02-vectors.py"))
        contracts_and_privacy(run, tmp, ir)
        rejections(run, tmp, ir)
        assert not list(work.iterdir())
    print("offline_review OK · 十二个候选、144 项义务定位、绑定与来源、订单修正、契约变化、字段保护和拒绝路径")


if __name__ == "__main__":
    main()

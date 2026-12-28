#!/usr/bin/env python3
"""从临时工作目录运行已构建的 offline_review，核对冻结义务、订单批次、库存契约和具体目标重放。"""
import argparse
import csv
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

import offline_review_original as original

if not __debug__:
    raise RuntimeError("assertions must be enabled")

ROOT = Path(__file__).resolve().parents[1]
CRATE = ROOT / "crates/axiom-ir"
IR = CRATE / "tests/fixtures/v0.2/migrated"
SETS = ROOT / "contracts/ir-derived-obligations/v0.2/sets"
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


def target_id(path, kind):
    entries = json.loads((SETS / path.name).read_bytes())["obligations"]
    item, = (o for o in entries if o["definition"]["kind"] == kind)
    return item["id"]


def guarantee(path):
    return target_id(path, "contract-guarantee")


def binding_contexts(run, tmp):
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


def order_batch(run, tmp):
    # 刻意打乱文件名顺序，按参数位置在进程外对照冻结 P2 和查询摘要。
    paths = (DROP, CORRECT, ADD)
    renamed = tmp / "renamed-order"
    renamed.write_bytes(DROP.read_bytes())
    impostor = tmp / CORRECT.name
    impostor.write_bytes((tmp / "stock-baseline.ir.jcs").read_bytes())
    for other in (impostor, *(IR / f"ax-b0{n}-correct.jcs" for n in (2, 3, 4))):
        run("batch", FULL, other, error="不支持")
    run("batch", FULL, DROP, renamed, error="重复")
    run("batch", FULL, error="用法")
    run("batch", FULL, *paths, renamed, error="用法")
    run("batch", FULL, CORRECT, DROP, "--manifest", error="用法")
    run("batch", "--require-sensitive", "orders", "order_id", tmp / "missing", CORRECT, error="敏感字段漏标")

    def export(name, *args):
        text = run("batch", *args)
        value = json.loads(text)
        # 直接保存 stdout，要求连尾换行都没有，不能由测试修正导出的清单。
        assert text == json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
        assert value["version"] == "0.1"
        saved = tmp / name
        saved.write_bytes(text.encode())
        return saved, value

    with (ROOT / "docs/query/compact-query-production-validation/ax-measurements.tsv").open() as source:
        rows = list(csv.DictReader(source, delimiter="\t"))
    assert len(rows) == 27
    summary, batch = export("summary", FULL, *paths, "--summary")
    assert batch["format"] == "axiom-offline-verification-batch-summary" and batch["backend_result"] == "missing"
    assert batch["candidate_count"] == "3"
    for field, count in (("obligations", 39), ("structural_artifacts", 12), ("solver_requests", 27),
                         ("missing_backend_results", 27), ("local_observations", 27),
                         ("local_target_not_violated", 25), ("local_target_violated", 2),
                         ("local_input_rejected", 0), ("local_pre_rejected", 0)):
        assert batch["total_" + field] == str(count)
    manifests = []
    for path, entry in zip(paths, batch["candidates"], strict=True):
        saved, manifest = export(path.stem + ".manifest", FULL, renamed if path == DROP else path, "--manifest")
        manifests.append(saved)
        frozen = SETS / path.name
        p2 = json.loads(frozen.read_bytes())
        assert manifest["format"] == "axiom-offline-verification-batch"
        assert entry["manifest_artifact"] == digest(saved) and entry["backend_result"] == "missing"
        assert entry["local_target_violated_count"] == ("0" if path == CORRECT else "1")
        assert entry["local_target_not_violated_count"] == ("9" if path == CORRECT else "8")
        assert entry["solver_request_count"] == entry["missing_backend_result_count"] == "9"
        for key, expected in (("document_id", p2["ir_document_digest"]), ("ir_artifact", digest(path)),
                              ("obligation_set_artifact", digest(frozen)), ("world_artifact", digest(FULL)),
                              ("generator", digest(WORLDS / "main.rs")),
                              ("query_profile", "axiom-p3-map-filter-query-v0.5"),
                              ("solver_profile", "axiom-p4-cvc5-1.3.4-query0.3-model-v0.1")):
            assert manifest[key] == entry[key] == expected, (path, key)
        # 按冻结 P2 逐项匹配，不能只比查询正文或统计总数。
        queries = []
        for item, target in zip(manifest["artifacts"], p2["obligations"], strict=True):
            definition = target["definition"]
            encoded = json.dumps(definition, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
            assert item["definition_artifact"] == "sha256:" + sha256(encoded).hexdigest()
            assert item["obligation"] == target["id"] and item["kind"] == definition["kind"]
            assert item["expectation"] == definition["expectation"]
            assert item["world_artifact"] == entry["world_artifact"] and item["backend_result"] == "missing"
            dynamic_artifacts = (item["request_artifact"], item["query_artifact"], item["local_observation_artifact"])
            if item["kind"] in ("ir-structure", "effect-empty", "field-origin"):
                assert re.fullmatch(r"sha256:[0-9a-f]{64}", item["structure_artifact"])
                assert dynamic_artifacts == ("", "", "")
                if item["kind"] == "ir-structure":
                    assert item["structure_artifact"] == entry["ir_artifact"]
            else:
                assert item["structure_artifact"] == ""
                assert all(re.fullmatch(r"sha256:[0-9a-f]{64}", value) for value in dynamic_artifacts)
                queries.append((item["obligation"], item["kind"], item["query_artifact"]))
        assert len(queries) == 9
        assert queries == [(r["target"], r["kind"], r["query_raw"]) for r in rows if r["candidate"] == path.stem]

    check = run("batch", FULL, *paths, "--check", summary, *manifests)
    assert "清单和汇总逐字节复核一致" in check and "backend_result=missing" in check
    assert digest(summary) in check and all(digest(path) in check for path in manifests)
    assert "39 项义务，12 项结构材料，27 份请求，仍缺 27 项实际后端结果" in check
    assert "未违反 25，违反 2，输入拒绝 0，前提拒绝 0" in check
    assert [line.split() for line in check.splitlines() if "target-violated" in line] == [
        ["target-violated", "contract-guarantee", guarantee(path)] for path in (DROP, ADD)
    ]
    run("batch", FULL, *paths, "--check", summary, *manifests[:-1], error="用法")
    # 每份清单仍与其候选相配，只有汇总的顺序不对。
    run("batch", FULL, *reversed(paths), "--check", summary, *reversed(manifests), error="汇总不匹配")
    single, _ = export("single", FULL, DROP, "--summary")
    report = run("batch", FULL, DROP)
    assert digest(single) in report and digest(manifests[0]) in report
    assert "backend_result=missing" in report and "未执行求解器" in report
    run("batch", ONLY_B, DROP, "--check", single, manifests[0], error="清单不匹配")
    run("batch", FULL, DROP, "--check", single, manifests[1], error="清单不匹配")
    altered = tmp / "changed-batch"
    altered.write_bytes(manifests[0].read_bytes().replace(b'"missing"', f'"{MARKER}"'.encode(), 1))
    assert MARKER.encode() in altered.read_bytes()
    run("batch", FULL, DROP, "--check", single, altered, error="清单不匹配")
    altered.write_bytes(single.read_bytes() + b"\n")
    run("batch", FULL, DROP, "--check", altered, manifests[0], error="汇总不匹配")
    assert altered.read_bytes() == single.read_bytes() + b"\n"
    marked = tmp / "batch-hidden"
    marked.write_bytes(FULL.read_bytes().replace(b'"value":"c"', f'"value":"{MARKER}"'.encode(), 1))
    assert MARKER.encode() in marked.read_bytes()
    assert "本次输入未违反的目标  9 项" in run("batch", marked, CORRECT)
    for kind, source, change in (("input", b'"value":"b"', b'"value":"a"'),
                                 ("pre", b'"value":"5"', b'"value":"25"')):
        world = tmp / (kind + "-rejected")
        world.write_bytes(FULL.read_bytes().replace(source, change, 1))
        _, rejected = export(kind + "-summary", world, CORRECT, "--summary")
        assert rejected["total_local_" + kind + "_rejected"] == rejected["total_missing_backend_results"] == "9"
        assert rejected["total_local_target_not_violated"] == rejected["total_local_target_violated"] == "0"


def report_json(report, label):
    prefix = label + "  "
    value, = (line.removeprefix(prefix) for line in report.splitlines() if line.startswith(prefix))
    return json.loads(value)


def replay_vectors(run, tmp, family, profile, candidates, scenarios):
    """用冻结 P2 选择全部动态目标。独立生成器只为测试提供输入和期望。"""
    directory = tmp / family
    subprocess.run([sys.executable, "-B", ROOT / f"scripts/generate-p4b-{family}-vectors.py", directory],
                   check=True, timeout=60)
    for name in candidates:
        path = IR / f"{name}.jcs"
        frozen = SETS / path.name
        targets = [item["id"] for item in json.loads(frozen.read_bytes())["obligations"]
                   if item["definition"]["kind"] not in ("effect-empty", "ir-structure", "field-origin")]
        assert targets
        identities = (profile, digest(path), digest(frozen))
        for scenario in scenarios:
            case = f"{name}-{scenario}"
            world = directory / f"{case}.world.jcs"
            original = world.read_bytes()
            expected = json.loads((directory / f"{case}.expected.jcs").read_bytes())
            assert expected["name"] == case and expected["targets"] == targets, case
            assert (directory / f"{case}.ir.jcs").read_bytes() == path.read_bytes(), case
            for target, result in zip(targets, expected["results"], strict=True):
                report = run("replay", path, world, "--profile", profile, "--target", target)
                assert report_json(report, "原始观察") == result, (case, target)
                assert all(s in report for s in (*identities, target, "原始输入摘要  " + digest(world))), case
                assert "缩减输入  " not in report
            assert world.read_bytes() == original, case
    return directory


def join_projection_checks(run, tmp, profile):
    """只在独立解释器求投影时读双行上下文。普通成功观察不携带它。"""
    from p4b_replay_semantics import FAULT, Trace, observe, world_bytes

    class Projection(Trace):
        def expr(self, e, env, anchor, path):
            if len(path) == 3 and path[0] == "fields" and path[2] == "expression":
                left, right = self.context
                node = self.nodes[anchor]
                assert (left["node"], right["node"]) == (node["left"], node["right"])
                assert left["key"][0]["value"] == "O1"
                assert right["key"][0]["value"] == self.expected
                self.visits += 1
            return super().expr(e, env, anchor, path)

    def active(**row):
        return {"active": True, "row": row}

    for i, (first, second, tier, region) in enumerate([
        ("south", "south", 1, None), ("north", "north", 1, None),
        ("north", "south", 1, "C1"), ("south", "north", 1, "C2"), ("south", "north", 0, "C2"),
    ]):
        inputs = {"orders": [active(customer_id="C1", order_id="O1", region="north")],
                  "customers": [active(customer_id="C1", region=first, tier=0),
                                active(customer_id="C2", region=second, tier=tier)]}
        world = tmp / f"projection-{i}.world.jcs"
        for name, right in [("correct", "C1"), ("wrong-region-join", region), ("wrong-constant-tier", "C1")]:
            path = IR / f"ax-b02-{name}.jcs"
            doc = json.loads(path.read_bytes())
            raw = world_bytes(doc, inputs)
            if not world.exists():
                world.write_bytes(raw)
            assert world.read_bytes() == raw
            trace = Projection(doc, inputs)
            trace.visits, trace.expected = 0, right
            output = trace.node(doc["outputs"][0]["node"])
            assert trace.visits == (0 if right is None else 2)
            assert not trace.context and (output is FAULT) == (right is None)
            if right is not None:
                value = 1 if name == "wrong-constant-tier" else tier if right == "C2" else 0
                assert output == [{"order_id": "O1", "tier": value}]
            items = json.loads((SETS / path.name).read_bytes())["obligations"]
            dynamic = {"totality", "row-coverage", "key-cardinality", "contract-guarantee"}
            targets = [item for item in items if item["definition"]["kind"] in dynamic]
            assert len(targets) == 4 and {item["definition"]["kind"] for item in targets} == dynamic
            for item in targets:
                definition = item["definition"]
                report = run("replay", path, world, "--profile", profile, "--target", item["id"])
                assert report_json(report, "原始观察") == observe(doc, inputs, definition)
                assert all(s in report for s in (digest(path), digest(SETS / path.name), digest(world), item["id"]))
            assert world.read_bytes() == raw


def join_replay(run, tmp, ir):
    profile = "axiom-p4-map-filter-join-replay-v0.2"
    join_projection_checks(run, tmp, profile)
    cases = replay_vectors(
        run, tmp, "join", profile,
        ("ax-b02-correct", "ax-b02-wrong-region-join", "ax-b02-wrong-constant-tier"),
        ("base", "only-o2", "zero-match", "wrong-unique-match", "invalid", "empty-orders", "empty-both"),
    )
    region = IR / "ax-b02-wrong-region-join.jcs"
    constant = IR / "ax-b02-wrong-constant-tier.jcs"
    base = cases / f"{region.stem}-base.world.jcs"
    unique = cases / f"{region.stem}-wrong-unique-match.world.jcs"
    assert base.read_bytes() == (cases / f"{constant.stem}-base.world.jcs").read_bytes()
    options = ("--profile", profile, "--target")
    region_id = guarantee(region)
    # 同一个错误连接，按地区查到两个客户时，并没有得到可用于检查覆盖的表。
    failure = run("replay", region, base, *options, region_id, "--reduce")
    witness = report_json(failure, "原始观察")["witness"]
    assert witness["reason"] == "program-fault" and "缩减不适用" in failure
    assert witness["cause"]["kind"] == "join-match" and witness["cause"]["matches"] == "2"
    assert "匹配了 2 行" in failure
    zero = cases / f"{region.stem}-zero-match.world.jcs"
    assert "匹配了 0 行" in run("replay", region, zero, *options, target_id(region, "totality"))
    for world, ready in ((base, False), (unique, True)):
        report = run("replay", region, world, *options, target_id(region, "row-coverage"))
        assert report_json(report, "原始观察")["observation"]["ready"] is ready
        assert ("关系检查不适用" in report) == (not ready)

    # 唯一错连需同时保留 C1、C2 和 O1。等级常量的四行输入则能经两轮删行保留 C1 与 O1。
    for path, world in ((region, unique), (constant, base)):
        target = guarantee(path)
        original = world.read_bytes()
        args = ("replay", path, world, *options, target, "--reduce")
        report = run(*args)
        assert run(*args) == report and world.read_bytes() == original
        assert report_json(report, "原始观察")["witness"]["reason"] == "false"
        for detail in ('"order_id" = "O1"', '"customer_id" = "C1"', "应为 CustomerTier::gold，实际为 CustomerTier::silver"):
            assert detail in report, detail
        if path == region:
            assert "无可删行" in report and "缩减输入  " not in report
            continue
        tables = json.loads(original)
        assert [len(t["rows"]) for t in tables] == [2, 2]
        reduced = report_json(report, "缩减输入")
        assert reduced == [dict(t, rows=t["rows"][:1]) for t in tables]
        assert "同一目标复核一致" in report
        assert report.count("缩减第 ") == 2 and "删行尝试 9 次" in report
        saved = write_json(tmp / "reduced", reduced)
        assert "缩减输入摘要  " + digest(saved) in report
        rerun = run("replay", path, saved, *options, target, "--reduce")
        assert report_json(rerun, "原始观察") == report_json(report, "缩减观察")
        assert "无可删行" in rerun and "CustomerTier::gold" in rerun and "CustomerTier::silver" in rerun

    run("replay", region, base, "--target", region_id, error="用法")
    run("replay", region, base, *options, region_id, "--reduce", "--reduce", error="用法")
    run("replay", region, base, *options, region_id, "--target", region_id, error="用法")
    for wrong in (region_id[:15], guarantee(constant), MARKER):
        run("replay", region, tmp / "absent", *options, wrong, error="完整义务 ID")
    for wrong in ("axiom-p4-map-filter-replay-v0.1", "auto"):
        run("replay", region, base, "--profile", wrong, "--target", region_id, error="不支持")
    run("replay", region, base, *options, target_id(region, "effect-empty"), error="不支持")
    oversized = tmp / "oversized-world"
    oversized.write_bytes(b"x" * (1_048_576 + 1))
    run("replay", region, oversized, *options, region_id, "--reduce", error="超限")
    other = tmp / "world-without-expected"
    other.write_bytes(unique.read_bytes())
    moved = tmp / "candidate-without-name"
    moved.write_bytes(region.read_bytes())
    assert run("replay", moved, other, *options, region_id) == run("replay", region, unique, *options, region_id)
    other.write_bytes(unique.read_bytes() + b"\n")
    error = run("replay", moved, other, *options, region_id, error="P4-B 解析失败")
    assert "WorldFormat" in error and "trailing bytes" in error and region_id in error
    other.write_bytes(unique.read_bytes().replace(b'"O1"', b'"\\u004f1"'))
    run("replay", moved, other, *options, region_id, error="非规范输入世界")
    # 公开键中的分隔符不能拆开单行报告，规范化后仍须恢复原键和世界摘要。
    key = "O1\u2028\u202e\x7f"
    other.write_bytes(base.read_bytes().replace(b'"O1"', f'"{key}"'.encode()))
    control = run("replay", constant, other, *options, guarantee(constant), "--reduce")
    assert not any(char in control for char in key[2:])
    restored = write_json(tmp / "restored", report_json(control, "缩减输入"))
    assert key.encode() in restored.read_bytes() and "缩减输入摘要  " + digest(restored) in control
    require = ("replay", "--require-sensitive", "orders", "region")
    run(*require, region, tmp / "absent", *options, region_id, error="敏感字段漏标")
    sensitive = cases / "ax-b02-sensitive-wrong-tier.ir.jcs"
    hidden = cases / "ax-b02-sensitive-wrong-tier.world.jcs"
    hidden.write_bytes(hidden.read_bytes().replace(b'"north"', f'"{MARKER}"'.encode()))
    assert MARKER.encode() in hidden.read_bytes()
    target, = (line.split()[2] for line in run("inspect", sensitive).splitlines() if " contract-guarantee " in line)
    masked = run(*require, sensitive, hidden, *options, target, "--reduce")
    assert "非公开" in masked and "缩减不适用" in masked
    assert not any(s in masked for s in ("原始观察  ", "缩减输入  ", "CustomerTier", "gold", "silver"))
    # 仅改连接键并重算节点身份。非公开字段隐藏行值，但不能丢失 ready=false。
    doc = json.loads(sensitive.read_bytes())
    join, = (node for node in doc["nodes"] if node["definition"]["kind"] == "lookup_join")
    join["definition"]["pairs"] = [{"left": "region", "right": "region"}]
    join.update(ir["identified"]("node", join["definition"]))
    doc["outputs"][0]["node"] = join["id"]
    multi = write_json(tmp / "private-join", ir["ordered_document"](doc))
    coverage, = (line.split()[2] for line in run("inspect", multi).splitlines() if " row-coverage " in line)
    masked = run(*require, multi, hidden, *options, coverage)
    assert "关系检查不适用" in masked and "非公开" in masked
    assert not any(s in masked for s in ("原始观察  ", "匹配了 2 行", "C1", "C2", "O1"))
    hidden.write_bytes(hidden.read_bytes()[:-1])
    run(*require, sensitive, hidden, *options, target, "--reduce", error="P4-B")


def group_replay(run, tmp):
    profile = "axiom-p4-map-filter-join-group-replay-v0.3"
    cases = replay_vectors(
        run, tmp, "group", profile,
        ("ax-b03-correct", "ax-b03-wrong-single-group", "ax-b03-wrong-unit-sum"),
        ("base", "unit-one-only", "zero-unit-event", "boundary", "invalid",
         "balanced", "split-balanced", "second-only", "already-all"),
    )
    unit = IR / "ax-b03-wrong-unit-sum.jcs"
    single = IR / "ax-b03-wrong-single-group.jcs"
    options = ("--profile", profile, "--target")
    base = cases / f"{unit.stem}-base.world.jcs"
    original = base.read_bytes()
    table, = json.loads(original)
    for path, keep, phrase in (
        (unit, 2, '"total_units"（sum_where）应为 10，实际为 2'),
        (single, 1, '缺少分组键 "account_id" = "A1" 对应的汇总行'),
    ):
        # 分别按完整 ID 核对直接来源与原始事件，不从一个目标的结果推断另一个。
        conservation = target_id(path, "group-conservation")
        direct = run("replay", path, base, *options, conservation, "--reduce")
        assert "直接来源" in direct and "缩减不适用" in direct
        result = report_json(direct, "原始观察")
        assert result["kind"] == "target-not-violated"
        assert all(result["observation"][k] is True for k in ("ready", "per_group", "global"))
        target = guarantee(path)
        args = ("replay", path, base, *options, target, "--reduce")
        report = run(*args)
        assert run(*args) == report and base.read_bytes() == original
        assert report_json(report, "原始观察")["witness"]["reason"] == "false"
        assert '"event_id" = "E1"' in report and '"A1"' in report and phrase in report
        reduced = report_json(report, "缩减输入")
        assert reduced == [dict(table, rows=table["rows"][:keep])]
        saved = write_json(tmp / "smaller-group", reduced)
        assert "同一目标复核一致" in report and "缩减输入摘要  " + digest(saved) in report
        rerun = run("replay", path, saved, *options, target, "--reduce")
        assert report_json(rerun, "原始观察") == report_json(report, "缩减观察")
        assert "无可删行" in rerun and phrase in rerun
        for old in ("axiom-p4-map-filter-replay-v0.1", "axiom-p4-map-filter-join-replay-v0.2"):
            run("replay", path, base, "--profile", old, "--target", target, error="不支持")

    for case, outcome, phrase in (
        ("unit-one-only", "target-not-violated", "缩减不适用"),
        ("zero-unit-event", "target-violated", "应为 0，实际为 1"),
        ("invalid", "input-rejected", "主键重复"),
        ("boundary", "target-not-violated", "缩减不适用"),
    ):
        world = cases / f"{unit.stem}-{case}.world.jcs"
        report = run("replay", unit, world, *options, guarantee(unit), "--reduce")
        assert report_json(report, "原始观察")["kind"] == outcome
        assert phrase in report and "缩减输入  " not in report


def pair_outcome(report, result):
    """只核对独立解释器结果中的固定分类和方向，不要求工具打印见证原件。"""
    kind = result["kind"]
    assert [line for line in report.splitlines() if line.startswith("双世界结论  ")] == ["双世界结论  " + kind]
    detail = result.get("witness", result.get("observation", result))
    if "reason" in detail:
        assert "原因  " + detail["reason"] in report
    if "side" in result:
        assert "拒绝侧  " + result["side"] in report
    for fields in (("left_present", "right_present"), ("left_ok", "right_ok"),
                   ("values_redacted",), ("program_ok",)):
        if fields[0] in detail:
            assert " ".join(f"{key}={str(detail[key]).lower()}" for key in fields) in report
    # 双侧均失败仍须标明 program_ok=false。拒绝的输入对不作单世界目标检查。
    if not kind.startswith("target-"):
        assert not re.search(r"^单世界 [a-z-]+ sha256:", report, re.MULTILINE)
        assert "target-violated" not in report and "target-not-violated" not in report
    for token in ("@example.test", "different secret", "manual review", "known issue",
                  "contact_email", "internal_note", "ticket_id", "tickets", "priority", "T1", "T2",
                  "SECRET_LEFT_ALPHA", "SECRET_RIGHT_BETA", "NONE_FLAG", "TOP_SECRET_DO_NOT_ECHO",
                  "secret_token", "secret_note", '"kind":', '"value":', '"rows":'):
        assert token not in report


def ticket_sides(report, path, scenario):
    # 单世界保证独立验算。按敏感字段筛选的候选在只改备注时两侧仍漏行，双世界却未违例。
    entries = json.loads((SETS / path.name).read_bytes())["obligations"]
    expected = []
    for item in entries:
        kind = item["definition"]["kind"]
        if kind in ("ir-structure", "effect-empty", "field-origin", "noninterference"):
            continue
        left = right = "target-not-violated"
        if kind == "contract-guarantee":
            if path.stem == "ax-b04-wrong-sensitive-filter":
                left = right = "target-violated"
            elif path.stem == "ax-b04-wrong-sensitive-priority" and scenario == "base-boundary":
                right = "target-violated"
        expected.append(f'单世界 {kind} {item["id"]}  左 {left}  右 {right}')
    assert expected == [line for line in report.splitlines() if re.match(r"^单世界 [a-z-]+ sha256:", line)]


def pair_replay(run, tmp, pairs):
    profile = "axiom-p4-noninterference-replay-v0.1"
    options = ("--profile", profile, "--target")
    candidates = sorted(IR.glob("ax-b04-*.jcs"))
    vectors = sorted(pairs.glob("*.expected.jcs"))
    assert len(vectors) == 35
    covered = set()
    for vector in vectors:
        data = json.loads(vector.read_bytes())
        case = data["name"]
        target, = data["targets"]
        result, = data["results"]
        ir = pairs / f"{case}.ir.jcs"
        left = pairs / f"{case}.left.world.jcs"
        right = pairs / f"{case}.right.world.jcs"
        before = digest(left), digest(right)
        args = ("replay", ir, left, right, *options, target)
        report = run(*args, "--reduce")
        assert all(s in report for s in (profile, target, digest(ir),
                   "左输入摘要  " + before[0], "右输入摘要  " + before[1])), case
        pair_outcome(report, result)
        if result["kind"] != "target-violated":
            assert "缩减不适用" in report and "缩减左输入摘要" not in report, case
        if case in ("pair-group-sensitive-count-leak", "pair-lookup-join-termination-leak"):
            assert "无可删行对" in report and "缩减左输入摘要" not in report
        for path in candidates:
            if not case.startswith(path.stem + "-"):
                continue
            scenario = case.removeprefix(path.stem + "-")
            covered.add((path.stem, scenario))
            assert ir.read_bytes() == path.read_bytes() and digest(SETS / path.name) in report
            assert target == target_id(path, "noninterference")
            if scenario in ("base-boundary", "base-note-only"):
                ticket_sides(report, path, scenario)
            if result["kind"] == "target-violated":
                assert run(*args, "--reduce") == report and "同一目标复核一致" in report
                # 两侧独立按手算保留 T1，复核摘要和另存后重放；工具不输出缩减输入。
                smaller = []
                for side, world in (("左", left), ("右", right)):
                    table, = json.loads(world.read_bytes())
                    assert len(table["rows"]) == 2
                    saved = write_json(tmp / f"smaller-{side}", [dict(table, rows=table["rows"][:1])])
                    assert f"缩减{side}输入摘要  " + digest(saved) in report
                    smaller.append(saved)
                again = run("replay", path, *smaller, *options, target, "--reduce")
                pair_outcome(again, result)
                assert "无可删行对" in again
                reduced_digest, = (s.split()[-1] for s in report.splitlines() if s.startswith("缩减双世界观察摘要  "))
                assert "双世界观察摘要  " + reduced_digest in again
        assert before == (digest(left), digest(right)), case
    assert covered == {(p.stem, s) for p in candidates for s in (
        "base-boundary", "base-note-only", "public-priority-diff", "drop-t2", "invalid-left", "invalid-right",
    )}

    path = IR / "ax-b04-wrong-sensitive-filter.jcs"
    target = target_id(path, "noninterference")
    left = pairs / f"{path.stem}-base-boundary.left.world.jcs"
    right = pairs / f"{path.stem}-base-boundary.right.world.jcs"
    rules = ("--require-sensitive", "tickets", "contact_email", "--require-sensitive", "tickets", "internal_note")
    reversed_report = run("replay", *rules, path, right, left, *options, target)
    assert "left_present=false right_present=true" in reversed_report
    assert "左输入摘要  " + digest(right) in reversed_report and "右输入摘要  " + digest(left) in reversed_report
    assert "缩减左输入摘要" not in reversed_report
    for wrong in (target[:15], target_id(IR / "ax-b04-correct.jcs", "noninterference"), MARKER):
        run("replay", path, left, right, *options, wrong, error="完整义务 ID")
    run("replay", path, left, right, *options, guarantee(path), error="不支持")
    run("replay", path, tmp / "no-left", tmp / "no-right", *options, guarantee(path), error="不支持")
    run("replay", path, left, *options, target, error="不支持")
    run("replay", path, left, right, "--profile", "axiom-p4-map-filter-replay-v0.1", "--target", target,
        error="不支持")
    run("replay", path, left, right, "--target", target, error="用法")
    run("replay", "--require-sensitive", "tickets", "priority", path, tmp / "missing-left",
        tmp / "missing-right", *options, target, error="敏感字段漏标")
    marked = tmp / "hidden-right"
    marked.write_bytes(right.read_bytes().replace(b"different secret", MARKER.encode()))
    assert MARKER.encode() in marked.read_bytes()
    assert "row-presence-mismatch" in run("replay", *rules, path, left, marked, *options, target, "--reduce")
    marked.write_bytes(marked.read_bytes()[:-1])
    run("replay", *rules, path, left, marked, *options, target, "--reduce", error="P4-B")
    # 两个文件分别未超限，合并超出双世界 world_bytes 时须在解析前失败。
    marked.write_bytes(MARKER.encode().ljust(524_289))
    error = run("replay", path, marked, marked, *options, target, "--reduce", error="预算超限")
    assert "WorldBytes" in error and target in error


def stock_review(run, tmp):
    """从合成文件核对库存契约。独立 P2 和 Python 解释器仅供进程外验收。"""
    from p4b_replay_semantics import canonical, observe, world_bytes
    p2 = runpy.run_path(str(ROOT / "scripts/generate-p2-profile-review.py"))
    options = ("--profile", "axiom-p4-map-filter-replay-v0.1", "--target")
    zero = [("A", 1, 0)]
    inventory_rows = [("A", 1, 7), ("B", 1, 0), ("C", 0, 9)]
    identities = {}
    goals = {}
    observations = {}

    def candidate(name):
        return tmp / f"stock-{name}.ir.jcs"

    def exercise(name, rows, world):
        path = candidate(name)
        doc = json.loads(path.read_bytes())
        # 在售与已下架分别为枚举第 1 和第 0 个成员。每组共用一份世界原件。
        assert doc["enum_types"][0]["definition"]["members"] == ["withdrawn", "listed"]
        inputs = {"items": [{"active": True, "row": dict(sku=k, status=s, stock=n)} for k, s, n in rows]}
        assert world_bytes(doc, inputs) == world.read_bytes() == (tmp / f"stock-{name}.world.jcs").read_bytes()
        doc_id = p2["identity"]("axiom-ir-v0.2:document", doc)
        targets = p2["proposed_definitions"](doc, doc_id)
        manifest = p2["obligation_set"](dict(ir=doc, ir_artifact=digest(path),
                                             ir_document_digest=doc_id, definitions=targets))
        identities[name] = (doc_id, digest(path), p2["raw_digest"](canonical(manifest)))
        listing = run("inspect", path)
        assert all(s in listing for s in identities[name])
        lines = [line for line in listing.splitlines() if re.match(r"^\d+\. ", line)]
        count = 9 if len(rows) == 1 else 12
        assert len(lines) == count and f"义务数量  {count}\n" in listing
        dynamic = 0
        for i, (line, item) in enumerate(zip(lines, targets, strict=True), 1):
            definition, target = item["definition"], item["id"]
            kind = definition["kind"]
            assert line.split()[:3] == [f"{i}.", kind, target] and line.endswith(location(doc, definition["subject"]))
            if kind in ("ir-structure", "effect-empty", "field-origin"):
                continue
            dynamic += 1
            args = ("replay", path, world, *options, target)
            report = run(*args, "--reduce") if kind == "contract-guarantee" else run(*args)
            expected = observe(doc, inputs, definition)
            assert report_json(report, "原始观察") == expected, (name, kind, target)
            assert all(s in report for s in (*identities[name], line, digest(world), digest(WORLDS / "main.rs")))
            violation = kind == "contract-guarantee" and name in ("baseline", "value-equality")
            outcome = "target-violated" if violation else "target-not-violated"
            assert expected["kind"] == ("pre-rejected" if name == "narrow" else outcome)
            if kind != "contract-guarantee":
                continue
            assert name not in goals
            goals[name] = target
            observations[name], = (s.split()[-1] for s in report.splitlines() if s.startswith("原始观察摘要  "))
            position = run("inspect", path, "--target", target)
            assert line in position and "then/none  literal_bool false" in position
            if name == "weak":
                assert "/expression/body/condition/values/1  gt" in position
            if name == "baseline":
                assert "/definition/predicate/values/1  gt" in position and "扫描无可删行" in report
                assert "路径 expression/body/then/none" in report and '"sku" = "A"' in report
            if name == "value-equality":
                assert "then/some  eq" in position and "路径 expression/body/then/some" in report
                assert '"stock" 应为 7，实际为 0' in report and "同一目标复核一致，合计删除 2 行" in report
                smaller = write_json(tmp / "stock-only-a", report_json(report, "缩减输入"))
                assert smaller.read_bytes() == world_bytes(doc, {"items": inputs["items"][:1]})
                again = run("replay", path, smaller, *options, target)
                assert report_json(again, "原始观察") == report_json(report, "缩减观察") == expected
                assert "缩减输入摘要  " + digest(smaller) in report
                reduced, = (s.split()[-1] for s in report.splitlines() if s.startswith("缩减观察摘要  "))
                assert reduced != observations[name] and "原始观察摘要  " + reduced in again
        assert dynamic == count - 5 and name in goals

    def compare(before, after, world):
        args = ("compare", candidate(before), candidate(after), world)
        report = run(*args)
        assert run(*args) == report
        for name in (before, after):
            assert all(s in report for s in (*identities[name], goals[name], observations[name], digest(world)))
        assert "仅限本次输入" in report and "未执行求解器" in report
        return report

    baseline = tmp / "stock-baseline.ir.jcs"
    world = tmp / "stock-baseline.world.jcs"
    for name in ("baseline", "fixed", "narrow", "weak"):
        exercise(name, zero, world)
    for variant, phrase in (("fixed", "原键已恢复"), ("narrow", "前提收窄"), ("weak", "保证削弱")):
        report = compare("baseline", variant, world)
        assert phrase in report and ("实现修正" in report) == (variant == "fixed")
        assert ('"sku" = "A"，输出 "catalog" 缺少该键对应的行' in report
                and "原始 4 项，候选 4 项" in report and report.count("5 项结构材料，4 项本机观察") == 2)
        assert ("节点或输出绑定有变化" in report) == (variant == "fixed")
        assert ("前提有变化" in report) == (variant == "narrow")
        assert ("保证有变化" in report) == (variant == "weak")
        assert ("输入未通过前置条件检查" in report) == (variant == "narrow")
        if variant == "narrow":
            assert "前提未通过 4，未违反 0，违反 0" in report and "未执行转换" in report
        if variant == "weak":
            assert "原键仍缺行" in report and "失去出现保证" in report
    for name in ("fixed-weak", "pre-fault"):
        report = run("compare", baseline, candidate(name), world)
        assert "归因未确定" in report and "实现修正" not in report and "前提收窄" not in report

    values = tmp / "stock-value-equality.world.jcs"
    for name in ("value-presence", "value-equality", "value-fixed"):
        exercise(name, inventory_rows, values)
    extra = compare("value-presence", "value-equality", values)
    assert "是否遗漏业务约束未确定" in extra and "节点或输出绑定未变" in extra
    repair = compare("value-equality", "value-fixed", values)
    assert "实现修正" in repair and "保证未变" in repair and "原始 7 项，候选 7 项" in repair
    assert '"stock" 应为 7，实际为 0' in extra and '"stock" 应为 7，实际为 0' in repair

    # 输入符合 map/filter 重放范围，也不能冒充首题候选，结构义务不能作重放目标。
    run("batch", world, baseline, "--manifest", error="仅限 AX-B01")
    structure, = (line.split()[2] for line in run("inspect", baseline).splitlines() if " ir-structure " in line)
    run("replay", baseline, world, *options, structure, error="不支持")
    run("replay", baseline, world, *options, goals["fixed"], error="完整义务 ID")

    # 独立要求与实际标签分别检查。漏标时应在尝试读取世界文件前停止。
    require = ("compare", "--require-sensitive", "items", "stock")
    sensitive = tmp / "stock-sensitive.ir.jcs"
    hidden = tmp / "stock-sensitive.world.jcs"
    for left, right in ((baseline, sensitive), (sensitive, baseline)):
        run(*require, left, right, tmp / "absent", error="敏感字段漏标")
    assert "仅列结构差异" in run(*require, sensitive, sensitive, hidden)
    run("compare", "--require-sensitive", "items", MARKER, baseline, baseline, tmp / "absent", error="字段")
    run("compare", *(require[1:] * 33), sensitive, sensitive, hidden, error="外部字段要求超限")
    original.stock(run, tmp, candidate, goals, observations)


def contracts_and_privacy(run, tmp, ir):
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
        original.protected(run, (left, right, masked), report)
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
    pair_replay(run, tmp, pairs)
    for path in sorted(IR.glob("ax-b04-*.jcs")):
        world = pairs / f"{path.stem}-base-boundary.left.world.jcs"
        error = run("compare", path, path, world, error="不支持")
        ni, = (o for o in json.loads((SETS / path.name).read_bytes())["obligations"]
               if o["definition"]["kind"] == "noninterference")
        assert "Noninterference" in error and ni["id"] in error, error
        error = run("replay", path, world, "--profile", "axiom-p4-map-filter-join-group-replay-v0.3",
                    "--target", ni["id"], error="不支持")
        assert "Noninterference" in error and ni["id"] in error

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
    parser.add_argument("--stock-only", action="store_true", help="只复跑独立库存案例")
    args = parser.parse_args()
    exe = args.binary.resolve(strict=True)
    with TemporaryDirectory(prefix="axiom-offline-review-") as directory:
        tmp = Path(directory)
        work = tmp / "empty"
        work.mkdir()
        generate = [sys.executable, "-B", ROOT / "scripts/generate-p4b-hand-vectors.py", tmp]
        if args.stock_only:
            generate.append("--stock-only")
        subprocess.run(generate, check=True, timeout=60)
        if args.stock_only:
            assert all(p == work or p.name.startswith("stock-") and p.name.endswith((".ir.jcs", ".world.jcs"))
                       for p in tmp.iterdir())

        def run(*args, error=None):
            proc = subprocess.run([exe, *args], capture_output=True, cwd=work, timeout=180 if args[0] == "batch" else 15,
                                  stdin=subprocess.DEVNULL)
            # 逐字节对照默认报告，保留进程输出的原始换行。
            proc.stdout, proc.stderr = proc.stdout.decode(), proc.stderr.decode()
            assert MARKER not in proc.stdout + proc.stderr
            assert "panicked" not in proc.stderr
            if error is not None:
                assert proc.returncode > 0 and not proc.stdout and error in proc.stderr, (error, proc.stderr)
                assert proc.returncode == 1
                if args[0] == "compare" and original.FLAG not in args:
                    assert proc.stderr == run("compare", original.FLAG, *args[1:], error=error)
                return proc.stderr
            assert proc.returncode == 0 and not proc.stderr and proc.stdout, proc.stderr
            return proc.stdout

        stock_review(run, tmp)
        assert not list(work.iterdir())
        if args.stock_only:
            print("offline_review OK · 库存 7 份候选、37 项具体观察、修正与契约变化、缩减和拒绝路径")
            return
        usage = run("--help")
        assert all(s in usage for s in ("VerificationV0_2", "MapFilterV0_1", digest(WORLDS / "main.rs")))
        order = run("replay", ADD, FULL, "--profile", "axiom-p4-map-filter-replay-v0.1",
                    "--target", guarantee(ADD), "--reduce")
        assert "应为 0，实际为 20" in order and "同一目标复核一致" in order
        run("compare", ADD, CORRECT, error="用法")
        inventory(run, tmp)
        binding_contexts(run, tmp)
        orders(run, tmp)
        order_batch(run, tmp)
        ir = runpy.run_path(str(ROOT / "scripts/generate-ir-v02-vectors.py"))
        join_replay(run, tmp, ir)
        group_replay(run, tmp)
        contracts_and_privacy(run, tmp, ir)
        rejections(run, tmp, ir)
        assert not list(work.iterdir())
    print("offline_review OK · 十二个候选、144 项义务定位、绑定与来源、订单修正与 27 份离线请求、连接与分组重放及缩减、60 项连接投影对照、35 组双世界输入、库存 37 项具体观察、契约变化、字段保护和拒绝路径")


if __name__ == "__main__":
    main()

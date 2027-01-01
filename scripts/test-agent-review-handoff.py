#!/usr/bin/env python3
"""直接驱动 Rust 管道，再在 Python 实际收发之间逐帧注入错误。只使用仓内合成输入。"""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import runpy
import select
import subprocess
from tempfile import TemporaryDirectory
import time
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "crates/axiom-ir/examples"
PROGRAMS = EXAMPLES / "rax/review"
W02 = PROGRAMS / "second"
BINARY = ROOT / (os.environ.get("CARGO_TARGET_DIR") or "target") / "debug/examples/agent_review_handoff"
VECTORS = runpy.run_path(str(ROOT / "contracts/agent-review-handoff/v0.1/vectors.py"))
encode, digest, prefix = (VECTORS[k] for k in ("encode", "digest", "prefix"))
PROFILE = VECTORS["PROFILE"]
STEPS = ["Open", "Summary", "Prepare", "Bound", "Go", "Result"]
MARK = "PRIVATE_SYNTHETIC_MARK"
OTHER = digest(b"another synthetic input")


def packet(obj):
    return prefix(encode(obj))


def unpack(raw):
    value = json.loads(raw[4:])
    if raw != packet(value):
        raise AssertionError("实收帧不是规范编码")
    return value


def generator():
    folder = EXAMPLES / "agent_review_handoff"
    files = sorted(p for p in folder.rglob("*.rs") if p.name != "tests.rs")
    parts = [prefix(p.relative_to(ROOT).as_posix().encode("ascii")) + prefix(p.read_bytes())
             for p in files]
    return digest(b"radishaxiom-agent-review-generator-v0.1\0" + b"".join(parts))


def context(directory, opening):
    inputs = [(directory / name).read_bytes() for name in ("source.json", "events.json")]
    source = json.loads(inputs[0])
    fields = [opening["call"], *map(digest, inputs),
              *(source[k] for k in ("task", "window", "actor", "scope")), opening["rows_digest"]]
    return digest(b"radishaxiom-agent-review-context-v0.1\0"
                  + b"".join(prefix(s.encode("ascii")) for s in fields))


def alter(raw, path, value):
    """只改一个含义。若改行值则连带修正本帧声明的摘要，以检验独立核算。"""
    obj = target = unpack(raw)
    *steps, key = path.split(".")
    for name in steps:
        target = target[int(name)] if isinstance(target, list) else target[name]
    if callable(value):
        value = value(target[key])
    target[key] = value
    if path.startswith("rows."):
        obj["rows_digest"] = digest(encode(obj["rows"]))
        if obj["step"] == "Bound":
            obj["binding"]["rows_digest"] = obj["rows_digest"]
    changed = packet(obj)
    if changed == raw:
        raise AssertionError(f"未修改 {path}")
    return changed


def exact(reader, count):
    buf = bytearray()
    deadline = time.monotonic() + 5
    while len(buf) < count:
        ready, _, _ = select.select([reader], [], [], max(0, deadline - time.monotonic()))
        if not ready:
            raise AssertionError("等待实收帧超时")
        chunk = os.read(reader.fileno(), count - len(buf))
        if not chunk:
            raise AssertionError("实收帧未完成")
        buf.extend(chunk)
    return bytes(buf)


def exchange(folder, after_summary=None, after_bound=None):
    # 向量只提供链首、请求字段和手算预期。每个后继确认都关联本次实际回复。
    trace = []
    with subprocess.Popen([BINARY], cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, bufsize=0) as child:
        try:
            for idx, example in enumerate(VECTORS["vectors"]()[0:6:2]):
                request = unpack(example)
                if idx == 0:
                    request["generator"] = generator()
                else:
                    request["previous"] = digest(trace[-1])
                wire = packet(request)
                trace.append(wire)
                # 拆开头部和正文。Go 写完关闭后才能取得 Result。
                for part in (wire[:1], wire[1:4], wire[4:40], wire[40:]):
                    if child.stdin.write(part) != len(part):
                        raise AssertionError("测试驱动写入中断")
                if idx == 2:
                    child.stdin.close()
                head = exact(child.stdout, 4)
                length = int.from_bytes(head, "big")
                if not 0 < length <= 65532:
                    raise AssertionError("帧长不符")
                trace.append(head + exact(child.stdout, length))
                hook = (after_summary, after_bound, None)[idx]
                if hook:
                    hook()
            if child.wait(timeout=5) or child.stdout.read() or child.stderr.read():
                raise AssertionError("实收帧后异常退出或有额外内容")
        finally:
            if child.poll() is None:
                child.kill()
    return trace


def check_chain(test, trace, directory):
    test.assertEqual([unpack(p)["step"] for p in trace], STEPS)
    opening = unpack(trace[0])
    test.assertRegex(opening["call"], r"^[0-9a-f]{32}$")
    test.assertEqual(opening["context"], context(directory, opening))
    test.assertEqual(opening["generator"], generator())
    for i, raw in enumerate(trace):
        msg = unpack(raw)
        test.assertEqual(msg.keys(), set(PROFILE["common"] + PROFILE["steps"][STEPS[i]]))
        test.assertEqual(msg["version"], "0.1")
        test.assertEqual(msg["call"], opening["call"])
        test.assertEqual(msg["context"], opening["context"])
        test.assertEqual(msg["previous"], digest(trace[i - 1]) if i else "start")
        if "rows" in msg:
            test.assertEqual(msg["rows_digest"], digest(encode(msg["rows"])))


class RustPeer(unittest.TestCase):
    """独立于应用宿主，直接核验 Rust 实收帧和截断/错配。"""

    @classmethod
    def setUpClass(cls):
        cls.trace = exchange(PROGRAMS)

    def test_six_frames_and_reference(self):
        check_chain(self, self.trace, W02)
        ref = [unpack(raw) for raw in VECTORS["vectors"]()]
        received = [unpack(raw) for raw in self.trace]
        for i, step in enumerate(STEPS):
            # 向量的生成器、世界、观察与计费是虚构值，逐项换用独立登记及原对照。
            for field in set(PROFILE["steps"][step]) - {"generator", "record", "binding", "first_total"}:
                self.assertEqual(received[i][field], ref[i][field])
        worlds = {
            "tally": "sha256:07f9790e52d375af69d52517bbb45e142247fb4d287a0beba487e2a3995917b8",
            "select": "sha256:cc61db96ae4fdd6b77e92f7d14a479ecebdd4aea73969acae493882357175c4d",
        }
        for i in (1, 3, 5):
            expected = ref[i]["binding"]
            expected.update(generator=generator(), world=worlds[expected["stage"]])
            self.assertEqual(received[i]["binding"], expected)
        # 第四阶段第二项 W02 规范与含交接用量，按 profile 的 13 项逐项核对。
        values = [
            (received[1]["record"]["usage"], (2352, 280, 7, 18, 10, 13735, 2515, 178, 8, 454, 384, 0, 1771)),
            (received[3]["first_total"], (2352, 280, 7, 84, 16, 13799, 2564, 225, 8, 489, 544, 0, 2049)),
            (received[5]["record"]["usage"], (885, 112, 7, 22, 6, 5617, 1372, 23, 8, 231, 16, 0, 1755)),
            (received[5]["record"]["total"], (885, 112, 7, 48, 10, 5696, 1395, 30, 8, 264, 144, 0, 1931)),
        ]
        keys = ("world_bytes world_nodes world_depth type_items rows value_cells evaluation_steps comparisons "
                "integer_digits digit_work text_bytes path_bytes output_bytes").split()
        for actual, numbers in values:
            self.assertEqual(actual, dict(zip(keys, map(str, numbers), strict=True)))
        intermediate = received[1]["record"]["total"]
        self.assertEqual(intermediate["output_bytes"], "1904")
        for key in keys:
            self.assertLessEqual(int(values[0][0][key]), int(intermediate[key]))
            self.assertLessEqual(int(intermediate[key]), int(values[1][0][key]))
        for i in (1, 5):
            record = received[i]["record"]
            self.assertEqual(record.keys(), set(PROFILE["record"]))
            self.assertEqual(record["outcome"], "TargetNotViolated")
            self.assertRegex(record["observation"], r"^sha256:[0-9a-f]{64}$")

    def test_load_select_after_prepare_and_do_not_reopen_after_bound(self):
        with TemporaryDirectory() as temp:
            path = Path(temp)
            (path / "tally.rax").write_bytes((PROGRAMS / "tally.rax").read_bytes())
            second = path / "select.rax"
            result = exchange(path, lambda: second.write_bytes((PROGRAMS / "select.rax").read_bytes()),
                              lambda: second.write_text(MARK, encoding="ascii"))
            self.assertEqual(result, self.trace)

    def reject(self, index, bad, cwd=PROGRAMS):
        run = subprocess.run([BINARY], cwd=cwd, capture_output=True, timeout=5,
                             input=b"".join(self.trace[:index:2]) + bad)
        self.assertEqual((run.returncode, run.stderr), (2, b""))
        prefix_bytes = b"".join(self.trace[1:index:2])
        self.assertTrue(run.stdout.startswith(prefix_bytes))
        rest = run.stdout[len(prefix_bytes):]
        if rest:
            self.assertEqual(unpack(rest)["step"], "Error")
        return rest

    def test_missing_select_vector(self):
        with TemporaryDirectory() as temp:
            path = Path(temp)
            (path / "tally.rax").write_bytes((PROGRAMS / "tally.rax").read_bytes())
            reply = self.reject(2, self.trace[2], path)
            expected = unpack(VECTORS["vectors"]()[-1])
            expected["previous"] = digest(self.trace[2])
            self.assertEqual(unpack(reply), expected)

    def test_program_file_guards(self):
        with programs() as folder:
            source = folder / "tally.rax"
            for bad in (b"x" * 65537, b"\xff", MARK.encode()):
                source.write_bytes(bad)
                request = alter(self.trace[0], "source", digest(bad))
                error = unpack(self.reject(0, request, folder))
                expected = "size" if len(bad) > 65536 else "encoding" if bad == b"\xff" else "compile"
                self.assertEqual((error["reason"], error["detail"]), ("source", expected))
        with TemporaryDirectory() as folder:
            (Path(folder) / "tally.rax").symlink_to(PROGRAMS / "tally.rax")
            error = unpack(self.reject(0, self.trace[0], folder))
            self.assertEqual((error["reason"], error["detail"]), ("source", "read"))

    def test_mismatched_inputs(self):
        for i in (0, 2, 4):
            for key, bad in [
                ("version", "0.0"), ("previous", OTHER), ("step", "Result"),
                ("call", "A" * 32 if i == 0 else "5" * 32), ("context", "unknown" if i == 0 else OTHER),
                ("extra", MARK),
            ]:
                with self.subTest(step=STEPS[i], field=key):
                    self.reject(i, alter(self.trace[i], key, bad))
        for i, path, value in [
            (0, "generator", OTHER), (0, "limits", OTHER), (0, "source", OTHER), (2, "source", OTHER),
            (0, "rows_digest", OTHER), (0, "rows.events.1.eid", "E01"), (0, "rows.events.0.bucket", MARK),
            (0, "rows.events.0.ordinary", "01"), (0, "rows.events", lambda rows: rows[::-1]),
            (4, "purpose", "diagnose"), (4, "rows", {"summary": []}),
        ]:
            with self.subTest(step=STEPS[i], field=path):
                self.reject(i, alter(self.trace[i], path, value))

    def test_canonical_encoding_and_eof(self):
        for i in (0, 2, 4):
            raw = self.trace[i]
            for label, bad in [
                ("header", raw[:2]), ("incomplete", raw[:-1]), ("missing", b""),
                ("huge", b"\xff" * 4), ("blank", prefix(raw[4:] + b" ")),
                ("duplicate", prefix(b'{"version":"0.1",' + raw[5:])),
                ("alias", prefix(raw[4:].replace(b'"step"', br'"st\u0065p"'))),
            ]:
                with self.subTest(step=STEPS[i], malformed=label):
                    self.assertNotEqual(raw, bad)
                    self.reject(i, bad)
        self.reject(4, self.trace[4] + b"x")
        self.reject(4, self.trace[4] * 2)


@contextmanager
def window(second_id, *, mixed=True):
    """从 W02 取相同内容换窗，或截取 W01 的 A 组形成同值样例。"""
    with TemporaryDirectory() as folder:
        directory = Path(folder)
        for name, rows in (("source.json", "requests"), ("events.json", "events")):
            item = json.loads(((W02 if mixed else PROGRAMS / "first") / name).read_bytes())
            item["window"] = second_id
            if not mixed:
                item[rows] = [r for r in item[rows] if r["bucket"] == "A"]
                item["count"] = 3
                if rows == "requests":
                    item["groups"] = {"A": item["groups"]["A"]}
                else:
                    for seq, row in enumerate(item[rows], 1):
                        row["seq"] = seq
            (directory / name).write_bytes(encode(item))
        yield directory


@contextmanager
def programs():
    with TemporaryDirectory() as folder:
        path = Path(folder)
        for stage in ("tally", "select"):
            name = stage + ".rax"
            (path / name).write_bytes((PROGRAMS / name).read_bytes())
        yield path


class Host(unittest.TestCase):
    """真实进程作答。只在收取指定帧后改动内容，按实际已写出的放行消息验首错。"""

    @classmethod
    def setUpClass(cls):
        import agent_review_protocol
        import agent_review_tables
        import agent_review_transport
        if generator() != agent_review_protocol.GENERATOR:
            raise AssertionError("宿主登记与辅助示例模块的实际摘要不符")
        cls.driver = runpy.run_path(str(ROOT / "scripts/agent-review.py"))
        cls.tables = agent_review_tables
        cls.pipe = agent_review_transport.Pipe

    def invoke(self, directory=W02, *, replace_at=None, change=None, code=0, reason=None):
        raw_trace, processes = [], []
        receive, send = self.pipe.receive, self.pipe.send
        altered = []

        def record(channel, packet, *, last=False):
            send(channel, packet, last=last)
            raw_trace.append(packet)
            if not processes:
                processes.append(channel)
            self.assertIs(processes[0], channel)

        def read(channel):
            raw = receive(channel)
            raw_trace.append(raw)
            if unpack(raw)["step"] != replace_at:
                return raw
            modified = change(raw)
            self.assertNotEqual(raw, modified)
            altered.append(replace_at)
            return modified

        with patch.object(self.pipe, "send", record), patch.object(self.pipe, "receive", read):
            result, message = self.driver["run"]([str(directory)])
        self.assertEqual(result, code, message)
        self.assertNotIn(MARK, message)
        self.assertNotIn(str(directory), message)
        self.assertTrue(processes[0].reaped)
        self.assertEqual(processes[0].counts, {
            "tally": {"stdin": len(raw_trace[0]), "stdout": len(raw_trace[1])},
            "select": {"stdin": sum(map(len, raw_trace[2::2])),
                       "stdout": sum(map(len, raw_trace[3::2]))},
        })
        if code:
            stage = "tally" if len(raw_trace) == 2 else "select"
            self.assertTrue(message.startswith(f"表转换受阻 · {stage}.rax · "), message)
            self.assertEqual(len(message.splitlines()), 1)
            if reason is not None:
                self.assertIn(reason, message)
        if replace_at:
            self.assertEqual(altered, [replace_at])
            expected = {"Summary": 2, "Bound": 4, "Result": 6, "Error": 6}[replace_at]
            self.assertEqual(len(raw_trace), expected)
            self.assertEqual([unpack(p)["step"] for p in raw_trace[:-1]], STEPS[:expected - 1])
        if not code:
            check_chain(self, raw_trace, directory)
        return raw_trace

    def reject(self, step, path, bad, directory=W02):
        with self.subTest(step=step, path=path):
            self.invoke(directory, replace_at=step, change=lambda raw: alter(raw, path, bad), code=2)

    def test_driver_matches_independent_peer(self):
        trace = self.invoke()
        reference = exchange(PROGRAMS)
        for actual, expected in zip(trace, reference, strict=True):
            a, e = unpack(actual), unpack(expected)
            for key in ("call", "context", "previous"):
                del a[key], e[key]
            self.assertEqual(a, e)

    def test_same_rows_another_window(self):
        trace = self.invoke()
        with window("W99") as clone:
            equal_rows = self.invoke(clone)
            for a, b in zip(trace, equal_rows, strict=True):
                self.assertNotEqual(unpack(a)["call"], unpack(b)["call"])
                self.assertNotEqual(unpack(a)["context"], unpack(b)["context"])
                self.assertEqual(unpack(a).get("rows"), unpack(b).get("rows"))
            for pos in (1, 3, 5):
                self.invoke(clone, replace_at=STEPS[pos], change=lambda _: trace[pos], code=2)
        again = self.invoke()
        self.assertNotEqual(unpack(again[0])["call"], unpack(trace[0])["call"])

    def test_envelope_identity_and_provenance(self):
        for step in ("Summary", "Bound", "Result"):
            for path, bad in [
                ("call", "5" * 32), ("context", OTHER), ("previous", OTHER), ("version", "0.2"),
                ("step", "Go"), ("extra", MARK), ("rows_digest", OTHER),
                ("binding.actual.target", OTHER), ("binding.approved", OTHER),
                ("binding.actual.source", OTHER), ("binding.actual.document", OTHER),
                ("binding.actual.ir", OTHER), ("binding.actual.p2", OTHER),
                ("binding.actual.profile", MARK), ("binding.generator", OTHER),
                ("binding.limits", OTHER), ("binding.world", OTHER),
                ("binding.input.key", MARK), ("binding.output.capacity", "101"),
                ("binding.input.fields.bucket", "Int<0..=1>"), ("binding.output.port", MARK),
                ("binding.rows_digest", OTHER), ("binding.purpose", "diagnose"),
            ]:
                self.reject(step, path, bad)
            for change in (
                lambda p: prefix(b'{"version":"0.1",' + p[5:]),
                lambda p: prefix(p[4:].replace(b'"step"', br'"st\u0065p"')),
                lambda p: prefix(p[4:] + b" "),
                lambda p: prefix(p[4:] + b"\xff"),
            ):
                self.invoke(replace_at=step, change=change, code=2)

    def test_counts_and_real_mapping(self):
        for step, table in (("Summary", "summary"), ("Bound", "summary"), ("Result", "review")):
            for wrong in (
                lambda rows: rows[:-1], lambda rows: rows + [rows[0]], lambda rows: rows[::-1],
                lambda rows: rows + [dict(rows[-1], bucket="Z")],
                lambda rows: [dict(rows[0], extra=MARK), rows[1]],
            ):
                self.reject(step, "rows." + table, wrong)
        for step in ("Summary", "Bound"):
            self.reject(step, "rows.summary.0.calls", "5")
            self.reject(step, "rows.summary.0.normal", "03")
            # 普通数之和守恒，分组错误。
            self.reject(step, "rows.summary",
                        lambda rows: [dict(rows[0], normal="2"), dict(rows[1], normal="3")])
        for key in ("first", "minimum"):
            self.reject("Bound", "rows.summary.0." + key, "3")
            self.reject("Bound", "mapping." + key + ".constant", "3")
        self.reject("Result", "rows.review.1.revisit", "3")
        self.reject("Result", "rows.review.0.protected_count", "0")

        def swap(mapping):
            return dict(mapping, calls=mapping["normal"], normal=mapping["calls"])

        with window("W98", mixed=False) as only_a:
            bound = unpack(self.invoke(only_a)[3])
            self.assertEqual(bound["rows"]["summary"], [
                {"bucket": "A", "calls": "3", "normal": "3", "first": "1", "minimum": "2"}])
            self.reject("Bound", "mapping", swap, only_a)
        self.reject("Bound", "mapping", swap, PROGRAMS / "first")

    def test_usage_and_outcome(self):
        for step in ("Summary", "Result"):
            for path, bad in [("observation", MARK), ("outcome", "TargetViolated"),
                              ("usage.rows", "01"), ("usage.rows", "10000"),
                              ("total.rows", "10001"), ("total.rows", 15),
                              ("total", lambda usage: {"rows": usage["rows"]})]:
                self.reject(step, "record." + path, bad)
        self.reject("Bound", "first_total.output_bytes", "1903")
        # 中间用量等于首段导出后的值，仍未包含绑定五列的实际字节。
        self.reject("Bound", "first_total.output_bytes", "1904")
        self.reject("Bound", "first_total.rows", "14")
        self.reject("Summary", "record.total.output_bytes", "1771")
        self.reject("Summary", "record.total.rows", "10")
        self.reject("Result", "record.total.output_bytes", "1755")
        self.reject("Result", "record.total.rows", "6")
        self.reject("Bound", "first_total.rows", "10001")

    def test_actual_changes_and_error_attribution(self):
        with programs() as folder, patch.object(self.tables, "PROGRAMS", folder):
            path = folder / "select.rax"
            base = path.read_bytes()
            path.write_bytes(b"// comment\n" + base)
            changed = unpack(self.invoke()[3])["binding"]
            self.assertEqual(changed["purpose"], "deliver")
            self.assertEqual(changed["actual"]["source"], digest(path.read_bytes()))
            self.assertEqual(changed["actual"]["target"], PROFILE["stages"]["select"]["target"])
            path.write_bytes(base.replace(b"g.first <= g.calls", b"g.calls <= g.first"))
            trace = self.invoke(code=2, reason="前提拒绝")
            self.assertEqual(unpack(trace[4])["purpose"], "diagnose")
            error = unpack(trace[-1])
            self.assertEqual((error["at"], error["reason"], error["detail"]), ("select", "replay", "pre"))
            self.assertEqual(error["trace"]["record"]["outcome"], "PreRejected")
            path.write_bytes(base.replace(b"revisit: g.normal - g.first", b"revisit: g.calls - g.first"))
            trace = self.invoke(code=1, reason="本次输入违反保证")
            bound, go, error = map(unpack, trace[3:])
            self.assertEqual((bound["binding"]["purpose"], go["purpose"]), ("diagnose", "diagnose"))
            self.assertEqual((error["at"], error["reason"], error["detail"]), ("select", "violated", "false"))
            self.assertEqual(error["trace"]["binding"], bound["binding"])
            self.assertEqual(error["trace"]["record"]["outcome"], "TargetViolated")
            self.assertEqual(bound["binding"]["actual"]["target"],
                             "sha256:e2c3d04ffb3d1de24bf16139eb9ffb8b33c40544a9e9b03e88ead0db4a155e5c")
            with window("W98", mixed=False) as only_a:
                error = unpack(self.invoke(only_a, code=2)[-1])
                self.assertEqual((error["reason"], error["detail"]), ("binding", "target"))
                self.assertEqual(error["trace"]["record"]["outcome"], "TargetNotViolated")

                def claim_violation(original):
                    # 帧上所有字段均指向违反，但实际进程退出 2，不得当作反例。
                    data = unpack(original)
                    data.update(reason="violated", detail="false")
                    data["trace"]["record"]["outcome"] = "TargetViolated"
                    return packet(data)

                self.invoke(only_a, replace_at="Error", change=claim_violation, code=2,
                            reason="错误帧与退出状态不符")
            for path_name, bad in [
                ("at", "tally"), ("detail", MARK), ("trace", {}), ("trace.binding.actual.target", OTHER),
                ("trace.record.outcome", "TargetNotViolated"), ("resource", {"stage": "Output"}),
            ]:
                self.reject("Error", path_name, bad)
            path.write_bytes(MARK.encode())
            trace = self.invoke(code=2, reason="源码翻译失败")
            self.assertEqual(len(trace), 4)
            failure = unpack(trace[-1])
            self.assertEqual((failure["reason"], failure["detail"]), ("source", "compile"))
            path.write_bytes((folder / "tally.rax").read_bytes())
            self.assertEqual(unpack(self.invoke(code=2)[-1])["step"], "Error")

    def test_diagnosis_stops_before_summary(self):
        with programs() as folder, patch.object(self.tables, "PROGRAMS", folder):
            path = folder / "tally.rax"
            path.write_bytes(path.read_bytes().replace(b"normal: sum(ordinary)", b"normal: count()"))
            trace = self.invoke(code=1, reason="本次输入违反保证")
            self.assertEqual(len(trace), 2)
            error = unpack(trace[-1])
            self.assertEqual((error["at"], error["reason"], error["detail"]), ("tally", "violated", "false"))
            self.assertEqual(error["trace"]["binding"]["actual"]["target"],
                             "sha256:47f582813ed0449391e9537d5655affc769284d4fddfcc95edc0f1538083f27a")
            with window("W98", mixed=False) as only_a:
                trace = self.invoke(only_a, code=2)
                self.assertEqual(len(trace), 2)
                error = unpack(trace[-1])
                self.assertEqual((error["reason"], error["detail"]), ("binding", "target"))

    def test_program_sizes_and_changed_fields(self):
        with programs() as folder, patch.object(self.tables, "PROGRAMS", folder):
            for stage in ("tally", "select"):
                path = folder / (stage + ".rax")
                original = path.read_bytes()
                path.write_bytes(original.ljust(65536, b" "))
                binding = unpack(self.invoke()[1 if stage == "tally" else 3])["binding"]
                self.assertEqual(binding["actual"]["source"], digest(path.read_bytes()))
                path.write_bytes(original.ljust(65537, b" "))
                status, report = self.driver["run"]([str(W02)])
                self.assertEqual(status, 2)
                self.assertIn(stage + ".rax · 源码超过 64 KiB", report)
                path.write_bytes(original.replace(b"normal", b"ordinary_total"))
                trace = self.invoke(code=2)
                self.assertEqual(len(trace), 2 if stage == "tally" else 4)
                self.assertEqual(unpack(trace[-1])["reason"], "binding")
                path.write_bytes(original)

    def test_source_only_and_source_conflict_never_launch(self):
        with patch.object(self.pipe, "__enter__", side_effect=AssertionError("不应启动")):
            self.assertEqual(self.driver["run"](["--source-only", str(W02)])[0], 0)
            with window("W99") as folder:
                path = folder / "events.json"
                original = json.loads(path.read_bytes())
                events = original["events"]
                for key in ("eid", "role"):
                    events[0][key], events[1][key] = events[1][key], events[0][key]
                    path.write_bytes(encode(original))
                    code, message = self.driver["run"]([str(folder)])
                    self.assertEqual(code, 2)
                    self.assertTrue(message.startswith("来源核对受阻"), message)
                    events[0][key], events[1][key] = events[1][key], events[0][key]


if __name__ == "__main__":
    unittest.main()

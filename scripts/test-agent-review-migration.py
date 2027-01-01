#!/usr/bin/env python3
"""新旧驱动的退出、两个输出流和整页逐字对照。只在本测试内装入旧驱动。"""
from hashlib import sha256
import json
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import agent_review_protocol as protocol
import agent_review_tables as tables
from agent_review_transport import Pipe


DRIVER = Path(__file__).resolve().with_name("agent-review.py")
DEMO = tables.PROGRAMS
MODES = ((), ("--all",), ("--tables",), ("--source-only",))
# 在 1f80897 依下列窗口、模式顺序重放。四字节大端长度分隔各次 stdout。
ORIGINAL = "2d51be3e713b3f4a0860cb1e45a2a0652b7bc0f36da181e463a0a6e563facc0f"


def original(args):
    import agent_review_text_baseline as old
    main = runpy.run_path(str(DRIVER))["main"]
    main.__globals__.update(
        TableError=old.TableError, describe_tables=old.describe_tables,
        run_tables=lambda s, r, e, raw: old.run_tables(s, r, e),
    )
    return main(args)


def put(path, only_k=False):
    for name, rows in [("source.json", "requests"), ("events.json", "events")]:
        data = json.loads((DEMO / "second" / name).read_bytes())
        if only_k:
            data.update(window="W03", count=4)
            data[rows] = data[rows][4:]
            if rows == "requests":
                del data["groups"]["J"]
            else:
                for seq, item in enumerate(data[rows], 1):
                    item["seq"] = seq
        (path / name).write_text(json.dumps(data), encoding="ascii")


class Migration(unittest.TestCase):
    def setUp(self):
        work = TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.window = Path(work.name)
        self.app = runpy.run_path(str(DRIVER))

    def compare(self, window, status):
        pages = []
        for options in MODES:
            result = []
            for start in ([__file__, "--original"], [DRIVER]):
                run = subprocess.run([sys.executable, "-B", *start, *options, window],
                                     capture_output=True, timeout=25)
                self.assertEqual(run.returncode, status, run.stderr)
                self.assertEqual(bool(run.stdout), status == 0)
                self.assertEqual(bool(run.stderr), status != 0)
                result.append((run.stdout, run.stderr))
            self.assertEqual(*result)
            pages.append(result[1][0 if status == 0 else 1])
        return pages

    def test_all_views_and_frozen_output(self):
        put(self.window, only_k=True)
        total = sha256()
        for window in (DEMO / "first", DEMO / "second", DEMO / "first", self.window):
            for page in self.compare(window, 0):
                total.update(len(page).to_bytes(4, "big") + page)
        self.assertEqual(total.hexdigest(), ORIGINAL)

    def test_empty_partial_and_conflicts(self):
        self.compare(self.window, 2)
        put(self.window)
        path = self.window / "events.json"
        data = json.loads(path.read_bytes())
        events = data["events"]
        events[0]["role"], events[1]["role"] = events[1]["role"], events[0]["role"]
        path.write_text(json.dumps(data), encoding="ascii")
        self.compare(self.window, 2)
        # 完整且全为必做，仍应交付汇总和原序清单。
        for name, key in (("source.json", "requests"), ("events.json", "events")):
            file = self.window / name
            item = json.loads(file.read_bytes())
            for row in item[key]:
                row["role"] = "required"
            file.write_text(json.dumps(item), encoding="ascii")
        self.compare(self.window, 0)
        put(self.window)
        data = json.loads(path.read_bytes())
        for row, change in zip(data["events"], ({"result": "truncated"}, {"role": None}, {"result": "failed"})):
            row.update(change)
        data["events"][4]["query"]["version"] = None
        path.write_text(json.dumps(data), encoding="ascii")
        self.compare(self.window, 3)
        with patch.object(tables, "HELPER", self.window / "missing"):
            self.assertEqual(self.app["run"]([str(self.window)])[0], 2)
        for row in data["events"]:
            row["result"] = "failed"
        path.write_text(json.dumps(data), encoding="ascii")
        self.compare(self.window, 3)
        for name, fields in (("source.json", {"groups": {}, "requests": []}), ("events.json", {"events": []})):
            path = self.window / name
            data = json.loads(path.read_bytes())
            data.update(count=0, **fields)
            path.write_text(json.dumps(data), encoding="ascii")
        self.compare(self.window, 0)

    def test_missing_or_stale_artifacts_never_fall_back(self):
        window = str(DEMO / "second")
        for module, attr, bad, reason in (
            (tables, "HELPER", self.window / "missing", "找不到仓内 agent_review_handoff"),
            (tables, "PROGRAMS", self.window, "源码读取失败"),
            (protocol, "PROFILE", self.window / "missing", "交接登记读取失败"),
            (protocol, "PROFILE", DEMO / "second/source.json", "交接登记不符"),
            (protocol, "GENERATOR", "sha256:" + "0" * 64, "程序身份不符"),
        ):
            with self.subTest(attr=attr), patch.object(module, attr, bad):
                run = self.app["run"]
                self.assertEqual(run(["--source-only", window])[0], 0)
                code, message = run([window])
                self.assertEqual(code, 2)
                self.assertIn(reason, message)
                self.assertNotIn(str(self.window), message)

    def test_raw_snapshot_changes_context_without_reopening(self):
        put(self.window)
        path = self.window / "events.json"
        before = path.read_bytes()
        send = Pipe.send
        opened = []

        def capture(pipe, raw, *, last=False):
            frame = json.loads(raw[4:])
            if frame["step"] == "Open":
                opened.append(frame)
            send(pipe, raw, last=last)

        # 复用标识只为隔离文件原字节的影响。投影之后换文件不得影响本次关联。
        with patch.object(Pipe, "send", capture), patch.object(protocol.secrets, "token_hex", return_value="a" * 32):
            def once():
                code, page = self.app["run"]([str(self.window)])
                self.assertEqual(code, 0, page)
                return page

            reference = once()
            project = tables.project

            def change(events):
                path.write_bytes(before + b"\n")
                return project(events)

            with patch.object(tables, "project", change):
                self.assertEqual(once(), reference)
            self.assertEqual(once(), reference)
        self.assertEqual(opened[0], opened[1])
        self.assertNotEqual(opened[1]["context"], opened[2]["context"])
        self.assertEqual(opened[1]["rows"], opened[2]["rows"])

    def test_cancellation_and_exit_cannot_publish(self):
        main = self.app["main"]
        path = str(DEMO / "first")
        send = Pipe.send
        finish = Pipe.finish
        for failure in ("before", "after", "status"):
            channels, output = [], []

            def intercept(pipe, packet, *, last=False):
                if last:
                    channels.append(pipe)
                    if failure == "before":
                        raise KeyboardInterrupt
                send(pipe, packet, last=last)
                if last and failure == "after":
                    raise KeyboardInterrupt

            def wrong_status(pipe):
                self.assertEqual(finish(pipe), 0)
                return 1

            def write(fd, message):
                output.append((fd, message))

            with patch.object(Pipe, "send", intercept), patch.object(Pipe, "finish", wrong_status), \
                    patch.dict(main.__globals__, write_utf8=write):
                self.assertEqual(main([path]), 2)
            self.assertEqual(len(channels), 1)
            self.assertTrue(channels[0].reaped)
            self.assertEqual(len(output), 1)
            self.assertEqual(output[0][0], 2)
            self.assertIn("退出状态不符" if failure == "status" else "已取消", output[0][1])
        self.assertEqual(self.app["run"]([path])[0], 0)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--original"]:
        sys.exit(original(sys.argv[2:]))
    unittest.main()

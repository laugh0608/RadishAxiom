#!/usr/bin/env python3
"""在临时构建副本中分别观察放行消息与目标重放次数，另改旧 rax 的展示作对照。"""
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import agent_review_tables as tables
import agent_review_text_baseline as legacy
from agent_review_transport import Pipe


ROOT = Path(__file__).resolve().parents[1]
IR = Path("crates/axiom-ir")
DEMO = ROOT / IR / "examples/rax/review"
DRIVER = runpy.run_path(str(ROOT / "scripts/agent-review.py"))
PROFILE = json.loads((ROOT / "contracts/agent-review-handoff/v0.1/profile.json").read_bytes())
TALLY, SELECT = (PROFILE["stages"][key]["target"] for key in ("tally", "select"))
# 对照改版用原 rax check 分别重取的完整保证。不能从被测的 Bound 或 Error 读取预期。
BAD_COUNT = "sha256:47f582813ed0449391e9537d5655affc769284d4fddfcc95edc0f1538083f27a"
BAD_REVISIT = "sha256:e2c3d04ffb3d1de24bf16139eb9ffb8b33c40544a9e9b03e88ead0db4a155e5c"
BAD_PRE = "sha256:e9a440b19ba852442ab73f896d6dc141f82c0a4cd7a6d713b6a247a7cb1e12b3"
SENT = ("Open", "Prepare", "Go")
TRIAL = "RAX_REVIEW_DISPLAY_TRIAL"


def replace_once(file, old, new):
    text = file.read_text(encoding="utf-8")
    if text.count(old) != 1:
        raise AssertionError(f"{file.name} 探针定位失败")
    file.write_text(text.replace(old, new), encoding="utf-8")


def build(tmp):
    # 复用锁定工作区和编译时引用的原件，不复制仓库历史、target 或本机配置。
    for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        shutil.copyfile(ROOT / name, tmp / name)
    for name in ("crates", "docs/adr", "docs/evidence", "docs/ir", "docs/query",
                 "contracts/execution-profiles/v0.1", "contracts/agent-review-handoff/v0.1"):
        shutil.copytree(ROOT / name, tmp / name)

    # 沿用库测试的精确计数点。日志只含实际进程号和目标，无应用输入，也不接入管道。
    anchor = "    tests::preview_conflict::entered();"
    replace_once(tmp / IR / "src/replay.rs", anchor, anchor + """
    {
        use std::io::Write;
        let mut log = std::fs::OpenOptions::new().append(true)
            .open(concat!(env!("CARGO_MANIFEST_DIR"), "/entered.log")).unwrap();
        writeln!(log, "{} {}", std::process::id(), input.obligation_id).unwrap();
    }""")
    (tmp / IR / "entered.log").touch()

    # 同一份 rax 副本运行基线和六种扰动。只在已经完成重放后改变最终写出的文字。
    main = tmp / IR / "examples/rax/main.rs"
    anchor = '    eprintln!("离线重放 · {status} · 仅限给定输入，未求解");'
    replace_once(main, anchor, """
    let id = compiled.guarantee()?.id();
    let trial = env::var("RAX_REVIEW_DISPLAY_TRIAL").unwrap_or_default();
    let mode = trial.split_once('/').filter(|(goal, _)| *goal == id).map(|(_, mode)| mode);
    let status = if mode == Some("word") { "此次输入未违反保证" } else { status };
""" + anchor)
    replace_once(main, "        out.write_all(terminal.output().as_bytes())?;", r"""
        let text = terminal.output();
        match mode {
            Some("space") => out.write_all(text.replace("  ", " ").as_bytes())?,
            Some("order") => for row in text.lines() {
                let mut cols: Vec<_> = row.split("  ").collect();
                cols.swap(1, 2);
                writeln!(out, "{}", cols.join("  "))?;
            }
            _ => out.write_all(text.as_bytes())?,
        }""")
    target = tmp / "build"
    subprocess.run(["cargo", "+1.97.1-aarch64-apple-darwin", "build", "--locked", "--offline",
                    "-p", "radishaxiom-ir", "--example", "rax", "--example", "agent_review_handoff",
                    "--target-dir", target], check=True, cwd=tmp, env=dict(os.environ, CARGO_INCREMENTAL="0"))
    return target / "debug/examples"


def encode(data):
    return json.dumps(data, separators=(",", ":"), sort_keys=True).encode("ascii")


def packet(data):
    body = encode(data)
    return len(body).to_bytes(4, "big") + body


def window(directory, name, bucket=None, ordinary=None, code=None):
    source, received = (json.loads((DEMO / name / filename).read_bytes())
                        for filename in ("source.json", "events.json"))
    if bucket:
        source["groups"] = {bucket: source["groups"][bucket]}
        source["requests"] = [r for r in source["requests"] if r["bucket"] == bucket]
        received["events"] = [r for r in received["events"] if r["bucket"] == bucket]
        for seq, event in enumerate(received["events"], 1):
            event["seq"] = seq
    if ordinary:
        # 100 条按文本主键的实际次序赋用途，E100 在 E10 与 E11 之间。
        ids = sorted(f"E{i:02}" for i in range(1, 101))
        event = received["events"][0]
        source["requests"], received["events"] = [], []
        for i, eid in enumerate(ids):
            row = dict(eid=eid, bucket=bucket, role="ordinary" if ordinary(i) else "required")
            source["requests"].append(row)
            received["events"].append(dict(event, seq=i + 1, **row))
    source["count"] = received["count"] = len(received["events"])
    if code:
        source["window"] = received["window"] = code
    (directory / "source.json").write_bytes(encode(source))
    (directory / "events.json").write_bytes(encode(received))
    return directory


class Probe(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        directory = TemporaryDirectory()
        cls.addClassCleanup(directory.cleanup)
        cls.tmp = Path(directory.name)
        examples = build(cls.tmp)
        cls.log = cls.tmp / IR / "entered.log"
        for module, field, file in ((tables, "HELPER", "agent_review_handoff"), (legacy, "RAX", "rax")):
            override = patch.object(module, field, examples / file)
            override.start()
            cls.addClassCleanup(override.stop)

    def trial(self, path, *, status=0, sent=SENT, targets=(TALLY, SELECT), fault=None, options=(), sizes=None):
        """分别核对父进程发送动作、实际进入同一辅助进程的目标、外层交付。"""
        before = self.log.stat().st_size
        children, messages, injected = [], {}, []
        spawn, send, receive = subprocess.Popen, Pipe.send, Pipe.receive

        def start(*args, **kwargs):
            child = spawn(*args, **kwargs)
            children.append(child)
            return child

        def remember(raw):
            self.assertEqual(len(raw), 4 + int.from_bytes(raw[:4], "big"))
            body = json.loads(raw[4:])
            self.assertNotIn(body["step"], messages)
            messages[body["step"]] = body
            if sizes is not None:
                sizes[body["step"]] = len(raw)
            return body

        def transmit(pipe, raw, *, last=False):
            body = remember(raw)
            step = body["step"]
            if fault == "Prepare" and step == "Prepare":
                injected.append(fault)
                raw = packet(dict(body, previous="sha256:" + "0" * 64))
            if step != "Go" or fault not in ("缺 Go", "截断 Go", "尾字节", "错用途"):
                return send(pipe, raw, last=last)

            # 破坏实际写给子进程的字节，父进程仍按完整发出 Go 等待终帧。
            write = os.write
            payload = {"缺 Go": b"", "截断 Go": raw[:-1], "尾字节": raw + b"!",
                       "错用途": packet(dict(body, purpose="diagnose"))}[fault]

            def damage(fd, data):
                self.assertEqual((fd, bytes(data)), (pipe.proc.stdin.fileno(), raw))
                self.assertEqual(write(fd, payload), len(payload))
                injected.append(fault)
                return len(data)

            with patch.object(os, "write", damage):
                return send(pipe, raw, last=last)

        def read(pipe):
            raw = receive(pipe)
            body = remember(raw)
            if body["step"] != fault:
                return raw
            if fault == "Bound":
                body["mapping"].update(calls={"same": "normal"}, normal={"same": "calls"})
            else:
                rows = body["rows"]
                if fault == "Summary":
                    rows["summary"][0]["calls"] = "5"
                elif fault == "Result":
                    self.assertEqual(rows["review"].pop()["bucket"], "K")
                body["rows_digest"] = "sha256:" + hashlib.sha256(encode(rows)).hexdigest()
            injected.append(fault)
            return packet(body)

        with patch.object(subprocess, "Popen", start), patch.object(Pipe, "send", transmit), \
                patch.object(Pipe, "receive", read):
            code, report = DRIVER["run"]([*options, str(path)])

        self.assertEqual(injected, [fault] if fault else [])
        self.assertEqual(code, status, report)
        self.assertEqual(tuple(step for step in messages if step in SENT), sent)
        self.assertEqual(len(children), int(bool(sent)))
        if children:
            self.assertEqual(list(map(Path, children[0].args)), [tables.HELPER])
            self.assertIsNotNone(children[0].returncode)
        entries = self.log.read_bytes()[before:].decode("ascii").splitlines()
        self.assertEqual(entries, [f"{children[0].pid} {target}" for target in targets])
        if code in (1, 2):
            self.assertEqual(len(report.splitlines()), 1)
        # 排除每次必变的关联字段，再比较实际两表、两输入、所有绑定和观察。
        fixed = {step: {k: v for k, v in body.items() if k not in ("call", "previous", "context")}
                 for step, body in messages.items()}
        return report, fixed

    def test_view_sequence(self):
        only_k = window(self.tmp, "second", "K", code="W03")
        for path, keys in ((DEMO / "first", "AB"), (DEMO / "second", "JK"),
                           (DEMO / "first", "AB"), (only_k, "K")):
            with self.subTest(keys=keys):
                _, fixed = self.trial(path)
                self.assertEqual([r["bucket"] for r in fixed["Result"]["rows"]["review"]], list(keys))
                for option in ("--all", "--tables"):
                    self.assertEqual(self.trial(path, options=(option,))[1], fixed)

    def test_stale_window(self):
        replies = {}
        receive = Pipe.receive

        def save(pipe):
            raw = receive(pipe)
            replies[json.loads(raw[4:])["step"]] = raw
            return raw

        with patch.object(Pipe, "receive", save):
            self.trial(DEMO / "second")
        path = window(self.tmp, "second", code="W99")
        for step, sent in (("Summary", SENT[:1]), ("Bound", SENT[:2])):
            def stale(pipe):
                raw = receive(pipe)
                fresh = json.loads(raw[4:])
                if fresh["step"] != step:
                    return raw
                old = json.loads(replies[step][4:])
                self.assertEqual(fresh["rows"], old["rows"])
                self.assertNotEqual(fresh["context"], old["context"])
                return replies[step]

            with patch.object(Pipe, "receive", stale):
                _, trace = self.trial(path, status=2, sent=sent, targets=(TALLY,))
                self.assertIn(step, trace)

    def test_rejection_and_gates(self):
        path = window(self.tmp, "second")
        baseline = self.trial(path)
        self.trial(path, options=("--source-only",), sent=(), targets=())
        with patch.object(tables, "project", return_value=b'{"events":[]}'):
            self.trial(path, status=2, sent=(), targets=())
        received = json.loads((path / "events.json").read_bytes())
        first, second = received["events"][:2]
        first["role"], second["role"] = second["role"], first["role"]
        (path / "events.json").write_bytes(encode(received))
        self.trial(path, status=2, sent=(), targets=())
        window(self.tmp, "second")
        self.trial(path, status=2, sent=SENT[:1], targets=(TALLY,), fault="Summary")
        for fault in ("Prepare", "Bound"):
            self.trial(path, status=2, sent=SENT[:2], targets=(TALLY,), fault=fault)
        for fault in ("缺 Go", "截断 Go", "尾字节", "错用途"):
            with self.subTest(fault=fault):
                self.trial(path, status=2, targets=(TALLY,), fault=fault)
        self.trial(path, status=2, fault="Result")
        self.assertEqual(baseline, self.trial(path))
        self.trial(window(self.tmp, "first", "A"), status=2, sent=SENT[:2], targets=(TALLY,), fault="Bound")

    def test_changed_target(self):
        with patch.object(tables, "PROGRAMS", self.tmp):
            # 首段改版不交付，连第二段文件都不存在时仍须保留首段诊断。
            tally = self.tmp / "tally.rax"
            select = self.tmp / "select.rax"
            shutil.copyfile(DEMO / tally.name, tally)
            replace_once(tally, "normal: sum(ordinary)", "normal: count()")
            for sent, targets in ((SENT[:1], (BAD_COUNT,)), (SENT, (TALLY, BAD_REVISIT))):
                if len(targets) == 2:
                    shutil.copyfile(DEMO / tally.name, tally)
                    shutil.copyfile(DEMO / select.name, select)
                    replace_once(select, "revisit: g.normal - g.first", "revisit: g.calls - g.first")
                for key, status, outcome in (("A", 2, "TargetNotViolated"), ("B", 1, "TargetViolated")):
                    path = window(self.tmp, "first", key)
                    _, trace = self.trial(path, status=status, sent=sent, targets=targets)
                    if len(targets) == 2:
                        self.assertEqual(trace["Go"]["purpose"], "diagnose")
                    self.assertEqual(trace["Error"]["trace"]["record"]["outcome"], outcome)
            shutil.copyfile(DEMO / select.name, select)
            replace_once(select, "g.first <= g.calls", "g.calls <= g.first")
            _, trace = self.trial(DEMO / "first", status=2, targets=(TALLY, BAD_PRE))
            self.assertEqual(trace["Error"]["trace"]["record"]["outcome"], "PreRejected")

    def test_hundred(self):
        for ordinary, stage in ((lambda i: i >= 34, None), (lambda i: i % 3 != 0, "Output"),
                                (lambda i: i < 66, "Evaluation"), (lambda i: True, "Evaluation")):
            path = window(self.tmp, "second", "J", ordinary)
            sizes = {}
            if stage:
                report, trace = self.trial(path, status=2, sent=SENT[:1], targets=(TALLY,), sizes=sizes)
                self.assertIn(f"资源超限（{stage} / ValueCells）", report)
                self.assertNotIn("record", trace["Error"]["trace"])
                self.assertEqual(sizes, {"Open": 4741, "Error": 1561 if stage == "Output" else 1565})
            else:
                _, trace = self.trial(path, sizes=sizes)
                self.assertEqual(sizes, {"Open": 4741, "Summary": 2284, "Prepare": 332,
                                         "Bound": 2113, "Go": 264, "Result": 2316})
                first, second = (trace[step]["record"] for step in ("Summary", "Result"))
                self.assertEqual(first["observation"],
                                 "sha256:5eaa0a03282d6a0097d52b2b592b2e0734438d5861878d243531f2deb7ea4b50")
                self.assertEqual(second["observation"],
                                 "sha256:9f9a7c8ebb69b0e8713b206d017577b0933fb0866256a63be5915201eea2cade")
                totals = [first["usage"], first["total"], trace["Bound"]["first_total"],
                          second["usage"], second["total"]]
                self.assertEqual([(int(u["value_cells"]), int(u["output_bytes"])) for u in totals],
                                 [(989700, 1783), (989731, 1862), (989738, 1944), (4298, 1752), (4339, 1850)])
                self.assertEqual(trace["Result"]["rows"]["review"],
                                 [{"bucket": "J", "protected_count": "34", "revisit": "65"}])
        self.trial(DEMO / "second")

    def test_order_and_budget_edges(self):
        # 与库内逐个 k 的核算分开，观察普通进程的放行和拒绝。
        for k, stage in ((12, "Evaluation"), (13, "Output"), (18, "Output"), (19, None)):
            path = window(self.tmp, "second", "J", lambda i: k - 10 <= i < k + 56)
            if stage:
                report, _ = self.trial(path, status=2, sent=SENT[:1], targets=(TALLY,))
                self.assertIn(f"资源超限（{stage} / ValueCells）", report)
            else:
                _, baseline = self.trial(path)
                self.assertEqual(baseline["Bound"]["first_total"]["value_cells"], "999838")
                for name, key in (("source.json", "requests"), ("events.json", "events")):
                    file = path / name
                    data = json.loads(file.read_bytes())
                    data[key].reverse()
                    if key == "events":
                        for index, event in enumerate(data[key], 1):
                            event["seq"] = index
                    file.write_bytes(encode(data))
                _, reordered = self.trial(path)
                self.assertEqual(reordered, baseline)

    def test_display_only(self):
        path = DEMO / "first"
        with patch.dict(os.environ, {TRIAL: ""}):
            baseline = self.trial(path)
            inputs = [encode(baseline[1][step]["rows"]) for step in ("Open", "Bound")]
            source, received, events = DRIVER["read_window"](path)[:3]
            legacy.run_tables(source, received, events)
            for stage, goal, data in zip(("tally", "select"), (TALLY, SELECT), inputs, strict=True):
                code, rows, err = legacy.invoke(stage, data)
                self.assertEqual(code, 0)
                columns = [line.split(b"  ") for line in rows.splitlines()]
                reordered = b"".join(b"  ".join((key, b, a)) + b"\n" for key, a, b in columns)
                wording = err.replace("本次输入".encode(), "此次输入".encode())
                for mode, changed in (("space", (rows.replace(b"  ", b" "), err)),
                                      ("order", (reordered, err)), ("word", (rows, wording))):
                    with self.subTest(stage=stage, mode=mode), patch.dict(os.environ, {TRIAL: goal + "/" + mode}):
                        self.assertNotEqual(changed, (rows, err))
                        self.assertEqual(legacy.invoke(stage, data), (0, *changed))
                        with self.assertRaisesRegex(legacy.TableError, stage + r"\.rax"):
                            legacy.run_tables(source, received, events)
                        self.assertEqual(baseline, self.trial(path))


if __name__ == "__main__":
    unittest.main()

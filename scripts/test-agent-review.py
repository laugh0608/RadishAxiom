#!/usr/bin/env python3
"""通过独立进程核对来源和两段表转换的实际交接。预期手写，不导入驱动。"""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest


DRIVER = Path(__file__).resolve().with_name("agent-review.py")
DEMO = DRIVER.parents[1] / "crates/axiom-ir/examples/rax/review"
MARK = "PRIVATE_SYNTHETIC_MARK"
LIMIT = 65536

FIRST = """来源核对 · 合成窗口 W01 · 完整覆盖
收到 12 条 · 可比 12 条 · 缺口 0 条
E01  A  V01  普通  可比 命中
E02  B  V01  普通  可比 读取完成
E03  A  V01  普通  可比 命中
E04  B  V01  普通  可比 读取完成
E05  B  V01  必做复核  可比 读取完成
E06  C  V01  普通  可比 读取完成
E07  C  V01  必做复核  可比 读取完成
E08  A  V01  普通  可比 命中
E09  D  V01  普通  可比 无匹配
E10  E  V02  普通  可比 命中
E11  F  V02  普通  可比 命中
E12  G  V02  必做复核  可比 读取完成
"""
SECOND = """来源核对 · 合成窗口 W02 · 完整覆盖
收到 8 条 · 可比 8 条 · 缺口 0 条
E01  J  V01  普通  可比 读取完成
E02  J  V01  必做复核  可比 读取完成
E03  J  V01  普通  可比 读取完成
E04  J  V01  普通  可比 读取完成
E05  K  V01  必做复核  可比 读取完成
E06  K  V01  普通  可比 读取完成
E07  K  V01  普通  可比 读取完成
E08  K  V01  必做复核  可比 读取完成
"""
FIRST_TABLES = """tally.rax · 可比请求汇总
A  总数 3  普通 3
B  总数 3  普通 2
C  总数 2  普通 1
D  总数 1  普通 1
E  总数 1  普通 1
F  总数 1  普通 1
G  总数 1  普通 0
select.rax · 普通重复候选
A  重复 2  必做复核 0
B  重复 1  必做复核 1
仅重放给定输入的保证，未求解。
"""
SECOND_TABLES = """tally.rax · 可比请求汇总
J  总数 4  普通 3
K  总数 4  普通 2
select.rax · 普通重复候选
J  重复 2  必做复核 1
K  重复 1  必做复核 2
仅重放给定输入的保证，未求解。
"""


def material(name="first"):
    return tuple(json.loads((DEMO / name / file).read_bytes()) for file in ("source.json", "events.json"))


def encode(obj):
    return json.dumps(obj, ensure_ascii=False).encode()


def put(directory, source, received):
    for name, obj in (("source.json", source), ("events.json", received)):
        (directory / name).write_bytes(obj if isinstance(obj, bytes) else encode(obj))


class WindowCase(unittest.TestCase):
    options = ()
    timeout = 10

    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.case = self.root / MARK
        self.case.mkdir()

    def invoke(self, directory, code=0):
        files = set(self.root.rglob("*"))
        result = subprocess.run([sys.executable, "-B", DRIVER, *self.options, directory], cwd=self.root,
                                capture_output=True, timeout=self.timeout)
        self.assertEqual(set(self.root.rglob("*")), files)
        self.assertNotIn(MARK.encode(), result.stdout + result.stderr)
        self.assertNotIn(b"Traceback", result.stderr)
        self.assertEqual(result.returncode, code, result.stderr)
        if code:
            self.assertEqual(result.stdout, b"")
            return result.stderr.decode()
        self.assertEqual(result.stderr, b"")
        return result.stdout.decode()


class Review(WindowCase):
    options = ("--source-only",)

    def reject(self, source, received, reason):
        put(self.case, source, received)
        err = self.invoke(self.case, 2)
        self.assertTrue(err.startswith("来源核对受阻 · "))
        self.assertIn(reason, err)
        self.assertEqual(len(err.splitlines()), 1)

    def test_windows_and_directory_names(self):
        for name, expected in (("first", FIRST), ("second", SECOND), ("first", FIRST)):
            self.assertEqual(self.invoke(DEMO / name), expected)
            # 同一路径换三次内容，不能按名字或上次结果选择答案。
            source, received = material(name)
            put(self.case, source, received)
            self.assertEqual(self.invoke(self.case), expected)
            self.assertEqual((self.case / "source.json").read_bytes(), encode(source))
            self.assertEqual((self.case / "events.json").read_bytes(), encode(received))
        first, a = material()
        second, b = material("second")
        self.reject(first, b, "窗口")
        self.reject(second, a, "窗口")

    def test_original_operations(self):
        # 直接核对两份手写样例里的条件，避免清单和记录一起漂移。
        first, _ = material()
        second, _ = material("second")
        for bucket, version, term in (("A", "V01", "Q01"), ("D", "V01", "Q02"),
                                      ("E", "V02", "Q01"), ("F", "V02", "Q02")):
            self.assertEqual(first["groups"][bucket], {
                "op": "search", "root": "D01", "term": term, "members": "M01",
                "match": "fixed", "ignore": "none", "version": version, "return": "lines",
            })
        for bucket, offset in (("B", 0), ("C", 64), ("G", 0), ("J", 0), ("K", 64)):
            doc = second if bucket in "JK" else first
            self.assertEqual(doc["groups"][bucket], {
                "op": "read", "file": "F01" if doc is second else "F07",
                "version": "V02" if bucket == "G" else "V01",
                "offset": offset, "length": 64, "return": "bytes",
            })

    def test_identity_and_roles(self):
        source, received = material()
        rows = received["events"]
        rows[3]["role"], rows[4]["role"] = rows[4]["role"], rows[3]["role"]
        self.reject(source, received, "E04 用途冲突")
        source, received = material()
        received["events"][0]["eid"] = "E99"
        self.reject(source, received, "缺少 E01，多出 E99")
        for side in ("events", "requests"):
            source, received = material()
            (received if side == "events" else source)[side][1]["eid"] = "E01"
            self.reject(source, received, "身份重复")
        source, received = material()
        received["events"].pop()
        self.reject(source, received, "声明数")
        received["count"] -= 1
        self.reject(source, received, "缺少 E12")
        source, received = material()
        received["events"][9]["bucket"] = "A"
        self.reject(source, received, "E10 分组不符")
        source["requests"][9]["bucket"] = "A"
        del source["groups"]["E"]
        self.reject(source, received, "E10 查阅条件冲突（version）")

    def test_order_is_explicit(self):
        source, received = material()
        received["events"].reverse()
        put(self.case, source, received)
        self.assertEqual(self.invoke(self.case), FIRST)
        received["events"][0]["seq"] = 1
        self.reject(source, received, "E12 顺序不符")
        # 原顺序可以不同于主键顺序。
        source, received = material()
        source["requests"][0]["eid"] = received["events"][0]["eid"] = "E99"
        put(self.case, source, received)
        self.assertEqual(self.invoke(self.case), FIRST.replace("E01", "E99"))

    def test_group_bijection(self):
        source, received = material()
        source["groups"]["Z"] = dict(reversed(list(source["groups"]["B"].items())))
        source["requests"][4]["bucket"] = received["events"][4]["bucket"] = "Z"
        self.reject(source, received, "拆成多组")
        source, received = material("second")
        for row in source["requests"] + received["events"]:
            row["bucket"] = "J"
        del source["groups"]["K"]
        self.reject(source, received, "E05 查阅条件冲突（offset）")
        source, received = material()
        source["groups"]["H"] = dict(source["groups"]["A"], root="D02")
        self.reject(source, received, "未使用的组")
        # 同版、同词、不同成员集合，单独成组成立，并入旧组须拒绝。
        source, received = material()
        source["groups"]["H"] = dict(source["groups"]["A"], members="M02")
        source["requests"][2]["bucket"] = received["events"][2]["bucket"] = "H"
        received["events"][2]["query"]["members"] = "M02"
        put(self.case, source, received)
        self.assertEqual(self.invoke(self.case), FIRST.replace("E03  A", "E03  H"))
        source["requests"][2]["bucket"] = received["events"][2]["bucket"] = "A"
        del source["groups"]["H"]
        self.reject(source, received, "冲突（members）")

    def test_query_and_result(self):
        for i, key, value in ((0, "root", "D02"), (0, "members", "M02"), (0, "term", "Q02"),
                              (9, "version", "V01"), (1, "file", "F08"), (5, "offset", 0),
                              (1, "length", 63)):
            with self.subTest(field=key):
                source, received = material()
                received["events"][i]["query"][key] = value
                self.reject(source, received, f"冲突（{key}）")
        source, received = material()
        received["events"][1]["query"] = source["groups"]["A"]
        self.reject(source, received, "查阅条件冲突")
        source, received = material()
        received["events"][2]["result"] = "miss"
        self.reject(source, received, "命中状态冲突")
        for i, value in ((0, "read"), (1, "miss"), (1, MARK)):
            source, received = material()
            received["events"][i]["result"] = value
            self.reject(source, received, "操作与结果不符")

    def test_empty_and_incomplete(self):
        self.assertIn("无资料", self.invoke(self.case, 2))
        source, received = material()
        source.update(count=0, requests=[], groups={})
        received.update(count=0, events=[])
        (self.case / "source.json").write_bytes(encode(source))
        self.assertIn("缺少 events.json", self.invoke(self.case, 2))
        put(self.case, source, received)
        self.assertEqual(self.invoke(self.case), "来源核对 · 合成窗口 W01 · 确认空窗口\n收到 0 条 · 可比 0 条 · 缺口 0 条\n")
        for key, bad in (("started", False), ("ended", False), ("truncated", True),
                         ("started", 1), ("ended", 1), ("truncated", 0)):
            self.reject(source, dict(received, **{key: bad}), "窗口" if key != "truncated" else "截断")
        del received["ended"]
        self.reject(source, received, "字段不符")

    def test_partial(self):
        source, received = material()
        rows = received["events"]
        rows[0]["query"]["version"] = None
        rows[1]["role"] = None
        rows[4]["result"] = "failed"
        rows[6]["result"] = "truncated"
        rows[11]["role"] = None
        rows[11]["query"]["version"] = None
        put(self.case, source, received)
        actual = self.invoke(self.case, 3)
        self.assertEqual(actual, FIRST.replace("完整覆盖", "部分覆盖")
                         .replace("可比 12 条 · 缺口 0 条", "可比 7 条 · 缺口 5 条")
                         .replace("E01  A  V01  普通  可比 命中", "E01  A  未知  普通  缺口 缺版本")
                         .replace("E02  B  V01  普通  可比 读取完成", "E02  B  V01  待定  缺口 用途不明")
                         .replace("E05  B  V01  必做复核  可比 读取完成", "E05  B  V01  必做复核  缺口 失败 · 未完成")
                         .replace("E07  C  V01  必做复核  可比 读取完成", "E07  C  V01  必做复核  缺口 单次截断 · 未完成")
                         .replace("E12  G  V02  必做复核  可比 读取完成", "E12  G  未知  必做复核  缺口 缺版本、用途不明 · 待核实"))
        rows[0]["query"]["term"] = "Q02"
        self.reject(source, received, "冲突（term）")
        rows[0]["query"]["term"] = "Q01"
        rows[4]["role"] = "ordinary"
        self.reject(source, received, "用途冲突")
        received["truncated"] = True
        self.reject(source, received, "截断")

    def test_no_comparable_events(self):
        source, received = material("second")
        for row in source["requests"]:
            row["role"] = None
        put(self.case, source, received)
        report = self.invoke(self.case, 3)
        self.assertIn("收到 8 条 · 可比 0 条 · 缺口 8 条", report)
        self.assertIn("E02  J  V01  必做复核  缺口 用途不明 · 待核实", report)
        self.assertNotIn("确认空窗口", report)
        self.assertNotIn("普通", report)

    def test_window_headers(self):
        for field, token in (("window", "W02"), ("scope", "S02"), ("actor", "U02"), ("task", "T02")):
            source, received = material()
            received[field] = token
            self.reject(source, received, field)
            source[field] = received[field] = MARK
            self.reject(source, received, "短号")
        source, received = material()
        self.reject(dict(source, count=12.0), received, "整数")
        self.reject(source, dict(received, count=True), "数量")
        self.reject(source, dict(received, count=-1), "整数")
        self.reject(source, dict(received, count=10**9), "整数")

    def test_fields_and_types(self):
        cases = (
            ("source", {"extra": MARK}, "字段"),
            ("request", {"role": True}, "用途"),
            ("request", {"eid": MARK}, "短号"),
            ("event", {"eid": "E001"}, "短号"),
            ("event", {"bucket": []}, "分组"),
            ("event", {"seq": True}, "顺序"),
            ("event", {"seq": 0}, "顺序"),
            ("event", {"role": MARK}, "用途"),
            ("event", {"query": []}, "查阅条件"),
            ("event", {"query": {MARK: None}}, "操作"),
            ("event", {"result": {}}, "结果"),
            ("search", {"root": "D01\n"}, "短号"),
            ("search", {"members": "M０１"}, "短号"),
            ("search", {"term": MARK}, "短号"),
            ("search", {"match": "regex"}, "参数"),
            ("search", {"ignore": "git"}, "参数"),
            ("search", {"return": "count"}, "返回"),
            ("search", {MARK: "extra"}, "字段"),
            ("read", {"offset": False}, "范围"),
            ("read", {"length": True}, "范围"),
            ("read", {"offset": 1048576}, "范围"),
            ("read", {"length": 0}, "范围"),
            ("read", {"return": MARK}, "返回"),
            ("read", {"version": "V01\t"}, "短号"),
        )
        for target, bad, error in cases:
            with self.subTest(target=target, fields=bad):
                source, received = material()
                rows = received["events"]
                obj = {"source": source, "request": source["requests"][0], "event": rows[0],
                       "search": rows[0]["query"], "read": rows[1]["query"]}[target]
                obj.update(bad)
                self.reject(source, received, error)
        source, received = material()
        del received["events"][0]["query"]["version"]
        self.reject(source, received, "字段")
        self.reject(dict(source, groups={MARK: {}}), received, "短号")

    def test_json_and_file_limits(self):
        source, received = material()
        for raw in (b"\xff", b"{", b"{}{}", b"\xef\xbb\xbf{}"):
            self.reject(raw, received, "UTF-8 或 JSON")
        for n in (5, 3000):
            self.reject(b"[" * n + b"]" * n, received, "JSON 嵌套超过 4 层")
        for raw in (b"NaN", b"Infinity", b"1.0", b"1e100"):
            self.reject(source, raw, "整数")
        self.reject(b'{"PRIVATE_SYNTHETIC_MARK":1,"PRIVATE_SYNTHETIC_MARK":1}', received, "重复")
        nested = encode(received).replace(b'"op":', b'"\\u006fp":"search","op":', 1)
        self.reject(source, nested, "重复")
        self.reject(source, b'{"key": "PRIVATE_SYNTHETIC_MARK"', "JSON")
        put(self.case, encode(source).ljust(LIMIT), encode(received).ljust(LIMIT))
        self.assertEqual(self.invoke(self.case), FIRST)
        self.reject(encode(source).ljust(LIMIT + 1), received, "超过 64 KiB")
        self.reject(source, encode(received).ljust(LIMIT + 1), "超过 64 KiB")

    def test_event_limit(self):
        source, received = material("second")
        del source["groups"]["K"]
        single = received["events"][0]
        for n in (100, 101):
            source.update(count=n, requests=[])
            received.update(count=n, events=[])
            for i in range(1, n + 1):
                row = {"eid": f"E{i:02}", "bucket": "J", "role": "ordinary"}
                source["requests"].append(row)
                received["events"].append(dict(single, seq=i, **row))
            if n == 100:
                put(self.case, source, received)
                lines = self.invoke(self.case).splitlines()
                self.assertEqual(len(lines), 102)
                self.assertEqual(lines[1], "收到 100 条 · 可比 100 条 · 缺口 0 条")
                self.assertTrue(lines[-1].startswith("E100  J"))
            else:
                self.reject(source, received, "超过 100 条")

    def test_regular_files_only(self):
        original = self.root / "original"
        original.mkdir()
        put(original, *material())
        (self.case / "source.json").symlink_to(original / "source.json")
        self.assertIn("普通文件", self.invoke(self.case, 2))
        link = self.root / "link"
        link.symlink_to(original, target_is_directory=True)
        self.assertIn("目录不可读", self.invoke(link, 2))
        pipe = self.root / "pipe"
        pipe.mkdir()
        os.mkfifo(pipe / "source.json")
        self.assertIn("普通文件", self.invoke(pipe, 2))

    def test_output_errors(self):
        cmd = [sys.executable, "-B", DRIVER, "--source-only", DEMO / "first"]
        result = subprocess.run(cmd, env=dict(os.environ, PYTHONIOENCODING="ascii"),
                                cwd=self.root, capture_output=True, timeout=10)
        self.assertEqual((result.returncode, result.stdout, result.stderr), (0, FIRST.encode(), b""))
        reader, writer = os.pipe()
        os.close(reader)
        with os.fdopen(writer, "wb") as sink:
            result = subprocess.run(cmd, cwd=self.root, stdout=sink, stderr=subprocess.PIPE, timeout=10)
        self.assertEqual((result.returncode, result.stderr), (2, "来源核对结果写出失败\n".encode()))


class Tables(WindowCase):
    timeout = 25  # 两段程序各有 10 秒期限，另留启动和写出时间。

    def test_two_windows_and_return(self):
        for name, expected in (("first", FIRST + FIRST_TABLES), ("second", SECOND + SECOND_TABLES),
                               ("first", FIRST + FIRST_TABLES)):
            self.assertEqual(self.invoke(DEMO / name), expected)
            source, received = material(name)
            received["events"].reverse()
            put(self.case, source, received)
            self.assertEqual(self.invoke(self.case), expected)
        put(self.case, source, material("second")[1])
        self.assertIn("来源核对受阻", self.invoke(self.case, 2))

    def test_gaps_and_exhausted_subset(self):
        source, received = material()
        rows = received["events"]
        rows[0]["query"]["version"] = None
        rows[4]["result"] = "failed"
        source["requests"][11]["role"] = None
        put(self.case, source, received)
        report = self.invoke(self.case, 3)
        self.assertIn("收到 12 条 · 可比 9 条 · 缺口 3 条", report)
        self.assertIn("E05  B  V01  必做复核  缺口 失败 · 未完成", report)
        self.assertIn("E12  G  V02  必做复核  缺口 用途不明 · 待核实", report)
        expected = (FIRST_TABLES.replace("A  总数 3  普通 3", "A  总数 2  普通 2")
                    .replace("B  总数 3", "B  总数 2").replace("G  总数 1  普通 0\n", "")
                    .replace("A  重复 2", "A  重复 1").replace("必做复核 1", "必做复核 0"))
        self.assertTrue(report.endswith(expected), report)
        for row in rows:
            row["role"] = None
        put(self.case, source, received)
        report = self.invoke(self.case, 3)
        self.assertIn("部分覆盖", report)
        self.assertIn("没有可比事件", report)
        self.assertNotIn("确认空窗口", report)

    def test_empty_and_no_candidates(self):
        source, received = material("second")
        for row in source["requests"] + received["events"]:
            row["role"] = "required"
        put(self.case, source, received)
        report = self.invoke(self.case)
        self.assertIn("J  总数 4  普通 0\nK  总数 4  普通 0\n", report)
        self.assertIn("可比范围内无候选", report)
        source.update(count=0, groups={}, requests=[])
        received.update(count=0, events=[])
        put(self.case, source, received)
        report = self.invoke(self.case)
        self.assertIn("确认空窗口", report)
        self.assertIn("没有可比事件", report)

    def test_same_bucket_budget(self):
        source, received = material("second")
        del source["groups"]["K"]
        single = received["events"][0]
        for stage in ("Evaluation", "Output"):
            source.update(count=100, requests=[])
            received.update(count=100, events=[])
            for i in range(1, 101):
                role = "required" if stage == "Output" and i % 3 == 0 else "ordinary"
                row = {"eid": f"E{i:02}", "bucket": "J", "role": role}
                source["requests"].append(row)
                received["events"].append(dict(single, seq=i, **row))
            put(self.case, source, received)
            self.assertEqual(self.invoke(self.case, 2), f"表转换受阻 · tally.rax · 资源超限（{stage} / ValueCells）\n")


if __name__ == "__main__":
    unittest.main()

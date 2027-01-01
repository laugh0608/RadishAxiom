#!/usr/bin/env python3
"""旧路径独立回归。仍实际调用两次 rax，保留对展示行和诊断的严格检查。"""
import json
import runpy
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import agent_review_text_baseline as tables


DRIVER = runpy.run_path(str(Path(__file__).with_name("agent-review.py")))
DRIVER["run"].__globals__.update(
    TableError=tables.TableError,
    run_tables=lambda source, received, events, raw: tables.run_tables(source, received, events),
    describe_tables=tables.describe_tables,
)
FIRST = tables.PROGRAMS / "first"
MARK = b"PRIVATE_SYNTHETIC_MARK"
SCOPE = " · 窗口 W01 · 收到 12 条 · 可比 12 条 · 缺口 0 条\n"


class Transfer(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # 采集一次真实返回，再分别破坏诊断和行。没有手写的成功路径替身。
        with patch.object(tables, "invoke", wraps=tables.invoke) as calls:
            code, report = DRIVER["run"]([str(FIRST)])
            if code or calls.call_count != 2:
                raise AssertionError(report)
        cls.payloads = dict(call.args for call in calls.call_args_list)
        cls.results = {stage: tables.invoke(stage, data) for stage, data in cls.payloads.items()}

    def blocked(self, stage, result, reason):
        def altered(name, data):
            self.assertEqual(data, self.payloads[name])
            return result if name == stage else self.results[name]

        with patch.object(tables, "invoke", side_effect=altered) as calls:
            code, message = DRIVER["run"]([str(FIRST)])
        self.assertEqual([c.args[0] for c in calls.call_args_list],
                         ["tally"] if stage == "tally" else ["tally", "select"])
        self.assertEqual(code, 2, message)
        self.assertIn(stage + ".rax · " + reason, message)
        self.assertTrue(message.endswith(SCOPE), message)
        self.assertEqual(len(message.splitlines()), 1)
        self.assertNotIn(MARK.decode(), message)

    def trace(self, window, *options):
        trace = []
        invoke = tables.invoke

        def record(stage, data):
            result = invoke(stage, data)
            trace.append((stage, data, result))
            return result

        with patch.object(tables, "invoke", side_effect=record):
            code, report = DRIVER["run"]([*options, str(tables.PROGRAMS / window)])
        self.assertEqual(code, 0, report)
        self.assertEqual([entry[0] for entry in trace], ["tally", "select"])
        return trace

    def test_second_window_handoff(self):
        # W02 手算，独立于驱动的投影、编码、参数绑定和读回逻辑。
        (_, events, tally), (_, summary, select) = self.trace("second", "--tables")
        self.assertEqual(events, (
            b'{"events":[{"bucket":"J","eid":"E01","ordinary":"1"},'
            b'{"bucket":"J","eid":"E02","ordinary":"0"},'
            b'{"bucket":"J","eid":"E03","ordinary":"1"},'
            b'{"bucket":"J","eid":"E04","ordinary":"1"},'
            b'{"bucket":"K","eid":"E05","ordinary":"0"},'
            b'{"bucket":"K","eid":"E06","ordinary":"1"},'
            b'{"bucket":"K","eid":"E07","ordinary":"1"},'
            b'{"bucket":"K","eid":"E08","ordinary":"0"}]}'))
        self.assertEqual(tally[:2], (0, b'bucket="J"  calls=4  normal=3\nbucket="K"  calls=4  normal=2\n'))
        self.assertEqual(summary, (
            b'{"summary":[{"bucket":"J","calls":"4","first":"1","minimum":"2","normal":"3"},'
            b'{"bucket":"K","calls":"4","first":"1","minimum":"2","normal":"2"}]}'))
        self.assertEqual(select[:2], (0, b'bucket="J"  protected_count=1  revisit=2\n'
                                        b'bucket="K"  protected_count=2  revisit=1\n'))
        for diagnostic, target in (
            (tally[2], "ae38adc2c2c9c73535f6f75e970bdd6dfcfbd3313d2ebbaf65cb71df083d7283"),
            (select[2], "94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c"),
        ):
            self.assertRegex(diagnostic.decode(), r"\A离线重放 · 本次输入未违反保证 · 仅限给定输入，未求解\n"
                             r"保证 [1-9][0-9]*:[1-9][0-9]*  sha256:" + target + r"\n\Z")

    def test_presentation_only_changes_block_text_handoff(self):
        # 只改真实返回的排版或措辞。保留数值、字段名和目标，旧路径应在对应阶段停止。
        for stage, columns, reversed_columns in (
            ("tally", b"calls=3  normal=2", b"normal=2  calls=3"),
            ("select", b"protected_count=1  revisit=1", b"revisit=1  protected_count=1"),
        ):
            code, raw, err = self.results[stage]
            self.assertEqual(code, 0)
            self.assertEqual(raw.count(columns), 1)
            for changed in (raw.replace(b'bucket="B"  ', b'bucket="B" '),
                            raw.replace(columns, reversed_columns)):
                self.assertNotEqual(changed, raw)
                self.blocked(stage, (code, changed, err), "结果列")
            wording = err.replace("本次输入".encode(), "此次输入".encode())
            self.assertNotEqual(wording, err)
            self.blocked(stage, (code, raw, wording), "成功诊断或保证目标不符")

    def test_view_does_not_change_either_call(self):
        # 记录每次真实调用的输入、退出码和两路输出，防止把阈值下推到程序或交接参数。
        for window in ("first", "second"):
            traces = [self.trace(window, *options) for options in ([], ["--all"], ["--tables"])]
            self.assertEqual(traces[0], traces[1])
            self.assertEqual(traces[0], traces[2])
            # 库测试内的跨语言对照只保存公开可比投影。字节必须来自本次已核对的原件。
            fixture = tables.ROOT / "crates/axiom-ir/tests/fixtures/agent-review" / f"{window}.json"
            self.assertEqual(fixture.read_bytes(), traces[0][0][1] + b"\n")
            rows = json.loads(traces[0][1][1])["summary"]
            self.assertEqual({(row["first"], row["minimum"]) for row in rows}, {("1", "2")})

    def test_unreadable_or_incomplete_rows(self):
        for stage, (_, raw, err) in self.results.items():
            lines = raw.splitlines(keepends=True)
            for bad, reason in (
                (lines[0] + raw, "结果键重复"), (b"".join(reversed(lines)), "结果键重复"),
                (raw.replace(b"bucket", MARK, 1), "结果列"), (raw.replace(b'="A"', b'="\xff"'), "结果列"),
                (raw.replace(b"=", b"=0", 1), "结果列"), (raw.replace(b"=1", b"=01"), "结果列"),
                (raw.replace(b"\n", b"\r\n"), "结果列"), (raw + b"\n", "结果列"),
                (raw.rstrip(), "结果行未结束"), (raw * 51, "结果行未结束或超出容量"),
            ):
                with self.subTest(stage=stage, reason=reason):
                    self.blocked(stage, (0, bad, err), reason)
            extra = lines[0].replace(b'bucket="A"', b'bucket="Z"')
            for bad in (b"", b"".join(lines[:-1]), raw + extra):
                reason = "汇总键集" if stage == "tally" else "候选键集"
                self.blocked(stage, (0, bad, err), reason)

    def test_wrong_counts_and_columns(self):
        _, raw, err = self.results["tally"]
        self.blocked("tally", (0, raw.replace(b"calls=3  normal=3", b"normal=3  calls=3"), err), "结果列")
        self.blocked("tally", (0, raw.replace(b"calls=3", b"calls=4", 1), err), "汇总次数不守恒")
        # 互换 A 和 B 的普通次数，两个总数与全部键都不变。
        swap = raw.replace(b"normal=2", b"normal=3").replace(b"normal=3", b"normal=2", 1)
        self.blocked("tally", (0, swap, err), "分组次数不符")
        _, raw, err = self.results["select"]
        for bad in (raw.replace(b"revisit=2", b"revisit=1"), raw.replace(b"protected_count=1", b"protected_count=0")):
            self.blocked("select", (0, bad, err), "候选键集、复核或重复次数不符")

    def test_projection_and_policy(self):
        for stage, key, value, reason in (
            ("tally", b'"ordinary":"1"', b'"ordinary":"0"', "可比事件投影不符"),
            ("select", b'"first":"1"', b'"first":"2"', "策略参数交接不符"),
            ("select", b'"minimum":"2"', b'"minimum":"3"', "策略参数交接不符"),
            ("select", b'"calls":"3"', b'"calls":"2"', "汇总明细"),
        ):
            data = self.payloads[stage].replace(key, value, 1)
            with patch.object(tables, "project" if stage == "tally" else "bind", return_value=data), \
                    patch.object(tables, "invoke", return_value=self.results["tally"]) as calls:
                code, message = DRIVER["run"]([str(FIRST)])
            self.assertEqual(calls.call_count, 0 if stage == "tally" else 1)
            self.assertEqual(code, 2)
            self.assertIn(reason, message)

    def test_diagnostics(self):
        with self.assertRaisesRegex(tables.TableError, "tally.rax · 输入拒绝"):
            tables.replay("tally", b'{"events":[{"eid":"E01","bucket":"A","ordinary":"2"}]}')
        with self.assertRaisesRegex(tables.TableError, "select.rax · 前提拒绝，未执行转换"):
            tables.replay("select", b'{"summary":[{"bucket":"A","calls":"1","normal":"2","first":"1","minimum":"2"}]}')
        _, raw, err = self.results["select"]
        for bad in (err + MARK, err[:-1], self.results["tally"][2]):
            self.blocked("select", (0, raw, bad), "成功诊断或保证目标不符")
        self.blocked("select", (0, raw, b"\xff"), "诊断编码无效")
        self.blocked("select", (2, raw, err), "失败时出现结果行")
        self.blocked("select", (-9, b"", MARK), "重放异常退出")
        self.blocked("select", (1, b"", "离线重放 · 本次输入违反保证 · ".encode()), "重放异常退出")
        no_reason = err.decode().replace("未违反", "违反").encode()
        self.blocked("select", (1, b"", no_reason), "重放异常退出")

    def test_true_violation_and_translation_error(self):
        with TemporaryDirectory() as directory:
            path = Path(directory)
            (path / "tally.rax").write_bytes((tables.PROGRAMS / "tally.rax").read_bytes())
            original = (tables.PROGRAMS / "select.rax").read_text(encoding="utf-8")
            wrong = original.replace("revisit: g.normal - g.first", "revisit: g.calls - g.first")
            with patch.object(tables, "PROGRAMS", path):
                (path / "select.rax").write_text(wrong, encoding="utf-8")
                self.assertEqual(DRIVER["run"]([str(FIRST)]), (1, "表转换受阻 · select.rax · 本次输入违反保证" + SCOPE))
                (path / "select.rax").write_bytes(MARK)
                self.assertEqual(DRIVER["run"]([str(FIRST)]), (2, "表转换受阻 · select.rax · 源码翻译失败" + SCOPE))

    def test_limits_and_missing_binary(self):
        with patch.object(tables, "MAX_STREAM", 32):
            with self.assertRaisesRegex(tables.TableError, "行输入超限"):
                tables.invoke("tally", self.payloads["tally"])
            with self.assertRaisesRegex(tables.TableError, "重放输出超限"):
                tables.invoke("tally", b'{"events":[]}')
        with patch.object(tables, "TIMEOUT", 0):
            with self.assertRaisesRegex(tables.TableError, "重放超时"):
                tables.invoke("tally", self.payloads["tally"])
            with patch.object(tables, "invoke", wraps=tables.invoke) as calls:
                self.assertEqual(DRIVER["run"]([str(FIRST)]), (2, "表转换受阻 · tally.rax · 重放超时" + SCOPE))
            calls.assert_called_once_with("tally", self.payloads["tally"])
        with patch.object(tables, "RAX", FIRST / "missing"):
            self.assertEqual(DRIVER["run"](["--source-only", str(FIRST)])[0], 0)
            self.assertEqual(DRIVER["run"]([str(FIRST)]),
                             (2, "表转换受阻 · tally.rax · 找不到仓内 rax 示例，请先离线构建" + SCOPE))


if __name__ == "__main__":
    unittest.main()

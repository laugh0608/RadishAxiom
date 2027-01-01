#!/usr/bin/env python3
"""以短命合成子进程测试宿主管道，正文只用填充字节，另由应用验证消息。"""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import os
import subprocess
import sys
import time
import unittest
from unittest.mock import patch

from agent_review_transport import MAX_STREAM, TIMEOUT, Pipe, TableError


HERE = Path(__file__).resolve()
MARK = b"SYNTHETIC_DIAGNOSTIC"


def frame(size):
    return (size - 4).to_bytes(4, "big") + b"x" * (size - 4)


def worker(mode):
    source = sys.stdin.buffer
    sink = sys.stdout.buffer
    if mode == "start":
        time.sleep(30)
    for index in range(3):
        head = source.read(4)
        if not head:
            return 2
        size = int.from_bytes(head, "big")
        body = source.read(size)
        if len(body) != size:
            return 2
        if index == 2 and source.read(1):
            return 2
        if (index, mode) in ((1, "summary"), (2, "bound")):
            time.sleep(30)
        if mode == "error":
            sink.write(frame(12))
            sink.flush()
            return 1 if source.read(1) == b"" else 2
        if mode == "extra":
            sink.write(frame(7) + MARK)
            sink.flush()
            time.sleep(30)
        if mode in ("empty", "huge"):
            sink.write(bytes(4) if mode == "empty" else b"\xff" * 4)
            sink.flush()
            time.sleep(30)
        if mode in ("no-reply", "short-head", "short-body"):
            sink.write({"no-reply": b"", "short-head": head[:3], "short-body": head + body[:-1]}[mode])
            return 2
        if mode == "late" and index == 2:
            os.write(2, MARK)
        if mode == "stderr":
            os.write(2, MARK[:1])
        if mode == "flood":
            os.write(2, MARK * MAX_STREAM)
        if mode == "broken":
            os.close(0)
        if mode == "over" and index == 1:
            sink.write(frame(MAX_STREAM - 4))
        else:
            sink.write(head + body)
        sink.flush()
        if mode == "broken":
            time.sleep(30)
    if mode == "tail":
        sink.write(MARK)
    if mode == "exit":
        os.close(1)
        os.close(2)
        time.sleep(30)
    return 0


def session(mode="echo"):
    command = [sys.executable, "-B", HERE, "--worker", mode]
    return Pipe(command, HERE.parent, time.monotonic() + TIMEOUT)


def exchange(pipe, sizes=(7, 8, 5)):
    for i, size in enumerate(sizes):
        if i == 1:
            pipe.second(time.monotonic() + TIMEOUT)
        message = frame(size)
        pipe.send(message, last=i == 2)
        if pipe.receive() != message:
            raise AssertionError("合成正文不一致")
    return pipe.finish()


class Transport(unittest.TestCase):
    def cleaned(self, pipe):
        self.assertTrue(pipe.reaped)
        self.assertIsNotNone(pipe.proc.returncode)
        self.assertTrue(all(s.closed for s in (pipe.proc.stdin, pipe.proc.stdout, pipe.proc.stderr)))
        self.assertGreaterEqual(pipe.cleanup_seconds, 0)

    def blocked(self, mode, reason, sizes=(7, 8, 5)):
        pipe = session(mode)
        with self.assertRaisesRegex(TableError, reason) as caught, pipe:
            exchange(pipe, sizes)
        self.cleaned(pipe)
        self.assertEqual(caught.exception.code, 2)
        self.assertNotIn(MARK.decode(), str(caught.exception))
        return pipe

    def test_exact_and_one_more(self):
        with session() as pipe:
            self.assertEqual(exchange(pipe, (MAX_STREAM, MAX_STREAM - 5, 5)), 0)
        self.cleaned(pipe)
        self.assertEqual(pipe.stderr_bytes, 0)
        for usage in pipe.counts.values():
            self.assertEqual(usage, {"stdin": MAX_STREAM, "stdout": MAX_STREAM})

        first = self.blocked("echo", "输入累计超限", (MAX_STREAM + 1, 8, 5))
        self.assertEqual(first.counts["tally"]["stdin"], 0)
        second = self.blocked("echo", "输入累计超限", (7, MAX_STREAM - 4, 5))
        self.assertEqual(second.counts["select"]["stdin"], MAX_STREAM - 4)
        # Bound 距上限仅差帧头。Go 仍须发得出，故另用一个小请求令子进程膨胀回复。
        with self.assertRaisesRegex(TableError, "输出累计超限"), session("over") as pipe:
            pipe.send(frame(7))
            pipe.receive()
            pipe.second(time.monotonic() + TIMEOUT)
            pipe.send(frame(MAX_STREAM - 5))
            pipe.receive()
            pipe.send(frame(5), last=True)
            pipe.receive()
        self.cleaned(pipe)
        self.assertEqual(pipe.counts["select"]["stdout"], MAX_STREAM)

    def test_short_reads_and_writes(self):
        with session() as pipe:
            write, read = os.write, os.read
            calls = [0, 0]

            def split_write(fd, data):
                calls[0] += 1
                if calls[0] == 1:
                    raise BlockingIOError()
                return write(fd, data[:2])

            def split_read(fd, length):
                calls[1] += 1
                if calls[1] == 1:
                    raise BlockingIOError()
                return read(fd, min(length, 1))

            with patch.object(os, "write", split_write), patch.object(os, "read", split_read):
                self.assertEqual(exchange(pipe), 0)
        self.cleaned(pipe)
        self.assertGreater(calls[0], 10)
        self.assertGreater(calls[1], 20)

    def test_terminal_error_uses_own_stage(self):
        with session("error") as pipe:
            pipe.send(frame(5))
            self.assertEqual(pipe.receive(), frame(12))
            self.assertEqual(pipe.finish(), 1)
        self.cleaned(pipe)
        self.assertEqual(pipe.counts["select"], {"stdin": 0, "stdout": 0})
        with self.assertRaisesRegex(TableError, "重放超时"), session("error") as pipe:
            pipe.send(frame(5))
            pipe.receive()
            self.assertEqual(pipe.finish(), 1)
            pipe.deadline = time.monotonic()
            raise TableError("tally", "本次输入违反保证", 1)
        self.cleaned(pipe)

    def test_reject_bad_frames_and_process_failures(self):
        for mode, label in (
            ("empty", "空回复帧"), ("huge", "输出累计超限"),
            ("no-reply", "提前结束"), ("short-head", "提前结束"), ("short-body", "提前结束"),
            ("stderr", "意外错误输出"), ("late", "意外错误输出"), ("flood", "意外错误输出"),
            ("extra", "提前回复"), ("tail", "多余输出"), ("broken", "管道读写失败"),
        ):
            with self.subTest(mode=mode):
                pipe = self.blocked(mode, label)
                if mode in ("stderr", "late", "flood"):
                    self.assertEqual(pipe.stderr_bytes, 1)
        with session() as pipe:
            self.assertEqual(exchange(pipe), 0)
        self.cleaned(pipe)

    def test_expiry_before_launch_and_between_rounds(self):
        pipe = session()
        pipe.deadline = time.monotonic()
        with self.assertRaisesRegex(TableError, "tally.rax · 重放超时"), pipe:
            self.fail("读程序已超时")
        self.assertIsNone(pipe.proc)
        with self.assertRaisesRegex(TableError, "tally.rax · 重放超时"), session() as pipe:
            pipe.send(frame(5))
            pipe.receive()
            pipe.deadline = time.monotonic()
            pipe.second(time.monotonic() + TIMEOUT)
        self.cleaned(pipe)
        self.assertEqual(pipe.counts["select"]["stdin"], 0)

    def test_initialization_and_reaping_failures(self):
        pipe = session()
        with self.assertRaisesRegex(TableError, "初始化失败"), \
                patch("os.set_blocking", side_effect=OSError(MARK)), pipe:
            self.fail("初始化失败不得进入调用")
        self.cleaned(pipe)
        pipe = session()
        with self.assertRaisesRegex(TableError, "回收失败"), pipe:
            wait = pipe.proc.wait

            def failed_wait(timeout):
                wait(timeout=timeout)
                raise subprocess.TimeoutExpired("synthetic", timeout)

            pipe.proc.wait = failed_wait
            raise TableError("tally", "本地拒绝")
        self.assertIsNotNone(pipe.proc.returncode)
        self.assertFalse(pipe.reaped)

    def test_cancel_either_side_of_last_go_byte(self):
        class Cancelled(Exception):
            pass

        for delivered in (False, True):
            with self.assertRaises(Cancelled), session() as pipe:
                pipe.send(frame(5))
                pipe.receive()
                pipe.second(time.monotonic() + TIMEOUT)
                pipe.send(frame(5))
                pipe.receive()
                if delivered:
                    pipe.send(frame(5), last=True)
                    self.assertTrue(pipe.proc.stdin.closed)
                    raise Cancelled
                write = os.write

                def cancel_last(fd, data):
                    if len(data) == 1:
                        raise Cancelled
                    return write(fd, data[:-1])

                with patch.object(os, "write", cancel_last):
                    pipe.send(frame(5), last=True)
            self.cleaned(pipe)
            self.assertEqual(pipe.counts["select"]["stdin"], 10 if delivered else 9)

    def test_absolute_deadlines(self):
        # 四个真实阻塞点并行等候，各用完整 10 秒。任何一段都不能借另一段时间。
        def stall(case):
            mode, stage, step = case
            start = time.monotonic()
            pipe = self.blocked(mode, f"{stage}.rax · 重放超时（{step}）")
            elapsed = time.monotonic() - start
            self.assertGreaterEqual(elapsed, TIMEOUT)
            self.assertLess(elapsed, 2 * TIMEOUT)
            self.assertEqual(pipe.stage, stage)

        cases = [("start", "tally", "Summary"), ("summary", "select", "Bound"),
                 ("bound", "select", "Result"), ("exit", "select", "Result 收尾")]
        with ThreadPoolExecutor(max_workers=4) as pool:
            list(pool.map(stall, cases))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--worker":
        sys.exit(worker(sys.argv[2]))
    unittest.main()

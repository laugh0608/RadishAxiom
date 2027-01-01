"""单窗辅助进程。只负责管道顺序、字节和时限，帧正文交给复盘单核对。"""
import os
import selectors
import subprocess
import time


TIMEOUT = 10
MAX_STREAM = 65_536
REAP_TIMEOUT = 1
REQUESTS = ("Open", "Prepare", "Go")
REPLIES = ("Summary", "Bound", "Result")


class TableError(Exception):
    """只显示固定阶段和诊断，不带管道内容、命令或路径。"""

    def __init__(self, stage, reason, code=2):
        self.code = code
        super().__init__(f"{stage}.rax · {reason}")


class Pipe:
    """每段接收调用方在读取程序前设定的绝对截止。异常时只做收尾。"""

    def __init__(self, command, cwd, deadline):
        self.command = command
        self.cwd = cwd
        self.deadline = deadline
        self.stage = "tally"
        self.step = "Open"
        self.counts = {stage: {"stdin": 0, "stdout": 0} for stage in ("tally", "select")}
        self.stderr_bytes = 0
        self.proc = self.selector = None
        self.completed = 0
        self.pending = self.finished = self.reaped = False
        self.cleanup_seconds = 0

    def check(self):
        remaining = self.deadline - time.monotonic()
        if remaining <= 0:
            raise TableError(self.stage, f"重放超时（{self.step}）")
        return remaining

    def __enter__(self):
        self.check()
        try:
            self.proc = subprocess.Popen(self.command, cwd=self.cwd, stdin=subprocess.PIPE,
                                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0)
        except FileNotFoundError:
            raise TableError("tally", "找不到仓内 agent_review_handoff 示例，请先离线构建") from None
        except OSError:
            raise TableError("tally", "辅助进程启动失败") from None
        try:
            self.check()
            self.selector = selectors.DefaultSelector()
            for stream in (self.proc.stdin, self.proc.stdout, self.proc.stderr):
                os.set_blocking(stream.fileno(), False)
            self.selector.register(self.proc.stdout, selectors.EVENT_READ)
            self.selector.register(self.proc.stderr, selectors.EVENT_READ)
            return self
        except BaseException as error:
            # __enter__ 失败不会触发 __exit__。
            self._cleanup()
            if isinstance(error, OSError):
                raise TableError("tally", "辅助管道初始化失败") from None
            raise

    def _cleanup(self):
        start = time.monotonic()
        failed = False
        proc = self.proc

        def stop():
            if proc.poll() is None:
                proc.kill()

        # 任一步出错仍尝试其余步骤。清理不允许重启、放行下一步或改变接受时限。
        for close in (proc.stdin.close, stop, proc.stdout.close, proc.stderr.close,
                      self.selector.close if self.selector is not None else None):
            try:
                if close is not None:
                    close()
            except OSError:
                failed = True
        try:
            proc.wait(timeout=max(0, start + REAP_TIMEOUT - time.monotonic()))
            self.reaped = True
        except (OSError, subprocess.TimeoutExpired):
            failed = True
        self.cleanup_seconds = time.monotonic() - start
        if failed:
            raise TableError(self.stage, "辅助进程回收失败")

    def __exit__(self, kind, error, traceback):
        try:
            # 真实违反也要求终帧、双路 EOF、退出与本地核对均在时限内完成。
            if error is None or (isinstance(error, TableError) and error.code == 1):
                if not self.finished:
                    raise TableError(self.stage, "辅助进程未完成")
                self.check()
            elif isinstance(error, OSError):
                raise TableError(self.stage, f"管道读写失败（{self.step}）") from None
        finally:
            self._cleanup()

    def second(self, deadline):
        self.check()
        if self.stage != "tally" or self.completed != 1 or self.pending or self.finished:
            raise TableError(self.stage, "交接顺序不符")
        self.stage = "select"
        self.step = "Prepare"
        self.deadline = deadline
        self.check()

    def _wait(self, direction):
        """写入时同时监视两路输出。任何可见的提前回复都阻止下一次写入。"""
        events = self.selector.select(self.check())
        self.check()
        ready = False
        for key, _ in events:
            stream = key.fileobj
            if stream is self.proc.stdin or (stream is self.proc.stdout and direction == "read"):
                ready = True
                continue
            try:
                extra = os.read(key.fd, 1)
            except BlockingIOError:
                continue
            if extra:
                if stream is self.proc.stderr:
                    self.stderr_bytes += len(extra)
                    raise TableError(self.stage, "辅助进程出现意外错误输出")
                self.counts[self.stage]["stdout"] += len(extra)
                raise TableError(self.stage, "提前回复或终帧后有多余输出")
            if stream is self.proc.stdout and direction != "finish":
                raise TableError(self.stage, "回复提前结束")
            self.selector.unregister(stream)
        return ready

    def send(self, packet, *, last=False):
        if (self.pending or self.finished or self.completed >= len(REQUESTS)
                or (self.stage == "tally") != (self.completed == 0) or last != (self.completed == 2)):
            raise TableError(self.stage, "发送顺序不符")
        self.step = REQUESTS[self.completed]
        self.check()
        usage = self.counts[self.stage]
        if len(packet) > MAX_STREAM - usage["stdin"]:
            raise TableError(self.stage, "管道输入累计超限")
        if len(packet) <= 4 or int.from_bytes(packet[:4], "big") != len(packet) - 4:
            raise TableError(self.stage, "输入帧长度不符")
        self.selector.register(self.proc.stdin, selectors.EVENT_WRITE)
        data = memoryview(packet)
        while data:
            if not self._wait("write"):
                continue
            self.check()
            try:
                written = os.write(self.proc.stdin.fileno(), data)
            except BlockingIOError:
                continue
            if not written:
                raise TableError(self.stage, "输入写出中断")
            usage["stdin"] += written
            data = data[written:]
        self.selector.unregister(self.proc.stdin)
        if last:
            self.proc.stdin.close()
        self.pending = True
        self.check()

    def _read(self, size):
        data = bytearray()
        while len(data) < size:
            if not self._wait("read"):
                continue
            self.check()
            try:
                chunk = os.read(self.proc.stdout.fileno(), size - len(data))
            except BlockingIOError:
                continue
            if not chunk:
                raise TableError(self.stage, f"回复提前结束（{self.step}）")
            self.counts[self.stage]["stdout"] += len(chunk)
            data.extend(chunk)
        return data

    def receive(self):
        if not self.pending:
            raise TableError(self.stage, "接收顺序不符")
        self.step = REPLIES[self.completed]
        self.check()
        usage = self.counts[self.stage]
        if MAX_STREAM - usage["stdout"] < 4:
            raise TableError(self.stage, "管道输出累计超限")
        header = self._read(4)
        size = int.from_bytes(header, "big")
        if size > MAX_STREAM - usage["stdout"]:
            raise TableError(self.stage, "管道输出累计超限")
        if not size:
            raise TableError(self.stage, "空回复帧")
        header.extend(self._read(size))
        self.completed += 1
        self.pending = False
        self.check()
        return bytes(header)

    def finish(self):
        """任何回复都可能是错误终帧，必须在该段余时内完成 EOF 和退出核对。"""
        if self.pending or self.finished or not self.completed:
            raise TableError(self.stage, "收尾顺序不符")
        self.step += " 收尾"
        self.check()
        self.proc.stdin.close()
        while self.selector.get_map():
            self._wait("finish")
        try:
            code = self.proc.wait(timeout=self.check())
        except subprocess.TimeoutExpired:
            raise TableError(self.stage, f"重放超时（{self.step}）") from None
        self.check()
        self.finished = True
        return code

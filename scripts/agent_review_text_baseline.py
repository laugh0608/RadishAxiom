"""仅作旧路径回归。保留 1f80897 两次 rax 的严格读回，应用不得导入或回退至此。"""
from collections import Counter
import json
import os
from pathlib import Path
import re
import selectors
import subprocess
import time


ROOT = Path(__file__).resolve().parents[1]
PROGRAMS = ROOT / "crates/axiom-ir/examples/rax/review"
RAX = ROOT / (os.environ.get("CARGO_TARGET_DIR") or "target") / "debug/examples/rax"
TIMEOUT = 10
MAX_STREAM = 64 * 1024

# 第 39 章 tally、V1 在 check 中的保证目标。允许注释改变位置，拒绝错用另一目标的成功诊断。
TARGET = {
    "tally": "ae38adc2c2c9c73535f6f75e970bdd6dfcfbd3313d2ebbaf65cb71df083d7283",
    "select": "94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c",
}
KEY = rb'bucket="([A-Z][0-9]{0,2})"'
COUNT = rb"(0|[1-9][0-9]?|100)"
ROW = {
    "tally": re.compile(KEY + rb"  calls=" + COUNT + rb"  normal=" + COUNT),
    "select": re.compile(KEY + rb"  protected_count=" + COUNT + rb"  revisit=" + COUNT),
}


class TableError(Exception):
    """禁止把子进程原文、路径或未验证的字段写给用户。"""

    def __init__(self, stage, reason, code=2):
        self.code = code
        super().__init__(f"{stage}.rax · {reason}")


def exchange(proc, data, deadline, stage):
    """同一截止时间内发送完整输入并排空两路管道，按字节限制实际读取量。"""
    buffers = [bytearray(), bytearray()]
    with selectors.DefaultSelector() as selector:
        for stream in (proc.stdin, proc.stdout, proc.stderr):
            os.set_blocking(stream.fileno(), False)
        selector.register(proc.stdin, selectors.EVENT_WRITE)
        selector.register(proc.stdout, selectors.EVENT_READ, buffers[0])
        selector.register(proc.stderr, selectors.EVENT_READ, buffers[1])
        while selector.get_map():
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TableError(stage, "重放超时")
            for key, _ in selector.select(remaining):
                if key.fileobj is proc.stdin:
                    try:
                        n = os.write(key.fd, data)
                    except BrokenPipeError:
                        # 编译失败可以先于读输入。继续收取退出码和诊断。
                        selector.unregister(proc.stdin)
                        proc.stdin.close()
                        continue
                    data = data[n:]
                    if not data:
                        selector.unregister(proc.stdin)
                        proc.stdin.close()
                else:
                    buffer = key.data
                    chunk = os.read(key.fd, min(8192, MAX_STREAM + 1 - len(buffer)))
                    if not chunk:
                        selector.unregister(key.fileobj)
                    buffer.extend(chunk)
                    if len(buffer) > MAX_STREAM:
                        raise TableError(stage, "重放输出超限")
    code = proc.wait(timeout=max(0, deadline - time.monotonic()))
    if code == 0 and data:
        raise TableError(stage, "输入未完整发送")
    return code, bytes(buffers[0]), bytes(buffers[1])


def invoke(stage, data):
    if len(data) > MAX_STREAM:
        raise TableError(stage, "行输入超限")
    command = [RAX, "run", PROGRAMS / f"{stage}.rax", "--rows", "-"]
    deadline = time.monotonic() + TIMEOUT
    try:
        with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, bufsize=0) as proc:
            try:
                return exchange(proc, data, deadline, stage)
            finally:
                if proc.poll() is None:
                    proc.kill()
    except subprocess.TimeoutExpired:
        raise TableError(stage, "重放超时") from None
    except FileNotFoundError:
        raise TableError(stage, "找不到仓内 rax 示例，请先离线构建") from None
    except OSError:
        raise TableError(stage, "启动或管道读写失败") from None


def failure(stage, code, diagnostic):
    # 修改实现也会改变目标 ID。失败时核对诊断结构，不能用原程序的 ID 排除真实反例。
    violated = (r"离线重放 · 本次输入违反保证 · 仅限给定输入，未求解\n"
                r"保证 [1-9][0-9]*:[1-9][0-9]*  sha256:[0-9a-f]{64}\n")
    if (code == 1 and re.match(violated, diagnostic) and diagnostic.endswith("\n")
            and ("\n原因 false · 保证表达式的值为假\n" in diagnostic
                 or "\n原因 program-fault · 转换求值失败\n" in diagnostic)):
        return TableError(stage, "本次输入违反保证", 1)
    if code == 2:
        for prefix, label in (("离线重放 · 前提拒绝", "前提拒绝，未执行转换"),
                              ("离线重放 · 输入拒绝", "输入拒绝"),
                              ("rax 原型 · P4 replay: NonCanonicalWorld", "输入世界不规范")):
            if diagnostic.startswith(prefix):
                return TableError(stage, label)
        if diagnostic.startswith("rax 原型 · P4 replay: ResourceLimit"):
            for where in ("Evaluation", "Output"):
                if diagnostic == f"rax 原型 · P4 replay: ResourceLimit {{ stage: {where}, resource: ValueCells }}\n":
                    return TableError(stage, f"资源超限（{where} / ValueCells）")
            return TableError(stage, "资源超限")
        if re.match(r"rax 原型 · [0-9]+:[0-9]+ ", diagnostic):
            return TableError(stage, "源码翻译失败")
        if diagnostic.startswith("rax 原型 · "):
            return TableError(stage, "源码读取、翻译或行输入失败")
    return TableError(stage, "重放异常退出或诊断不符")


def replay(stage, payload):
    code, raw, err = invoke(stage, payload)
    try:
        diagnostic = err.decode("utf-8")
    except UnicodeDecodeError:
        raise TableError(stage, "诊断编码无效") from None
    if code:
        if raw:
            raise TableError(stage, "失败时出现结果行")
        raise failure(stage, code, diagnostic)

    success = (r"离线重放 · 本次输入未违反保证 · 仅限给定输入，未求解\n"
               r"保证 [1-9][0-9]*:[1-9][0-9]*  sha256:" + TARGET[stage] + "\n")
    if not re.fullmatch(success, diagnostic):
        raise TableError(stage, "成功诊断或保证目标不符")
    # 用字节精确匹配列、数值和 LF，不折叠 CRLF、空行或行末空格。
    lines = raw.split(b"\n")
    if lines.pop() or len(lines) > 100:
        raise TableError(stage, "结果行未结束或超出容量")
    rows = {}
    previous = ""
    for line in lines:
        match = ROW[stage].fullmatch(line)
        if not match:
            raise TableError(stage, "结果列、短号或数值不符")
        bucket = match[1].decode("ascii")
        if bucket <= previous:
            raise TableError(stage, "结果键重复或非升序")
        rows[bucket] = (int(match[2]), int(match[3]))
        previous = bucket
    return rows


def reference(source, received):
    """从两份已核对原件直接取事实，不读取投影、表输出或展示文本。"""
    observations = {row["eid"]: row for row in received["events"]}
    comparable = {}
    ordinary, required = Counter(), Counter()
    for request in source["requests"]:
        eid, bucket, role = request["eid"], request["bucket"], request["role"]
        row = observations[eid]
        if (role is None or row["role"] is None or row["query"]["version"] is None
                or row["result"] not in ("hit", "miss", "read")):
            continue
        comparable[eid] = (bucket, role)
        if role == "ordinary":
            ordinary[bucket] += 1
        else:
            required[bucket] += 1
    return comparable, ordinary, required


def encode(port, rows):
    return json.dumps({port: rows}, separators=(",", ":"), sort_keys=True).encode("ascii")


def project(events):
    rows = [{"eid": e.eid, "bucket": e.bucket, "ordinary": "1" if e.role == "ordinary" else "0"}
            for e in events if not e.gaps]
    return encode("events", sorted(rows, key=lambda r: r["eid"]))


def bind(summary):
    # 只把 tally 的实收行转交给 select。两项固定参数来自当前的应用策略。
    return encode("summary", [
        {"bucket": key, "calls": str(calls), "normal": str(normal), "first": "1", "minimum": "2"}
        for key, (calls, normal) in summary.items()
    ])


def run_tables(source, received, events):
    comparable, ordinary, required = reference(source, received)
    data = project(events)
    expected = [{"eid": eid, "bucket": bucket, "ordinary": str(int(role == "ordinary"))}
                for eid, (bucket, role) in sorted(comparable.items())]
    if data != encode("events", expected):
        raise TableError("tally", "可比事件投影不符")

    summary = replay("tally", data)
    totals = ordinary + required
    if summary.keys() != totals.keys():
        raise TableError("tally", "汇总键集不符")
    if (sum(n for n, _ in summary.values()) != len(comparable)
            or sum(m for _, m in summary.values()) != sum(ordinary.values())):
        raise TableError("tally", "汇总次数不守恒")
    if any(row != (totals[k], ordinary[k]) for k, row in summary.items()):
        raise TableError("tally", "分组次数不符")

    # 逐字核对将要发送的完整行输入。即使总数守恒，漏组、错组或策略替换也不能通过。
    data = bind(summary)
    expected = [{"bucket": k, "calls": str(totals[k]), "normal": str(ordinary[k]),
                 "first": "1", "minimum": "2"} for k in sorted(totals)]
    if data != encode("summary", expected):
        raise TableError("select", "汇总明细或策略参数交接不符")

    review = replay("select", data)
    candidates = {k: (required[k], n - 1) for k, n in ordinary.items() if n >= 2}
    if review != candidates:
        raise TableError("select", "候选键集、复核或重复次数不符")
    return summary, review


def describe_tables(summary, review):
    lines = ["tally.rax · 可比请求汇总"]
    for key, (calls, normal) in summary.items():
        lines.append(f"{key}  总数 {calls}  普通 {normal}")
    lines.append("select.rax · 普通重复候选")
    for key, (protected, revisit) in review.items():
        lines.append(f"{key}  重复 {revisit}  必做复核 {protected}")
    if not review:
        lines.append("可比范围内无候选" if summary else "没有可比事件")
    lines.append("仅重放给定输入的保证，未求解。")
    return "\n".join(lines) + "\n"

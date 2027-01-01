"""从本次原件独立核对投影、实收三列、实际绑定五列和完整候选。"""
from collections import Counter
import os
import re
import time

from agent_review_protocol import ROOT, Session, digest, encode, read_file
from agent_review_transport import Pipe, TableError, TIMEOUT


PROGRAMS = ROOT / "crates/axiom-ir/examples/rax/review"
HELPER = ROOT / (os.environ.get("CARGO_TARGET_DIR") or "target") / "debug/examples/agent_review_handoff"
KEY = re.compile(r"[A-Z][0-9]{0,2}")
COUNT = re.compile(r"0|[1-9][0-9]?|100")


def read_program(stage):
    return digest(read_file(PROGRAMS / f"{stage}.rax", stage, "源码"))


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


def project(events):
    rows = [{"eid": e.eid, "bucket": e.bucket, "ordinary": "1" if e.role == "ordinary" else "0"}
            for e in events if not e.gaps]
    return encode({"events": sorted(rows, key=lambda r: r["eid"])})


def read_table(stage, obj, port, columns):
    if (not isinstance(obj, dict) or obj.keys() != {port}
            or not isinstance(obj[port], list) or len(obj[port]) > 100):
        raise TableError(stage, "实收表端口或容量不符")
    result = {}
    previous = ""
    for row in obj[port]:
        if (not isinstance(row, dict) or row.keys() != {"bucket", *columns}
                or not isinstance(row["bucket"], str) or not KEY.fullmatch(row["bucket"])
                or not all(isinstance(row[c], str) and COUNT.fullmatch(row[c]) for c in columns)):
            raise TableError(stage, "结果列、短号或数值不符")
        if row["bucket"] <= previous:
            raise TableError(stage, "结果键重复或非升序")
        previous = row["bucket"]
        result[previous] = tuple(int(row[c]) for c in columns)
    return result


def check_export(stage, message, port):
    # 只在实收表与独立预期一致后核账。短号和数字均为 ASCII，取表另计字段名与值。
    obj = message["rows"]
    captured = sum(len(name) + len(value) for row in obj[port] for name, value in row.items())
    record = message["record"]
    base, total = record["usage"], record["total"]
    if (int(total["output_bytes"]) - int(base["output_bytes"]) != captured + len(encode(obj))
            or int(total["rows"]) - int(base["rows"]) != 2 * len(obj[port])):
        raise TableError(stage, "取表或导出用量不符")


def run_tables(source, received, events, raw):
    comparable, ordinary, required = reference(source, received)
    projection = project(events)
    expected = [{"eid": eid, "bucket": bucket, "ordinary": str(int(role == "ordinary"))}
                for eid, (bucket, role) in sorted(comparable.items())]
    if projection != encode({"events": expected}):
        raise TableError("tally", "可比事件投影不符")
    totals = ordinary + required
    session = Session(source, raw, projection)
    deadline = time.monotonic() + TIMEOUT
    tally = read_program("tally")
    with Pipe([HELPER], PROGRAMS, deadline) as pipe:
        counted = session.summary(pipe, projection, tally)
        summary = read_table("tally", counted["rows"], "summary", ("calls", "normal"))
        if summary.keys() != totals.keys():
            raise TableError("tally", "汇总键集不符")
        if (sum(n for n, _ in summary.values()) != len(comparable)
                or sum(m for _, m in summary.values()) != sum(ordinary.values())):
            raise TableError("tally", "汇总次数不守恒")
        if any(row != (totals[k], ordinary[k]) for k, row in summary.items()):
            raise TableError("tally", "分组次数不符")
        check_export("tally", counted, "summary")

        pipe.second(time.monotonic() + TIMEOUT)
        select = read_program("select")
        # 独立预期只能否决。Prepare 不传第二段的行，Go 不传参数。
        bound = [{"bucket": k, "calls": str(totals[k]), "normal": str(ordinary[k]),
                  "first": "1", "minimum": "2"} for k in sorted(totals)]
        session.prepare(pipe, {"summary": bound}, select)
        final = session.result(pipe)
        review = read_table("select", final["rows"], "review", ("protected_count", "revisit"))
        candidates = {k: (required[k], n - 1) for k, n in ordinary.items() if n >= 2}
        if review != candidates:
            raise TableError("select", "候选键集、复核或重复次数不符")
        check_export("select", final, "review")
        if pipe.finish() != 0:
            raise TableError("select", "成功终帧与退出状态不符")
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

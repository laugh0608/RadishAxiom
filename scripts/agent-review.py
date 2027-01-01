#!/usr/bin/env python3
"""核对一个公开合成窗口，离线重放两段查阅统计程序。不执行原查阅。"""
from dataclasses import dataclass
import json
import os
import re
import stat
import sys

from agent_review_tables import TableError, describe_tables, run_tables


MAX_BYTES = 64 * 1024
MAX_EVENTS = 100
WINDOW = {"task": "T", "window": "W", "actor": "U", "scope": "S"}
REQUEST = {"eid", "bucket", "role"}
RESULT = {"hit": "命中", "miss": "无匹配", "read": "读取完成",
          "failed": "失败", "truncated": "单次截断"}


class Rejected(Exception):
    """只携带固定诊断与已核对的短号。"""


def require(ok, message):
    if not ok:
        raise Rejected(message)


def unique_fields(pairs):
    obj = {}
    for key, value in pairs:
        require(key not in obj, "JSON 字段重复")
        obj[key] = value
    return obj


def reject_number(_):
    raise Rejected("只接受非负整数")


def integer(token):
    require(len(token) <= 7 and not token.startswith("-"), "只接受至多七位非负整数")
    return int(token)


def check_depth(value, depth=1):
    # 最深是导出对象、事件列表、单次事件、查阅条件。避免依赖解释器的递归上限。
    if isinstance(value, (dict, list)):
        require(depth <= 4, "JSON 嵌套超过 4 层")
        items = value.values() if isinstance(value, dict) else value
        for item in items:
            check_depth(item, depth + 1)


def load_file(directory, name):
    def opener(path, flags):
        return os.open(path, flags | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory)

    try:
        metadata = os.stat(name, dir_fd=directory, follow_symlinks=False)
        require(stat.S_ISREG(metadata.st_mode), f"{name} 需要普通文件")
        with open(name, "rb", opener=opener) as f:
            require(stat.S_ISREG(os.fstat(f.fileno()).st_mode), f"{name} 需要普通文件")
            raw = f.read(MAX_BYTES + 1)
    except FileNotFoundError:
        raise Rejected(f"无资料，缺少 {name}") from None
    except OSError:
        raise Rejected(f"{name} 读取失败") from None
    require(len(raw) <= MAX_BYTES, f"{name} 超过 64 KiB")
    try:
        data = json.loads(raw.decode("utf-8"), object_pairs_hook=unique_fields,
                          parse_int=integer, parse_float=reject_number, parse_constant=reject_number)
        check_depth(data)
        return data
    except Rejected as error:
        raise Rejected(f"{name} {error}") from None
    except RecursionError:
        raise Rejected(f"{name} JSON 嵌套超过 4 层") from None
    except ValueError:
        raise Rejected(f"{name} UTF-8 或 JSON 无效") from None


def fields(obj, keys, where):
    require(isinstance(obj, dict) and obj.keys() == keys, f"{where} 字段不符")


def short_id(value, prefix):
    require(isinstance(value, str) and re.fullmatch(prefix + r"[0-9]{2}", value),
            "标识须为规定的短号")


def header(source, received):
    common = set(WINDOW) | {"count"}
    fields(source, common | {"groups", "requests"}, "来源清单")
    fields(received, common | {"started", "ended", "truncated", "events"}, "收到的窗口")
    for field, prefix in WINDOW.items():
        short_id(source[field], prefix)
        require(received[field] == source[field], f"任务、窗口或权限不符（{field}）")
    require(received["started"] is True, "窗口缺少开始确认")
    require(received["ended"] is True, "窗口未正常结束")
    require(received["truncated"] is False, "导出截断或覆盖未知")
    for obj, key in ((source, "requests"), (received, "events")):
        n = obj["count"]
        require(type(n) is int and 0 <= n <= MAX_EVENTS, "事件数量无效或超过 100 条")
        require(isinstance(obj[key], list) and len(obj[key]) == n, "声明数与实际条数不符")


def query_spec(query, *, observed=False):
    require(isinstance(query, dict), "查阅条件无效")
    op = query.get("op")
    if op == "search":
        fields(query, {"op", "version", "root", "members", "term", "match", "ignore", "return"}, "搜索")
        short_id(query["root"], "D")
        short_id(query["members"], "M")
        short_id(query["term"], "Q")
        require((query["match"], query["ignore"], query["return"]) == ("fixed", "none", "lines"),
                "搜索参数或返回约定不支持")
    elif op == "read":
        fields(query, {"op", "version", "file", "offset", "length", "return"}, "片段读取")
        short_id(query["file"], "F")
        start, size = query["offset"], query["length"]
        require(type(start) is int and type(size) is int and start >= 0 and size > 0
                and start + size <= (1 << 20), "读取范围无效")
        require(query["return"] == "bytes", "读取返回约定不支持")
    else:
        raise Rejected("操作不支持")
    if not observed or query["version"] is not None:
        short_id(query["version"], "V")


def check_groups(groups):
    require(isinstance(groups, dict) and len(groups) <= MAX_EVENTS, "分组表无效")
    # 固定任务与权限内，所有查询字段共同决定分组。事件用途不参与。
    seen = set()
    for bucket, query in groups.items():
        require(re.fullmatch(r"[A-Z][0-9]{0,2}", bucket), "分组短号无效")
        query_spec(query)
        key = frozenset(query.items())
        require(key not in seen, "同一问题被拆成多组")
        seen.add(key)


def index(rows, groups, *, observed=False):
    keys = REQUEST | {"seq", "result", "query"} if observed else REQUEST
    by_id = {}
    for row in rows:
        fields(row, keys, "事件")
        eid = row["eid"]
        require(isinstance(eid, str) and re.fullmatch(r"E(?:0[1-9]|[1-9][0-9]|100)", eid),
                "事件短号无效")
        require(eid not in by_id, f"{eid} 事件身份重复")
        require(isinstance(row["bucket"], str) and row["bucket"] in groups, f"{eid} 分组未登记")
        require(row["role"] in ("ordinary", "required", None), f"{eid} 用途无效")
        by_id[eid] = row
    return by_id


@dataclass(frozen=True)
class Event:
    eid: str
    bucket: str
    role: str | None
    query: dict
    result: str
    gaps: tuple[str, ...]


def check_event(seq, request, row, expected):
    eid = row["eid"]
    require(type(row["seq"]) is int and row["seq"] == seq, f"{eid} 顺序不符")
    require(request["bucket"] == row["bucket"], f"{eid} 分组不符")
    wanted, actual = request["role"], row["role"]
    require(None in (wanted, actual) or wanted == actual, f"{eid} 用途冲突")
    query = row["query"]
    query_spec(query, observed=True)
    # 缺版本只影响这一字段的可比性，其他冲突仍须阻断整批。
    for key, value in query.items():
        if key == "version" and value is None:
            continue
        require(value == expected.get(key), f"{eid} 查阅条件冲突（{key}）")
    result = row["result"]
    successful = ("hit", "miss") if query["op"] == "search" else ("read",)
    require(result in successful + ("failed", "truncated"), f"{eid} 操作与结果不符")
    gaps = []
    if result not in successful:
        gaps.append(RESULT[result])
    if query["version"] is None:
        gaps.append("缺版本")
    if None in (wanted, actual):
        gaps.append("用途不明")
    # 任一侧明确要求的复核都要留下。另一侧未知时不能按普通查阅计入。
    role = wanted if wanted == actual else None
    if "required" in (wanted, actual):
        role = "required"
    return Event(eid, row["bucket"], role, query, result, tuple(gaps))


def verify(source, received):
    header(source, received)
    groups = source["groups"]
    check_groups(groups)
    expected = index(source["requests"], groups)
    observed = index(received["events"], groups, observed=True)
    if expected.keys() != observed.keys():
        missing = sorted(expected.keys() - observed.keys())
        extra = sorted(observed.keys() - expected.keys())
        raise Rejected(f"事件身份不符，缺少 {' '.join(missing) or '无'}，多出 {' '.join(extra) or '无'}")
    require({r["bucket"] for r in expected.values()} == groups.keys(), "清单含未使用的组")

    # 使用清单顺序逐条核对，对照收到的原序号。不依赖导出行序或事件号字典序。
    events = []
    answers = {}
    for seq, (eid, request) in enumerate(expected.items(), 1):
        event = check_event(seq, request, observed[eid], groups[request["bucket"]])
        if event.query["version"] is not None and event.result in ("hit", "miss"):
            previous = answers.setdefault(event.bucket, event.result)
            require(previous == event.result, f"{eid} 同版搜索命中状态冲突")
        events.append(event)
    return events


def read_window(path):
    try:
        directory = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    except OSError:
        raise Rejected("无资料或窗口目录不可读") from None
    try:
        source = load_file(directory, "source.json")
        received = load_file(directory, "events.json")
    finally:
        os.close(directory)
    events = verify(source, received)
    return source, received, events


def describe(window, events):
    missing = sum(bool(event.gaps) for event in events)
    state = "部分覆盖" if missing else "完整覆盖"
    if not events:
        state = "确认空窗口"
    lines = [f"来源核对 · 合成窗口 {window} · {state}",
             f"收到 {len(events)} 条 · 可比 {len(events) - missing} 条 · 缺口 {missing} 条"]
    for event in events:
        version = event.query["version"] or "未知"
        role = {"ordinary": "普通", "required": "必做复核", None: "待定"}[event.role]
        if event.gaps:
            detail = "缺口 " + "、".join(event.gaps)
            if event.role == "required":
                detail += " · 未完成" if event.result in ("failed", "truncated") else " · 待核实"
        else:
            detail = "可比 " + RESULT[event.result]
        lines.append(f"{event.eid}  {event.bucket}  {version}  {role}  {detail}")
    return "\n".join(lines) + "\n", bool(missing)


def run(args):
    source_only = args[:1] == ["--source-only"]
    if source_only:
        args = args[1:]
    if len(args) != 1 or args[0].startswith("-"):
        return 2, "用法：python3 -B scripts/agent-review.py [--source-only] 合成窗口目录\n"
    try:
        source, received, events = read_window(args[0])
    except Rejected as error:
        return 2, f"来源核对受阻 · {error}\n"
    report, partial = describe(source["window"], events)
    if not source_only:
        try:
            summary, review = run_tables(source, received, events)
        except TableError as error:
            return error.code, f"表转换受阻 · {error}\n"
        report += describe_tables(summary, review)
    return (3 if partial else 0), report


def write_utf8(fd, message):
    data = message.encode("utf-8")
    while data:
        written = os.write(fd, data)
        if not written:
            raise OSError("写出中断")
        data = data[written:]


def main(args):
    code, message = run(args)
    try:
        write_utf8(2 if code else 1, message)
    except OSError:
        try:
            write_utf8(2, "来源核对结果写出失败\n")
        except OSError:
            # 诊断流本身不可用，仍须由退出状态报告失败。
            return 2
        return 2
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

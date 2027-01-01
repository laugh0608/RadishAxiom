"""把同一合成窗口的核对结果和两段实际输出排成一张终端复盘单。"""
from collections import defaultdict
from unicodedata import east_asian_width


ROLE = {"ordinary": "普通", "required": "必做复核", None: "待定"}
RESULT = {"hit": "命中", "miss": "无匹配", "read": "读取完成",
          "failed": "失败", "truncated": "单次截断"}


def coverage(events):
    missing = sum(bool(e.gaps) for e in events)
    counts = f"收到 {len(events)} 条 · 可比 {len(events) - missing} 条 · 缺口 {missing} 条"
    state = "部分覆盖" if missing else "完整覆盖"
    return state if events else "确认空窗口", counts, bool(missing)


def pending(event):
    if event.role == "required" and event.gaps:
        return "未完成" if event.result in ("failed", "truncated") else "待核实"
    return ""


def detail(event):
    if not event.gaps:
        return "可比 " + RESULT[event.result]
    status = pending(event)
    return "缺口 " + "、".join(event.gaps) + (f" · {status}" if status else "")


def describe(window, events, state, counts):
    """保留来源核对与逐表排查的原有简表。"""
    lines = [f"来源核对 · 合成窗口 {window} · {state}", counts]
    for e in events:
        lines.append(f"{e.eid}  {e.bucket}  {e.query['version'] or '未知'}  {ROLE[e.role]}  {detail(e)}")
    return "\n".join(lines) + "\n"


def operation(query):
    if query["op"] == "search":
        return f"搜索 {query['term']} 于 {query['root']}/{query['members']}"
    start = query["offset"]
    return f"读取 {query['file']} 字节 [{start}, {start + query['length']})"


def rechecks(events):
    # 同一搜索问题只去掉版本比较。每次换版，引用前后两段各自最早的可比请求。
    anchors = {}
    for e in events:
        q = e.query
        if e.gaps or q["op"] != "search":
            continue
        key = frozenset((k, v) for k, v in q.items() if k != "version")
        old = anchors.get(key)
        if old is not None:
            if old.query["version"] == q["version"]:
                continue
            yield f"{old.eid} → {e.eid}（{RESULT[old.result]} → {RESULT[e.result]}）"
        anchors[key] = e


def rows(label, items):
    """长清单只在条目之间折行，保持每个事件号和它的状态相邻。"""
    line = label
    for item in items:
        longer = f"{line}  {item}"
        if line != label and sum(2 if east_asian_width(c) in "WF" else 1 for c in longer) > 78:
            yield line
            line = f"    {item}"
        else:
            line = longer
    if line != label:
        yield line


def candidates(events, review):
    groups = defaultdict(list)
    for e in events:
        if not e.gaps:
            groups[e.bucket].append(e)
    for key, (protected, revisit) in review.items():
        group = groups[key]
        kind = "同版搜索    " if group[0].query["op"] == "search" else "同版片段读取"
        items = ["普通", *(e.eid for e in group if e.role == "ordinary")]
        if protected:
            items += [f"必做 {protected} 次", *(e.eid for e in group if e.role == "required")]
        yield from rows(f"{key}  {kind}  重复 {revisit}", items)


def page(source, events, state, counts, summary, review, *, show_all):
    # 只筛选候选行和随行建议。重复总数仍取自完整的筛选结果。
    visible = {k: (protected, revisit) for k, (protected, revisit) in review.items()
               if show_all or revisit >= 2}
    view = "全部候选" if show_all else "普通重复至少 2 次"
    if any(e.gaps for e in events):
        view = "仅列可比子集" if show_all else f"仅列可比子集 · {view}"
    lines = [f"Agent 查阅复盘单 · 合成窗口 {source['window']} · {state} · {view}", counts]
    if summary:
        ordinary = sum(n for _, n in summary.values())
        required = sum(total - n for total, n in summary.values())
        repeats = sum(n for _, n in review.values())
        lines.append(f"可比范围  普通查阅 {ordinary} 次 · 其中重复 {repeats} 次 · 必做复核 {required} 次")
        lines.append("")
        if review:
            lines.extend(candidates(events, visible))
            hidden = len(review) - len(visible)
            if hidden:
                lines.append(f"候选共 {len(review)} 组，已隐藏 {hidden} 组。用 --all 查看全部。")
        else:
            lines.append("可比范围内无候选。")
    elif events:
        lines.append("没有可比事件，无法判断普通查阅是否重复。")
    else:
        lines.append("本窗口无事件。")

    # 全窗必做项包括未入选组和不可比的事件。始终从原序取，不能对候选行求和。
    keep = []
    for e in events:
        if e.role == "required":
            status = pending(e)
            keep.append(f"{e.eid}（{status}）" if status else e.eid)
    if keep:
        lines.extend(rows(f"保留复核（全窗已知 {len(keep)} 次）", keep))
    elif events:
        lines.append("全窗没有已知必做复核。")
    changes = list(rechecks(events))
    lines.extend(rows("换版重查", changes))
    if visible:
        lines.append(f"下次先核对 {next(iter(visible))} 组的普通查阅能否合并。必做复核逐次保留。")

    if summary:
        lines.extend(rows("分组汇总（可比总数/普通）", (f"{k} {n}/{o}" for k, (n, o) in summary.items())))
    if events:
        lines.append(f"原序回查 · 任务 {source['task']} · 主体 {source['actor']} · 范围 {source['scope']}")
        for seq, e in enumerate(events, 1):
            version = e.query["version"] or "未知"
            role = ROLE[e.role] if e.role == "required" else ROLE[e.role] + "    "
            note = detail(e)
            if e.gaps and e.result in ("hit", "miss", "read"):
                note += f" · 实收{RESULT[e.result]}"
            lines.append(f"{seq:02}  {e.eid}  {e.bucket}  {version}  {role}  {operation(e.query)}  {note}")
    caution = "换版须重新取答，命中状态不能说明内容相同。" if changes else ""
    lines.append(caution + "仅重放给定输入的保证，未求解。")
    return "\n".join(lines) + "\n"

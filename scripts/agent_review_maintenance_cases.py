"""隔离维护验收用的公开合成窗口。两张预期表直接按原序清单手算。"""


def _window(window, offsets, rows):
    """原序清单的每项给出事件号、组和用途。实收到同一版本的完整字节片段。"""
    common = {
        "task": "T71", "window": window, "actor": "U71", "scope": "S71",
        "count": len(rows),
    }
    groups = {
        bucket: {
            "op": "read", "version": "V71", "file": "F71",
            "offset": offset, "length": 32, "return": "bytes",
        }
        for bucket, offset in offsets.items()
    }
    requests = [
        {"eid": eid, "bucket": bucket, "role": role}
        for eid, bucket, role in rows
    ]
    source = {**common, "groups": groups, "requests": requests}
    received = {
        **common, "started": True, "ended": True, "truncated": False,
        "events": [
            {
                "seq": seq, **request, "result": "read",
                "query": groups[request["bucket"]].copy(),
            }
            for seq, request in enumerate(requests, 1)
        ],
    }
    return source, received


def cases():
    """逐窗给出清单、实收、汇总（总数、普通）、完整候选（必做、普通重复）。"""
    # W71 全为普通。H 的 02、03、05 与 L 的 01、04 均入选，默认只展开 H。
    # 每组的总数和普通次数相等，单看数值无法识别两列来源互换。
    source, received = _window("W71", {"L": 32, "H": 0}, [
        ("E01", "L", "ordinary"),
        ("E02", "H", "ordinary"),
        ("E03", "H", "ordinary"),
        ("E04", "L", "ordinary"),
        ("E05", "H", "ordinary"),
    ])
    yield source, received, {"H": (3, 3), "L": (2, 2)}, {"H": (0, 2), "L": (0, 1)}

    offsets = {"D": 64, "R": 96, "F": 128, "C": 160, "V": 192, "P": 224}
    source, received = _window("W72", offsets, [
        ("E01", "D", "required"),
        ("E02", "R", "ordinary"),
        ("E03", "F", "ordinary"),
        ("E04", "C", "required"),
        ("E05", "R", "ordinary"),
        ("E06", "V", "ordinary"),
        ("E07", "R", "ordinary"),
        ("E08", "D", "ordinary"),
        ("E09", "F", "required"),
        ("E10", "P", "ordinary"),
        ("E11", "R", "ordinary"),
        ("E12", "V", "required"),
        ("E13", "R", "ordinary"),
        ("E14", "F", "ordinary"),
        ("E15", "D", "required"),
        ("E16", "C", "required"),
        ("E17", "R", "ordinary"),
        ("E18", "V", "ordinary"),
        ("E19", "F", "required"),
        ("E20", "R", "ordinary"),
        ("E21", "P", "required"),
        ("E22", "R", "ordinary"),
        ("E23", "D", "ordinary"),
        ("E24", "R", "ordinary"),
        ("E25", "F", "ordinary"),
        ("E26", "V", "ordinary"),
        ("E27", "R", "ordinary"),
        ("E28", "R", "ordinary"),
    ])
    # C 只有必做 04、16。P 的 10 普通、21 必做。两组都不足两次普通。
    # D 必做 01、15，普通 08、23。仅重复一次，入选但默认隐藏。
    # F 必做 09、19，普通 03、14、25。必做和重复各两次。
    # R 全普通，02 后还有 05、07、11、13、17、20、22、24、27、28。
    # V 必做 12，普通 06、18、26。与 F、R 一样达到默认展开门槛。
    summary = {
        "C": (2, 0), "D": (4, 2), "F": (5, 3),
        "P": (2, 1), "R": (11, 11), "V": (4, 3),
    }
    review = {"D": (2, 1), "F": (2, 2), "R": (0, 10), "V": (1, 2)}
    yield source, received, summary, review

    # W73 明确开始并正常结束，清单和实收都没有事件。
    source, received = _window("W73", {}, [])
    yield source, received, {}, {}

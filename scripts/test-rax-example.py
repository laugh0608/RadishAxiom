#!/usr/bin/env python3
"""从空工作目录运行仓内 rax 原型，核对表翻译、源码定位和无参文本入口。"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

if not __debug__:
    raise RuntimeError("assertions must be enabled")

ROOT = Path(__file__).resolve().parents[1]
CRATE = ROOT / "crates/axiom-ir"
EXAMPLES = CRATE / "examples/rax"
WORLD = CRATE / "examples/offline_review/orders.world.jcs"
IR = CRATE / "tests/fixtures/v0.2/migrated"
SETS = ROOT / "contracts/ir-derived-obligations-v0.2/sets"


def digest(raw):
    return "sha256:" + sha256(raw).hexdigest()


def position(src, fragment, *, exact=False, offset=0):
    lines = src.read_text(encoding="utf-8").splitlines()
    (pos,) = (f"{i}:{line.index(fragment)+1+offset}" for i, line in enumerate(lines, 1)
              if not line.lstrip().startswith("//") and (line.strip() == fragment if exact else fragment in line))
    return pos


def marked(err, label, expression, pos):
    assert f'{label} {pos}  "{expression}"\n' in err, err
    code, caret = err.partition("\n" + label + " ")[2].splitlines()[1:3]
    assert caret == "  | " + " " * code.removeprefix("  | ").index(expression) + "^" * len(expression)


def equivalent(run, program, predicate, *others):
    for op in ("ir", "obligations"):
        original = run(op, program(predicate)).stdout
        for other in others:
            assert run(op, program(other)).stdout == original


def expected_span(doc, definition):
    """由冻结义务的主体确定订单源码中的原表达式。契约中的减法始终保留。"""
    subject = definition["subject"]
    kind = subject["kind"]
    if kind in ("document", "program"):
        return "settle"
    if kind == "contract":
        return "forall o in orders"
    if kind == "contract-path":
        assert subject["path"] == ["expression", "body", "then", "some", "right"]
        return "o.subtotal_cents - o.discount_cents"
    if kind == "node":
        node, = (n["definition"] for n in doc["nodes"] if n["id"] == subject["id"])
        if node["kind"] == "map":
            return "kept"
        assert node["kind"] == "filter"
        if node["predicate"]["op"] == "and":
            return "(o.state == OrderState.settled) and not (o.discount_cents == o.subtotal_cents)"
        return "o.state == OrderState.settled"
    if kind == "field" and subject["name"] == "order_id":
        return "o.order_id"
    if kind == "node-path":
        assert subject["path"] == ["fields", "0", "expression"]
    else:
        assert kind == "field" and subject["name"] == "net_cents"
    node, = (n["definition"] for n in doc["nodes"] if n["definition"]["kind"] == "map")
    op = {"int_add": "+", "int_sub": "-"}[node["fields"][0]["expression"]["op"]]
    return f"o.subtotal_cents {op} o.discount_cents"


def inventory(run, source, candidate, bench="ax-b01", count=13):
    ir = (IR / f"{bench}-{candidate}.jcs").read_bytes()
    p2 = (SETS / f"{bench}-{candidate}.jcs").read_bytes()
    return check_inventory(run, source, ir, p2, bench, count)


def check_inventory(run, source, ir, p2, bench, count):
    doc, manifest = json.loads(ir), json.loads(p2)
    assert run("ir", source).stdout == ir
    assert run("obligations", source).stdout == p2
    assert manifest["ir_artifact"] == digest(ir)
    raw = source.read_bytes()
    original = raw.decode().splitlines(keepends=True)
    shorthand = any(".must_find(" in line and not line.lstrip().startswith("//") for line in original)
    lines = run("check", source).stdout.decode().splitlines()
    assert lines[:3] == ["源码 " + digest(raw), "IR " + manifest["ir_document_digest"], "P2 " + digest(p2)]
    assert len(lines[4:]) == len(manifest["obligations"]) == count
    for line, target in zip(lines[4:], manifest["obligations"], strict=True):
        kind, ident, position = line.split()
        assert (kind, ident) == (target["definition"]["kind"], target["id"])
        row, col = map(int, position.split(":"))
        assert row >= 1 and col >= 1
        focus = run("check", source, "--target", ident).stdout.decode().splitlines()
        assert focus[:5] == [*lines[:4], line] and len(focus) == 6
        fragment = json.loads(focus[5])
        definition = target["definition"]
        if bench == "hello":
            subject = definition["subject"]
            prefix = {"program": "hello", "document": "hello", "contract": "forall s in seeds",
                      "node": "seeds", "id": "s.id", "message": '"Hello World"'}[subject.get("name", subject["kind"])]
        elif bench == "ax-b01":
            prefix = expected_span(doc, definition)
        else:
            prefix = relational_span(doc, definition, bench)
        assert fragment.startswith(prefix), (line, fragment, prefix)
        assert "".join(original[row - 1:])[col - 1:].startswith(fragment), line
        if kind == "contract-guarantee" and shorthand:
            assert ".must_find(" in fragment
        if kind == "field-origin" and shorthand:
            # 保证和映射里会出现同一个键和字符串，来源必须指向后者。
            assert ".map(" in "".join(original[:row])
        if bench == "ax-b01" and kind == "numeric-range":
            contract = target["definition"]["subject"]["kind"] == "contract-path"
            left = "must_find(o.order_id).net_cents ==" if shorthand else "n.net_cents =="
            assert (left if contract else "net_cents:") in original[row-1]
    guarantee, = (o for o in manifest["obligations"] if o["definition"]["kind"] == "contract-guarantee")
    return guarantee["id"]


def order_candidates(run, good, add, drop):
    programs = ((good, "correct"), (add, "wrong-add"), (drop, "wrong-drop-zero"))
    ids = {src: inventory(run, src, name) for src, name in programs}
    for src, target in ids.items():
        for other in [target[:16], *(ident for ident in ids.values() if ident != target)]:
            error = run("check", src, "--target", other, code=2)
            assert "完整义务 ID" in error.stderr.decode()
        replay = run("run", src, WORLD, code=0 if src == good else 1)
        if src == good:
            assert replay.stdout == b'net_cents=0  order_id="a"\nnet_cents=15  order_id="b"\n'
        status = replay.stderr.decode()
        assert "保证 " + position(src, "forall o in orders {", exact=True) + "  " + target in status
        assert ("本次输入未违反保证" if src == good else "本次输入违反保证") in status
        assert "保证查找" not in status  # 查找位于 if 分支内。
        if src == add:
            assert '键 "a" 的 net_cents 应为 0，实际为 20' in status
            expr = "o.subtotal_cents + o.discount_cents"
            assert f'相关实现 {position(src, expr)}  "{expr}"' in status
        if src == drop:
            assert '键 "a" 缺行' in status and "相关实现 " + position(src, "(o.state ==") in status
    return ids


def orders(run, tmp):
    good = EXAMPLES / "orders.rax"
    add = EXAMPLES / "orders-wrong-add.rax"
    drop = EXAMPLES / "orders-wrong-drop-zero.rax"
    ids = order_candidates(run, good, add, drop)

    # 文件名、注释和换行变化可移动区间，但不应改变规范 IR、P2 或沿用旧行号。
    path = tmp / "copy.rax"
    path.write_bytes(("// 合成副本\n" + good.read_text(encoding="utf-8")).replace("\n", "\r\n").encode())
    assert run("ir", path).stdout == (IR / "ax-b01-correct.jcs").read_bytes()
    assert run("obligations", path).stdout == (SETS / "ax-b01-correct.jcs").read_bytes()
    focused = run("check", path, "--target", ids[good]).stdout.decode()
    assert "源码 " + digest(path.read_bytes()) in focused and position(path, "forall o in orders {", exact=True) in focused
    path.write_bytes(good.read_bytes().replace(b"none => false,", b""))
    assert "none" in run("ir", path, code=2).stderr.decode()
    path.write_bytes(good.read_bytes().replace(b"none => false", b"none => n.net_cents == o.discount_cents"))
    assert "分支" in run("run", path, WORLD, code=2).stderr.decode()
    path.write_bytes(good.read_bytes().replace(b" <= ", b" == "))
    rejected = run("run", path, WORLD, code=2).stderr.decode()
    assert "前提 " + position(path, "forall o in orders { o.") in rejected and "\n保证 " not in rejected
    condition = "o.discount_cents == o.subtotal_cents"
    assert f'失败条件 {position(path, condition)}  "{condition}"' in rejected
    assert '键 "b" · 左值 5 · 右值 20' in rejected and "未执行转换" in rejected
    # 枚举成员在左，按源码顺序报告两侧的实际观测值。
    path.write_bytes(good.read_bytes().replace(
        b"o.discount_cents <= o.subtotal_cents", b"OrderState.pending == o.state"))
    rejected = run("run", path, WORLD, code=2).stderr.decode()
    assert '键 "a" · 左值 pending · 右值 settled' in rejected and "相关实现" not in rejected
    path.write_bytes(good.read_bytes().replace(b"order_id: o.order_id", b'order_id: "fixed"'))
    assert position(path, '"fixed"') in run("ir", path, code=2).stderr.decode()


def hello(run, tmp):
    src = EXAMPLES / "hello.rax"
    world = EXAMPLES / "hello.world.jcs"
    # 手工构造一行输入。表与行身份由声明重算，不从原型输出推取。
    def canonical(value):
        return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()

    def identity(kind, value):
        return digest(f"axiom-ir-v0.2:{kind}\0".encode() + canonical(value))

    record = identity("record-type", {"fields": [{"label": "public", "name": "id", "type": {"kind": "text"}}]})
    table = identity("table-type", {"record_type": record, "primary_key": ["id"], "capacity": "1"})
    seed = {"kind": "record", "record_type": record,
            "fields": [{"name": "id", "value": {"kind": "text", "value": "one"}}]}
    assert world.read_bytes() == canonical([{"interface": "seeds", "table_type": table, "rows": [seed]}])
    assert run("run", EXAMPLES / "echo.rax", world).stdout == b"one\n"
    assert run("run", EXAMPLES / "pending.rax", WORLD).stdout == b'fully_discounted=false  id="c"\n'
    original = src.read_text(encoding="utf-8")
    greeting = "Hello World"
    assert original.count(greeting) == 2
    assert run("run", src, world).stdout == b"Hello World\n"
    run("run", src, WORLD, code=2)
    changed = tmp / "greet.rax"
    replacement = "你好，世界"
    prefix, _, suffix = original.rpartition(greeting)
    changed.write_text(prefix + replacement + suffix, encoding="utf-8")
    assert "本次输入违反保证" in run("run", changed, world, code=1).stderr.decode()
    changed.write_text(original.replace(greeting, replacement), encoding="utf-8")
    assert run("run", changed, world).stdout == (replacement + "\n").encode()
    changed.write_text(original.replace("public", "sensitive", 1), encoding="utf-8")
    error = run("run", changed, world, code=2).stderr.decode()
    assert "public" in error and greeting not in error

    # 改为投影输入。同一份程序应随实际行变化，不能直接打印源码中的常量。
    changed.write_text(original.replace('"Hello World"', 's.id'), encoding="utf-8")
    assert run("run", changed, world).stdout == b"one\n"
    other = tmp / "another.world.jcs"
    row = json.loads(world.read_bytes())
    row[0]["rows"][0]["fields"][0]["value"]["value"] = "第二行"
    other.write_bytes(json.dumps(row, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode())
    assert run("run", changed, other).stdout == "第二行\n".encode()


def short_forms(run, tmp):
    # 问候没有独立冻结文件，取完整写法的 IR 与 P2，逐项在两种源码上重新定位。
    full = EXAMPLES / "hello.rax"
    short = EXAMPLES / "hello-short.rax"
    world = EXAMPLES / "hello.world.jcs"
    ir = run("ir", full).stdout
    p2 = run("obligations", full).stdout
    for src in [full, short]:
        target = check_inventory(run, src, ir, p2, "hello", 8)
        result = run("run", src, world)
        assert result.stdout == b"Hello World\n"
        assert f'保证 {position(src, "forall s in seeds")}  {target}' in result.stderr.decode()
        assert run("run", src, "--rows", "-", data=b'{"seeds":[]}').stdout == b""

    raw = short.read_bytes()
    message = b'"Hello World"'
    assert raw.count(message) == 2
    changed = tmp / "short.rax"
    original = json.loads(ir)
    for part, other in [("contracts", "nodes"), ("nodes", "contracts")]:
        before, _, after = (raw.partition(message) if part == "contracts" else raw.rpartition(message))
        changed.write_bytes(before + b'"Hello"' + after)
        updated = json.loads(run("ir", changed).stdout)
        assert updated[part] != original[part] and updated[other] == original[other]
        assert "本次输入违反保证" in run("run", changed, world, code=1).stderr.decode()

    condition = b'.must_find(s.id).message == "Hello World"'
    assert raw.count(condition) == 1
    for bad in [b".must_find(s.id).message", condition + b" and true"]:
        changed.write_bytes(raw.replace(condition, bad))
        run("check", changed, code=2)

    # 在简写中只改实现，三份候选仍须逐件匹配独立原件、13 项位置和原失败键。
    good = EXAMPLES / "orders-short.rax"
    raw = good.read_bytes()
    add, drop = tmp / "add.rax", tmp / "drop.rax"
    add.write_bytes(raw.replace(b"net_cents: o.subtotal_cents -", b"net_cents: o.subtotal_cents +"))
    drop.write_bytes(raw.replace(
        b"filter(o => o.state == OrderState.settled)",
        b"filter(o => (o.state == OrderState.settled) and not (o.discount_cents == o.subtotal_cents))"))
    order_candidates(run, good, add, drop)
    # 故意让待结算的 c 出现在输出中，must_miss 必须实际拒绝。
    assert b"net_orders.must_miss(o.order_id)" in raw
    changed.write_bytes(raw.replace(b"filter(o => o.state == OrderState.settled)", b"filter(o => true)"))
    extra = run("run", changed, WORLD, code=1).stderr.decode()
    assert "本次输入违反保证" in extra and '"c"' in extra
    changed.write_bytes(raw.replace(b" <= ", b" == "))
    rejected = run("run", changed, WORLD, code=2).stderr.decode()
    assert "前提 " + position(changed, "forall o in orders { o.") in rejected and "\n保证 " not in rejected


def text_entry(run, tmp):
    # main 无需行输入。原始单行写法和带注释的示例都要实际检查、运行。
    short = (EXAMPLES / "hello-short.rax").read_bytes()
    path = tmp / "entry.rax"
    entry = b'fn main() -> Text effects [] ensures result == "Hello World" { return "Hello World" }'
    path.write_bytes(entry)
    for src in (path, EXAMPLES / "hello-main.rax"):
        report = run("check", src).stdout.decode()
        assert "源码 " + digest(src.read_bytes()) in report and "义务数量 4" in report
        assert run("run", src).stdout == b"Hello World\n"
        run("ir", src, code=2)
        run("obligations", src, code=2)
        run("run", src, EXAMPLES / "hello.world.jcs", code=2)

    # 核心写出与非空效果仍然越界，分别在两种入口下拒绝。
    for source in [
        entry.replace(b"effects []", b"effects [stdout]"),
        entry.replace(b'return "Hello World"', b'return println("Hello World")'),
        b'fn main() effects [stdout] { println("Hello World") }',
        short.replace(b"effects []", b"effects [stdout]"),
        short.replace(b'message: "Hello World"', b'message: println("Hello World")'),
    ]:
        assert source not in (short, entry)
        path.write_bytes(source)
        run("check", path, code=2)


def row_input(run, tmp):
    for name, rows, world in [
        ("hello", "hello", EXAMPLES / "hello.world.jcs"),
        ("echo", "hello", EXAMPLES / "hello.world.jcs"),
        ("orders", "orders", WORLD),
        ("pending", "orders", WORLD),
    ]:
        source = EXAMPLES / f"{name}.rax"
        file = EXAMPLES / f"{rows}.json"
        old = run("run", source, world)
        for new in [run("run", source, "--rows", file),
                    run("run", source, "--rows", "-", data=file.read_bytes())]:
            assert (new.stdout, new.stderr) == (old.stdout, old.stderr)

    source = EXAMPLES / "echo.rax"
    def echo(rows, code):
        return run("run", source, "--rows", "-", data=rows, code=code)

    assert echo(b'{"seeds":[]}', 0).stdout == b""
    assert echo('{"seeds":[{"id":"你好"}]}'.encode(), 0).stdout == "你好\n".encode()
    for bad in [b'{}', b'{"seeds":[],"x":[]}', b'{"seeds":[{}]}', b'{"seeds":[{"id":true}]}',
                b'{"seeds":[{"id":"x","id":"y"}]}', b'{"seeds":[{"id":"x","extra":"y"}]}',
                b'{"seeds":[{"id":"x"},{"id":"x"}]}', b'{"seeds":[],"seeds":[]}', b' ' * (2**20+1)]:
        echo(bad, 2)
    # 输出标识符和指针，排除同行的注释与文本内容。
    typo = tmp / "typo.rax"
    typo.write_text(source.read_text(encoding="utf-8").replace(
        "message: s.id })", 'message: s.miss }) // hidden'), encoding="utf-8")
    err = run("check", typo, code=2).stderr.decode()
    assert position(typo, "miss") in err and "hidden" not in err
    code, mark = err.splitlines()[-2:]
    assert code.index("miss") == mark.index("^^^^")
    run("run", source, "--rows", code=2)



def relational_span(doc, definition, bench):
    subject = definition["subject"]
    kind = subject["kind"]
    join = bench == "ax-b02"
    if kind in ("document", "program"):
        return "enrich" if join else "summarize"
    if kind == "contract":
        return "forall o in orders" if join else "forall e in usage_events"
    if join:
        node, = (n["definition"] for n in doc["nodes"] if n["definition"]["kind"] == "lookup_join")
        if kind == "node":
            pair, = node["pairs"]
            return f'o.{pair["left"]} == c.{pair["right"]}'
        assert kind == "field"
        if subject["name"] == "order_id":
            return "o.order_id"
        assert subject["name"] == "tier"
        return "c.tier" if node["fields"][1]["expression"]["op"] == "field" else "CustomerTier.silver"
    if kind == "node":
        node, = (n["definition"] for n in doc["nodes"] if n["id"] == subject["id"])
        return {"map": "usage_events", "group": "account_id"}[node["kind"]]
    if kind == "field":
        return {"account_id": "account_id", "event_count": "count()", "total_units": "sum(units)"}[subject["name"]]
    if kind == "node-path":
        path, i = subject["path"]
        assert path == "aggregates"
        return ["count()", "sum(units)"][int(i)]
    assert kind == "contract-path"
    *prefix, i, suffix = subject["path"]
    assert prefix == ["expression", "body", "some", "values"] and suffix == "right"
    return ["usage_events.count_where(", "usage_events.sum_where("][int(i)]


def relational(run, tmp):
    for bench, name, cases, expected in [
        ("ax-b02", "tiers", [("correct", 8), ("wrong-region-join", 8), ("wrong-constant-tier", 8)],
         'order_id="O1"  tier=gold\norder_id="O2"  tier=silver\n'),
        ("ax-b03", "usage", [("correct", 14), ("wrong-single-group", 17), ("wrong-unit-sum", 17)],
         'account_id="A1"  event_count=2  total_units=10\naccount_id="A2"  event_count=1  total_units=3\n'),
    ]:
        rows = EXAMPLES / f"{name}.json"
        base = ROOT / f"benchmarks/keyed-finite-table-v0.1/{bench}/fixtures/base.input.json"
        tables = json.loads(base.read_bytes())["tables"]
        assert json.loads(rows.read_bytes()) == {t["name"]: t["rows"] for t in tables}
        original = EXAMPLES / f"{name}.rax"
        for case, count in cases:
            ok = case == "correct"
            src = original if ok else EXAMPLES / f"{name}-{case}.rax"
            target = inventory(run, src, case, bench, count)
            proc = run("run", src, "--rows", rows, code=0 if ok else 1)
            status = proc.stderr.decode()
            assert target in status
            if ok:
                assert proc.stdout.decode() == expected
                continue
            run("check", original, "--target", target, code=2)
            assert "本次输入违反保证" in status and "^^" in status
            if case == "wrong-region-join":
                assert "本次匹配 2 行" in status and "连接条件 " + position(src, "o.region ==") in status
            elif case == "wrong-constant-tier":
                assert '键 "O1" 的 tier 应为 "gold"，实际为 "silver"' in status
                assert "相关实现 " + position(src, "CustomerTier.silver") in status
            elif case == "wrong-single-group":
                assert 'account_id="A1"' in status and "缺行" in status
                assert "分组前映射 " + position(src, '"ALL"') in status
            else:
                assert 'account_id="A1" 的 total_units 应为 10，实际为 2' in status
                assert "分组前映射 " + position(src, "units: 1", offset=len("units: ")) in status

    usage = EXAMPLES / "usage.rax"
    raw = b'{"usage_events":[{"event_id":"E4","account_id":"B","units":"0"}]}'
    assert run("run", usage, "--rows", "-", data=raw).stdout == b'account_id="B"  event_count=1  total_units=0\n'
    assert not run("run", usage, "--rows", "-", data=b'{"usage_events":[]}').stdout
    # 保证用错查找字段时，不能擅自将失败归到同名输出字段。
    changed = tmp / "bad-key.rax"
    changed.write_bytes(usage.read_bytes().replace(b"lookup(e.account_id)", b"lookup(e.event_id)"))
    status = run("run", changed, "--rows", EXAMPLES / "usage.json", code=1).stderr.decode()
    assert 'event_id="E1"' in status and "相关实现" not in status and "分组前映射" not in status


def lookup_preconditions(run, tmp):
    tiers = EXAMPLES / "tiers.rax"
    source = tiers.read_text(encoding="utf-8")
    rows = json.loads((EXAMPLES / "tiers.json").read_bytes())
    first, second = rows["orders"]
    good, silver = rows["customers"]
    lookup = "customers.lookup(o.customer_id)"
    fk = f"match {lookup} {{ none => false, some(c) => true }}"
    assert source.count(fk) == 1

    def program(predicate):
        if predicate == fk:
            return tiers
        path = tmp / "precondition.rax"
        path.write_text(source.replace(fk, predicate), encoding="utf-8")
        return path

    def execute(path, customers, orders, code):
        data = json.dumps(dict(customers=customers, orders=orders)).encode()
        return run("run", path, "--rows", "-", data=data, code=code).stderr.decode()

    def rejected(predicate, customers, query=None, failure=None, *, orders=(first,), key="O1",
                 call=lookup, forbidden=False):
        path = program(predicate)
        err = execute(path, customers, orders, 2)
        assert "前提拒绝，未检查保证" in err and "未执行转换" in err and "原因 false" in err, err
        assert not any(s in err for s in ("\n保证 ", "违反保证", "失败等式", "相关实现", "分组前映射",
                                          "连接条件", "本次匹配", "program-fault", "缩减", "删行", "\n键 ")), err
        # 保证中可能有同样的查找，只接受原前提里的区间。
        pre = path.read_text(encoding="utf-8").partition("// ensures")[0]
        labels = []

        def mark(label, expression):
            assert pre.count(expression) == 1
            before = pre.partition(expression)[0].split("\n")
            pos = f"{len(before)}:{len(before[-1]) + 1}"
            labels.append((label, pos))
            if label != "前提":
                marked(err, label, expression, pos)

        mark("前提", "forall o in orders")
        reasons = ("关联记录缺失", "命中后条件不成立", "不应命中却命中")
        if query is None:
            assert not any(s in err for s in ("前提查找", "键 ", *reasons)), err
        else:
            mark("前提查找", call)
            reason = "关联记录缺失" if failure is None else "命中后条件不成立"
            if forbidden:
                assert failure is None
                reason = "不应命中却命中"
            assert [s for s in reasons if s in err] == [reason], err
            assert [line for line in err.splitlines() if "键 " in line] == [
                f'{reason} · 行键 "{key}" · 查找键 "{query}"']
        if failure is None:
            assert not any(s in err for s in ("失败条件", "左值", "右值", "命中后条件不成立")), err
        else:
            expr, left, right = failure
            mark("失败条件", expr)
            assert "关联记录缺失" not in err and f"左值 {left} · 右值 {right}\n" in err, err
        assert re.findall(r"^(\S+) (\d+:\d+)", err, re.M) == labels, err
        assert err.count("\n  | ") == len(labels) * 2, err

    # 缺少外键先拒绝前提，缺少整张表则直接拒绝输入。
    rejected(fk, [good], "C2", orders=[first, second], key="O2")
    bad = run("run", tiers, "--rows", "-", data=json.dumps(dict(orders=rows["orders"])).encode(), code=2)
    assert "缺少输入端口 customers" in bad.stderr.decode() and "前提查找" not in bad.stderr.decode()

    region, tier = "c.region == o.region", "c.tier == CustomerTier.gold"
    flipped = "CustomerTier.gold == c.tier"
    pair = fk.replace("=> true", f"=> {region} and {tier}")
    swapped = fk.replace("=> true", f"=> {flipped} and o.region == c.region")
    repeated = pair.replace(tier, f"{tier} and {flipped}")
    outer = pair + "\n        and " + swapped.replace("some(c)", "some(z)").replace("c.", "z.")
    equivalent(run, program, pair, swapped, repeated, outer)

    # 两行都失败。首行命中且两个条件均假，规范顺序先看等级，次行缺失不能抢先。
    wrong = dict(good, region="south", tier="silver")
    rejected(pair, [wrong], "C1", (tier, "silver", "gold"), orders=[first, second])
    rejected(swapped, [wrong], "C1", (flipped, "gold", "silver"))
    rejected(pair, [silver], "C1", orders=[first, second])
    rejected(repeated, [wrong])  # 首错重复，不移到唯一的地区等式。
    rejected(repeated, [dict(good, region="south")], "C1", (region, '"south"', '"north"'))
    rejected(outer, [wrong])
    rejected(outer, [])

    # 行键 O1、查找键 north 与实际连接值 C1 各不相同。
    other = "customers.lookup(o.region)"
    by_region = fk.replace(lookup, other).replace("=> true", "=> " + tier)
    hit = dict(good, customer_id="north")
    rejected(by_region, [good], "north", call=other)
    rejected(by_region, [good, dict(hit, tier="silver")], "north", (tier, "silver", "gold"), call=other)
    joined = execute(program(by_region), [hit], [first], 1)
    assert "program-fault" in joined and "本次匹配 0 行" in joined and "前提" not in joined

    # 简写缺行时即使源码含有 ==，也没有执行比较。命中后才标完整原式。
    find = "customers.must_find(o.customer_id)"
    equal_region = f"{find}.region == o.region"
    equivalent(run, program, equal_region, fk.replace("=> true", "=> " + region))
    rejected(equal_region, [dict(silver, region="south")], "C1", orders=[first, second], call=find)
    rejected(equal_region, [wrong], "C1", (equal_region, '"south"', '"north"'),
             orders=[first, second], call=find)
    find_region = "customers.must_find(o.region)"
    equal_tier = f"{find_region}.tier == CustomerTier.gold"
    equivalent(run, program, equal_tier, by_region, by_region.replace(tier, flipped))
    rejected(equal_tier, [good], "north", call=find_region)
    rejected(equal_tier, [good, dict(hit, tier="silver")], "north",
             (equal_tier, "silver", "gold"), call=find_region)

    # 要求缺席时，未命中应放行。只有实际命中的行可拒绝前提，且没有失败等式。
    miss = "customers.must_miss(o.region)"
    explicit_miss = f"match {other} {{ none => true, some(c) => false }}"
    duplicate = f"{explicit_miss} and {explicit_miss.replace('some(c)', 'some(z)')}"
    equivalent(run, program, miss, explicit_miss, duplicate)
    both = [first, dict(second, region="south")]
    for predicate, call in ((miss, miss), (explicit_miss, other)):
        rejected(predicate, [hit], "north", orders=both, call=call, forbidden=True)
        rejected(predicate, [good, dict(hit, customer_id="south")], "south", orders=both,
                 key="O2", call=call, forbidden=True)
        passed = execute(program(predicate), [good], [first], 0)
        assert "本次输入未违反保证" in passed and "前提" not in passed
        joined = execute(program(predicate), [], [first], 1)
        assert "program-fault" in joined and "本次匹配 0 行" in joined and "前提" not in joined
    rejected(duplicate, [hit])

    # 局部假值、命中或缺行均不足以说明拒绝原因。
    allow_missing = by_region.replace("none => false", "none => true")
    passed = execute(program(allow_missing), [good], [first], 0)
    assert "本次输入未违反保证" in passed and "前提" not in passed
    rejected(allow_missing, [good, dict(hit, tier="silver")])
    rejected(fk.replace("=> true", "=> false"), [good])
    rejected(fk.replace("=> true", "=> false"), [])
    rejected(f"not ({pair})", [good])
    rejected(f'if o.region == "south" {{ true }} else {{ {pair} }}', [wrong])
    rejected(f"{pair} and {by_region}", [good])
    rejected(f'if o.region == "north" {{ {miss} }} else {{ true }}', [hit])
    rejected('customers.must_miss("C1")', [good])
    rejected(f'{find}.region == "masked"', [good])
    rejected(fk.replace("o.customer_id", '"not-a-customer"'), [good])
    rejected(fk.replace("=> true", '=> c.region == "masked"'), [good])
    rejected(fk.replace("=> true", "=> o.region == o.customer_id"), [good])
    escaped = execute(tiers, [], [dict(first, order_id="A\n", customer_id="B\x1b")], 2)
    assert r'关联记录缺失 · 行键 "A\n" · 查找键 "B\u{1b}"' in escaped and "\x1b" not in escaped

    # 行键与实际查询值可独立取四种标量类型。整数行输入用字符串，显示时不带引号。
    keys = [("Text", "O1", "C1"), ("CustomerTier", "gold", "silver"),
            ("Bool", True, False), ("Number", "1", "3")]

    def shown(ty, value):
        return json.dumps(value) if ty in ("Text", "Bool") else value

    typed = tmp / "typed-lookup.rax"
    for outer, key, _ in keys:
        for inner, _, query in keys:
            src = source.replace("order_id: public Text", f"order_id: public {outer}")
            src = src.replace("customer_id: public Text", f"customer_id: public {inner}")
            if "Number" in (outer, inner):
                src = "type Number = Int<0..=5>\n" + src
            order = dict(first, order_id=key, customer_id=query)
            found = [dict(good, customer_id=query, region="south")]
            reverse = fk.replace("=> true", "=> o.region == c.region")
            for predicate, customers, reason, values in [
                (reverse, [], "关联记录缺失", None),
                (reverse, found, "命中后条件不成立", '左值 "north" · 右值 "south"'),
                (equal_region, [], "关联记录缺失", None),
                (equal_region, found, "命中后条件不成立", '左值 "south" · 右值 "north"'),
                ("customers.must_miss(o.customer_id)", found, "不应命中却命中", None),
                (explicit_miss.replace(other, lookup), found, "不应命中却命中", None),
            ]:
                typed.write_text(src.replace(fk, predicate), encoding="utf-8")
                err = execute(typed, customers, [order], 2)
                assert f"{reason} · 行键 {shown(outer, key)} · 查找键 {shown(inner, query)}" in err, err
                assert ("失败条件" in err) == bool(values)
                assert [line for line in err.splitlines() if "左值" in line or "右值" in line] == (
                    [values] if values else [])
                assert "未执行转换" in err and "连接条件" not in err


def output_lookups(run, tmp):
    # 实现误用加法。A 的折扣为零，B 与 C 可分别构造缺行和金额错误。
    path = tmp / "output-lookup.rax"
    source = """type Money = Int<0..=100>
table Orders key(id) capacity(3) {
    id: public Text, ref: public Text, keep: public Bool,
    price: public Money, discount: public Money
}
table Bills key(id) capacity(3) { id: public Text, amount: public Money }
transform settle(orders: Orders) -> bills: Bills effects []
requires { forall o in orders { o.discount <= o.price } }
ensures {
    forall o in orders {
        CONDITION
    }
}
{
    let selected = orders.filter(o => o.keep)
    return selected.map(o => { o.id, amount: o.price + o.discount })
}
"""

    def program(condition, direct=False, template=source):
        text = template.replace("CONDITION", condition)
        if direct:
            text = text.replace("    let selected = orders.filter(o => o.keep)\n", "")
            text = text.replace("selected.map", "orders.map")
        path.write_text(text, encoding="utf-8")
        return path

    def execute(condition, *rows, code=1, direct=False, template=source):
        data = json.dumps(dict(orders=rows)).encode()
        path = program(condition, direct, template)
        return run("run", path, "--rows", "-", data=data, code=code).stderr.decode()

    def check(err, summary=None, *, call=None, equality=None, implementation=None, values=None):
        assert "本次输入违反保证" in err and "原因 false" in err and "前提" not in err, err
        labels = [("保证", position(path, "forall o in orders {", exact=True))]
        for label, expr in [("保证查找", call), ("失败等式", equality), ("相关实现", implementation)]:
            if expr:
                pos = position(path, expr)
                marked(err, label, expr, pos)
                labels.append((label, pos))
        assert sorted(re.findall(r"^(\S+) (\d+:\d+)", err, re.M)) == sorted(labels), err
        assert err.count("\n  | ") == 2 * len(labels), err
        details = [line for line in err.splitlines() if line.startswith(("键 ", "行键 ", "操作数 ", "左值 "))]
        expected = [summary] if summary else []
        if values:
            left, right = values
            expected += ["操作数 price=7 · discount=2", f"左值 {left} · 右值 {right}"]
        assert sorted(details) == sorted(expected), err
        if not summary:
            assert len(err.splitlines()) == 5, err
        elif summary.startswith("行键 "):
            assert err.index("\n保证查找 ") < err.index("\n" + summary), err

    a = dict(id="A", ref="X", keep=True, price="7", discount="0")
    b = dict(a, id="B", discount="2")
    absent = dict(b, keep=False)
    c = dict(b, id="C")
    find, miss, lookup = ("bills." + name + "(o.id)" for name in ("must_find", "must_miss", "lookup"))
    short = find + ".amount == o.price - o.discount"
    eq, flip = "r.amount == o.price - o.discount", "o.price - o.discount == r.amount"

    def found(expr):
        return f"match {lookup} {{\n            none => false, some(r) => {expr}\n        }}"

    full, swapped = found(eq), found(flip)
    clause = found(f"{eq} and {flip}")
    outer = full + " and " + swapped.replace("some(r)", "some(z)").replace("r.", "z.")
    equivalent(run, program, short, full, swapped, clause, outer)
    for condition, call, expr in [(short, find, short), (full, lookup, eq), (swapped, lookup, flip)]:
        check(execute(condition, a, absent, c), '键 "B" 缺行', call=call, implementation="o.keep")
        for direct in (False, True):
            err = execute(condition, a, b, dict(c, keep=False), direct=direct)
            check(err, '键 "B" 的 amount 应为 5，实际为 9', call=call, equality=expr,
                  implementation="o.price + o.discount", values=(5, 9) if expr == flip else (9, 5))
        assert "未违反保证" in execute(condition, a, code=0)

    # 只有命中分支重复时，缺行仍有唯一来源。首错重复不能借用后续失败行。
    check(execute(clause, a, absent, c), '键 "B" 缺行', call=lookup, implementation="o.keep")
    check(execute(clause, a, b, dict(c, keep=False)))
    check(execute(outer, a, absent, c))
    check(execute(outer, a, b))

    forbidden = f"match {lookup} {{ none => true, some(r) => false }}"
    repeated = forbidden + " and " + forbidden.replace("some(r)", "some(z)")
    equivalent(run, program, miss, forbidden, repeated)
    for condition, call in [(miss, miss), (forbidden, lookup)]:
        check(execute(condition, dict(a, keep=False), b, c), '键 "B" 不应命中却命中', call=call)
        check(execute(condition, b, direct=True), '键 "B" 不应命中却命中', call=call)
        assert "未违反保证" in execute(condition, absent, code=0)
    check(execute(repeated, b))
    check(execute(found("false"), b))  # 两支恒假，不能只看命中分支推定缺席要求。

    # 非主键查找。A 的预期来自 A 的 7 - 2，实际值来自 B 的 12 + 1。
    # 删掉 B、筛掉 B、命中 B 但金额错误三者都返回 false。
    def by_ref(expr):
        return expr.replace("o.id", "o.ref")

    requester = dict(a, ref="B", discount="2")
    target = dict(b, ref="B", price="12", discount="1")
    filtered = dict(target, keep=False)
    prefix = '行键 "A" · 查询字段 ref · 查找键 "B" · '
    missing = prefix + "被引用行不存在"
    excluded = prefix + "被引用行已被筛掉"
    mismatch = prefix + '命中行 "B" 的 amount 应为 5，实际为 13'
    query = by_ref(lookup)
    equivalent(run, program, *map(by_ref, [short, full, swapped, clause, outer]))
    for condition, call, expr in [(by_ref(short), by_ref(find), by_ref(short)),
                                  (by_ref(full), query, eq), (by_ref(swapped), query, flip)]:
        check(execute(condition, requester), missing, call=call)
        check(execute(condition, requester, filtered), excluded, call=call, implementation="o.keep")
        values = (5, 13) if expr == flip else (13, 5)
        for direct in (False, True):
            err = execute(condition, requester, target, c, direct=direct)
            check(err, mismatch, call=call, equality=expr, implementation="o.price + o.discount",
                  values=values)
        # 被筛掉的是 A 自身，B 仍在。不能把 A 的筛选条件标为缺行原因。
        check(execute(condition, dict(requester, keep=False), target), mismatch, call=call,
              equality=expr, implementation="o.price + o.discount", values=values)
        assert "未违反保证" in execute(condition, requester, dict(target, price="5", discount="0"), code=0)

    # B、C 的输出金额相同。改查 C 后要同时换掉查找键与命中行。
    err = execute(by_ref(short), dict(requester, ref="C"), target, dict(target, id="C"))
    check(err, mismatch.replace('"B"', '"C"'), call=by_ref(find), equality=by_ref(short),
          implementation="o.price + o.discount", values=(13, 5))

    # 命中分支为常量真或重复等式，都不影响唯一的缺行分支。
    for condition in (by_ref(found("true")), by_ref(clause)):
        check(execute(condition, requester), missing, call=query)
        check(execute(condition, requester, filtered), excluded, call=query, implementation="o.keep")
    check(execute(by_ref(clause), requester, target, c))
    for rows in [(requester,), (requester, filtered), (requester, target)]:
        check(execute(by_ref(outer), *rows))

    # 规范顺序先减 discount。重复另一式不影响首错，重复首错或整个查询则只能标保证。
    other = "r.amount == o.price - o.price"
    multi = by_ref(found(f"{other} and {eq}"))
    reversed_multi = by_ref(found(f"{flip} and {other} and {other}"))
    ambiguous = by_ref(found(f"{eq} and {other} and {flip}"))
    duplicate = f"{multi} and {reversed_multi}"
    equivalent(run, program, multi, reversed_multi, ambiguous, duplicate)
    for direct in (True, False):
        for body, expr, sides in [(multi, eq, (13, 5)), (reversed_multi, flip, (5, 13))]:
            check(execute(body, requester, target, direct=direct), mismatch, call=query,
                  equality=expr, implementation="o.price + o.discount", values=sides)
        for body in (ambiguous, duplicate):
            check(execute(body, requester, target, direct=direct))
    check(execute(multi, requester))
    check(execute(multi, requester, filtered))
    check(execute(by_ref(found(f"{eq} and r.amount == o.price")), requester, target))
    check(execute(found(f"{eq} and {other}"), b))  # 同键的筛选再映射不在合取扩展内。

    # 只有把缺行归因于筛选时才依赖谓词来源。
    duplicate_filter = source.replace("o.keep)", "o.keep and o.keep)")
    check(execute(by_ref(short), requester, filtered, template=duplicate_filter))
    check(execute(short, absent, template=duplicate_filter))
    check(execute(by_ref(short), requester, template=duplicate_filter), missing, call=by_ref(find))
    check(execute(by_ref(short), requester, target, template=duplicate_filter), mismatch,
          call=by_ref(find), equality=by_ref(short), implementation="o.price + o.discount",
          values=(13, 5))

    equivalent(run, program, *map(by_ref, [miss, forbidden, repeated]))
    for condition, call in [(by_ref(miss), by_ref(miss)), (by_ref(forbidden), query)]:
        check(execute(condition, requester, target), prefix + '命中行 "B"，不应命中却命中', call=call)
        assert "未违反保证" in execute(condition, requester, code=0)
        assert "未违反保证" in execute(condition, requester, filtered, code=0)
    check(execute(by_ref(repeated), requester, target))

    # 查询值碰巧等于本行主键时仍按查询字段解释。
    self_ref = dict(b, ref="B")
    same = '行键 "B" · 查询字段 ref · 查找键 "B" · '
    check(execute(by_ref(short), self_ref), same + '命中行 "B" 的 amount 应为 5，实际为 9',
          call=by_ref(find), equality=by_ref(short), implementation="o.price + o.discount", values=(9, 5))
    check(execute(by_ref(miss), self_ref), same + '命中行 "B"，不应命中却命中', call=by_ref(miss))
    check(execute(by_ref(short), dict(self_ref, keep=False)), same + "被引用行已被筛掉",
          call=by_ref(find), implementation="o.keep")
    check(execute(by_ref(short), a), '行键 "A" · 查询字段 ref · 查找键 "X" · 被引用行不存在',
          call=by_ref(find))

    # 两支恒假、非减法比较和允许缺行的比较均不在本次范围内。
    check(execute(by_ref(found("false")), requester))
    check(execute(by_ref(found("false")), requester, target))
    check(execute(by_ref(found("r.amount == o.price")), requester, target))
    check(execute(by_ref(full.replace("none => false", "none => true")), requester, target))
    check(execute(found("r.amount == o.price"), b))
    check(execute(found(eq).replace("none => false", "none => true"), b))
    check(execute(found("false"), absent))
    rejected = execute(short, absent, dict(c, discount="9"), code=2)
    assert "前提拒绝，未检查保证" in rejected and "\n保证 " not in rejected
    fault = execute(short, dict(b, price="99"))
    assert "program-fault" in fault
    ref_rejected = execute(by_ref(short), requester, dict(target, discount="13"), code=2)
    assert "前提拒绝，未检查保证" in ref_rejected and "\n保证 " not in ref_rejected
    ref_fault = execute(by_ref(short), requester, dict(target, price="100"))
    assert "program-fault" in ref_fault
    for err in (rejected, fault, ref_rejected, ref_fault):
        assert not any(s in err for s in ("保证查找", "失败等式", "操作数", "相关实现", "行键 ")), err

    # 仍是保键映射，但主键改名或换成整数不提供行级提示。
    renamed = source.replace("Bills key(id) capacity(3) { id:", "Bills key(bill) capacity(3) { bill:")
    renamed = renamed.replace("{ o.id, amount:", "{ bill: o.id, amount:")
    integer = source.replace("id: public Text", "id: public Money")
    for template, row in [(renamed, b), (integer, dict(b, id="1"))]:
        check(execute(short, row, template=template))
        check(execute(short, dict(row, keep=False), template=template))
        check(execute(miss, row, template=template))
    numeric = integer.replace("ref: public Text", "ref: public Money")
    for template, first, second in [
        (renamed, requester, target),
        (numeric, dict(requester, id="1", ref="2"), dict(target, id="2", ref="2")),
    ]:
        check(execute(by_ref(short), first, template=template))
        check(execute(by_ref(short), first, dict(second, keep=False), template=template))
        check(execute(by_ref(short), first, second, template=template))
        check(execute(by_ref(miss), first, second, template=template))


def row_failures(run, tmp):
    orders = EXAMPLES / "orders.rax"
    for issue in ["主键升序", "duplicate-key", "enum-member", "range"]:
        data = json.loads((EXAMPLES / "orders.json").read_bytes())
        items = data["orders"]
        if issue == "主键升序":
            items.reverse()
        elif issue == "duplicate-key":
            items[1]["order_id"] = "a"
        elif issue == "enum-member":
            items[1]["state"] = "other"
        else:
            items[1]["subtotal_cents"] = "100001"
        result = run("run", orders, "--rows", "-", data=json.dumps(data).encode(), code=2)
        assert issue in result.stderr.decode() and "\n保证 " not in result.stderr.decode()
    changed = tmp / "hidden.rax"
    changed.write_bytes(b'transform q("a\nMASKME" ?)')
    assert b"MASKME" not in run("check", changed, code=2).stderr
    wrong = (EXAMPLES / "orders-wrong-add.rax").read_bytes()
    changed.write_bytes(wrong.replace(b"+ o.discount_cents", b"+ // MASKME\n o.discount_cents"))
    assert b"MASKME" not in run("run", changed, WORLD, code=1).stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    exe = parser.parse_args().binary.resolve(strict=True)
    with TemporaryDirectory(prefix="axiom-rax-") as directory:
        tmp = Path(directory)
        work = tmp / "empty"
        work.mkdir()

        def run(*args, code=0, data=b""):
            proc = subprocess.run([exe, *args], cwd=work, capture_output=True, input=data, timeout=15)
            assert proc.returncode == code and b"panicked" not in proc.stderr, (args, proc.returncode, proc.stderr)
            if code:
                assert not proc.stdout and proc.stderr, args
            elif args[0] != "run":
                assert proc.stdout and not proc.stderr, (args, proc.stderr)
            return proc

        orders(run, tmp)
        hello(run, tmp)
        short_forms(run, tmp)
        text_entry(run, tmp)
        row_input(run, tmp)
        row_failures(run, tmp)
        relational(run, tmp)
        lookup_preconditions(run, tmp)
        output_lookups(run, tmp)
        assert not list(work.iterdir())
    print("rax OK · 9 份基准 IR 与完整 P2、111 项定位、问候与订单简写对照、无参文本入口、跨候选拒绝、"
          "六种错误实现、文本变体、查找前提、保证输出查找、行输入与错误标记")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""从空工作目录运行仓内 rax 原型，核对订单翻译、源码定位和实际文本输出。"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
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


def inventory(run, source, candidate):
    ir = (IR / f"ax-b01-{candidate}.jcs").read_bytes()
    p2 = (SETS / f"ax-b01-{candidate}.jcs").read_bytes()
    doc, manifest = json.loads(ir), json.loads(p2)
    assert run("ir", source).stdout == ir
    assert run("obligations", source).stdout == p2
    assert manifest["ir_artifact"] == digest(ir)
    raw = source.read_bytes()
    original = raw.decode().splitlines(keepends=True)
    lines = run("check", source).stdout.decode().splitlines()
    assert lines[:3] == ["源码 " + digest(raw), "IR " + manifest["ir_document_digest"], "P2 " + digest(p2)]
    assert len(lines[4:]) == len(manifest["obligations"]) == 13
    for line, target in zip(lines[4:], manifest["obligations"], strict=True):
        kind, ident, position = line.split()
        assert (kind, ident) == (target["definition"]["kind"], target["id"])
        row, col = map(int, position.split(":"))
        assert row >= 1 and col >= 1
        focus = run("check", source, "--target", ident).stdout.decode().splitlines()
        assert focus[:5] == [*lines[:4], line] and len(focus) == 6
        fragment = json.loads(focus[5])
        assert fragment.startswith(expected_span(doc, target["definition"])), (line, fragment)
        assert "".join(original[row - 1:])[col - 1:].startswith(fragment), line
        if kind == "numeric-range":
            assert (row == 21) == (target["definition"]["subject"]["kind"] == "contract-path")
    guarantee, = (o for o in manifest["obligations"] if o["definition"]["kind"] == "contract-guarantee")
    return guarantee["id"]


def orders(run, tmp):
    good = EXAMPLES / "orders.rax"
    add = EXAMPLES / "orders-wrong-add.rax"
    drop = EXAMPLES / "orders-wrong-drop-zero.rax"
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
        assert "保证 17:5  " + target in status
        assert ("本次输入未违反保证" if src == good else "本次输入违反保证") in status
        if src == add:
            assert '键 "a" 的 net_cents 应为 0，实际为 20' in status
            assert '相关实现 32:20  "o.subtotal_cents + o.discount_cents"' in status
        if src == drop:
            assert '键 "a" 缺行' in status and "相关实现 30:9" in status

    # 文件名、注释和换行变化可移动区间，但不应改变规范 IR、P2 或沿用旧行号。
    path = tmp / "copy.rax"
    path.write_bytes(("// 合成副本\n" + good.read_text(encoding="utf-8")).replace("\n", "\r\n").encode())
    assert run("ir", path).stdout == (IR / "ax-b01-correct.jcs").read_bytes()
    assert run("obligations", path).stdout == (SETS / "ax-b01-correct.jcs").read_bytes()
    focused = run("check", path, "--target", ids[good]).stdout.decode()
    assert "源码 " + digest(path.read_bytes()) in focused and "18:5" in focused
    path.write_bytes(good.read_bytes().replace(b"none => false,", b""))
    assert "none" in run("ir", path, code=2).stderr.decode()
    path.write_bytes(good.read_bytes().replace(b"none => false", b"none => n.net_cents == o.discount_cents"))
    assert "分支" in run("run", path, WORLD, code=2).stderr.decode()
    path.write_bytes(good.read_bytes().replace(b" <= ", b" == "))
    rejected = run("run", path, WORLD, code=2).stderr.decode()
    assert "前提 14:5" in rejected and "保证 17:5" not in rejected
    path.write_bytes(good.read_bytes().replace(b"order_id: o.order_id", b'order_id: "fixed"'))
    assert "31:19" in run("ir", path, code=2).stderr.decode()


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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    exe = parser.parse_args().binary.resolve(strict=True)
    with TemporaryDirectory(prefix="axiom-rax-") as directory:
        tmp = Path(directory)
        work = tmp / "empty"
        work.mkdir()

        def run(*args, code=0):
            proc = subprocess.run([exe, *args], cwd=work, capture_output=True, stdin=subprocess.DEVNULL, timeout=15)
            assert proc.returncode == code and b"panicked" not in proc.stderr, (args, proc.returncode, proc.stderr)
            if code:
                assert not proc.stdout and proc.stderr, args
            elif args[0] != "run":
                assert proc.stdout and not proc.stderr, (args, proc.stderr)
            return proc

        orders(run, tmp)
        hello(run, tmp)
        assert not list(work.iterdir())
    print("rax OK · 3 份订单 IR 与完整 P2、39 项定位、跨候选拒绝、两种错误实现、问候与文本变体")


if __name__ == "__main__":
    main()

"""重现合成班次审阅。枚举假设输出只用于检查 Post，与真实候选的执行分开。"""
from collections import Counter
from itertools import product
import json
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

if not __debug__:
    raise RuntimeError("assertions must be enabled")

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from p3_query_semantics import Interpreter
from p4b_replay_semantics import observe, world_bytes

REF = runpy.run_path(str(ROOT / "scripts/test-reference-repair.py"))
TOOLS = REF["TOOLS"]
A, B, C = (REF[k] for k in "ABC")
REPAIR = REF["PROGRAMS"]["repair"]
DROP = REPAIR.replace("return trips.map", "let kept = trips.filter(t => t.id != t.service)\n    return kept.map")
LATE = dict(A, depart=72)
BACK = dict(B, service="A")
# C 与 A 同要 B.gate=67，只有 warn 冲突。两行都保留才看得出来。
HIDDEN = dict(C, service="B", gap=23, lead=25)

# 手算期望。数字指 rax run 退出码。可满足时只列出被引用的键。
SAME = {"B": (65, 65)}
SWAP = {"A": (65, 65), "B": (67, 67)}
CASES = [
    ("original", "wrong", (A, B), 1, SAME),
    ("drop", "filtered", (A, B), 1, SAME),
    ("repair", "empty", (), 0, {}),
    ("repair", "absent", (A,), 1, SAME),
    ("repair", "agree", (A, B), 0, SAME),
    ("repair", "offsets", (dict(LATE, gap=7, lead=7), B), 0, SAME),
    ("repair", "gate", (dict(A, gap=6), B), 1, None),
    ("repair", "warn", (dict(A, lead=6), B), 1, None),
    ("repair", "both", (LATE, B), 1, None),
    ("repair", "cycle", (LATE, BACK), 1, SWAP),
    ("repair", "free", (LATE, BACK, C), 1, {**SWAP, "C": (82, 78)}),
    ("repair", "hidden", (LATE, BACK, HIDDEN), 1, None),
    # 连同 empty、cycle 和 hidden 检查三行的全部子集。AC 仍冲突，但已查不到 B。
    ("repair", "A", (LATE,), 1, {"B": (67, 67)}),
    ("repair", "B", (BACK,), 1, {"A": (65, 65)}),
    ("repair", "C", (HIDDEN,), 1, {"B": (67, 65)}),
    ("repair", "AC", (LATE, HIDDEN), 1, None),
    ("repair", "BC", (BACK, HIDDEN), 1, {"A": (65, 65), "B": (67, 65)}),
    ("repair", "pre-rejected", (dict(A, gap=71), B), 2, None),
    ("repair", "input-rejected", (A, A), 2, None),
]


def world(rows):
    return {"trips": [dict(active=True, row=row) for row in rows]}


def requests(rows):
    required = {}
    for row in rows:
        pair = (row["depart"] - row["gap"], row["depart"] - row["lead"])
        if required.setdefault(row["service"], pair) != pair:
            return None
    return required


def formula(evaluator, role):
    item, = [c for c in evaluator.ir["contracts"] if c["definition"]["role"] == role]
    return evaluator.expr(item["definition"]["expression"], [], item["id"], ("expression",))


def times(values):
    return [dict(id=k, gate=g, warn=w) for k, (g, w) in sorted(values.items())]


def check_output(evaluator, output):
    # 仅解释原保证。每次显式提供一个按唯一 id 构造的良构 Times 值，不运行 map。
    node = evaluator.interfaces["output", "times"]
    table = evaluator.tables[evaluator.nodes[node]["table_type"]]
    assert table["primary_key"] == ["id"] and len(output) <= int(table["capacity"])
    assert len({r["id"] for r in output}) == len(output)
    ty = {"kind": "record", "record_type": table["record_type"]}
    assert all(evaluator.value_wf(ty, row) for row in output)
    evaluator.computed[node] = output
    result = formula(evaluator, "guarantee")
    assert type(result) is bool and not evaluator.overflow
    return result


def run_file(rax, source, path, goal, status):
    run = subprocess.run([rax, "run", source, path], capture_output=True, timeout=15)
    assert run.returncode == status and (goal.encode() in run.stderr) == (status != 2), (source, path, run)
    assert not status or not run.stdout
    return run


def enumerate_tables(rax, model):
    ir, doc, _, goal = model
    path = ir.with_suffix(".world.jcs")
    pairs = list(product(range(2), repeat=2))
    outputs = [times({k: v for k, v in zip("ABC", choice) if v is not None})
               for choice in product([None, *pairs], repeat=3)]
    options = [None, *product("ABC", pairs)]
    stats = Counter()
    for combo in product(options, repeat=3):
        rows = [dict(id=k, service=v[0], depart=1, gap=v[1][0], lead=v[1][1], buffer=0)
                for k, v in zip("ABC", combo) if v is not None]
        inputs = world(rows)
        hypothetical = Interpreter(doc, inputs)
        assert hypothetical.wf() and formula(hypothetical, "assume") is True
        count = sum(check_output(hypothetical, out) for out in outputs)
        need = requests(rows)
        assert count == (0 if need is None else 5 ** (3 - len(need))), (rows, count)
        actual = Interpreter(doc, inputs)
        passed = formula(actual, "guarantee")
        assert type(passed) is bool and not actual.overflow
        own = {k: (1 - v[1][0], 1 - v[1][1]) for k, v in zip("ABC", combo) if v is not None}
        assert passed == (need is not None and all(own.get(k) == pair for k, pair in need.items())), rows
        path.write_bytes(world_bytes(doc, inputs))
        run = run_file(rax, ir.with_suffix(".rax"), path, goal, 0 if passed else 1)
        if passed:
            assert run.stdout.decode() == "".join(f'gate={g}  id="{k}"  warn={w}\n' for k, (g, w) in own.items())
        else:
            assert "本次输入违反保证" in run.stderr.decode() and "原因 false" in run.stderr.decode()
        missing = any(r["service"] not in own for r in rows)
        assert not passed or (count and not missing)
        stats[("conflict" if not count else "satisfiable", "missing" if missing else "present", passed)] += 1
    assert len(outputs) == 125 and sum(stats.values()) == 2197
    assert stats == {
        ("conflict", "missing", False): 36, ("conflict", "present", False): 1116,
        ("satisfiable", "missing", False): 228, ("satisfiable", "present", False): 444,
        ("satisfiable", "present", True): 373,
    }
    print("小域输入分类", sorted(stats.items()))


def review(tmp, rax, offline):
    models, errors = {}, {}
    for name, code in [("original", REF["SOURCE"]), ("repair", REPAIR), ("drop", DROP)]:
        src = tmp / f"{name}.rax"
        src.write_text(code, encoding="utf-8")
        models[name] = TOOLS["compile_source"](rax, src, dynamic_count=11 if name == "drop" else 8)
    assert len({v[3] for v in models.values()}) == 3
    original = models["original"][1]
    for _, doc, _, _ in models.values():
        for field in ("semantics", "contracts", "record_types", "table_types", "effects"):
            assert doc[field] == original[field]
    checked = 0
    for name, label, rows, status, witness in CASES:
        ir, doc, targets, goal = models[name]
        inputs = world(rows)
        path = tmp / f"{label}.world.jcs"
        path.write_bytes(world_bytes(doc, inputs))
        run = run_file(rax, ir.with_suffix(".rax"), path, goal, status)
        err = run.stderr.decode()
        if status != 2:
            hypothetical = Interpreter(doc, inputs)
            assert hypothetical.wf() and formula(hypothetical, "assume") is True
            assert requests(rows) == witness, label
            if witness is not None:
                assert check_output(hypothetical, times(witness)), label
            # 另取实际候选的解释结果，核对哪些键来自输入、哪些键被筛掉。
            actual = Interpreter(doc, inputs)
            assert formula(actual, "guarantee") is (status == 0), label
            result = actual.node(actual.interfaces["output", "times"])
            if label in {"filtered", "absent"}:
                assert result == times({"A": (65, 65)})
            if label == "wrong":
                assert result == times({"A": (69, 69), "B": (68, 68)})
        for item in targets:
            target = item["id"]
            args = [offline, "replay", ir, path, "--profile", TOOLS["PROFILE"], "--target", target]
            if target == goal:
                args.append("--reduce")
            report = TOOLS["output"](*args).decode()
            observation = json.loads(REF["value"](report, "原始观察"))
            assert observation == observe(doc, inputs, item["definition"]), label
            violated = status == 1 and target == goal
            kind = label if status == 2 else ("target-violated" if violated else "target-not-violated")
            assert observation["kind"] == kind, (label, item, observation)
            checked += 1
            if not violated:
                continue
            assert observation["witness"]["reason"] == "false"
            if label in {"absent", "filtered", "A", "B", "C", "AC", "BC"}:
                assert "缩减不适用" in report and "逐行诊断" not in report and "失败等式" not in err
            if label in {"gate", "warn"}:
                assert f'命中行 "B" 的 {label} 应为 64，实际为 65' in err
            if label in {"both", "cycle", "free", "hidden"}:
                errors[label] = run.stderr
                assert '命中行 "B" 的 gate 应为 67，实际为 65' in err
                if len(rows) == 3:
                    kept = world((LATE, BACK))
                    assert "删行尝试 5 次" in report
                    assert REF["value"](report, "缩减输入").encode() == world_bytes(doc, kept)
                    assert json.loads(REF["value"](report, "缩减观察")) == observe(doc, kept, item["definition"])
    assert len(errors) == 4 and len(set(errors.values())) == 1
    assert len(CASES) == 19 and checked == 155
    print("文件入口", len(CASES), "组，动态观察", checked, "项，四份首错完全相同")
    enumerate_tables(rax, models["repair"])


if __name__ == "__main__":
    rax, offline = (Path(arg).resolve(strict=True) for arg in sys.argv[1:])
    with TemporaryDirectory(prefix="rax-consistency-") as folder:
        review(Path(folder), rax, offline)

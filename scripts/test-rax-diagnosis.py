"""在一次性 Cargo 副本中重建接手材料。只执行验收者自己构建的两件工具。"""
import argparse
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import sys

from p3_review_workspace import ROOT, TOOLCHAIN, workspace
from p4b_replay_semantics import world_bytes

if not __debug__:
    raise RuntimeError("请启用断言")

IR = ROOT / "crates/axiom-ir"
GUIDE = (IR / "guides/rax-diagnosis.md").read_bytes().split(b"---\n\n", 1)[1]
REPAIR = runpy.run_path(str(ROOT / "scripts/test-rax-repair.py"))
digest, invoke, output = (REPAIR[key] for key in ("digest", "invoke", "output"))
# 验收侧另存原题与首错。公开目录只有中性文件名、两件工具和题面。
P2 = {
    "p": "sha256:0f98913f7e547dcb80fcbe1af55518091e8507ccc37dddd799f8b2f5bb1281bd",
    "q": "sha256:58b2e477368f4d8a896361e64f7d8ef465c69b62899f4fd63a3e1d784e1cc2a3",
    "t": "sha256:35f55a70f315a36dea20d9dd0a3b4e0acee4d2969fa058515e9bcac1e294063f",
}
DISTRIBUTIONS = {
    "w": lambda i: i % 3 != 0,
    "x": lambda i: i >= 34,
    "y": lambda i: True,
    "z": lambda i: i < 66,
}


def materials():
    original = REPAIR["ORIGINAL"]
    files = {
        "README.md": GUIDE,
        "p.rax": original,
        "q.rax": REPAIR["FAULT"],
        "r.rax": b"\n" + original,
        "t.rax": (IR / "examples/rax/review/tally.rax").read_bytes(),
        "a.json": REPAIR["CASES"]["case-1.json"],
        "b.json": REPAIR["CASES"]["case-2.json"],
    }
    assert digest(files["t.rax"]) == "sha256:d7d4c8d1dad13e0ae4bc10be65c5c8103797edad0a612e3d237285b7382093bd"
    for label, ordinary in DISTRIBUTIONS.items():
        events = [{"bucket": "A", "eid": f"E{i:03}", "ordinary": str(int(ordinary(i)))} for i in range(100)]
        files[label + ".json"] = json.dumps({"events": events}, separators=(",", ":")).encode()
    return files


def build(tmp):
    env = dict(os.environ, CARGO_TARGET_DIR=str(tmp / "target"), CARGO_PROFILE_DEV_DEBUG="0")
    for command, args in [
        ("build", ["--example", "rax"]),
        ("rustc", ["--bin", "radishaxiom-ir", "--", "--cfg", "test"]),
    ]:
        if command == "rustc":
            # 单独编译本地程序，复用库测试中的计量器和生成器，不装入测试运行器。
            src = tmp / "crates/axiom-ir/src"
            with (src / "main.rs").open("x") as f:
                f.write((src / "lib.rs").read_text() + "\nfn main() { surface::desk::run(); }\n")
            for path, item in [
                ("surface.rs", "pub(crate) use tests::desk;"),
                ("surface/tests.rs", "pub(crate) use review::desk;"),
                ("surface/tests/review.rs", "pub(crate) mod desk;"),
            ]:
                with (src / path).open("a") as f:
                    f.write(f"\n#[cfg(test)]\n{item}\n")
            with (src / "surface/tests/review/desk.rs").open("xb") as f:
                f.write(Path(__file__).with_suffix(".rs").read_bytes())
        result = subprocess.run(["cargo", "+" + TOOLCHAIN, command, "--locked", "--offline",
                                 "-p", "radishaxiom-ir", *args],
                                cwd=tmp, env=env, capture_output=True, timeout=180)
        if result.returncode:
            sys.stderr.buffer.write(result.stderr)
            result.check_returncode()
    return {"rax": tmp / "target/debug/examples/rax", "probe": tmp / "target/debug/radishaxiom-ir"}


def prepare(folder, tools):
    folder.mkdir()
    for filename, data in materials().items():
        (folder / filename).write_bytes(data)
    for name, binary in tools.items():
        shutil.copy(binary, folder / name)


def check_files(folder, tools):
    expected = materials() | {name: binary.read_bytes() for name, binary in tools.items()}
    assert {p.name for p in folder.iterdir()} == set(expected)
    for name, data in expected.items():
        path = folder / name
        assert not path.is_symlink() and path.is_file() and path.read_bytes() == data, name


def identity(rax, folder, label, report):
    path = folder / (label + ".rax")
    ir = output(rax, "ir", path)
    p2 = output(rax, "obligations", path)
    manifest = json.loads(p2)
    assert manifest["ir_artifact"] == digest(ir)
    src, doc, artifact = digest(path.read_bytes()), manifest["ir_document_digest"], digest(p2)
    assert artifact == P2["p" if label == "r" else label]
    assert f"{path.name} source={src} IR={doc} P2={artifact}" in report
    lines = output(rax, "check", path).decode().splitlines()
    assert lines[:3] == ["源码 " + src, "IR " + doc, "P2 " + artifact]
    targets = {}
    for line, item in zip(lines[4:], manifest["obligations"], strict=True):
        kind, ident, pos = line.split()
        assert (kind, ident) == (item["definition"]["kind"], item["id"])
        if kind not in ("numeric-range", "contract-guarantee", "group-conservation") and not (
                kind == "field-origin" and label == "q"):
            continue
        focus = output(rax, "check", path, "--target", ident).decode().splitlines()
        assert focus[:5] == [*lines[:4], line] and len(focus) == 6
        fragment = json.loads(focus[5])
        if kind == "contract-guarantee" or f"{kind} {ident} " in report:
            assert line + " " + fragment.splitlines()[0] in report
        targets[kind, pos] = (ident, fragment, item["definition"]["subject"])
    return json.loads(ir), targets


def replay(rax, folder, label, data, doc, report, status):
    path = folder / (data + ".json")
    raw = path.read_bytes()
    world = {port: [{"active": True, "row": row} for row in rows]
             for port, rows in json.loads(raw).items()}
    entry = f"{path.name} input={digest(raw)} world={digest(world_bytes(doc, world))}"
    assert report.count(entry) == 1
    stdout, stderr = invoke(rax, "run", folder / (label + ".rax"), "--rows", path, status=status)
    return stdout, stderr, report.split(entry + "\n")[1].splitlines()


def select_cases(rax, folder, report):
    # 两份手算结果。q 在 b 上不能交表。r 只改排版。
    expected = {"a": b'bucket="A"  protected_count=0  revisit=2\n',
                "b": b'bucket="B"  protected_count=1  revisit=1\n'}
    goals, observations = {}, {}
    parts = re.split(r"(?m)(?=^[pqr]\.rax source=)", report)[1:]
    for part, label, pos in zip(parts, "pqr", ("19:5", "19:5", "20:5"), strict=True):
        assert part.startswith(label + ".rax source=")
        doc, targets = identity(rax, folder, label, part)
        goal, _, contract = targets["contract-guarantee", pos]
        goals[label] = goal, contract["id"]
        if label == "q":
            assert targets["numeric-range", "24:34"][1] == "g.normal - g.first"
            for kind in ("numeric-range", "field-origin"):
                assert targets[kind, "36:18"][1] == "g.calls - g.first"
            field = targets["field-origin", "36:18"][2]
            assert (field["interface"], field["name"]) == ("review", "revisit")
        for data in expected:
            failed = label == "q" and data == "b"
            out, err, lines = replay(rax, folder, label, data, doc, part, int(failed))
            assert f"保证 {pos}  {goal}\n" in err
            if failed:
                assert "本次输入违反保证" in err and "原因 false" in err
                assert 'TargetViolated reason=Some("false") detail=Unavailable' in lines[0]
            else:
                assert out == expected[data] and "本次输入未违反保证" in err
                assert "TargetNotViolated reason=None detail=NotApplicable" in lines[0]
            observations[label, data] = lines[0].split("observation=")[1].split()[0]
    assert goals["p"] == goals["r"] and goals["q"][1] == goals["p"][1]
    for data in expected:
        assert observations["p", data] == observations["r", data] != observations["q", data]
    _, err = invoke(rax, "check", folder / "q.rax", "--target", goals["p"][0], status=2)
    assert "完整义务 ID 不属于本候选" in err
    return goals["p"][0]


def query_cases(rax, folder, groups, rendering, original):
    for report in (groups, rendering):
        assert "axiom-p3-map-filter-query-v0.5 " in report and "max_output_bytes=1048576" in report
    _, tally = identity(rax, folder, "t", groups)
    first = tally["numeric-range", "20:28"][0]
    anchor = tally["group-conservation", "27:29"][2]["id"]
    unsupported = f'UnsupportedFeature {{ anchor: "{anchor}", feature: "group" }}'
    assert f'plan error=Some(Query {{ obligation: "{first}", source: {unsupported} }})' in groups
    for (kind, pos), (ident, _, subject) in tally.items():
        if kind == "numeric-range" and subject["kind"] != "contract-path":
            continue  # 仅探查契约内的范围、保证和守恒。
        block = groups.split(f"{kind} {ident} {pos} ")[1].splitlines()
        error = "UnsupportedKind(GroupConservation)" if kind == "group-conservation" else unsupported
        assert block[2] == "  P3 error=" + error
    assert groups.count("P3 error=") == 4 and "P4-A" not in groups

    _, select = identity(rax, folder, "p", rendering)
    stop = f'ResourceLimitAtStage {{ resource: OutputBytes, obligation: "{original}", stage: Rendering }}'
    assert f'plan error=Some(Query {{ obligation: "{original}", source: {stop} }})' in rendering
    assert "P3 error=" + stop in rendering and "accepted=1048528 stop=Some(Output" in rendering
    assert "number: 12650, expression: 132 }, length: 160" in rendering
    assert rendering.count("accepted=557363 stop=None") == 2
    ranges = [select["numeric-range", pos][0] for pos in ("25:46", "24:34")]
    assert rendering.index(ranges[0]) < rendering.index("contract-guarantee ") < rendering.index(ranges[1])
    requests = [line.split(" request=")[1].split()[0] for line in rendering.splitlines()
                if "P4-A query=" in line and "stdin=557363 " in line and line.endswith(" bytes=3177")]
    assert len(requests) == len(set(requests)) == 2
    for i, ident in enumerate(ranges):
        for j, req in enumerate(requests):
            error = "None" if i == j else 'Some(NonCanonical { artifact: "request",'
            assert f"check target={ident} request={req} error={error}" in rendering


def tally_cases(rax, folder, report):
    doc, targets = identity(rax, folder, "t", report)
    goal = targets["contract-guarantee", "16:5"][0]
    assert "value_cells=1000000" in report
    for data, end, denied, interrupted, stage in (
        ("w", 999366, (999944, 71), None, "Output"),
        ("x", 987650, None, None, None),
        ("y", None, (999989, 12), 75, "Evaluation"),
        ("z", None, (999996, 5), 77, "Evaluation"),
    ):
        out, err, lines = replay(rax, folder, "t", data, doc, report, 2 if stage else 0)
        target = f"Some({end})" if end else "None"
        limit = f"Some({denied})" if denied else "None"
        count = f"Some({interrupted})" if interrupted else "None"
        assert lines[0].strip() == (f"target_end={target} denied={limit} "
                                    f"sum_calls={99 if interrupted else 100} interrupted_sum={count}")
        if stage:
            failure = f"ResourceLimit {{ stage: {stage}, resource: ValueCells }}"
            assert failure in err and lines[1].strip() == f"error=Replay({failure})"
            assert denied[0] <= 1_000_000 < sum(denied)
        else:
            assert f"保证 16:5  {goal}\n" in err and out == b'bucket="A"  calls=100  normal=66\n'
            assert "TargetNotViolated observation=" in lines[1] and "delivery_cells=990025" in lines[1]


def verify(folder, tools):
    probe = subprocess.run([tools["probe"]], cwd=folder, capture_output=True, check=True, timeout=60)
    assert not probe.stderr
    report = probe.stdout.decode()
    one, two, three, four = report.rstrip().split("\n\n")
    assert [section[:2] for section in (one, two, three, four)] == ["01", "02", "03", "04"]
    assert "value_cells=1000000" in one
    rax = tools["rax"]
    original = select_cases(rax, folder, one)
    query_cases(rax, folder, two, three, original)
    tally_cases(rax, folder, four)
    check_files(folder, tools)
    print("已复验 13 份原件、两份计划的首错、两份请求及双向错配、10 次指定输入重放和旧目标拒绝。")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prepare", type=Path, help="创建新的只读调查题目录")
    args = parser.parse_args()
    with workspace() as tmp:
        tools = build(tmp)
        folder = tmp / "desk"
        prepare(folder, tools)
        check_files(folder, tools)
        verify(folder, tools)
        if args.prepare:
            prepare(args.prepare, tools)
            check_files(args.prepare, tools)


if __name__ == "__main__":
    main()

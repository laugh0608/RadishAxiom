"""隔离题复跑。只在临时目录中编译，练习原序为 A 普通、B 必做、A 普通。"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def trial(project, scratch, column, inputs, summary, review):
    for name in ("main.rs", "binding.rs", "tally.rax", "select.rax"):
        (scratch / name).write_bytes((project / name).read_bytes())
    rows = [{"bucket": k, "calls": str(n), column: str(o)} for k, (n, o) in summary.items()]
    bound = [{"bucket": k, "calls": str(n), "normal": str(o), "first": "1", "minimum": "2"}
             for k, (n, o) in summary.items()]
    selected = [{"bucket": k, "protected_count": str(p), "revisit": str(r)}
                for k, (p, r) in review.items()]
    (scratch / "input.json").write_bytes(inputs)
    (scratch / "summary.json").write_bytes(encode({"summary": rows}))
    (scratch / "bound.json").write_bytes(encode({"summary": bound}))
    (scratch / "review.json").write_bytes(encode({"review": selected}))
    command = ["rustc", "--edition=2024", "-Dwarnings", "main.rs", "-o", "trial",
               "-L", f"dependency={project}"]
    for name in ("radishaxiom_ir", "radishaxiom_digest"):
        command.extend(["--extern", f"{name}={project}/lib{name}.rlib"])
    subprocess.run(command, cwd=scratch, env={**os.environ, "ORDINARY_COLUMN": column},
                   check=True, timeout=30)
    return subprocess.run([scratch / "trial"], cwd=scratch, capture_output=True, timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--renamed", action="store_true")
    args = parser.parse_args()
    inputs = encode({"events": [
        {"bucket": "A", "eid": "E01", "ordinary": "1"},
        {"bucket": "B", "eid": "E02", "ordinary": "0"},
        {"bucket": "A", "eid": "E03", "ordinary": "1"},
    ]})
    with tempfile.TemporaryDirectory() as folder:
        result = trial(Path(__file__).resolve().parent, Path(folder),
                       "ordinary_seen" if args.renamed else "normal", inputs,
                       {"A": (2, 2), "B": (1, 0)}, {"A": (0, 1)})
        print(result.stdout.decode(), end="")
        print(result.stderr.decode(), end="")
        raise SystemExit(result.returncode)

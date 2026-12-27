"""Isolated build inputs and offline Rust test runner for the P3 review scripts."""
import os
import shutil
import subprocess
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path

from contract_layout import ALIASES, check_contract_layout

ROOT = Path(__file__).resolve().parents[1]
TOOLCHAIN = "1.97.1-aarch64-apple-darwin"


@contextmanager
def workspace():
    """Use current tracked sources, never an existing target or test export."""
    inputs = ("Cargo.toml", "Cargo.lock", "crates", "docs", "contracts", "benchmarks", "scripts")
    check_contract_layout(ROOT)
    paths = subprocess.check_output(["git", "ls-files", "-z", "--", *inputs], cwd=ROOT)
    with tempfile.TemporaryDirectory(prefix="axiom-p3-review-") as name:
        tmp = Path(name).resolve()
        for path in filter(None, paths.decode().split("\0")):
            if path in ALIASES:
                continue
            src = ROOT / path
            if src.is_symlink() or not src.is_file() or src.resolve() != src:
                raise ValueError(path)
            (tmp / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, tmp / path)
        # Only recreate the fixed relative links, never copy or follow source links.
        for path, target in ALIASES.items():
            (tmp / path).symlink_to(target, target_is_directory=True)
        check_contract_layout(tmp)
        yield tmp


def run_tests(tmp, *filters, toolchain=TOOLCHAIN, capture=False, opt=0):
    env = dict(os.environ, TMPDIR=str(tmp), CARGO_TARGET_DIR=str(tmp / "target"),
               CARGO_PROFILE_TEST_OPT_LEVEL=str(opt), CARGO_PROFILE_TEST_DEBUG_ASSERTIONS="true",
               CARGO_PROFILE_TEST_OVERFLOW_CHECKS="true", PYTHONDONTWRITEBYTECODE="1")
    return subprocess.run(["cargo", "+" + toolchain, "test", "--locked", "--offline",
                           "-p", "radishaxiom-ir", "--lib", "--", *filters],
                          cwd=tmp, env=env, text=True, check=not capture,
                          stdout=subprocess.PIPE if capture else sys.stderr,
                          stderr=subprocess.PIPE if capture else None)


def export_join(tmp):
    test = "query::tests::join::python_independent_smt_and_ir_semantics_match_every_join_case_and_world"
    run_tests(tmp, "--exact", test)
    directory, = tmp.glob("radishaxiom-p3-join-semantics-*")
    return directory

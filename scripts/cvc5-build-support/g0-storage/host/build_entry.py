#!/usr/bin/env python3
"""Build the storage-02 supervisor and both fixed workers. No installation or VM execution."""
import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import build_inputs

first = build_inputs.first_boot
RECEIPT = first.REPO / "docs/records/2026-11-29-ax-b01-g0-storage-inputs.json"
RECEIPT_SHA = "96d17e3520ebbda0a7eebacf534571cf4e7282d147ce1eb8984d6b857478b029"
BATCH = "/private/var/db/radishaxiom/ax-b01-g0/storage-02"


def build(bundle, output):
    if output.parent != first.REPO / ".tmp":
        raise ValueError("expected a new directory directly under repository .tmp")
    if plistlib.loads((first.XCODE.parent / "version.plist").read_bytes())["ProductBuildVersion"] != "27B52":
        raise ValueError("unexpected Xcode build")
    raw = build_inputs.pinned(RECEIPT.read_bytes(), RECEIPT_SHA)
    inputs = json.loads(raw)
    expected = {"Image": inputs["kernel"], "storage-inspect": inputs["storage_inspect"]}
    expected.update({f"{role}.cpio.gz": inputs["roles"][role]["archive"] for role in ("prepare", "read")})
    for name, pin in expected.items():
        if (bundle / name).is_symlink() or first.identity(bundle / name) != pin:
            raise ValueError(f"unexpected input: {name}")
    output.mkdir(mode=0o700)
    artifacts = {}
    with tempfile.TemporaryDirectory(dir=output) as scratch:
        for role in ("prepare", "read"):
            artifacts["vm-" + role] = build_inputs.host_config(scratch, output, role, bundle / (role + ".cpio.gz"),
                                                                execution=True)
        flags = ["-buildid=", "-s", "-w", "-linkmode=external"]
        for role in ("prepare", "read"):
            flags += ["-X", f"main.{role}VM=" + artifacts["vm-" + role]["sha256"]]
        env = {"PATH": "/usr/bin:/bin", "GOROOT": str(first.GO), "GOTOOLCHAIN": "local", "GOENV": "off",
               "GO111MODULE": "off", "GOWORK": "off", "GOPROXY": "off", "GOSUMDB": "off", "GOARCH": "arm64",
               "GOOS": "darwin", "GOCACHE": scratch + "/cache", "GOTMPDIR": scratch, "GOPATH": scratch + "/gopath",
               "CGO_ENABLED": "1", "CC": str(first.TOOLS / "clang"), "SDKROOT": str(first.SDK),
               "MACOSX_DEPLOYMENT_TARGET": "27.0"}
        target = output / "storage-once"
        subprocess.run([first.GO / "bin/go", "build", "-trimpath", "-buildvcs=false", "-ldflags=" + " ".join(flags),
                        "-o", target, "."], env=env, cwd=HERE / "entry", check=True, timeout=180)
        first.capture(["/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", "--options", "runtime",
                       "--identifier", "org.radishaxiom.ax-b01.g0-storage-once", target])
        first.capture(["/usr/bin/codesign", "--verify", "--strict", target])
        # Invalid arity exercises dyld and main before either execution gate can open.
        for name, message, status in (("storage-once", b"expected exactly prepare or read", 2),
                                      ("vm-prepare", b"storage worker accepts no arguments", 1),
                                      ("vm-read", b"storage worker accepts no arguments", 1)):
            binary = (output / name).read_bytes()
            if BATCH.encode() not in binary or b"/ax-b01-g0/storage-01" in binary:
                raise ValueError(f"{name} does not bind the expected isolated batch")
            rejected = subprocess.run([output / name, "invalid", "arity"], capture_output=True, timeout=5,
                                      env={"PATH": "/usr/bin:/bin", "LC_ALL": "C"})
            if rejected.returncode != status or rejected.stderr.strip() != message or rejected.stdout:
                raise ValueError(f"{name} did not reach its argument guard: {rejected.stderr!r}")
        artifacts[target.name] = first.identity(target)
    sources = sorted((HERE / "entry").glob("*.go")) + [Path(__file__), HERE / "entry/storage_root.h", HERE / "storage_config.m", HERE / "storage_run.h",
               Path(build_inputs.__file__), Path(first.__file__), first.HERE / "entitlements.plist"]
    report = {"scope": "offline-storage-entry", "batch": BATCH, "xcode": "27B52", "go": "1.26.7", "inputs_receipt_sha256": RECEIPT_SHA,
              "boot_inputs": expected, "artifacts": artifacts,
              "sources": {str(p.relative_to(first.REPO)): first.identity(p) for p in sources if not p.name.endswith("_test.go")}}
    (output / "build.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: build_entry.py FROZEN_STORAGE_INPUT_DIRECTORY NEW_REPOSITORY_TMP_DIRECTORY")
    os.umask(0o077)
    build(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).absolute())

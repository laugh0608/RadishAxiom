#!/usr/bin/env python3
"""Build a fixed storage supervisor and its two workers. No installation or VM execution."""
import argparse
import json
import os
from pathlib import Path
import plistlib
import re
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
BLOCK_ROLES = ("block-write", "block-read")
FIRST_BLOCK_BATCH = "g0-block-01"


def build_supervisor(scratch, target, pins, *, block_root=None):
    flags = ["-buildid=", "-s", "-w", "-linkmode=external"]
    for name, value in pins.items():
        flags += ["-X", f"main.{name}={value}"]
    env = {"PATH": "/usr/bin:/bin", "GOROOT": str(first.GO), "GOTOOLCHAIN": "local", "GOENV": "off",
           "GO111MODULE": "off", "GOWORK": "off", "GOPROXY": "off", "GOSUMDB": "off", "GOARCH": "arm64",
           "GOOS": "darwin", "GOCACHE": scratch + "/cache", "GOTMPDIR": scratch, "GOPATH": scratch + "/gopath",
           "CGO_ENABLED": "1", "CC": str(first.TOOLS / "clang"), "SDKROOT": str(first.SDK),
           "MACOSX_DEPLOYMENT_TARGET": "27.0"}
    if block_root:
        env["CGO_CPPFLAGS"] = f'-include "{block_root}"'
        flags += ["-extldflags=-Wl,-no_adhoc_codesign"]
    subprocess.run([first.GO / "bin/go", "build", "-trimpath", "-buildvcs=false", "-ldflags=" + " ".join(flags),
                    "-o", target, "."], env=env, cwd=HERE / "entry", check=True, timeout=180)


def source_pins():
    sources = sorted((HERE / "entry").glob("*.go")) + [Path(__file__), HERE / "entry/storage_root.h",
               HERE / "storage_config.m", HERE / "storage_run.h", Path(build_inputs.__file__),
               Path(first.__file__), first.HERE / "entitlements.plist"]
    return {str(p.relative_to(first.REPO)): first.identity(p) for p in sources if not p.name.endswith("_test.go")}


def check_xcode():
    if plistlib.loads((first.XCODE.parent / "version.plist").read_bytes())["ProductBuildVersion"] != "27B52":
        raise ValueError("unexpected Xcode build")


def check_inputs(bundle, expected):
    for name, pin in expected.items():
        if (bundle / name).is_symlink() or not (bundle / name).is_file() or first.identity(bundle / name) != pin:
            raise ValueError(f"unexpected input: {name}")


def storage_pins(roles):
    raw = build_inputs.pinned(RECEIPT.read_bytes(), RECEIPT_SHA)
    inputs = json.loads(raw)
    expected = {"Image": inputs["kernel"], "storage-inspect": inputs["storage_inspect"]}
    expected.update({f"{role}.cpio.gz": inputs["roles"][role]["archive"] for role in roles})
    return expected


def build(bundle, output):
    if output.parent != first.REPO / ".tmp":
        raise ValueError("expected a new directory directly under repository .tmp")
    check_xcode()
    expected = storage_pins(("prepare", "read"))
    check_inputs(bundle, expected)
    output.mkdir(mode=0o700)
    artifacts = {}
    with tempfile.TemporaryDirectory(dir=output) as scratch:
        for role in ("prepare", "read"):
            artifacts["vm-" + role] = build_inputs.host_config(scratch, output, role, bundle / (role + ".cpio.gz"),
                                                                execution=True)
        target = output / "storage-once"
        build_supervisor(scratch, target, {role + "VM": artifacts["vm-" + role]["sha256"] for role in ("prepare", "read")})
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
    report = {"scope": "offline-storage-entry", "batch": BATCH, "xcode": "27B52", "go": "1.26.7", "inputs_receipt_sha256": RECEIPT_SHA,
              "boot_inputs": expected, "artifacts": artifacts, "sources": source_pins()}
    (output / "build.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")


def build_block_preparation(bundle, output, batch=FIRST_BLOCK_BATCH):
    check_xcode()
    expected = storage_pins(("prepare",))
    check_inputs(bundle, expected)
    build_inputs.create_output(output)
    root = str(Path(BATCH).with_name(batch + "-prepare"))
    with tempfile.TemporaryDirectory(dir=output) as scratch:
        header = Path(scratch) / "storage-prepare-root.h"
        header.write_text(f'#define STORAGE_ROOT "{root}"\n')
        name = "prepare.cpio.gz"
        worker = build_inputs.host_config(scratch, output, "prepare", bundle / name, execution=True,
                                         sign=False, block_root=header, archive_pin=expected[name])
        pins = {"prepareForBlockBatch": batch, "prepareVM": worker["sha256"]}
        target = output / "storage-once"
        build_supervisor(scratch, target, pins, block_root=header)
        check_inputs(bundle, expected)
        artifacts = {"vm-prepare": worker, target.name: first.identity(target)}
    report = {"scope": "offline-unsigned-block-preparation-entry", "batch_root": root,
              "block_batch": batch, "xcode": "27B52", "go": "1.26.7",
              "inputs_receipt_sha256": RECEIPT_SHA, "supervisor_pins": pins,
              "boot_inputs": expected, "artifacts": artifacts, "sources": source_pins()}
    (output / "build.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")


def block_supervisor_pins(inputs):
    binding = inputs["binding"]
    batch, input_sha = binding["batch"], binding["input_disk_sha256"]
    roles = inputs["roles"]
    timing_review = batch == build_inputs.BLOCK_TIMING_BATCH
    segmented = batch == build_inputs.BLOCK_SEGMENTED_BATCH
    if segmented:
        scope, host_scope = build_inputs.BLOCK_SEGMENTED_SCOPE, "offline-unsigned-block-storage-v2-entry"
    elif timing_review:
        scope, host_scope = build_inputs.BLOCK_TIMING_SCOPE, "offline-unsigned-block-timing-entry"
    else:
        scope, host_scope = build_inputs.BLOCK_GUEST_SCOPE, "offline-unsigned-block-storage-entry"
    role_names = ("block-write",) if timing_review else BLOCK_ROLES
    if (inputs["scope"] != scope or set(roles) != set(role_names)
            or not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,47}", batch) or batch in ("storage-01", "storage-02")
            or not re.fullmatch(r"[0-9a-f]{64}", input_sha)):
        raise ValueError("unexpected block guest build binding")
    pins = {"blockBatch": batch, "blockInputSHA": input_sha}
    if segmented:
        worker_sha = binding.get("worker_sha256")
        member = roles["block-write"]["members"].get("block-worker")
        if (set(binding) != {"batch", "input_disk_sha256", "worker_sha256"}
                or not isinstance(worker_sha, str) or not re.fullmatch(r"[0-9a-f]{64}", worker_sha)
                or not isinstance(member, dict) or member.get("sha256") != worker_sha or member.get("mode") != "0o100555"
                or "block-worker" in roles["block-read"]["members"]):
            raise ValueError("invalid segmented block worker binding")
        pins["blockWorkerSHA"] = worker_sha
    return pins, role_names, host_scope


def build_block(bundle, output, receipt_sha):
    check_xcode()
    inputs = json.loads(build_inputs.pinned((bundle / "build.json").read_bytes(), receipt_sha))
    pins, role_names, host_scope = block_supervisor_pins(inputs)
    binding, roles = inputs["binding"], inputs["roles"]
    expected = {"Image": {"bytes": 36306944, "sha256": first.IMAGE_SHA}}
    for role in role_names:
        row = roles[role]
        if row["read_only"] is not (role == "block-read") or row["serial_frame_bytes"] != 16384:
            raise ValueError(f"unexpected guest role: {role}")
        expected[f"{role}.cpio.gz"] = row["archive"]
    check_inputs(bundle, expected)
    build_inputs.create_output(output)
    root = str(Path(BATCH).with_name(binding["batch"]))
    artifacts = {}
    with tempfile.TemporaryDirectory(dir=output) as scratch:
        header = Path(scratch) / "storage-block-root.h"
        header.write_text(f'#define STORAGE_ROOT "{root}"\n')
        for role in role_names:
            prefix = {"block-write": "blockWrite", "block-read": "blockRead"}[role]
            name = f"{role}.cpio.gz"
            artifacts[f"vm-{role}"] = build_inputs.host_config(scratch, output, role, bundle / name, execution=True,
                                                              sign=False, block_root=header, archive_pin=expected[name])
            pins[prefix + "VM"] = artifacts[f"vm-{role}"]["sha256"]
            pins[prefix + "Archive"] = expected[name]["sha256"]
        check_inputs(bundle, expected)
        target = output / "storage-once"
        build_supervisor(scratch, target, pins, block_root=header)
        artifacts[target.name] = first.identity(target)
    report = {"scope": host_scope, "batch_root": root, "guest_binding": binding,
              "xcode": "27B52", "go": "1.26.7", "inputs_receipt_sha256": receipt_sha, "supervisor_pins": pins,
              "boot_inputs": expected, "artifacts": artifacts, "sources": source_pins()}
    (output / "build.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path, metavar="FROZEN_STORAGE_INPUT_DIRECTORY")
    parser.add_argument("output", type=Path, metavar="NEW_REPOSITORY_TMP_DIRECTORY")
    scope = parser.add_mutually_exclusive_group()
    scope.add_argument("--block-inputs-sha256", help="compile unsigned block host artifacts using this guest build.json SHA-256")
    scope.add_argument("--prepare-block", action="store_true", help="compile the unsigned preparation-only entry for the first block case")
    scope.add_argument("--prepare-block-timing", action="store_true", help="compile the unsigned preparation-only entry for the timing batch")
    args = parser.parse_args()
    os.umask(0o077)
    if args.prepare_block:
        build_block_preparation(args.bundle.resolve(), args.output.absolute())
    elif args.prepare_block_timing:
        build_block_preparation(args.bundle.resolve(), args.output.absolute(), build_inputs.BLOCK_TIMING_BATCH)
    elif args.block_inputs_sha256 is None:
        build(args.bundle.resolve(), args.output.absolute())
    else:
        build_block(args.bundle.resolve(), args.output.absolute(), args.block_inputs_sha256)

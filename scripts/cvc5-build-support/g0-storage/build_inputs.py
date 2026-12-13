#!/usr/bin/env python3
"""Build AX-B01 guest boot inputs offline without opening a target disk."""
import argparse
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "g0-first-boot"))
import build as first_boot

SOURCE = first_boot.REPO / ".tmp/ax-b01-g0-host-review-20261122"
BLOCK_GUEST_SCOPE = "offline-block-exhaustion-guest-inputs"
BLOCK_SEGMENTED_SCOPE = "offline-block-exhaustion-v2-guest-inputs"
BLOCK_SEGMENTED_BATCH = "g0-block-segmented-01"
BLOCK_TIMING_SCOPE = "offline-block-timing-guest-inputs"
BLOCK_TIMING_BATCH = "g0-block-timing-01"
MODULE_ROOT = "usr/lib/modules/6.18.60-0-virt/kernel/"
MODULES = {
    "virtio_blk": ("drivers/block/virtio_blk.ko", "281fdaf8f4538d1a2ac6caf8db28a43e055febfba63c62c411deed23b03d4791"),
    "ext4": ("fs/ext4/ext4.ko", "349bc568d2324a5c15e6dd023816219a0b37a0610d3eb60e563519795ab68d2f"),
    "jbd2": ("fs/jbd2/jbd2.ko", "d34d8602752fa0f29b70f07870981d3edaf44c5a707893c8f36af1868f099de1"),
    "mbcache": ("fs/mbcache.ko", "d132f2d734ed19bcb8f1ea7ff6dbb5bac8c0fb35dfe0c8b60b268cf7212bdc0c"),
    "crc16": ("lib/crc/crc16.ko", "e21c815cc7dd67fb8cc69203f8f5acfbb786353c1972ee12c4d1735d8ef61e40"),
}

# Preserve the runtime loader's original relative SONAME links and their targets.
PACKAGES = {
    "e2fsprogs-1.47.4-r0": ("52fd401e79ce6b0ff7648733ba4de3135083cd0132543534e72106e7ea767a00", ["sbin/mke2fs", "etc/mke2fs.conf"]),
    "sfdisk-2.42.3-r1": ("ca922fbfb1be4c3736b011608086db92a4396c300fa13079eda430438e3fb865", ["sbin/sfdisk"]),
    "musl-1.2.6-r3": ("2e17864102278d9049c3a56f1bceed9e8cf287065617e579325123443daed8a5", ["lib/ld-musl-aarch64.so.1", "lib/libc.musl-aarch64.so.1"]),
    "e2fsprogs-libs-1.47.4-r0": ("52124971ae397d599aadd79263fcd68fc9e271922ccf8185b124f35fe24c60c8", ["usr/lib/libe2p.so.2", "usr/lib/libext2fs.so.2"]),
    "libcom_err-1.47.4-r0": ("a75b5955ff57046e33fc2842cfe466dc77d8e68305d5c86c6646b38a069490a2", ["usr/lib/libcom_err.so.2"]),
    "libblkid-2.42.3-r1": ("9d0f24976c575c53c12526b6e078edf34c980c153bc8e5f1c1053cbece5b8cfa", ["usr/lib/libblkid.so.1"]),
    "libuuid-2.42.3-r1": ("9ce20c7ffe2ccaa7c321893c10564abbca13c3f2edb82f60a35f1f68e004f86c", ["usr/lib/libuuid.so.1"]),
    "libeconf-0.8.3-r0": ("cf0899d49ded0a6891e3cdf1b37887f2ecd77293afe1d8f3cb8937763c83f183", ["usr/lib/libeconf.so.0"]),
    "libfdisk-2.42.3-r1": ("061e5c9c82eff00f806bd51bdd414d3ff6aaec99de02ed4c1b60f3e13578e2b7", ["usr/lib/libfdisk.so.1"]),
    "libsmartcols-2.42.3-r1": ("e2a4b6c2e2f493100305b0e62b9b10454611a49625534b1b06a3bc8aa0087818", ["usr/lib/libsmartcols.so.1"]),
    "libncursesw-6.6_p20260516-r0": ("51a7aa4b3ec40b144d0801c0544e0a9f62e2a41d04b6067bb5e95786040741c6", ["usr/lib/libncursesw.so.6"]),
    "ncurses-terminfo-base-6.6_p20260516-r0": ("e0c546b9461bdce206a90bc720cb69aa4628b5a5b8d908c3e5084e00f28f6a9d", ["etc/terminfo/d/dumb"]),
}

def pinned(raw, sha):
    if hashlib.sha256(raw).hexdigest() != sha:
        raise ValueError(f"input differs from {sha}")
    return raw

def regular(raw, mode=0o444):
    return (stat.S_IFREG | mode, raw, 0, 0)

def runtime_files(iso):
    entries, provenance = {}, {}
    for name, (expected, paths) in PACKAGES.items():
        raw = first_boot.capture(["/usr/bin/bsdtar", "-xOf", "-", f"apks/aarch64/{name}.apk"], data=iso)
        with tarfile.open(fileobj=io.BytesIO(pinned(raw, expected)), mode="r:gz", ignore_zeros=True) as apk:
            meta = apk.extractfile(".PKGINFO").read().decode().splitlines()
            provenance[name] = {"sha256": expected, "declared_license": next(v[10:] for v in meta if v.startswith("license = "))}
            for key in paths:
                item = apk.getmember(key)
                if item.issym():
                    if Path(item.linkname).name != item.linkname or item.linkname in (".", ".."):
                        raise ValueError(f"unexpected SONAME link: {key}")
                    entries[key] = (stat.S_IFLNK | 0o777, item.linkname.encode(), 0, 0)
                    key = str(Path(key).with_name(item.linkname))
                    item = apk.getmember(key)
                if not item.isfile():
                    raise ValueError(f"missing regular archive member: {key}")
                entries[key] = regular(apk.extractfile(item).read(), 0o555 if item.mode & 0o111 else 0o444)
    return entries, provenance

def archive(entries):
    entries = dict(entries)
    for name in list(entries):
        for parent in Path(name).parents:
            if parent != Path("."):
                entries.setdefault(str(parent), (stat.S_IFDIR | 0o755, b"", 0, 0))
    # newc parents precede their children. Metadata is independent of the build machine.
    out = bytearray()
    trailer = ("TRAILER!!!", (0, b"", 0, 0))
    for ino, (name, (mode, raw, major, minor)) in enumerate([*sorted(entries.items()), trailer], 1):
        key = name.encode("ascii") + b"\x00"
        fields = (ino, mode, 0, 0, 2 if stat.S_ISDIR(mode) else 1, 0, len(raw), 0, 0, major, minor, len(key), 0)
        out.extend(b"070701" + "".join(f"{v:08x}" for v in fields).encode() + key)
        out.extend(b"\x00" * (-len(out) % 4))
        out.extend(raw)
        out.extend(b"\x00" * (-len(out) % 4))
    return gzip.compress(bytes(out), mtime=0)

def host_config(tmp, output, role, bundle, *, execution=False, sign=True, block_root=None, archive_pin=None):
    data = first_boot.identity(bundle) if archive_pin is None else archive_pin
    header = Path(tmp) / "storage-pins.h"
    header.write_text(f'#define STORAGE_ROLE "{role}"\n#define STORAGE_RO {int(role in ("read", "block-read"))}\n'
                      f'#define STORAGE_FRAME_BYTES {16384 if role in ("block-write", "block-read") else 8192}\n'
                      f'#define STORAGE_BLOCK_WRITE {int(role == "block-write")}\n'
                      f'#define STORAGE_ARCHIVE "{bundle.name}"\n#define STORAGE_BYTES {data["bytes"]}\n'
                      f'#define STORAGE_SHA "{data["sha256"]}"\n#define KERNEL_SHA "{first_boot.IMAGE_SHA}"\n')
    kind = "vm" if execution else "config"
    target = output / f"{kind}-{role}"
    first_boot.capture([first_boot.TOOLS / "clang", "-isysroot", first_boot.SDK, "-target", "arm64-apple-macos27.0",
                        "-fobjc-arc", "-O2", "-Wall", "-Wextra", "-Werror", "-I", tmp,
                        *(["-DSTORAGE_EXECUTION=1"] if execution else []),
                        *(["-include", block_root] if block_root else []),
                        *(["-Wl,-no_adhoc_codesign"] if not sign else []),
                        "-framework", "Foundation", "-framework", "Virtualization",
                        HERE / "host/storage_config.m", "-o", target])
    if sign:
        first_boot.capture(["/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", "--options", "runtime",
                            "--identifier", f"org.radishaxiom.ax-b01.g0-storage-{kind}-{role}",
                            "--entitlements", first_boot.HERE / "entitlements.plist", target])
        first_boot.capture(["/usr/bin/codesign", "--verify", "--strict", target])
    return first_boot.identity(target)

def create_output(output):
    if output.parent != first_boot.REPO / ".tmp":
        raise ValueError("use a new direct child of the repository .tmp")
    output.mkdir(mode=0o700)


def storage_inputs():
    kernel, mmio = first_boot.kernel_inputs(SOURCE)
    iso = pinned((SOURCE / first_boot.ISO).read_bytes(), first_boot.ISO_SHA)
    initrd = pinned(first_boot.capture(["/usr/bin/bsdtar", "-xOf", "-", "boot/initramfs-virt"], data=iso),
                    "a0aca3b06df6b029711099e78cf01635f53331754d14af608f87bf9254630bac")
    modules = {name + ".ko": regular(pinned(first_boot.capture(["/usr/bin/bsdtar", "-xOf", "-", MODULE_ROOT + path], data=initrd), sha))
               for name, (path, sha) in MODULES.items()}
    base = {p: (stat.S_IFDIR | 0o755, b"", 0, 0) for p in ("sys", "dev", "proc")}
    base.update({"dev/console": (stat.S_IFCHR | 0o600, b"", 5, 1), "dev/null": (stat.S_IFCHR | 0o666, b"", 1, 3),
                 "virtio_mmio.ko": regular(mmio), "virtio_blk.ko": modules["virtio_blk.ko"]})
    return kernel, iso, base, modules


def guest_env(tmp):
    return {"PATH": "/usr/bin:/bin", "GOROOT": str(first_boot.GO), "GOCACHE": tmp + "/cache",
            "GOTMPDIR": tmp, "GOPATH": tmp + "/gopath", "GOTOOLCHAIN": "local", "GO111MODULE": "off",
            "GOENV": "off", "GOWORK": "off", "GOPROXY": "off", "GOSUMDB": "off", "CGO_ENABLED": "0",
            "GOOS": "linux", "GOARCH": "arm64", "GOARM64": "v8.0"}


def build_guest(tmp, env, tag, pins=()):
    binary = Path(tmp) / tag
    flags = " ".join(("-buildid=", *(f"-X=main.{key}={value}" for key, value in pins)))
    subprocess.run([first_boot.GO / "bin/go", "build", "-tags=" + tag, "-trimpath", "-buildvcs=false",
                    "-ldflags=" + flags, "-o", binary, "."], cwd=HERE, env=env, check=True, timeout=180)
    return binary.read_bytes()


def write_bundle(output, role, entries):
    bundle = output / (role + ".cpio.gz")
    bundle.write_bytes(archive(entries))
    return bundle, {
        "archive": first_boot.identity(bundle),
        "members": {name: {"mode": oct(mode), "bytes": len(raw), "sha256": first_boot.sha(raw)}
                    for name, (mode, raw, _, _) in sorted(entries.items())},
    }


def build_report(output, scope, roles):
    return {"scope": scope, "iso_sha256": first_boot.ISO_SHA, "kernel": first_boot.identity(output / "Image"),
            "go": "1.26.7", "python": sys.version.split()[0], "roles": roles,
            "sources": {p.name: first_boot.identity(p) for p in [Path(__file__), *sorted(HERE.glob("*.go"))]
                        if not p.name.endswith("_test.go")},
            "first_boot_builder": first_boot.identity(Path(first_boot.__file__))}


def build(output):
    create_output(output)
    kernel, iso, base, modules = storage_inputs()
    tools, packages = runtime_files(iso)
    (output / "Image").write_bytes(kernel)
    inventory = {}
    with tempfile.TemporaryDirectory(dir=output) as tmp:
        env = guest_env(tmp)
        for role in ("prepare", "read"):
            init = build_guest(tmp, env, "g0" + role)
            entries = dict(base)
            if role == "prepare":
                entries.update(tools)
                for name in ("tmp", "run"):
                    entries[name] = (stat.S_IFDIR | 0o700, b"", 0, 0)
            else:
                entries.update(modules)
                entries["inspect"] = (stat.S_IFDIR | 0o555, b"", 0, 0)
            entries["init"] = regular(init, 0o555)
            bundle, inventory[role] = write_bundle(output, role, entries)
            inventory[role]["configuration_tool"] = host_config(tmp, output, role, bundle)
        inspector = output / "storage-inspect"
        subprocess.run([first_boot.GO / "bin/go", "build", "-trimpath", "-buildvcs=false",
                        "-ldflags=-buildid=", "-o", inspector, "."], cwd=HERE,
                       env={**env, "GOOS": "darwin"}, check=True, timeout=180)
        first_boot.capture(["/usr/bin/codesign", "--force", "--sign", "-", "--timestamp=none", "--options", "runtime",
                            "--identifier", "org.radishaxiom.ax-b01.g0-storage-inspect", inspector])
        first_boot.capture(["/usr/bin/codesign", "--verify", "--strict", inspector])
    (output / "attachment-check.bin").write_bytes(bytes(4096))
    report = build_report(output, "offline-guest-inputs", inventory)
    report.update(packages=packages, storage_inspect=first_boot.identity(inspector),
                  darwin_config_source=first_boot.identity(HERE / "host/storage_config.m"),
                  entitlements=first_boot.identity(first_boot.HERE / "entitlements.plist"))
    (output / "build.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n")


def build_block(output, batch, input_disk_sha256, *, timing_review=False, segmented_v2=False):
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,47}", batch) or not re.fullmatch(r"[0-9a-f]{64}", input_disk_sha256):
        raise ValueError("invalid block batch or lowercase input disk SHA-256")
    if timing_review != (batch == BLOCK_TIMING_BATCH):
        raise ValueError(f"the timing review requires its reserved batch {BLOCK_TIMING_BATCH}")
    if segmented_v2 != (batch == BLOCK_SEGMENTED_BATCH):
        raise ValueError(f"segmented v2 requires its reserved batch {BLOCK_SEGMENTED_BATCH}")
    create_output(output)
    kernel, _, base, modules = storage_inputs()
    (output / "Image").write_bytes(kernel)
    base.update(modules)
    with tempfile.TemporaryDirectory(dir=output) as tmp:
        env = guest_env(tmp)
        if segmented_v2:
            worker = build_guest(tmp, env, "g0blockworker", (("blockWorkerBatch", batch),))
            scope = BLOCK_SEGMENTED_SCOPE
        else:
            worker_tag = "g0blockworker,g0blocktiming" if timing_review else "g0blockworker"
            worker = build_guest(tmp, env, worker_tag)
            scope = BLOCK_TIMING_SCOPE if timing_review else BLOCK_GUEST_SCOPE
        worker_sha256 = first_boot.sha(worker)
        pins = (("blockWriteBatch", batch), ("blockWriteInputSHA", input_disk_sha256), ("blockWriteWorkerSHA", worker_sha256))
        writer = build_guest(tmp, env, "g0blockwrite", pins)
        reader = None if timing_review else build_guest(tmp, env, "g0blockread")
    write_entries = {**base, "init": regular(writer, 0o555), "block-worker": regular(worker, 0o555)}
    _, write = write_bundle(output, "block-write", write_entries)
    write.update(read_only=False, serial_frame_bytes=16384)
    roles = {"block-write": write}
    if reader is not None:
        read_entries = {**base, "init": regular(reader, 0o555), "inspect": (stat.S_IFDIR | 0o555, b"", 0, 0)}
        _, read = write_bundle(output, "block-read", read_entries)
        read.update(read_only=True, serial_frame_bytes=16384)
        roles["block-read"] = read
    report = build_report(output, scope, roles)
    report["binding"] = {"batch": batch, "input_disk_sha256": input_disk_sha256, "worker_sha256": worker_sha256}
    (output / "build.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, metavar="NEW_REPOSITORY_TMP_DIRECTORY")
    parser.add_argument("--block-batch", help="build the two block exhaustion roles for this batch")
    parser.add_argument("--input-disk-sha256", help="bind the block-write guest to this formatted input digest")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--block-timing-review", action="store_true", help="build only the diagnostic writer for the reserved timing batch")
    mode.add_argument("--block-segmented-v2", action="store_true", help="build the offline segmented v2 candidate for its reserved batch")
    args = parser.parse_args()
    if (args.block_batch is None) != (args.input_disk_sha256 is None):
        parser.error("--block-batch and --input-disk-sha256 must be provided together")
    if args.block_timing_review and args.block_batch is None:
        parser.error("--block-timing-review requires a block batch and input disk SHA-256")
    if args.block_segmented_v2 and args.block_batch is None:
        parser.error("--block-segmented-v2 requires a block batch and input disk SHA-256")
    os.umask(0o077)
    try:
        if args.block_batch is None:
            build(args.output.absolute())
        else:
            build_block(args.output.absolute(), args.block_batch, args.input_disk_sha256,
                        timing_review=args.block_timing_review, segmented_v2=args.block_segmented_v2)
    except ValueError as error:
        parser.exit(1, f"{error}\n")

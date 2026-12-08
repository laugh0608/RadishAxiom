"""Observe an exact L4 bind source on macOS, without opening anything for write."""
import argparse
import hashlib
import json
import os
import re
import runpy
import stat
import sys
from contextlib import ExitStack
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
READ_BOUNDED = runpy.run_path(str(ROOT / "scripts/check-solver-bootstrap-inputs.py"))["read_bounded"]
ELF = "a888541af00efe30f85ef4222f2914266d864d156045fc28dde90b45caaccbcc"
RECEIPT = "dc450f5f269cc653a3af91cf2afc7d576afd508c4e69dfe74cbb293940165059"
DELIVERIES = Path(".tmp/linux-channel-delivery")
ENTRY = "axiom-linux-channel-init"
MODE = "0555"
FLAGS = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK


def require(condition, message):
    if not condition:
        raise ValueError(message)


def observation(root, source, artifact):
    rows = []
    directory = None
    with ExitStack() as opened:
        for path in (*reversed(source.parents), source):
            directory = os.open(path.name or "/", FLAGS | os.O_DIRECTORY, dir_fd=directory)
            opened.callback(os.close, directory)
            s = os.fstat(directory)
            label = (str(path.relative_to(root)) if path.is_relative_to(root)
                     else f"ancestor-{len(root.parts) - len(path.parts)}")
            rows.append(dict(path=label, dev=s.st_dev, ino=s.st_ino, uid=s.st_uid,
                             gid=s.st_gid, mode=format(stat.S_IMODE(s.st_mode), "04o"), flags=s.st_flags))
        require(rows[-1]["mode"] == MODE, "L4 runtime directory mode")
        with os.scandir(directory) as entries:
            first = next(entries, None)
            require(first is not None and first.name == ENTRY and next(entries, None) is None,
                    "unexpected runtime contents")
        leaf = os.stat(ENTRY, dir_fd=directory, follow_symlinks=False)
        require(stat.S_ISREG(leaf.st_mode), "expected regular ELF")
        fd = os.open(ENTRY, FLAGS, dir_fd=directory)
        opened.callback(os.close, fd)
        with os.fdopen(fd, "rb", closefd=False) as stream:
            s = os.fstat(fd)
            size = artifact["bytes"]
            require(os.path.samestat(leaf, s) and stat.S_ISREG(s.st_mode) and s.st_size == size and
                    format(stat.S_IMODE(s.st_mode), "04o") == MODE, "L4 ELF metadata")
            hasher = hashlib.sha256()
            length = 0
            while data := stream.read(min(1024 * 1024, size + 1 - length)):
                hasher.update(data)
                length += len(data)
            digest = hasher.hexdigest()
            require(length == size and "sha256:" + digest == artifact["digest"], "L4 ELF bytes")
            after = os.fstat(fd)
            require(s.st_ctime_ns == after.st_ctime_ns and s.st_mtime_ns == after.st_mtime_ns,
                    "ELF changed during read")
            file_record = dict(name=ENTRY, dev=s.st_dev, ino=s.st_ino, uid=s.st_uid, gid=s.st_gid,
                               mode=artifact["mode"], flags=s.st_flags, links=s.st_nlink,
                               bytes=size, sha256=digest, ctime_ns=s.st_ctime_ns, mtime_ns=s.st_mtime_ns)
    return dict(directories=rows, file=file_record)


def review(root, *, elf_sha256=ELF, receipt_sha256=RECEIPT):
    require(all(re.fullmatch(r"[0-9a-f]{64}", digest) for digest in (elf_sha256, receipt_sha256)),
            "expected lowercase SHA-256 values")
    delivery = root / DELIVERIES / elf_sha256
    source = delivery / "runtime"
    raw = READ_BOUNDED(delivery / "records/l4-acceptance.json", 64 * 1024)
    require(hashlib.sha256(raw).hexdigest() == receipt_sha256, "unexpected L4 receipt")
    receipt = json.loads(raw)
    require(isinstance(receipt, dict)
            and receipt.get("format") == "radishaxiom-private-linux-channel-l4-artifact-review"
            and receipt.get("scope") == "offline-artifact-acceptance"
            and receipt.get("decision") == "accepted-for-offline-delivery"
            and receipt.get("runtime_directory_mode") == MODE, "unexpected L4 receipt decision or layout")
    artifact = receipt.get("artifact")
    require(isinstance(artifact, dict) and artifact.get("path") == "runtime/" + ENTRY
            and artifact.get("digest") == "sha256:" + elf_sha256 and artifact.get("mode") == MODE
            and type(artifact.get("bytes")) is int and artifact["bytes"] > 0,
            "unexpected L4 artifact")
    first = observation(root, source, artifact)
    require(first == observation(root, source, artifact), "source observations differ")
    return dict(scope="mac-source-observation-only", receipt_sha256=receipt_sha256, **first,
                matching_observations=2, batch_exclusivity="not-established", daemon_source_checked=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--elf-sha256", help="independently recorded SHA-256 of the delivered ELF")
    parser.add_argument("--receipt-sha256", help="independently recorded SHA-256 of its L4 acceptance receipt")
    args = parser.parse_args()
    if (args.elf_sha256 is None) != (args.receipt_sha256 is None):
        parser.error("--elf-sha256 and --receipt-sha256 must be supplied together")
    try:
        if args.elf_sha256 is None:
            result = review(ROOT)
        else:
            result = review(ROOT, elf_sha256=args.elf_sha256, receipt_sha256=args.receipt_sha256)
    except (OSError, ValueError) as exc:
        print(f"L4 source check failed: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

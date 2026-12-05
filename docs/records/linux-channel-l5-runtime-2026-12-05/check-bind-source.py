"""Observe the retained L4 bind source on macOS, without opening anything for write."""
import hashlib
import json
import os
import runpy
import stat
from contextlib import ExitStack
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
READ_BOUNDED = runpy.run_path(str(ROOT / "scripts/check-solver-bootstrap-inputs.py"))["read_bounded"]
ELF = "a888541af00efe30f85ef4222f2914266d864d156045fc28dde90b45caaccbcc"
RECEIPT = "dc450f5f269cc653a3af91cf2afc7d576afd508c4e69dfe74cbb293940165059"
SOURCE = Path(".tmp/linux-channel-delivery") / ELF / "runtime"
ENTRY = "axiom-linux-channel-init"
FLAGS = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK


def require(condition, message):
    if not condition:
        raise ValueError(message)


def observation(root, artifact, directory_mode):
    source = root / SOURCE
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
        require(rows[-1]["mode"] == directory_mode, "L4 runtime directory mode")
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
                    format(stat.S_IMODE(s.st_mode), "04o") == artifact["mode"], "L4 ELF metadata")
            data = stream.read(size + 1)
            digest = hashlib.sha256(data).hexdigest()
            require(len(data) == size and "sha256:" + digest == artifact["digest"], "L4 ELF bytes")
            after = os.fstat(fd)
            require(s.st_ctime_ns == after.st_ctime_ns and s.st_mtime_ns == after.st_mtime_ns,
                    "ELF changed during read")
            file_record = dict(name=ENTRY, dev=s.st_dev, ino=s.st_ino, uid=s.st_uid, gid=s.st_gid,
                               mode=artifact["mode"], flags=s.st_flags, links=s.st_nlink,
                               bytes=size, sha256=digest, ctime_ns=s.st_ctime_ns, mtime_ns=s.st_mtime_ns)
    return dict(directories=rows, file=file_record)


def review(root):
    raw = READ_BOUNDED((root / SOURCE).parent / "records/l4-acceptance.json", 64 * 1024)
    require(hashlib.sha256(raw).hexdigest() == RECEIPT, "unexpected L4 receipt")
    receipt = json.loads(raw)
    artifact = receipt["artifact"]
    require(artifact["path"] == "runtime/" + ENTRY and artifact["digest"] == "sha256:" + ELF,
            "unexpected L4 artifact")
    first = observation(root, artifact, receipt["runtime_directory_mode"])
    require(first == observation(root, artifact, receipt["runtime_directory_mode"]), "source observations differ")
    return dict(scope="mac-source-observation-only", receipt_sha256=RECEIPT, **first,
                matching_observations=2, batch_exclusivity="not-established", daemon_source_checked=False)


if __name__ == "__main__":
    print(json.dumps(review(ROOT), indent=2))

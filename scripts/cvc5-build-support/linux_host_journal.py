"""One exclusive, bounded append-only file in a private replay directory."""
from contextlib import contextmanager
import hashlib
import json
import os
import stat
import struct


NAME = "l5-batch.journal"
LIMIT = 8 * 1024 * 1024
META_LIMIT = 8192
HEADER = struct.Struct(">III")  # JSON, stdout, stderr lengths
DIGEST_SIZE = hashlib.sha256().digest_size
META_FRAME_LIMIT = HEADER.size + META_LIMIT + DIGEST_SIZE


@contextmanager
def private_directory(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        info = os.fstat(fd)
        if info.st_uid != os.getuid() or info.st_mode & 0o077:
            raise ValueError("journal-directory-not-private")
        yield fd
    finally:
        os.close(fd)


def metadata(value):
    data = json.dumps(value, ensure_ascii=True, allow_nan=False, sort_keys=True, separators=(",", ":")).encode("ascii")
    if len(data) > META_LIMIT:
        raise ValueError("journal-metadata-too-large")
    return data


class Journal:
    def __init__(self, file):
        self.file = file
        self.size = 0

    def append(self, value, stdout=b"", stderr=b""):
        body = metadata(value)
        header = HEADER.pack(len(body), len(stdout), len(stderr))
        length = len(header) + len(body) + len(stdout) + len(stderr) + DIGEST_SIZE
        if self.size + length > LIMIT:
            raise ValueError("journal-byte-budget")
        digest = hashlib.sha256()
        parts = (header, body, stdout, stderr)
        for part in parts:
            digest.update(part)
        for part in (*parts, digest.digest()):
            view = memoryview(part)
            while view:
                count = self.file.write(view)
                if not count:
                    raise OSError("short journal write")
                view = view[count:]
        os.fsync(self.file.fileno())
        self.size += length

    def begin(self, intent, *, reserve_bytes=0):
        # Reserve a full receipt header and closing record before dispatch.
        raw_room = LIMIT - self.size - HEADER.size - len(metadata(intent)) - DIGEST_SIZE - 2 * META_FRAME_LIMIT
        raw_room -= reserve_bytes
        if raw_room <= 0:
            return 0
        self.append(intent)
        return raw_room


@contextmanager
def claim(directory, registration):
    with private_directory(directory) as parent:
        fd = os.open(NAME, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600, dir_fd=parent)
        with os.fdopen(fd, "wb", buffering=0) as file:
            journal = Journal(file)
            journal.append(registration)
            os.fsync(parent)
            yield journal


class PartialFrame(ValueError):
    """The observed file ends inside a frame, including a possibly active write."""


def frames(directory):
    with private_directory(directory) as parent:
        fd = os.open(NAME, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=parent)
        with os.fdopen(fd, "rb", buffering=0) as file:
            info = os.fstat(fd)
            if (not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid()
                    or info.st_mode & 0o077 or info.st_nlink != 1 or info.st_size > LIMIT):
                raise ValueError("invalid-journal-file")
            # A fixed-size snapshot also permits inspection of a currently active writer.
            data = file.read(info.st_size)
            if len(data) != info.st_size:
                raise ValueError("journal-size-changed")
    pos = 0
    while pos < len(data):
        if len(data) - pos < HEADER.size:
            raise PartialFrame("partial-journal-header")
        meta_len, out_len, err_len = HEADER.unpack_from(data, pos)
        meta_start = pos + HEADER.size
        out_start = meta_start + meta_len
        err_start = out_start + out_len
        digest_start = err_start + err_len
        end = digest_start + DIGEST_SIZE
        if not 0 < meta_len <= META_LIMIT or end > LIMIT:
            raise ValueError("invalid-journal-length")
        if end > len(data):
            raise PartialFrame("partial-journal-body")
        if hashlib.sha256(memoryview(data)[pos:digest_start]).digest() != data[digest_start:end]:
            raise ValueError("journal-checksum")
        raw = data[meta_start:out_start]
        value = json.loads(raw)
        if not isinstance(value, dict) or metadata(value) != raw:
            raise ValueError("invalid-journal-metadata")
        yield value, data[out_start:err_start], data[err_start:digest_start]
        pos = end

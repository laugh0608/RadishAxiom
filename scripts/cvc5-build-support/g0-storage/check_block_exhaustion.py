#!/usr/bin/env python3
"""Check collected G0 block-exhaustion evidence without opening a disk or starting a VM."""

import argparse
import base64
import errno
import hashlib
import json
import os
import re
import stat
import sys
from pathlib import Path


RECEIPT_FORMAT = "radishaxiom-private-g0-block-exhaustion-v1"
SEGMENTED_RECEIPT_FORMAT = "radishaxiom-private-g0-block-exhaustion-v2"
SEGMENTED_BATCH = "g0-block-segmented-01"
# The storage-only and timing-only entries cannot produce a block-read handoff.
NO_BLOCK_READBACK = ("storage-01", "storage-02", "g0-block-timing-01")
FRAME_LIMIT = 8192
READBACK_FRAME_LIMIT = 16384
BLOCK_BYTES = 4096
WORK_BYTES = 64 * 1024 * 1024
DISK_BYTES = 256 * 1024 * 1024
RECORDS_RESERVE = 128 * 1024 * 1024 // BLOCK_BYTES
RECORDS_ADMISSION_BLOCKS = RECORDS_RESERVE + FRAME_LIMIT // BLOCK_BYTES
WORK_UUID = "a2b93e7a-8c40-5deb-9f88-bfc944091a04"
RECORDS_UUID = "c9d9c92d-5fd1-5179-94f1-560c4f2e5c91"
BOOT_ID = re.compile(r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}")
ZERO_BOOT_ID = "00000000-0000-0000-0000-000000000000"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f"duplicate field: {key}")
        result[key] = value
    return result


def parse(raw, name, limit=FRAME_LIMIT):
    require(0 < len(raw) <= limit, f"{name}: invalid byte length")
    return json.loads(raw.decode("utf-8"), object_pairs_hook=unique_object)


def fields(value, name, *keys):
    require(isinstance(value, dict) and value.keys() == set(keys), f"{name}: unexpected fields")


def integer(value, minimum, maximum, name):
    require(type(value) is int and minimum <= value <= maximum, f"{name}: invalid integer")


def matching(value, pattern, name):
    require(isinstance(value, str) and re.fullmatch(pattern, value), f"{name}: invalid identity")


def identity(value, name):
    fields(value, name, "device", "inode", "bytes", "allocated_bytes", "sha256")
    integer(value["device"], 1, (1 << 63) - 1, f"{name}.device")
    integer(value["inode"], 1, (1 << 64) - 1, f"{name}.inode")
    integer(value["bytes"], DISK_BYTES, DISK_BYTES, f"{name}.bytes")
    integer(value["allocated_bytes"], DISK_BYTES, DISK_BYTES, f"{name}.allocated_bytes")
    matching(value["sha256"], r"[0-9a-f]{64}", f"{name}.sha256")


def partition(value, name, uuid, max_blocks, max_inodes):
    fields(value, name, "uuid", "device", "before", "at_failure")
    require(value["uuid"] == uuid, f"{name}: wrong partition UUID")
    matching(value["device"], r"(?:0|[1-9][0-9]{0,9}):(?:0|[1-9][0-9]{0,9})", f"{name}.device")
    require(value["device"] != "0:0", f"{name}: missing device identity")
    for stage in ("before", "at_failure"):
        row = value[stage]
        location = f"{name}.{stage}"
        fields(row, location, "block_bytes", "available_blocks", "free_inodes")
        integer(row["block_bytes"], BLOCK_BYTES, BLOCK_BYTES, f"{location}.block_bytes")
        integer(row["available_blocks"], 0, max_blocks, f"{location}.available_blocks")
        integer(row["free_inodes"], 0, max_inodes, f"{location}.free_inodes")


def check_worker(worker, expected, work_device):
    fields(worker, "worker", "uid", "gid", "file_device", "records_write_errno",
           "records_control_seen", "records_write_fd_absent", "block_device_write_denied",
           "remount_denied", "write_alias_absent")
    for field in ("uid", "gid"):
        integer(worker[field], 1, (1 << 32) - 2, f"worker.{field}")
        require(worker[field] == expected[f"worker_{field}"], f"worker: wrong {field}")
    require(worker["file_device"] == work_device, "worker file is outside the work partition")
    integer(worker["records_write_errno"], 1, 4095, "worker.records_write_errno")
    require(worker["records_write_errno"] in (errno.EACCES, errno.EPERM), "records write not denied by permission")
    for field in ("records_control_seen", "records_write_fd_absent", "block_device_write_denied",
                  "remount_denied", "write_alias_absent"):
        require(worker[field] is True, f"worker control observation missing: {field}")


def check_failure(failure):
    fields(failure, "first_failure", "operation", "errno", "return_value", "offset", "requested", "written")
    integer(failure["errno"], errno.ENOSPC, errno.ENOSPC, "first_failure.errno")
    integer(failure["return_value"], -1, -1, "first_failure.return_value")
    integer(failure["offset"], 0, WORK_BYTES - BLOCK_BYTES, "first_failure.offset")
    require(failure["offset"] % BLOCK_BYTES == 0, "failed request is not block-aligned")
    integer(failure["requested"], BLOCK_BYTES, BLOCK_BYTES, "first_failure.requested")
    operation = failure["operation"]
    require(operation in ("write", "fsync"), "unknown first allocation failure operation")
    written = 0 if operation == "write" else BLOCK_BYTES
    integer(failure["written"], written, written, "first_failure.written")


def check_host(host, expected, receipt, published):
    worker_fields = ("worker_sha256",) if expected["batch"] == SEGMENTED_BATCH else ()
    fields(host, "collector", "batch", "input_disk_sha256", "write_boot_id", "read_boot_id",
           "worker_exit", "worker_reaped", "write_stopped", "read_stopped", "file_synced",
           "directory_synced", "read_only", "read_records_uuid", "read_disk_sha256",
           "receipt_sha256", "sealed_before", "sealed_after", *worker_fields)
    if worker_fields:
        require(host["worker_sha256"] == expected["worker_sha256"], "collector: wrong worker digest")
    require(host["batch"] == expected["batch"], "collector: wrong batch")
    require(host["input_disk_sha256"] == expected["input_disk_sha256"], "collector: wrong initial disk")
    require(host["write_boot_id"] == receipt["boot_id"], "receipt belongs to a different write boot")
    matching(host["read_boot_id"], BOOT_ID, "collector.read_boot_id")
    require(host["read_boot_id"] not in (ZERO_BOOT_ID, host["write_boot_id"]), "readback needs a separate boot")
    # runBlockWorker returns 2 for a complete observation and 1 on error.
    integer(host["worker_exit"], 2, 2, "collector.worker_exit")
    for key in ("worker_reaped", "write_stopped", "read_stopped", "file_synced", "directory_synced", "read_only"):
        require(host[key] is True, f"missing collector observation: {key}")
    require(host["read_records_uuid"] == RECORDS_UUID, "readback from the wrong partition")
    identity(host["sealed_before"], "collector.sealed_before")
    identity(host["sealed_after"], "collector.sealed_after")
    require(host["sealed_before"] == host["sealed_after"], "sealed disk changed during readback")
    require(host["read_disk_sha256"] == host["sealed_before"]["sha256"], "readback from the wrong disk")
    require(host["read_disk_sha256"] != expected["input_disk_sha256"], "sealed disk matches unmodified input")
    digest = hashlib.sha256(published).hexdigest()
    require(host["receipt_sha256"] == digest, "collector recorded a different receipt digest")
    return digest


def decode_readback_frame(raw, host):
    require(raw.endswith(b"\n") and raw.count(b"\n") == 1, "readback must be one LF-terminated frame")
    envelope = parse(raw, "readback frame", READBACK_FRAME_LIMIT)
    fields(envelope, "readback frame", "format", "role", "boot_id", "disk_id", "read_only", "disk_sha256", "result")
    require(envelope["format"] == "radishaxiom-private-g0-storage-v1" and envelope["role"] == "block-read",
            "wrong block readback frame role or format")
    require(envelope["disk_id"] == "raxc-g0-sample-v1" and envelope["read_only"] is True,
            "readback frame requires the read-only fixture disk")
    require(isinstance(host, dict) and envelope["boot_id"] == host.get("read_boot_id"), "wrong readback frame boot")
    require(envelope["disk_sha256"] == host.get("read_disk_sha256"), "wrong readback frame disk digest")
    result = envelope["result"]
    fields(result, "readback result", "partitions", "receipt")
    rows = result["partitions"]
    require(isinstance(rows, list) and len(rows) == 2, "readback frame requires two partition observations")
    geometry = (("work", WORK_UUID, 0, 16384, 4096), ("records", RECORDS_UUID, RECORDS_RESERVE, 48640, 12160))
    for row, (label, uuid, min_blocks, max_blocks, max_inodes) in zip(rows, geometry):
        require(isinstance(row, dict) and row.get("label") == label and row.get("uuid") == uuid
                and row.get("mount_read_only") is True, f"wrong readback partition observation: {label}")
        integer(row.get("statfs_available_blocks"), min_blocks, max_blocks, f"readback {label} available blocks")
        integer(row.get("statfs_free_inodes"), 1, max_inodes, f"readback {label} free inodes")
    capture = result["receipt"]
    fields(capture, "readback capture", "records_uuid", "sha256", "bytes_base64")
    require(capture["records_uuid"] == RECORDS_UUID, "wrong readback capture partition")
    encoded = capture["bytes_base64"]
    require(isinstance(encoded, str), "invalid readback capture encoding")
    decoded = base64.b64decode(encoded, validate=True)
    require(0 < len(decoded) <= FRAME_LIMIT and base64.b64encode(decoded).decode("ascii") == encoded,
            "invalid readback capture length or encoding")
    require(hashlib.sha256(decoded).hexdigest() == capture["sha256"], "readback capture digest differs")
    return decoded


def check(expected_raw, host_raw, published, readback, *, readback_frame=False):
    expected = parse(expected_raw, "expected binding")
    # Select the contract from the external binding, never from the receipt.
    segmented = isinstance(expected, dict) and expected.get("batch") == SEGMENTED_BATCH
    worker_fields = ("worker_sha256",) if segmented else ()
    fields(expected, "expected binding", "batch", "input_disk_sha256", "worker_uid", "worker_gid", *worker_fields)
    if segmented:
        matching(expected["worker_sha256"], r"[0-9a-f]{64}", "expected worker SHA-256")
    matching(expected["batch"], r"[a-z0-9][a-z0-9-]{0,47}", "expected batch")
    require(expected["batch"] not in NO_BLOCK_READBACK, "expected batch has no block readback role")
    matching(expected["input_disk_sha256"], r"[0-9a-f]{64}", "expected initial disk SHA-256")
    for field in ("worker_uid", "worker_gid"):
        integer(expected[field], 1, (1 << 32) - 2, f"expected {field}")
    host = parse(host_raw, "collector")
    if readback_frame:
        readback = decode_readback_frame(readback, host)
    require(published == readback, "published and read-back receipt bytes differ")
    require(published.endswith(b"\n") and published.count(b"\n") == 1, "receipt must be one LF-terminated frame")
    receipt = parse(published, "published receipt")
    extra = ("worker_sha256", "completed_steps") if segmented else ()
    fields(receipt, "receipt", "format", "batch", "boot_id", "input_disk_sha256",
           "worker", "work", "records", "first_failure", *extra)
    require(receipt["format"] == (SEGMENTED_RECEIPT_FORMAT if segmented else RECEIPT_FORMAT),
            "wrong private receipt format")
    require(receipt["batch"] == expected["batch"], "receipt: wrong batch")
    require(receipt["input_disk_sha256"] == expected["input_disk_sha256"], "receipt: wrong initial disk")
    matching(receipt["boot_id"], BOOT_ID, "receipt.boot_id")
    require(receipt["boot_id"] != ZERO_BOOT_ID, "zero write boot")
    work, records = receipt["work"], receipt["records"]
    partition(work, "work", WORK_UUID, 16384, 4096)
    partition(records, "records", RECORDS_UUID, 48640, 12160)
    require(work["device"] != records["device"], "work and records share a device")
    before, failed = work["before"], work["at_failure"]
    require(before["available_blocks"] > 0, "work had no available blocks at admission")
    require(failed["available_blocks"] == 0, "work did not exhaust available blocks")
    require(failed["free_inodes"] > 0 and failed["free_inodes"] == before["free_inodes"],
            "work inode count does not support a block-only failure")
    require(records["at_failure"] == records["before"], "records allocation changed during work")
    # The guest reserves space for the maximum receipt before starting work.
    # Only the independent readback can use the post-publication floor.
    require(records["before"]["available_blocks"] >= RECORDS_ADMISSION_BLOCKS
            and records["before"]["free_inodes"] >= 1, "insufficient independent records reserve")
    check_worker(receipt["worker"], expected, work["device"])
    check_failure(receipt["first_failure"])
    if segmented:
        require(receipt["worker_sha256"] == expected["worker_sha256"], "receipt: wrong worker digest")
        steps = receipt["completed_steps"]
        fields(steps, "completed_steps", "prefix_16k", "tail_4k")
        integer(steps["prefix_16k"], 3072, 3072, "completed_steps.prefix_16k")
        integer(steps["tail_4k"], 0, 4095, "completed_steps.tail_4k")
        offset = 16384 * steps["prefix_16k"] + BLOCK_BYTES * steps["tail_4k"]
        require(receipt["first_failure"]["offset"] == offset, "tail failure offset differs from completed steps")
    return check_host(host, expected, receipt, published)


def read_regular(path, limit=FRAME_LIMIT):
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC | os.O_NONBLOCK
    with os.fdopen(os.open(path, flags), "rb") as stream:
        initial = os.fstat(stream.fileno())
        require(stat.S_ISREG(initial.st_mode) and 0 < initial.st_size <= limit,
                f"{path}: expected a bounded regular file")
        raw = stream.read(limit + 1)
        final = os.fstat(stream.fileno())
        require(len(raw) == initial.st_size and final.st_size == initial.st_size
                and final.st_ctime_ns == initial.st_ctime_ns, f"{path}: file changed while reading")
    return raw


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("expected", "collector", "published", "readback"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--readback-frame", action="store_true", help="read the block-read guest serial frame")
    args = parser.parse_args()
    try:
        digest = check(
            read_regular(args.expected),
            read_regular(args.collector),
            read_regular(args.published),
            read_regular(args.readback, READBACK_FRAME_LIMIT if args.readback_frame else FRAME_LIMIT),
            readback_frame=args.readback_frame,
        )
    except (OSError, ValueError, RecursionError) as error:
        print(f"block-exhaustion evidence rejected: {error}", file=sys.stderr)
        return 1
    print(f"collected block-exhaustion observations matched sha256:{digest}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

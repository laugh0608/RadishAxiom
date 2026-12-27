#!/usr/bin/env python3
"""Extract bounded per-operation timings from the isolated G0 guest frame."""

import argparse
import base64
import json
from pathlib import Path
import re

from check_block_exhaustion import (
    BOOT_ID, READBACK_FRAME_LIMIT, ZERO_BOOT_ID, integer, matching, parse, read_regular, require,
)


INTERVAL = 1024
RECORD_BYTES = 53
MAX_RECORDS = 17
RECORD = re.compile(rb"n=([0-9]{6}) w=([0-9]{8}) s=([0-9]{8}) a=([0-9]{8}) e=([0-9]{8})\n")


def timing_checkpoints(raw):
    require(0 < len(raw) <= MAX_RECORDS * RECORD_BYTES and len(raw) % RECORD_BYTES == 0,
            "invalid timing length or truncated checkpoint")
    rows = []
    previous = (0, 0, 0, 0)
    for index, offset in enumerate(range(0, len(raw), RECORD_BYTES)):
        match = RECORD.fullmatch(raw[offset:offset + RECORD_BYTES])
        require(match is not None, "invalid timing record")
        steps, pwrite, sync, fstat, elapsed = map(int, match.groups())
        require(steps == index * INTERVAL, "missing, duplicated or reordered timing checkpoint")
        require(index != 0 or pwrite == sync == fstat == 0, "initial checkpoint contains operation time")
        totals = pwrite, sync, fstat, elapsed
        require(all(current >= prior for current, prior in zip(totals, previous, strict=True)),
                "timing totals decreased")
        require(pwrite + sync + fstat <= elapsed, "operation time exceeds elapsed time")
        row = {"steps": steps, "pwrite_us": pwrite, "fsync_us": sync, "fstat_us": fstat, "elapsed_us": elapsed}
        # Go truncates cumulative nanoseconds to microseconds. Check all spans
        # (at most 136) so adjacent intervals cannot reuse the same remainder.
        for start in reversed(rows):
            remainder_ns = 999 if start["steps"] else 0  # No calls before checkpoint zero.
            minimum_ns = sum(max(0, (row[key] - start[key]) * 1000 - remainder_ns)
                             for key in ("pwrite_us", "fsync_us", "fstat_us"))
            maximum_ns = (elapsed - start["elapsed_us"]) * 1000 + 999
            require(minimum_ns <= maximum_ns,
                    f"operation time exceeds interval {start['steps']} to {steps} "
                    f"(at least {minimum_ns} ns required, at most {maximum_ns} ns available)")
        rows.append(row)
        previous = totals
    return rows


def read_timing_frame(raw):
    require(raw.endswith(b"\n") and raw.count(b"\n") == 1, "expected one LF-terminated timing frame")
    frame = parse(raw, "block timing frame", READBACK_FRAME_LIMIT)
    require(isinstance(frame, dict) and frame.get("format") == "radishaxiom-private-g0-storage-v1"
            and frame.get("role") == "block-write" and frame.get("disk_id") == "raxc-g0-sample-v1"
            and frame.get("read_only") is False, "unexpected timing frame identity")
    boot = frame.get("boot_id")
    matching(boot, BOOT_ID, "timing boot")
    require(boot != ZERO_BOOT_ID, "zero timing boot")
    require(isinstance(frame.get("error"), str) and frame["error"], "timing frame needs a diagnostic outcome")
    result = frame.get("result")
    # A nonempty timing capture prevents the recorder from publishing a receipt,
    # even if the worker reported its first incomplete operation (exit 2).
    require(isinstance(result, dict) and result.get("worker_reaped") is True
            and result.get("file_synced") is False and result.get("directory_synced") is False
            and "published_base64" not in result and "records_after_publish" not in result,
            "unexpected timing worker result")
    integer(result.get("worker_exit"), -1, 255, "timing worker_exit")
    encoded = result.get("worker_stderr_base64")
    require(isinstance(encoded, str), "missing timing worker capture")
    capture = base64.b64decode(encoded, validate=True)
    require(base64.b64encode(capture).decode("ascii") == encoded, "noncanonical timing capture")
    return {"scope": "g0-block-timing-diagnostic", "boot_id": boot, "guest_error": frame["error"],
            "checkpoints": timing_checkpoints(capture)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial_frame", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(read_timing_frame(read_regular(args.serial_frame, READBACK_FRAME_LIMIT)), indent=2))
    except (OSError, ValueError, RecursionError) as error:
        parser.exit(1, f"block timing frame rejected: {error}\n")


if __name__ == "__main__":
    main()

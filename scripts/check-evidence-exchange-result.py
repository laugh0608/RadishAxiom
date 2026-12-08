#!/usr/bin/env python3
"""Read back a local Evidence v0.2 simulation companion and its inputs."""

import argparse
import os
from pathlib import Path
import stat
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_exchange_review as review

MAX_ARTIFACT_BYTES = 1024**2
MAX_BUNDLE_BYTES = 8 * MAX_ARTIFACT_BYTES


def check_result(result_raw, request_raw, evidence_raw, *, observed_missing=None):
    result = review.strict(result_raw)
    review.result_binding(result, request_raw, evidence_raw)

    diagnosed_missing = set()
    for row in result["checks"]:
        definition = row["definition"]
        if "artifact-missing" in definition["codes"]:
            review.require(definition["outcome"] == "incomplete", "result-aggregation")
            refs = {ref["ref"] for ref in definition["refs"] if ref["kind"] == "artifact"}
            review.require(refs, "result-reference-mismatch")
            diagnosed_missing.update(refs)
    review.require(diagnosed_missing == set(result["missing_artifacts"]), "result-reference-mismatch")
    if observed_missing is not None:
        review.require(result["missing_artifacts"] == observed_missing, "reported-missing-mismatch")
    return result["result"]["kind"]


def read_bundle_file(path, maximum, size_error):
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as stream:
        review.require(stat.S_ISREG(os.fstat(stream.fileno()).st_mode), "not-regular-file")
        raw = stream.read(maximum + 1)
    review.require(len(raw) <= maximum, size_error)
    return raw


def check_bundle_result(result_raw, bundle_root, request_pin, batch_pin):
    bundle_root = bundle_root.absolute()
    blob_root = bundle_root / "blobs/sha256"
    review.require(blob_root.resolve(strict=True) == blob_root, "noncanonical-bundle-path")
    request_raw = read_bundle_file(bundle_root / "request.jcs", 64 * 1024, "review-input-limit")
    review.require(review.digest(request_raw) == request_pin, "request-authority-mismatch")
    manifest_raw = read_bundle_file(bundle_root / "manifest.jcs", MAX_ARTIFACT_BYTES, "review-input-limit")
    # Validate the pinned envelope and the declared inventory before opening its blobs.
    review.bundle_binding(request_raw, manifest_raw, {}, request_pin, batch_pin)
    manifest = review.strict(manifest_raw)
    sizes = {row["content_digest"]: int(row["byte_length"]) for row in manifest["artifacts"]}
    review.require(sum(sizes.values()) <= MAX_BUNDLE_BYTES and max(sizes.values()) <= MAX_ARTIFACT_BYTES,
                   "review-input-limit")
    blobs = {}
    with os.scandir(blob_root) as entries:
        for entry in entries:
            content = f"sha256:{entry.name}"
            review.require(content in sizes, "unlisted-artifact")
            blobs[content] = read_bundle_file(entry.path, sizes[content], "length-mismatch")
    missing = review.bundle_binding(request_raw, manifest_raw, blobs, request_pin, batch_pin)
    request = review.strict(request_raw)
    return check_result(result_raw, request_raw, blobs.get(request["evidence"]), observed_missing=missing)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--result", type=Path, required=True)
    inputs = parser.add_mutually_exclusive_group(required=True)
    inputs.add_argument("--request", type=Path)
    inputs.add_argument("--bundle-root", type=Path)
    parser.add_argument("--evidence", type=Path, help="omit if the companion reports missing Evidence")
    parser.add_argument("--request-pin", help="caller-supplied raw request digest for --bundle-root")
    parser.add_argument("--batch-pin", help="caller-supplied raw batch digest for a backend bundle")
    args = parser.parse_args()
    if args.bundle_root is not None:
        if args.request_pin is None or args.evidence is not None:
            parser.error("--bundle-root requires --request-pin and reads Evidence from the bundle")
    elif args.request_pin is not None or args.batch_pin is not None:
        parser.error("--request-pin and --batch-pin require --bundle-root")

    try:
        if args.bundle_root is not None:
            result_raw = read_bundle_file(args.result, MAX_ARTIFACT_BYTES, "review-input-limit")
            outcome = check_bundle_result(result_raw, args.bundle_root, args.request_pin, args.batch_pin)
        else:
            evidence_raw = None if args.evidence is None else args.evidence.read_bytes()
            outcome = check_result(args.result.read_bytes(), args.request.read_bytes(), evidence_raw)
    except (OSError, ValueError) as error:
        print(f"Evidence result check failed: {error}", file=sys.stderr)
        return 1
    print(f"Evidence simulation result binding checked: {outcome}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Export pinned AX-B01 stdin simulations without changing the v0.2 machine bytes."""

import argparse
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_exchange_review as review


ORIGINAL = ("stdin-complete", "stdin-prefix", "stdin-wrong-prefix", "stdin-false-complete")
BOUNDARY = ("stdin-empty-prefix", "stdin-full-prefix", "stdin-started-absent", "stdin-wrong-format")
CASES = ORIGINAL + BOUNDARY
FIXTURES = review.ROOT / "crates/axiom-ir/src/evidence_review/backend/tests/fixtures"


def fingerprints():
    original = json.loads((FIXTURES / "stdin-fingerprints.json").read_bytes())
    boundary = json.loads((FIXTURES / "stdin-boundary-fingerprints.json").read_bytes())
    review.require(set(original) == set(ORIGINAL) and set(boundary) == set(BOUNDARY), "stdin-fingerprint-set")
    return {**original, **boundary}


def check_observation(name, packet):
    def read(pin):
        return json.loads(bytes.fromhex(packet["blobs"][pin]))

    rows = packet["batch"]["executions"]
    review.require(len(rows) == 9, "stdin-history-size")
    row = rows[0]
    query = bytes.fromhex(packet["blobs"][read(row["request"])["query"]["raw_digest"]])
    capture = read(row["provenance"])
    observation = read(capture["observation"])
    review.require(capture["terminal"] == {"kind": "interrupted", "code": "deadline"}
                   and observation["started"] is True and observation["elapsed_ms"] == "6001"
                   and observation["failures"] == [{"at_ms": "6000", "code": "deadline"}],
                   "stdin-deadline")
    review.require(len(query) > 32, "stdin-query-size")
    if name == "stdin-started-absent":
        review.require(observation["stdin"] == {"kind": "absent"}, "stdin-observation")
        return
    full = name in ("stdin-complete", "stdin-full-prefix")
    expected = query if full else query[:32]
    if name == "stdin-empty-prefix":
        expected = b""
    if name == "stdin-wrong-prefix":
        expected = expected[:-1] + bytes([expected[-1] ^ 1])
    kind = "complete" if name in ("stdin-complete", "stdin-false-complete") else "prefix"
    review.require(observation["stdin"] == {
        "kind": kind, "artifact": review.digest(expected)}, "stdin-observation")
    if not full:
        fmt = "captured-source" if name == "stdin-wrong-format" else "raw-stream"
        review.require({"format": fmt, "format_version": "0.1", "content_digest": review.digest(expected),
                        "byte_length": str(len(expected))} in packet["document"]["artifacts"], "stdin-format")


def export(name, packet, root):
    base = root.resolve()
    tmp = review.ROOT / ".tmp"
    review.require(base != tmp and base.is_relative_to(tmp), "export-outside-task-temp")
    pins = fingerprints()
    review.require(name in CASES, "stdin-fingerprint-set")
    # Even the semantic negatives must be intact, independently pinned exchanges.
    summary = review.check_packet(packet, native_backend=True)
    review.require(summary == pins[name], "stdin-fingerprint-mismatch")
    check_observation(name, packet)
    request, manifest, blobs = review.wrap_packet(packet, native_backend=True)
    output = base / name
    output.mkdir(parents=True, exist_ok=False)
    bundle = output / "bundle"
    files = bundle / "blobs/sha256"
    files.mkdir(parents=True)
    (bundle / "request.jcs").write_bytes(review.encode(request))
    (bundle / "manifest.jcs").write_bytes(review.encode(manifest))
    for key, data in blobs.items():
        (files / key[7:]).write_bytes(data)
    (output / "authority.json").write_bytes(review.pretty(summary))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=CASES)
    args = parser.parse_args()
    export(args.case, json.load(sys.stdin), Path(os.environ["AXIOM_STDIN_REVIEW_EXPORT"]))

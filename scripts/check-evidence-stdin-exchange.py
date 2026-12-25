#!/usr/bin/env python3
"""Export pinned AX-B01 source simulations without changing the v0.2 machine bytes."""

import argparse
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_exchange_review as review


ORIGINAL = ("stdin-complete", "stdin-prefix", "stdin-wrong-prefix", "stdin-false-complete")
BOUNDARY = ("stdin-empty-prefix", "stdin-full-prefix", "stdin-started-absent", "stdin-wrong-format")
STDERR = ("stderr-limit", "stderr-extra", "stderr-late-deadline", "stderr-short", "stderr-complete",
          "stderr-at-limit", "stderr-wrong-invocation", "stderr-reversed", "stderr-wrong-first")
STDOUT = ("stdout-primary", "stdout-complete", "stdout-secondary", "stdout-underreported",
          "stdout-false-event", "stdout-deadline", "stdout-response-short",
          "stdout-response-leading-zero", "stdout-response-stderr", "stdout-response-pin",
          "stdout-response-valid")
OWNER = ("owner-shared", "owner-peer", "owner-dual", "owner-dual-over", "owner-observation",
         "owner-policy", "owner-response")
LAUNCH = ("launch-valid", "launch-archive", "launch-acceptance", "launch-cli", "launch-deadline-cli")
CASES = ORIGINAL + BOUNDARY + STDERR + STDOUT + OWNER + LAUNCH
FIXTURES = review.ROOT / "crates/axiom-ir/src/evidence_review/backend/tests/fixtures"


def fingerprints(stream="stdin"):
    if stream != "stdin":
        cases = {"stderr": STDERR, "stdout": STDOUT, "owner": OWNER, "launch": LAUNCH}[stream]
        pins = json.loads((FIXTURES / f"{stream}-fingerprints.json").read_bytes())
        review.require(set(pins) == set(cases), f"{stream}-fingerprint-set")
        return pins
    original = json.loads((FIXTURES / "stdin-fingerprints.json").read_bytes())
    boundary = json.loads((FIXTURES / "stdin-boundary-fingerprints.json").read_bytes())
    review.require(set(original) == set(ORIGINAL) and set(boundary) == set(BOUNDARY), "stdin-fingerprint-set")
    return {**original, **boundary}


def check_observation(name, packet):
    def read(pin):
        return json.loads(bytes.fromhex(packet["blobs"][pin]))

    rows = packet["batch"]["executions"]
    if name in OWNER:
        check_retry(name, packet, rows, read)
        return
    review.require(len(rows) == 9, "stream-history-size")
    if name in LAUNCH:
        check_launch(name, packet, rows, read)
        return
    row = rows[0]
    capture = read(row["provenance"])
    observation = read(capture["observation"])
    if name in STDERR:
        check_stderr(name, packet, rows, capture, observation)
        return
    if name in STDOUT:
        check_stdout(name, packet, row, capture, observation, read)
        return
    query = bytes.fromhex(packet["blobs"][read(row["request"])["query"]["raw_digest"]])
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


def check_launch(name, packet, rows, read):
    # Independent expectations for the eight original launches and one
    # deliberately changed capture. Neither the tool nor P4 is rebased on it.
    archive = b"synthetic source-bound solver archive"
    acceptance = b"synthetic acceptance, not qualified"
    cli = review.digest(b"synthetic solver executable")
    document = packet["document"]
    tools = {r["id"]: r["definition"]["artifact"] for r in document["tools"]}
    for index, row in enumerate(rows):
        run = solve(document, row)
        request = read(row["request"])["tool"]
        capture = read(row["provenance"])
        launch = capture["launch"]
        review.require(tools[run["tool"]] == cli and request["payload_digest"] == review.digest(archive)
                       and request["acceptance_record_digest"] == review.digest(acceptance), "launch-reference")
        deadline = index == 0 and name == "launch-deadline-cli"
        terminal = {"kind": "interrupted", "code": "deadline"} if deadline else {"kind": "completed", "status": "unsat"}
        review.require(capture["terminal"] == terminal and launch["supervisor"] == review.digest(b"synthetic supervisor")
                       and launch["cli"] == (launch["supervisor"] if index == 0 and name.endswith("-cli") else cli),
                       "launch-executable")
        for key, raw in (("archive", archive), ("acceptance", acceptance)):
            if index == 0 and name == "launch-" + key:
                raw = b"r" + raw[1:]
            review.require(bytes.fromhex(packet["blobs"][launch[key]]) == raw, "launch-material")


def check_stderr(name, packet, rows, capture, observation):
    stream = capture["stderr"]
    expected = b"x" * (65535 if name == "stderr-short" else 65536)
    tag = "complete" if name == "stderr-complete" else "prefix"
    count = {"stderr-at-limit": "65536", "stderr-extra": "65538"}.get(name, "65537")
    invocation = rows[int(name == "stderr-wrong-invocation")]["invocation"]
    review.require(capture["terminal"] == {"kind": "interrupted", "code": "stderr-limit"}
                   and observation["invocation"] == invocation and observation["started"] is True
                   and stream == observation["stderr"] == {"kind": tag, "artifact": review.digest(expected)}
                   and bytes.fromhex(packet["blobs"][stream["artifact"]]) == expected
                   and observation["stderr_observed"] == count, "stderr-prefix")
    tie = name in {"stderr-reversed", "stderr-wrong-first"}
    events = [{"code": "stderr-limit", "at_ms": "6000" if tie else "20"}]
    if tie or name == "stderr-late-deadline":
        events.append({"code": "deadline", "at_ms": "6000"})
    if name == "stderr-wrong-first":
        events.reverse()
    review.require(observation["failures"] == events
                   and observation["elapsed_ms"] == ("6001" if len(events) == 2 else "30"), "stderr-order")


def solve(document, row):
    run, = (x["definition"] for x in document["executions"] if x["id"] == row["execution"])
    return run


def response_pin(document, row):
    run = solve(document, row)
    output, = run["outputs"]
    review.require(output["role"] == "response", "stdout-response-role")
    return output["artifact"]


def check_retry(name, packet, rows, read):
    review.require(len(rows) == 10 and rows[0]["request"] == rows[1]["request"]
                   and all(rows[0][k] != rows[1][k] for k in ("invocation", "execution", "provenance")),
                   "retry-history")
    size = {"owner-dual": 65536, "owner-dual-over": 65537}.get(name, 1048576)
    raw = review.digest(b"x" * size)
    stream = {"kind": "prefix", "artifact": raw}
    first, retry = (read(row["provenance"]) for row in rows[:2])
    document = packet["document"]
    target = solve(document, rows[0])["obligation"]
    result, = (x["result"] for x in document["obligations"] if x["id"] == target)
    review.require(result == {"kind": "unknown", "reason": "timeout",
                              "attempts": sorted(row["execution"] for row in rows[:2])}
                   and (first["observation"] == retry["observation"]) == (name == "owner-observation"),
                   "retry-target")
    for i, cap in enumerate((first, retry)):
        run = solve(document, rows[i])
        obs = read(cap["observation"])
        peer = i == 1 and name == "owner-peer"
        dual = i == 1 and name in {"owner-dual", "owner-dual-over"}
        borrowed = i == 1 and name == "owner-response"
        outputs = solve(document, rows[2])["outputs"] if borrowed else []
        observed = {"kind": "prefix", "artifact": review.digest(b"y" * size)} if peer else stream
        review.require(run["obligation"] == target and run["outputs"] == outputs
                       and cap["terminal"] == {"kind": "interrupted", "code": "deadline"}
                       and cap["stdout"] == stream and obs["stdout"] == observed
                       and obs["stdout_observed"] == str(size)
                       and obs["invocation"] == rows[0 if name == "owner-observation" else i]["invocation"]
                       and (cap["stderr"] == obs["stderr"] == stream) == dual
                       and (cap["launch"]["policy"] == raw) == (i == 1 and name == "owner-policy"),
                       "retry-stream-binding")


def check_stdout(name, packet, row, capture, obs, read):
    completed = name.startswith("stdout-response-")
    expected = b"unsat\n" if completed else b"x" * 1048576
    tag = "complete" if completed or name == "stdout-complete" else "prefix"
    stream = capture["stdout"]
    review.require(obs["started"] is True and obs["invocation"] == row["invocation"]
                   and stream == obs["stdout"] == {"kind": tag, "artifact": review.digest(expected)}
                   and bytes.fromhex(packet["blobs"][stream["artifact"]]) == expected, "stdout-stream")
    if completed:
        response = read(response_pin(packet["document"], row))
        length = {"stdout-response-short": "5", "stdout-response-leading-zero": "06"}.get(name, "6")
        raw = b"other\n" if name == "stdout-response-pin" else expected
        review.require(capture["terminal"] == {"kind": "completed", "status": "unsat"}
                       and obs["stdout_observed"] == "6" and obs["failures"] == []
                       and response["request"] == row["request"]
                       and response["stdout"] == {"complete": True, "byte_length": length,
                                                   "raw_digest": review.digest(raw)}
                       and response["stderr"] == {"complete": True, "raw_digest": review.digest(b""),
                                                   "byte_length": "1" if name == "stdout-response-stderr" else "0"},
                       "stdout-response")
        return
    primary = name in {"stdout-primary", "stdout-complete"}
    count = {"stdout-underreported": "1048575", "stdout-false-event": "1048576",
             "stdout-deadline": "1048576"}.get(name, "4194305")
    code = "stdout-limit" if primary else "deadline"
    events = [{"code": code, "at_ms": "20" if primary else "6000"}]
    if name in {"stdout-secondary", "stdout-false-event"}:
        events.append({"code": "stdout-limit", "at_ms": "6001"})
    review.require(capture["terminal"] == {"kind": "interrupted", "code": code}
                   and obs["stdout_observed"] == count and obs["failures"] == events
                   and obs["elapsed_ms"] == ("30" if primary else "6001"), "stdout-facts")


def export(name, packet, root):
    base = root.resolve()
    tmp = review.ROOT / ".tmp"
    review.require(base != tmp and base.is_relative_to(tmp), "export-outside-task-temp")
    pins = fingerprints(name.split("-", 1)[0])
    review.require(name in pins, "stream-fingerprint-set")
    # Even the semantic negatives must be intact, independently pinned exchanges.
    summary = review.check_packet(packet, native_backend=True)
    review.require(summary == pins[name], "stream-fingerprint-mismatch")
    check_observation(name, packet)
    request, manifest, blobs = review.wrap_packet(packet, native_backend=True)
    # The fixture request uses measured sizes. It cannot authorize a larger
    # artifact or batch than the exchange allows.
    review.require(max(map(len, blobs.values())) <= 1 << 20 and sum(map(len, blobs.values())) <= 8 << 20,
                   "stream-exchange-limit")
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
    dest = "AXIOM_" + args.case.split("-", 1)[0].upper() + "_REVIEW_EXPORT"
    export(args.case, json.load(sys.stdin), Path(os.environ[dest]))

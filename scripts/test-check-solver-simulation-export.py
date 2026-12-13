#!/usr/bin/env python3
"""独立导出核对器的拒绝边界；只用自有内存合成材料。"""
import importlib.util
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("simulation_check", Path(__file__).with_name("check-solver-simulation-export.py"))
checker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(checker)


def check_export_mutations(directory):
    """Use the existing Rust export read-only. Rebind hashes before checking the contradictory facts."""
    checker.check(directory)
    read = checker.read
    manifest_path = directory / "manifest.jcs"
    rejected = 0

    def encode(value):
        return json.dumps(checker.normalized(value), ensure_ascii=False, separators=(",", ":")).encode()

    def reject(name, error, *, manifest_changes=None, **changes):
        nonlocal rejected
        files = {}
        manifest = checker.parse(read(manifest_path))
        row = next(r for r in manifest["cases"] if r["case"] == name)
        row.update(manifest_changes or {})
        if "request" in changes:
            request = checker.parse(read(directory / name / "request.jcs")) | changes["request"]
            pin = checker.raw(encode(request))
            plan = checker.parse(read(directory / name / "plan.jcs"))
            plan.update(request_raw_digest=pin, request_raw_hex=encode(request).hex())
            changes.update(plan=plan, observation={"request_raw_digest": pin,
                                                  "plan_record_raw_digest": checker.raw(encode(plan))})
        for role, fields in changes.items():
            path = directory / name / f"{role}.jcs"
            files[path] = encode(checker.parse(read(path)) | fields)
            if role in ("request", "plan", "observation"):
                row[role + "_raw_digest"] = checker.raw(files[path])
        files[manifest_path] = encode(manifest)
        with patch.object(checker, "read", lambda path: files[path] if path in files else read(path)):
            with unittest.TestCase().assertRaisesRegex(ValueError, f"^{error}$", msg=name):
                checker.check(directory)
        rejected += 1

    request = checker.parse(read(directory / "exit137/request.jcs"))
    reject("exit137", "request profile", request={"profile": "other"})
    reject("exit137", "tool identity", request={"tool": request["tool"] | {"platform": "other"}})
    limits = request["limits"]
    reject("exit137", "internal limits", request={"limits": limits | {
        "tool_internal": limits["tool_internal"] | {"wall_clock_ms": "9999"}}})
    reject("exit137", "query limit", request={"query": request["query"] | {"byte_length": "0"}})
    reject("exit137", "symbol count", manifest_changes={"symbols": "0"})
    reject("exit137", "process start facts", observation={"started": False})
    fact = {"at_ms": "1", "kind": "stderr-limit", "stage": "capture"}
    reject("exit137", "stderr limit fact", observation={"failures": [fact], "primary_outer": "stderr-limit"})
    reject("stdout-limit", "stdout limit fact", observation={"failures": [], "primary_outer": "none"})
    reject("minimal-unknown", "backend status", manifest_changes={"status": "Sat"})
    reject("minimal-sat", "backend status", manifest_changes={"status": "other"})
    reject("minimal-unsat", "P4 source", response={"exit": {"kind": "exited", "code": "137"}})
    for channel in ("stdout", "stderr"):
        original = checker.parse(read(directory / "minimal-unknown/response.jcs"))[channel]
        for change in ({"complete": False}, {"byte_length": "0"}):
            reject("minimal-unknown", "P4 raw transfer", response={channel: original | change})

    replay = checker.parse(read(directory / "minimal-sat/replay.jcs"))
    reject("minimal-sat", "replay target", replay={"binding": replay["binding"] | {"obligation": checker.raw(b"x")}})
    name = "wrong-add-sat"
    source = checker.parse(read(directory / name / "replay.jcs"))["source"]
    reject(name, "replay source chain", replay={"source": source | {"query": checker.raw(b"other input")}})
    candidate = checker.parse(read(directory / name / "candidate.jcs"))
    for change in ({"world": []}, {"response": checker.raw(b"other response")}):
        rebound = source | {"candidate": checker.raw(encode(candidate | change))}
        reject(name, "candidate binding", candidate=change, replay={"source": rebound})
    print(f"Simulation export checked, {rejected} mutations rejected")


class ExportCheckTests(unittest.TestCase):
    def test_failed_capture_cannot_publish_partial_p4_outputs(self):
        for role in ("response", "candidate", "world", "replay"):
            with self.subTest(role=role), TemporaryDirectory() as directory:
                case = Path(directory)
                (case / f"{role}.jcs").touch()
                with self.assertRaisesRegex(ValueError, f"^unexpected P4 {role}$"):
                    checker.check_p4(case, "rejected-before-P4", {}, {"started": False}, {})

    def test_canonical_subset_rejects_duplicate_null_number_and_spacing(self):
        self.assertEqual(checker.parse(b'{"a":"1","b":true}'), {"a": "1", "b": True})
        for data in [b'{"a":"1","a":"2"}', b'{"a":null}', b'{"a":1}', b'{ "a":"1"}', b'{"b":true,"a":"1"}']:
            with self.subTest(data=data), self.assertRaises(ValueError):
                checker.parse(data)

    def test_prefix_cannot_be_claimed_as_complete_or_hide_extra_byte(self):
        prefix = {"raw_hex": "6162", "captured_bytes": "2", "complete": False, "exceeded": True,
                  "observed_bytes_lower_bound": "3", "prefix_raw_digest": checker.raw(b"ab"), "kind": "prefix"}
        self.assertEqual(checker.stream(prefix, 2), b"ab")
        for changes in [{"complete": True}, {"observed_bytes_lower_bound": "2"},
                        {"full_raw_digest": checker.raw(b"ab")}, {"captured_bytes": "1"},
                        {"prefix_raw_digest": checker.raw(b"ac")}, {"raw_hex": "ABCD"}]:
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                checker.stream(prefix | changes, 2)

    def test_complete_and_incomplete_streams_use_distinct_digest_fields(self):
        complete = {"raw_hex": "6162", "captured_bytes": "2", "complete": True, "exceeded": False,
                    "observed_bytes_lower_bound": "2", "full_raw_digest": checker.raw(b"ab"), "kind": "complete"}
        self.assertEqual(checker.stream(complete, 2), b"ab")
        with self.assertRaises(ValueError):
            checker.stream(complete, 1)
        with self.assertRaises(ValueError):
            checker.stream(complete | {"complete": False, "kind": "prefix"}, 2)
        for value in ["01", "-1", "1.0", 1, None]:
            with self.subTest(value=value), self.assertRaises(ValueError):
                checker.decimal(value)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--export":
        check_export_mutations(Path(sys.argv[2]))
    else:
        unittest.main()

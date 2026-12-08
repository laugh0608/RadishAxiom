"""Offline tests for the Mac L5 single-batch receipt review."""
from dataclasses import replace
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import time
import unittest

SCRIPTS = Path(__file__).resolve().parent
HOST = runpy.run_path(str(SCRIPTS / "cvc5-build-support/inspect_linux_host.py"))
FRAMES = runpy.run_path(str(SCRIPTS / "test-linux-channel.py"))
PROFILE = HOST["PROFILE"]
BATCH = HOST["Batch"](FRAMES["B"]["run_id"])
CREATE_ARGS = BATCH.create_args
RECORDS = SCRIPTS.parent / "docs/records/linux-channel-l5-runtime-2026-12-05"
CID = "a" * 64
ACK = (CID + "\n").encode()
MISSING = f"Error response from daemon: No such container: {CID}\n".encode()


def create_request():
    saved = json.loads((RECORDS / "create-request.fixture.json").read_bytes())
    for mount in saved["body"]["HostConfig"]["Mounts"]:
        if mount["Source"] == "<L4 runtime directory>":
            mount["Source"] = PROFILE["RUNTIME"]
    return saved


def inspected(status, **state):
    config = create_request()["body"]
    host = config.pop("HostConfig")
    config.pop("NetworkingConfig")
    config["Hostname"] = CID[:12]
    host["MaskedPaths"] = sorted(PROFILE["MASKED"])
    host["ReadonlyPaths"] = sorted(PROFILE["READONLY"])
    mounts = [dict(Type="bind", Source=m["Source"], Destination=m["Target"], Mode="", RW=False,
                   Propagation="rprivate") for m in host["Mounts"]]
    return {"Id": CID, "Name": "/" + BATCH.name, "Image": BATCH.image,
            "Path": config["Entrypoint"][0], "Args": config["Cmd"], "Platform": "linux", "RestartCount": 0,
            "ImageManifestDescriptor": {"digest": PROFILE["MANIFEST"], "size": 1025, "mediaType": "application/vnd.oci.image.manifest.v1+json",
                                        "platform": {"os": "linux", "architecture": "arm64", "variant": "v8"}},
            "Config": config, "HostConfig": host, "Mounts": mounts, "NetworkSettings": {"Ports": {}, "Networks": {}},
            "SizeRw": 4096, "SizeRootFs": 16384,
            "State": dict({"Status": status, "Running": False, "Paused": False, "Restarting": False,
                           "Dead": False, "Pid": 0, "ExitCode": 0, "OOMKilled": False, "Error": ""}, **state)}


def report_stream():
    start, final = FRAMES["fixture"]()
    start["binding"] = final["binding"] = BATCH.report_binding
    frame, canonical = FRAMES["frame"], FRAMES["canonical"]
    return frame(0, 1, 0, canonical(start)) + frame(1, 2, 1, b"abc") + frame(2, 3, 0, canonical(final))


def wire_json(item):
    return json.dumps(item).encode() + b"\n"


def call(op, ms, stdout=b"", **changes):
    target = BATCH.name if op in ("create", "lookup") else CID
    args = HOST["management_args"](op, target) if op != "create" else CREATE_ARGS
    return replace(HOST["Call"](op, BATCH.daemon, target, ms, ms + 10, 0, stdout, args=args), **changes)


def trace():
    return [call("create", 0, ACK), call("created", 20, wire_json(inspected("created"))),
            call("start", 40, report_stream()), call("wait", 80, b"0\n"),
            call("stopped", 100, wire_json(inspected("exited"))), call("remove", 120, ACK),
            call("inspect-removed", 140, b"\n", returncode=1, stderr=MISSING),
            call("list-removed", 160)]


def review(calls, elapsed_ms=1000):
    return HOST["review_lifecycle"](BATCH, calls, elapsed_ms=elapsed_ms, version=1)


class Lifecycle(unittest.TestCase):
    def test_current_review_requires_a_daemon_receipt_before_create(self):
        result = HOST["review_lifecycle"](BATCH, trace(), elapsed_ms=1000)
        self.assertIsNone(result.daemon_id)
        self.assertIsNone(result.cid)
        self.assertEqual(result.issues, [("create", "missing-prerequisite")])

    def test_separate_receipts(self):
        r = review(trace())
        self.assertEqual(r.issues, [])
        self.assertEqual((r.cid, r.wait_code, r.exit_code, r.remove_ack, r.view),
                         (CID, 0, 0, True, "not-listed"))
        self.assertEqual(r.size_baseline, (4096, 16384))
        self.assertTrue(r.report["collection_succeeded"])
        self.assertFalse(r.report["runtime_exit_confirmed"])
        self.assertEqual(r.report["qualification"], "not-established")

    def assert_config_refused(self, item):
        calls = trace()
        calls[1] = replace(calls[1], stdout=wire_json(item))
        r = review(calls)
        self.assertTrue(r.created_seen)
        self.assertFalse(r.configuration_checked)
        self.assertIsNone(r.size_baseline)
        self.assertEqual(r.issues[0][0], "created")
        self.assertEqual(r.issues[-1], ("start", "missing-prerequisite"))
        self.assertIsNone(r.report)

    def test_creation_uses_only_registered_run_id(self):
        second = HOST["Batch"]("c" * 64)
        self.assertNotEqual(second.name, BATCH.name)
        self.assertEqual(second.create_args[-4:], ("--entrypoint=/mnt/axiom-linux-channel-init",
                                                  BATCH.image, "--run-id", second.run_id))
        self.assertEqual(BATCH.report_binding["collector_digest"],
                         "sha256:e1f884bc7762c5cd64a456b93785860810cd16ba21bb1a67a9bb5607a71f54ae")
        for invalid in ("x" * 64, BATCH.run_id + "\n", None):
            with self.assertRaises(ValueError):
                HOST["Batch"](invalid)

    def test_created_with_runtime_failure_cannot_start(self):
        for change in ({"Error": "fixture error"}, {"ExitCode": 1}, {"OOMKilled": True}):
            with self.subTest(change=change):
                calls = trace()
                calls[1] = replace(calls[1], stdout=wire_json(inspected("created", **change)))
                result = review(calls)
                self.assertEqual(result.issues, [("created", "unexpected-created-state"),
                                                 ("start", "missing-prerequisite")])
                self.assertIsNone(result.report)

    def test_execution_identity_and_resource_drift(self):
        for group, key, value in (
            (None, "Path", "/bin/sh"), (None, "Args", []), (None, "Platform", "darwin"),
            ("ImageManifestDescriptor", "digest", BATCH.image), ("ImageManifestDescriptor", "size", 1),
            ("ImageManifestDescriptor", "platform", {"os": "linux", "architecture": "arm64"}),
            ("Config", "Entrypoint", ["/bin/sh"]), ("Config", "Cmd", []),
            ("Config", "Hostname", "other"), ("Config", "User", "0"), ("Config", "WorkingDir", "/mnt"), ("Config", "Tty", True),
            ("Config", "OpenStdin", True), ("Config", "Image", "alpine:3.23.5"),
            ("Config", "Healthcheck", {"Test": ["CMD", "true"]}), ("Config", "Volumes", {"/extra": {}}),
            ("HostConfig", "Privileged", True), ("HostConfig", "GroupAdd", ["0"]), ("HostConfig", "CapDrop", []),
            ("HostConfig", "CapAdd", ["CHOWN"]), ("HostConfig", "SecurityOpt", []), ("HostConfig", "Init", True),
            ("HostConfig", "NetworkMode", "bridge"), ("HostConfig", "IpcMode", "host"),
            ("HostConfig", "PidMode", "host"), ("HostConfig", "UTSMode", "host"), ("HostConfig", "UsernsMode", "host"),
            ("HostConfig", "CgroupnsMode", "private"), ("HostConfig", "Runtime", "other"),
            ("HostConfig", "LogConfig", {"Type": "json-file", "Config": {}}), ("HostConfig", "AutoRemove", True),
            ("HostConfig", "RestartPolicy", {"Name": "always", "MaximumRetryCount": 0}),
            ("HostConfig", "ReadonlyRootfs", False), ("HostConfig", "PidsLimit", True),
            ("HostConfig", "Memory", 0), ("HostConfig", "MemorySwap", -1), ("HostConfig", "NanoCpus", 0),
            ("HostConfig", "Ulimits", [{"Name": "nofile", "Hard": 64, "Soft": 128}]),
            ("HostConfig", "Tmpfs", {"/extra": ""}), ("HostConfig", "Binds", ["/unexpected:/mnt"]),
            ("HostConfig", "Devices", [{}]), ("HostConfig", "MaskedPaths", []),
            ("HostConfig", "ReadonlyPaths", []), ("NetworkSettings", "Networks", {"bridge": {}}),
        ):
            with self.subTest(group=group, key=key):
                item = inspected("created")
                (item if group is None else item[group])[key] = value
                self.assert_config_refused(item)

    def test_environ_is_order_independent_and_requires_hostname_unset(self):
        item = inspected("created")
        env = item["Config"]["Env"]
        env.reverse()
        HOST["PROFILE"]["check_created"](item, BATCH)
        for replacement in (env + ["LANG=C"], env + ["OTHER=value"], [v for v in env if v != "HOSTNAME"],
                            ["HOSTNAME=l5-fixture" if v == "HOSTNAME" else v for v in env]):
            item["Config"]["Env"] = replacement
            self.assert_config_refused(item)

    def test_requested_and_resolved_mounts(self):
        for layer, key, value in (("requested", "Source", "/other"), ("requested", "ReadOnly", 1),
                                  ("requested", "BindOptions", {"Propagation": "rprivate"}),
                                  ("requested", "VolumeOptions", {}), ("resolved", "Destination", "/other"),
                                  ("resolved", "Source", "/other"), ("resolved", "RW", True),
                                  ("resolved", "Propagation", "shared")):
            item = inspected("created")
            rows = item["HostConfig"]["Mounts"] if layer == "requested" else item["Mounts"]
            rows[-1][key] = value
            self.assert_config_refused(item)
        for scope in ("HostConfig", None):
            item = inspected("created")
            rows = (item[scope] if scope else item)["Mounts"]
            rows[0] = rows[-1]
            self.assert_config_refused(item)
        item = inspected("created")
        item["Mounts"].reverse()
        item["HostConfig"]["Mounts"].reverse()
        PROFILE["check_created"](item, BATCH)

    def test_missing_config_blocks_start_and_preserves_cleanup(self):
        calls = trace()
        item = inspected("created")
        del item["HostConfig"]["MemorySwap"]
        self.assert_config_refused(item)
        calls[1] = replace(calls[1], stdout=wire_json(item))
        calls[4] = replace(calls[4], stdout=wire_json(inspected("created")))
        r = review(calls[:2] + calls[4:])
        self.assertTrue(r.remove_ack)
        self.assertEqual(r.view, "not-listed")
        self.assertEqual(r.issues, [("created", "created-config:HostConfig.MemorySwap:missing")])

    def test_size_baseline_is_independent_of_config(self):
        for bad in ({"SizeRw": False}, {"SizeRootFs": -1}, {"SizeRootFs": 0, "SizeRw": 0},
                    {"SizeRw": 100, "SizeRootFs": 50}, {"SizeRw": None}):
            calls = trace()
            item = inspected("created")
            item.update(bad)
            if item["SizeRw"] is None:
                del item["SizeRw"]
            calls[1] = replace(calls[1], stdout=wire_json(item))
            r = review(calls)
            self.assertTrue(r.configuration_checked)
            self.assertIsNone(r.size_baseline)
            self.assertEqual(r.issues[-1], ("start", "missing-prerequisite"))

    def test_final_size_is_signed_and_only_counts_the_writable_snapshot(self):
        calls = trace()
        for rw, total, delta in ((4096, 40000, 0), (0, 12000, -4096), (8192, 8192, 4096)):
            item = inspected("exited") | {"SizeRw": rw, "SizeRootFs": total}
            r = review(calls[:5] + [call("final-size", 110, wire_json(item))] + calls[5:])
            self.assertEqual((r.size_baseline, r.size_final, r.size_rw_delta), ((4096, 16384), (rw, total), delta))
            self.assertEqual(r.issues, [("final-size", "writable-snapshot-grew")] if delta > 0 else [])
            self.assertTrue(r.remove_ack)
        # The original transcript has no terminal measurement, even though the
        # plain stopped fixture contains both fields.
        old = review(calls)
        self.assertEqual((old.size_final, old.size_rw_delta), (None, None))

    def test_unusable_final_size_leaves_confirmed_cleanup_available(self):
        calls = trace()
        for sizes in ({}, {"SizeRw": True, "SizeRootFs": 1024}, {"SizeRw": 0, "SizeRootFs": 0},
                      {"SizeRw": 4096, "SizeRootFs": 4095}, {"SizeRw": 1 << 63, "SizeRootFs": 1 << 63}):
            item = inspected("exited")
            del item["SizeRw"], item["SizeRootFs"]
            item.update(sizes)
            r = review(calls[:5] + [call("final-size", 110, wire_json(item))] + calls[5:])
            self.assertTrue(r.issues[0][1].startswith("final-size:"))
            self.assertEqual((r.size_final, r.size_rw_delta, r.remove_ack, r.view), (None, None, True, "not-listed"))

    def test_terminal_deadline_reserves_remaining_cleanup_calls(self):
        deadline = HOST["call_deadline_ms"]
        self.assertEqual(deadline("final-size", 1000), 9000)
        self.assertEqual(deadline("final-size", 64_500), 65_000)
        end = 65_000 + HOST["CLIENT_REAP_MS"]
        for step in ("remove", "inspect-removed", "list-removed"):
            self.assertEqual(deadline(step, end), end + 8000)
            end += 8000
        self.assertEqual(end, HOST["BATCH_MS"])

    def test_final_measurement_requires_bound_stopped_identity(self):
        calls = trace()
        for item in (inspected("exited") | {"Id": "b" * 64}, inspected("running", Running=True, Pid=70),
                     inspected("exited", ExitCode=137)):
            sample = call("final-size", 110, wire_json(item))
            r = review(calls[:5] + [sample] + calls[5:])
            self.assertEqual((r.size_final, r.remove_ack, r.view), (None, None, "unknown"))
        r = review(calls[:4] + [sample])
        self.assertEqual(r.issues, [("final-size", "missing-prerequisite")])

    def test_lost_create_and_read_by_name(self):
        calls = [call("create", 0, ACK, problem="lost-response"),
                 call("lookup", 20, wire_json(inspected("created")))]
        r = review(calls)
        self.assertEqual((r.cid, r.candidate_cid, r.remove_ack, r.view), (None, CID, None, "unknown"))
        for op, target in (("remove", CID), ("start", BATCH.name), ("create", BATCH.name)):
            r = review(calls + [call(op, 50, target=target)])
            self.assertEqual(r.issues[0], ("create", "lost-response"))
            self.assertEqual(len(r.issues), 2)
            self.assertIsNone(r.remove_ack)

    def test_exact_daemon_and_target_on_each_call(self):
        for i in range(8):
            for change in ({"daemon": "other"}, {"target": CID[:12]}):
                with self.subTest(i=i, change=change):
                    calls = trace()
                    calls[i] = replace(calls[i], **change)
                    r = review(calls)
                    self.assertIn((calls[i].step, "unbound-target"), r.issues)
                    self.assertEqual(r.view, "unknown")
                    self.assertEqual(len(r.reviewed_steps), i + 1)

    def test_changed_identity_does_not_replace_the_last_observation(self):
        for key, value in (("Id", "c" * 64), ("Image", "sha256:" + "d" * 64),
                           ("Config", {"Labels": {BATCH.label_key: "other"}}), ("Name", "/replacement")):
            calls = trace()
            body = inspected("exited")
            body[key] = value
            calls[4] = replace(calls[4], stdout=wire_json(body))
            r = review(calls)
            self.assertEqual(r.issues, [("stopped", "inspect-identity")])
            self.assertEqual(r.last_observation, ("created", 30, "present", "created"))
            self.assertEqual((r.view, r.exit_code, r.remove_ack), ("unknown", None, None))

    def test_non_stopped_object_cannot_have_an_accepted_remove(self):
        for state in ({"Running": True}, {"Paused": True}, {"Restarting": True}, {"Pid": 1},
                      {"Dead": True}, {"Running": 0}, {"Status": "removing"}):
            calls = trace()
            calls[4] = replace(calls[4], stdout=wire_json(inspected("exited", **state)))
            r = review(calls)
            self.assertIsNone(r.remove_ack)
            self.assertIsNone(r.exit_code)

    def test_wait_zero_does_not_establish_a_clean_exit(self):
        for state, reason in ((inspected("created"), "run-exit-unobserved"),
                              (inspected("exited", Error="engine error"), "runtime-state-error"),
                              (inspected("exited", OOMKilled=True), "runtime-state-error"),
                              (inspected("exited", ExitCode=137), "wait-inspect-disagree")):
            calls = trace()
            calls[4] = replace(calls[4], stdout=wire_json(state))
            r = review(calls)
            self.assertEqual((r.wait_code, r.exit_code, r.stopped_state), (0, None, state["State"]))
            self.assertIn(("stopped", reason), r.issues)
            self.assertTrue(r.remove_ack)

    def test_report_and_external_exit_remain_independent(self):
        calls = trace()
        calls[2] = replace(calls[2], stdout=calls[2].stdout[:-1])
        r = review(calls)
        self.assertIsNone(r.report)
        self.assertEqual(r.exit_code, 0)
        calls = trace()
        calls[3] = replace(calls[3], stdout=b"137\n")
        calls[4] = replace(calls[4], stdout=wire_json(inspected("exited", ExitCode=137)))
        r = review(calls)
        self.assertEqual(r.exit_code, 137)
        self.assertIn(("stopped", "report-inspect-disagree"), r.issues)
        r = review(calls[:3] + calls[4:])
        self.assertIsNone(r.exit_code)

    def test_present_absent_and_unknown_after_lost_remove(self):
        calls = trace()
        calls[5] = replace(calls[5], problem="client-timeout")
        for suffix, view in ((calls[6:], "not-listed"), (calls[6:7], "unknown"),
                             ([call("inspect-removed", 140, wire_json(inspected("exited"))),
                               call("list-removed", 160, ACK)], "present"),
                             ([replace(calls[6], stderr=b"service failed\n"), calls[7]], "unknown")):
            r = review(calls[:6] + suffix)
            self.assertEqual((r.remove_ack, r.view), (None, view))
            self.assertEqual(r.issues[0], ("remove", "client-timeout"))

    def test_absence_requires_unambiguous_complete_pair(self):
        for listing in ({"returncode": 1}, {"stdout": b"\n"}, {"stderr": b"warning"},
                        {"problem": "partial-eof"}, {"stdout": ACK}):
            calls = trace()
            calls[-1] = replace(calls[-1], **listing)
            r = review(calls)
            self.assertTrue(r.remove_ack)
            self.assertEqual(r.view, "unknown")
            self.assertTrue(r.issues)
        calls = trace()
        calls[6] = replace(calls[6], stdout=wire_json(inspected("exited")), stderr=b"", returncode=0)
        self.assertEqual(review(calls).view, "unknown")

    def test_budget_boundaries_do_not_renew(self):
        for i, begin, end in ((0, 0, 8000), (2, 40, 20040), (2, 49999, 50000),
                              (5, 82000, 90000), (7, 89999, 90000), (7, 90000, 90000)):
            calls = trace()[:i + 1]
            calls[i] = replace(calls[i], begin_ms=begin, end_ms=end)
            r = review(calls, elapsed_ms=end)
            self.assertIn(r.issues[0][1], ("deadline", "dispatched-after-deadline"))
            self.assertNotEqual(r.view, "not-listed")
        calls = trace()
        calls[-1] = replace(calls[-1], begin_ms=89998, end_ms=89999)
        self.assertEqual(review(calls, elapsed_ms=90000).issues, [])
        r = review(trace()[:6], elapsed_ms=90000)
        self.assertEqual((r.remove_ack, r.view, r.issues[-1]), (True, "unknown", ("batch", "deadline")))
        self.assertEqual(r.last_observation[0], "stopped")

    def test_management_arguments_preserve_request_scope(self):
        for index, args in ((0, ("create", "some-tag")), (2, ("start", "--attach", BATCH.name)),
                            (5, ("rm", "--force", CID)), (5, ("rm", "--volumes", CID)),
                            (6, ("inspect", CID)), (7, ("ls", "--filter", "id=" + CID)),
                            (7, ("ls", "--all", "--no-trunc", "--format", "{{.ID}}"))):
            calls = trace()
            calls[index] = replace(calls[index], args=args)
            r = review(calls)
            self.assertEqual(r.issues[-1], (calls[index].step, "unexpected-management-args"))
            self.assertEqual(r.view, "unknown")

    def test_kill_receipt_and_timeout_do_not_establish_exit(self):
        calls = trace()
        for kill, ack in ((call("kill", 60, ACK), True), (call("kill", 60, ACK, problem="timeout"), None)):
            r = review(calls[:3] + [kill])
            self.assertEqual(r.kill_ack, ack)
            self.assertIsNone(r.exit_code)
            r = review(calls[:3] + [kill] + calls[3:])
            self.assertEqual((r.exit_code, r.remove_ack), (0, True))

    def test_output_budgets_and_invalid_exit_codes(self):
        for data in (b"256\n", b"00\n", b"0", b"-1\n"):
            calls = trace()
            calls[3] = replace(calls[3], stdout=data)
            r = review(calls)
            self.assertEqual(r.issues[0], ("wait", "invalid-wait-code"))
            self.assertIsNone(r.exit_code)
        calls = trace()
        calls[2] = replace(calls[2], stderr=b"x" * (HOST["STDERR_LIMIT"] + 1))
        self.assertIsNone(review(calls).report)
        calls[-1] = replace(calls[-1], stdout=b"x" * (8 * 1024 * 1024))
        r = review(calls)
        self.assertEqual((r.view, r.issues[-1]), ("unknown", ("list-removed", "batch-byte-budget")))

    def test_bad_order_clock_capture_and_duplicate_json(self):
        calls = trace()
        for seq in (calls[:1] * 2, calls[:3] + [replace(calls[3], begin_ms=45)],
                    [replace(calls[0], stdout=ACK[:12])],
                    [replace(calls[0], stdout=b"x" * (HOST["WIRE_LIMIT"] + 1))],
                    [replace(calls[0], end_ms=False)],
                    calls[:1] + [replace(calls[1], stdout=b'{"Id":"a","Id":"b"}')]):
            r = review(seq)
            self.assertTrue(r.issues)
            self.assertIsNone(r.remove_ack)


    def test_incomplete_eof_cannot_accept_a_complete_payload(self):
        for out, err in ((True, False), (False, True), (None, None), (1, True)):
            calls = trace()
            calls[2] = replace(calls[2], client_started=True, stdout_eof=out, stderr_eof=err)
            r = review(calls)
            self.assertIsNone(r.report)
            self.assertEqual(r.issues[0], ("start", "incomplete-or-oversize-capture"))


@unittest.skipUnless(os.name == "posix", "requires POSIX exclusive files")
class JournalRecovery(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.store = HOST["JOURNAL"]
        self.path = self.root / self.store["NAME"]

    def claim(self, *, version=1):
        return self.store["claim"](self.root, HOST["registration"](BATCH, version=version))

    def test_partial_header_body_and_checksum_leave_intent_pending(self):
        intent = HOST["request_intent"](BATCH, "create", BATCH.name)
        call = replace(trace()[0], client_started=True, stdout_eof=True, stderr_eof=True)
        with self.claim() as journal:
            journal.begin(intent)
            start = journal.size
            journal.append(dict(kind="receipt", call=HOST["receipt_metadata"](call)), call.stdout)
        whole = self.path.read_bytes()
        for cut in (1, self.store["HEADER"].size, len(whole) - start - 1):
            self.path.write_bytes(whole[:start + cut])
            saved = HOST["recover_batch"](self.root, BATCH)
            self.assertEqual((saved.calls, saved.pending, saved.partial_tail), ((), intent, True))
        self.path.write_bytes(whole)
        self.assertEqual(HOST["recover_batch"](self.root, BATCH).calls, (call,))
        self.path.write_bytes(whole[:-1] + bytes([whole[-1] ^ 1]))
        with self.assertRaisesRegex(ValueError, "journal-checksum"):
            HOST["recover_batch"](self.root, BATCH)
        with self.assertRaises(FileExistsError), self.claim():
            self.fail("replaced damaged registration")

    def test_recover_pre_measurement_journal(self):
        calls = tuple(replace(c, client_started=True, stdout_eof=True, stderr_eof=True) for c in trace())
        with self.claim() as journal:
            for c in calls:
                journal.begin(HOST["request_intent"](BATCH, c.step, c.target))
                journal.append(dict(kind="receipt", call=HOST["receipt_metadata"](c)), c.stdout, c.stderr)
            journal.append(dict(kind="end", elapsed_ms=1000, issues=[]))
        saved = HOST["recover_batch"](self.root, BATCH)
        self.assertEqual(saved.calls, calls)
        self.assertEqual(saved.version, 1)
        r = HOST["review_lifecycle"](BATCH, saved.calls, elapsed_ms=1000, version=saved.version)
        self.assertIsNone(r.daemon_id)
        self.assertEqual((r.size_final, r.size_rw_delta, r.remove_ack), (None, None, True))

    def test_recovery_recomputes_batch_deadline_from_receipts(self):
        deadline = HOST["BATCH_MS"]
        marker = ["batch", "deadline"]
        for version in (1, 2):
            for case, confirmed, elapsed, issues, valid in (
                ("before-deadline", False, deadline - 1, [], True),
                ("spurious-early", False, deadline - 1, [marker], False),
                ("omitted-at-deadline", False, deadline, [], False),
                ("unconfirmed-at-deadline", False, deadline, [marker], True),
                ("duplicate-deadline", False, deadline, [marker, marker], False),
                ("confirmed-at-deadline", True, deadline, [], True),
                ("spurious-after-confirmation", True, deadline, [marker], False),
            ):
                with self.subTest(version=version, case=case):
                    directory = self.root / f"v{version}-{case}"
                    directory.mkdir(mode=0o700)
                    calls = trace() if confirmed else trace()[:6]  # Receipt from rm alone.
                    if version == 2:
                        daemon = HOST["Call"]("daemon-info", None, BATCH.daemon, 0, 10, 0,
                                              (BATCH.daemon + "\n").encode(),
                                              args=HOST["management_args"]("daemon-info", BATCH.daemon))
                        calls = [daemon] + [replace(c, begin_ms=c.begin_ms + 20, end_ms=c.end_ms + 20)
                                            for c in calls]
                    if confirmed:
                        calls[-1] = replace(calls[-1], begin_ms=deadline - 2, end_ms=deadline - 1)
                    calls = tuple(replace(c, client_started=True, stdout_eof=True, stderr_eof=True)
                                  for c in calls)
                    with self.store["claim"](directory, HOST["registration"](BATCH, version=version)) as journal:
                        for c in calls:
                            journal.begin(HOST["request_intent"](BATCH, c.step, c.target))
                            journal.append(dict(kind="receipt", call=HOST["receipt_metadata"](c)), c.stdout, c.stderr)
                        journal.append(dict(kind="end", elapsed_ms=elapsed, issues=issues))
                    if valid:
                        saved = HOST["recover_batch"](directory, BATCH)
                        self.assertEqual((saved.calls, saved.end["issues"]), (calls, issues))
                    else:
                        with self.assertRaisesRegex(ValueError, "inconsistent-journal-end"):
                            HOST["recover_batch"](directory, BATCH)

    def test_current_journal_rejects_create_intent_without_daemon_receipt(self):
        with self.claim(version=2) as journal:
            journal.begin(HOST["request_intent"](BATCH, "create", BATCH.name))
        with self.assertRaisesRegex(ValueError, "unexpected-journal-intent"):
            HOST["recover_batch"](self.root, BATCH)

    def test_current_journal_rejects_create_after_failed_daemon_read(self):
        intent = HOST["request_intent"](BATCH, "daemon-info", BATCH.daemon)
        call = HOST["Call"]("daemon-info", None, BATCH.daemon, 0, 10, 0, b"\n",
                            args=("info", "--format", "{{.ID}}"),
                            stdout_eof=True, stderr_eof=True, client_started=True)
        with self.claim(version=2) as journal:
            journal.begin(intent)
            journal.append(dict(kind="receipt", call=HOST["receipt_metadata"](call)), call.stdout)
            journal.begin(HOST["request_intent"](BATCH, "create", BATCH.name))
        with self.assertRaisesRegex(ValueError, "unexpected-journal-intent"):
            HOST["recover_batch"](self.root, BATCH)

    def test_wrong_batch_or_replaced_file_is_refused(self):
        with self.claim():
            pass
        with self.assertRaisesRegex(ValueError, "unbound-journal"):
            HOST["recover_batch"](self.root, HOST["Batch"]("b" * 64))
        saved = self.path.rename(self.root / "original")
        self.path.symlink_to(saved)
        with self.assertRaises(OSError):
            HOST["recover_batch"](self.root, BATCH)
        with self.assertRaises(FileExistsError), self.claim():
            self.fail("followed existing link")

    def test_frames_and_raw_output_share_exact_file_limit(self):
        maximum = self.store["META_LIMIT"]
        padded = {"padding": ""}
        padded["padding"] = "x" * (maximum - len(self.store["metadata"](padded)))
        with self.claim() as journal:
            for _ in range(3):
                journal.append({"kind": "fixture"}, b"a" * HOST["WIRE_LIMIT"])
            room = journal.begin(HOST["request_intent"](BATCH, "create", BATCH.name))
            self.assertGreater(room, 0)
            self.assertLess(room, HOST["WIRE_LIMIT"])
            journal.append(padded, b"b" * room)
            self.assertEqual(journal.begin({"kind": "intent"}), 0)
            journal.append(padded)
            self.assertEqual(self.path.stat().st_size, HOST["BATCH_BYTES"])
            with self.assertRaisesRegex(ValueError, "journal-byte-budget"):
                journal.append({"kind": "extra"})
            self.assertEqual(journal.size, self.path.stat().st_size)


@unittest.skipUnless(sys.platform == "darwin", "requires Darwin bind source metadata")
class BindSourceReview(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.source_check = runpy.run_path(str(RECORDS / "check-bind-source.py"))
        raw = b"synthetic L4 ELF for source observation"
        self.elf = hashlib.sha256(raw).hexdigest()
        self.delivery = self.root / self.source_check["DELIVERIES"] / self.elf
        self.runtime = self.delivery / "runtime"
        self.runtime.mkdir(parents=True)
        self.artifact = self.runtime / self.source_check["ENTRY"]
        self.artifact.write_bytes(raw)
        self.artifact.chmod(0o555)
        self.addCleanup(self.runtime.chmod, 0o755)
        self.runtime.chmod(0o555)
        self.receipt = {
            "format": "radishaxiom-private-linux-channel-l4-artifact-review",
            "scope": "offline-artifact-acceptance",
            "decision": "accepted-for-offline-delivery",
            "artifact": {"path": "runtime/" + self.artifact.name, "bytes": len(raw),
                         "digest": "sha256:" + self.elf, "mode": "0555"},
            "runtime_directory_mode": "0555",
        }

    def write_receipt(self):
        path = self.delivery / "records/l4-acceptance.json"
        path.parent.mkdir(exist_ok=True)
        raw = json.dumps(self.receipt).encode()
        path.write_bytes(raw)
        return hashlib.sha256(raw).hexdigest()

    def review(self, receipt_sha256):
        return self.source_check["review"](self.root, elf_sha256=self.elf, receipt_sha256=receipt_sha256)

    def test_caller_pins_select_an_independent_delivery(self):
        receipt_sha256 = self.write_receipt()
        result = self.review(receipt_sha256)
        self.assertEqual((result["file"]["sha256"], result["receipt_sha256"], result["matching_observations"]),
                         (self.elf, receipt_sha256, 2))
        self.assertEqual((result["scope"], result["batch_exclusivity"], result["daemon_source_checked"]),
                         ("mac-source-observation-only", "not-established", False))
        with self.assertRaisesRegex(ValueError, "unexpected L4 receipt$"):
            self.review("0" * 64)

    def test_receipt_must_name_the_pinned_artifact_and_accept_offline_delivery(self):
        self.receipt["artifact"]["digest"] = "sha256:" + "0" * 64
        with self.assertRaisesRegex(ValueError, "unexpected L4 artifact"):
            self.review(self.write_receipt())
        self.receipt["artifact"]["digest"] = "sha256:" + self.elf
        self.receipt["decision"] = "not-accepted"
        with self.assertRaisesRegex(ValueError, "unexpected L4 receipt decision"):
            self.review(self.write_receipt())

    def test_bound_source_must_keep_the_single_readonly_artifact(self):
        receipt_sha256 = self.write_receipt()
        self.runtime.chmod(0o755)
        extra = self.runtime / "extra"
        extra.write_bytes(b"extra")
        self.runtime.chmod(0o555)
        with self.assertRaisesRegex(ValueError, "unexpected runtime contents"):
            self.review(receipt_sha256)
        self.runtime.chmod(0o755)
        extra.unlink()
        self.runtime.chmod(0o555)
        self.artifact.chmod(0o755)
        raw = self.artifact.read_bytes()
        self.artifact.write_bytes(b"X" + raw[1:])
        self.artifact.chmod(0o555)
        with self.assertRaisesRegex(ValueError, "L4 ELF bytes"):
            self.review(receipt_sha256)


@unittest.skipUnless(os.name == "posix", "requires selectable POSIX pipes")
class PipeCapture(unittest.TestCase):
    def child(self, program, *, stdout=subprocess.PIPE):
        proc = subprocess.Popen([sys.executable, "-I", "-S", "-c", program],
                                stdin=subprocess.DEVNULL, stdout=stdout, stderr=subprocess.PIPE)
        def finish():
            if proc.poll() is None:
                proc.kill()
            proc.wait(timeout=2)
            proc.stdout.close()
            proc.stderr.close()
        self.addCleanup(finish)
        return proc

    def test_batch_prefix_and_stream_limit_are_independent(self):
        for budget, expected, issue in ((4, b"abcd", "batch-byte-budget"), (0, b"", "batch-byte-budget"),
                                        (5, b"abcde", None)):
            proc = self.child("import os; os.write(1, b'abcde')")
            pipes = HOST["read_pipes"](proc, time.monotonic_ns() + 2_000_000_000, 10, 10, budget)
            self.assertEqual((pipes.stdout, pipes.problem, pipes.stdout_eof), (expected, issue, issue is None))

    def test_eof_on_both_pipes_does_not_establish_exit(self):
        proc = self.child("import os,time; os.close(1); os.close(2); time.sleep(5)")
        pipes = HOST["read_pipes"](proc, time.monotonic_ns() + 500_000_000, 10, 10, 20)
        self.assertEqual((pipes.stdout_eof, pipes.stderr_eof, pipes.problem), (True, True, "deadline"))
        self.assertIsNone(proc.poll())

    def test_exited_client_does_not_establish_pipe_eof(self):
        # The test owns an extra stdout writer without spawning an orphan process.
        read_fd, write_fd = os.pipe()
        with os.fdopen(write_fd, "wb") as writer:
            proc = self.child("import os; os.write(1, b'prefix')", stdout=writer)
            proc.stdout = os.fdopen(read_fd, "rb")
            self.assertEqual(proc.wait(timeout=2), 0)
            pipes = HOST["read_pipes"](proc, time.monotonic_ns() + 40_000_000, 10, 10, 20)
        self.assertEqual((pipes.stdout, pipes.stdout_eof, pipes.stderr_eof, pipes.problem),
                         (b"prefix", False, True, "deadline"))



if __name__ == "__main__":
    unittest.main()

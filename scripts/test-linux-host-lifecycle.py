"""Offline tests for the Mac L5 single-batch receipt review."""
from dataclasses import replace
import json
from pathlib import Path
import runpy
import unittest

SCRIPTS = Path(__file__).resolve().parent
HOST = runpy.run_path(str(SCRIPTS / "cvc5-build-support/inspect_linux_host.py"))
FRAMES = runpy.run_path(str(SCRIPTS / "test-linux-channel.py"))
IMAGE = "sha256:" + "b" * 64
CREATE_ARGS = ("create", "--pull=never", "--name", "l5-fixture", "--label", "batch=" + FRAMES["B"]["run_id"],
               IMAGE, "/fixture")
BATCH = HOST["Batch"]("fixture-daemon", "l5-fixture", IMAGE, "batch", FRAMES["B"], CREATE_ARGS)
CID = "a" * 64
ACK = (CID + "\n").encode()
MISSING = f"Error response from daemon: No such container: {CID}\n".encode()


def inspected(status, **state):
    return {"Id": CID, "Name": "/" + BATCH.name, "Image": BATCH.image,
            "Config": {"Labels": {BATCH.label_key: BATCH.report_binding["run_id"]}},
            "State": dict({"Status": status, "Running": False, "Paused": False,
                           "Restarting": False, "Dead": False, "Pid": 0, "ExitCode": 0,
                           "OOMKilled": False, "Error": ""}, **state)}


def wire_json(item):
    return json.dumps(item).encode() + b"\n"


def call(op, ms, stdout=b"", **changes):
    target = BATCH.name if op in ("create", "lookup") else CID
    args = HOST["management_args"](op, target) if op != "create" else CREATE_ARGS
    return replace(HOST["Call"](op, BATCH.daemon, target, ms, ms + 10, 0, stdout, args=args), **changes)


def trace():
    return [call("create", 0, ACK), call("created", 20, wire_json(inspected("created"))),
            call("start", 40, FRAMES["wire"]()), call("wait", 80, b"0\n"),
            call("stopped", 100, wire_json(inspected("exited"))), call("remove", 120, ACK),
            call("inspect-removed", 140, b"\n", returncode=1, stderr=MISSING),
            call("list-removed", 160)]


def review(calls, elapsed_ms=1000):
    return HOST["review_lifecycle"](BATCH, calls, elapsed_ms=elapsed_ms)


class Lifecycle(unittest.TestCase):
    def test_separate_receipts(self):
        r = review(trace())
        self.assertEqual(r.issues, [])
        self.assertEqual((r.cid, r.wait_code, r.exit_code, r.remove_ack, r.view),
                         (CID, 0, 0, True, "not-listed"))
        self.assertTrue(r.report["collection_succeeded"])
        self.assertFalse(r.report["runtime_exit_confirmed"])
        self.assertEqual(r.report["qualification"], "not-established")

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
                           ("Config", {"Labels": {"batch": "other"}}), ("Name", "/replacement")):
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


if __name__ == "__main__":
    unittest.main()

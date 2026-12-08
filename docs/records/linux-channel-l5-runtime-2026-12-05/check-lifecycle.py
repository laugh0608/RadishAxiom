"""Replay the pinned Docker CLI against scripted replies on a private Unix socket."""
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
import errno
import json
import os
import runpy
import socketserver
import struct
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import unittest
from unittest.mock import patch
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from urllib.parse import parse_qs, urlsplit


DOCKER = "/usr/local/bin/docker"
CID = "a" * 64
NAME = "l5-receipt-fixture"
IMAGE = "example.invalid/l5-fixture:local"
CONTAINERS = "/v1.56/containers"
INFO_REQUEST = ("GET", "/v1.56/info")
NOT_FOUND = {"message": "No such container: " + CID}


class EngineReply(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self):
        try:
            self.send_reply()
        except (BrokenPipeError, ConnectionResetError) as exc:
            if not self.server.expect_disconnect:
                raise RuntimeError(f"unexpected disconnect on {self.command} {self.path}") from exc

    def send_reply(self):
        target = urlsplit(self.path)
        if self.command == "HEAD" and target.path == "/_ping":
            self.send_response(200)
            self.send_header("API-Version", "1.56")
            self.send_header("Ostype", "linux")
            self.end_headers()
            return

        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        self.server.requests.append((self.command, target.path, parse_qs(target.query), body))
        if not self.server.replies:
            self.send_error(500, "unexpected fixture request")
            return
        status, data = self.server.replies.pop(0)
        if status in ("attach", "attach-hold"):
            self.send_response_only(101, "UPGRADED")
            self.send_header("Connection", "Upgrade")
            self.send_header("Upgrade", "tcp")
            self.send_header("Content-Type", "application/vnd.docker.multiplexed-stream")
            self.end_headers()
            if not self.server.started.wait(4):
                return
            for stream, payload in data:
                self.wfile.write(struct.pack(">BxxxI", stream, len(payload)) + payload)
            if status == "attach-hold":
                self.server.release.wait(4)
            return
        if self.command == "POST" and target.path.endswith("/start"):
            self.server.started.set()
        if status == "hold":
            self.server.received.set()
            self.server.release.wait(5)
            return
        if status == "drop":
            return
        payload = json.dumps(data).encode() if data is not None else b""
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        if payload:
            self.wfile.write(payload)

    do_HEAD = do_POST = do_GET = do_DELETE = reply


class ReplayServer(socketserver.ThreadingUnixStreamServer):
    def handle_error(self, request, client_address):
        self.errors.append(traceback.format_exc())


def run_journal_worker(sock_fd, cut):
    """A separate test process using only the inherited private fixture socket."""
    import socket

    scripts = Path(__file__).resolve().parents[3] / "scripts"
    fixtures = runpy.run_path(str(scripts / "test-linux-host-lifecycle.py"))
    host, batch = fixtures["HOST"], fixtures["BATCH"]
    with socket.socket(fileno=sock_fd) as listener:
        client = host["ReplayCapture"](batch, listener)
        capture = client._capture

        def interrupted(step, target):
            if cut == "before-daemon-info" and step == "daemon-info":
                os._exit(23)
            call = capture(step, target)
            if cut == "after-" + step:
                os._exit(23)  # CLI has returned, writer has not yet recorded its reply.
            return call

        journal_type = host["JOURNAL"]["Journal"]
        append = journal_type.append

        def after_sync(journal, value, *streams):
            append(journal, value, *streams)
            if cut == "synced-create" and value["kind"] == "receipt" and value["call"]["step"] == "create":
                os._exit(23)

        with patch.object(client, "_capture", interrupted), patch.object(journal_type, "append", after_sync):
            try:
                client.run_batch()
            except FileExistsError:
                return 17
    return 0


class LifecycleReplay(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        version = subprocess.check_output([DOCKER, "--version"], text=True, timeout=5)
        if version.strip() != "Docker version 29.8.2, build 7fc2dff":
            raise ValueError("this record requires the reviewed Docker CLI 29.8.2 (7fc2dff)")

    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="ax-l5-", dir="/tmp")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        config = self.root / "config"
        config.mkdir()
        address = str(self.root / "engine.sock")
        self.server = ReplayServer(address, EngineReply)
        self.server.errors = []
        self.addCleanup(lambda: self.assertEqual(self.server.errors, []))
        self.server.expect_disconnect = False
        self.server.requests = []
        self.server.replies = []
        self.server.received = threading.Event()
        self.server.release = threading.Event()
        self.server.started = threading.Event()
        thread = threading.Thread(target=self.server.serve_forever, args=(0.02,))
        thread.start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(thread.join)
        self.addCleanup(self.server.shutdown)
        self.addCleanup(self.server.release.set)
        self.addCleanup(self.server.started.set)
        self.argv = [DOCKER, "--config", str(config), "--host", "unix://" + address, "container"]
        self.env = {"HOME": str(self.root), "PATH": "/usr/bin:/bin", "LC_ALL": "C",
                    "DOCKER_API_VERSION": "1.56", "DOCKER_CLI_HINTS": "false"}

    def run_cli(self, *args, text=True):
        return subprocess.run(self.argv + list(args), cwd=self.root, env=self.env,
                              capture_output=True, text=text, timeout=5)

    def check_requests(self, *expected):
        seen = [(method, path) for method, path, _, _ in self.server.requests]
        self.assertEqual(seen, list(expected))
        self.assertEqual(self.server.replies, [])
        for method, _, query, _ in self.server.requests:
            if method == "DELETE":
                for key in ("force", "v", "link"):
                    self.assertTrue(all(value in ("0", "false") for value in query.get(key, [])))

    def test_create_reply_lost(self):
        self.server.replies.extend([("drop", None), (200, {"Id": CID, "Name": "/" + NAME})])
        cidfile = self.root / "fixture.cid"
        result = self.run_cli("create", "--pull=never", "--name", NAME, "--cidfile",
                              str(cidfile), IMAGE, "/fixture")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
        self.assertFalse(cidfile.exists())
        lookup = self.run_cli("inspect", "--format", "{{.Id}}", NAME)
        self.assertEqual((lookup.returncode, lookup.stdout.strip()), (0, CID))
        self.check_requests(("POST", CONTAINERS + "/create"), ("GET", f"{CONTAINERS}/{NAME}/json"))
        _, _, query, body = self.server.requests[0]
        self.assertEqual(query.get("name"), [NAME])
        self.assertEqual(json.loads(body)["Image"], IMAGE)

    def check_wait(self, body, expected_stdout, success):
        self.server.replies.append((200, body))
        result = self.run_cli("wait", CID)
        self.assertEqual((result.returncode == 0, result.stdout.strip()), (success, expected_stdout))
        if success:
            self.assertEqual(result.stderr, "")
        self.check_requests(("POST", f"{CONTAINERS}/{CID}/wait"))

    def test_wait_exit_code_is_output(self):
        self.check_wait({"StatusCode": 137}, "137", True)

    def test_wait_omits_engine_error(self):
        self.check_wait({"StatusCode": 0, "Error": {"Message": "fixture state error"}}, "0", True)

    def test_wait_without_body(self):
        self.check_wait(None, "", False)

    def test_inspect_error_text_does_not_identify_http_status(self):
        self.server.replies.extend([(404, NOT_FOUND), (500, NOT_FOUND)])
        first, second = [self.run_cli("inspect", "--format", "{{.Id}}", CID) for _ in range(2)]
        self.assertNotEqual(first.returncode, 0)
        self.assertIn(NOT_FOUND["message"], first.stderr)
        self.assertEqual((first.returncode, first.stdout, first.stderr),
                         (second.returncode, second.stdout, second.stderr))
        self.check_requests(*[("GET", f"{CONTAINERS}/{CID}/json")] * 2)

    def check_listing(self, containers):
        self.server.replies.append((200, containers))
        listing = self.run_cli("ls", "--all", "--no-trunc", "--filter", "id=" + CID,
                               "--format", "{{.ID}}")
        self.assertEqual((listing.returncode, listing.stderr), (0, ""))
        self.assertEqual(listing.stdout.splitlines(), [row["Id"] for row in containers])
        query = self.server.requests[-1][2]
        self.assertEqual(query["all"], ["1"])
        self.assertEqual(json.loads(query["filters"][0]), {"id": {CID: True}})

    def removal(self, timeout, inspect_status):
        reply = {200: {"Id": CID}, 404: NOT_FOUND, 500: {"message": "fixture read error"}}
        self.server.replies.extend([("hold" if timeout else 204, None),
                                    (inspect_status, reply[inspect_status])])
        if timeout:
            with subprocess.Popen(self.argv + ["rm", CID], cwd=self.root, env=self.env,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE) as client:
                try:
                    self.assertTrue(self.server.received.wait(5))
                    with self.assertRaises(subprocess.TimeoutExpired):
                        client.communicate(timeout=0.15)
                finally:
                    client.kill()
                    client.communicate(timeout=5)
                    self.server.release.set()
        else:
            result = self.run_cli("rm", CID)
            self.assertEqual((result.returncode, result.stdout.strip()), (0, CID))
        lookup = self.run_cli("inspect", "--format", "{{.Id}}", CID)
        if inspect_status == 200:
            self.assertEqual((lookup.returncode, lookup.stdout.strip()), (0, CID))
        else:
            self.assertNotEqual(lookup.returncode, 0)
            self.assertIn(reply[inspect_status]["message"], lookup.stderr)
            self.assertEqual(lookup.stdout.strip(), "")
        expected = [("DELETE", f"{CONTAINERS}/{CID}"), ("GET", f"{CONTAINERS}/{CID}/json")]
        if inspect_status in (200, 404):
            self.check_listing([{"Id": CID}] if inspect_status == 200 else [])
            expected.append(("GET", CONTAINERS + "/json"))
        self.check_requests(*expected)

    def test_remove_timeout_then_present(self):
        self.removal(True, 200)

    def test_remove_timeout_then_absent(self):
        self.removal(True, 404)

    def test_remove_timeout_then_read_error(self):
        self.removal(True, 500)

    def test_remove_ack_then_absent(self):
        self.removal(False, 404)

    def test_inherited_hostname_prevents_config_acceptance(self):
        scripts = Path(__file__).resolve().parents[3] / "scripts"
        fixtures = runpy.run_path(str(scripts / "test-linux-host-lifecycle.py"))
        self.env["HOSTNAME"] = "l5-host-fixture"
        self.server.replies.append((201, {"Id": CID, "Warnings": []}))
        cli = self.run_cli(*fixtures["BATCH"].create_args)
        self.assertEqual(cli.returncode, 0)
        env = json.loads(self.server.requests[0][3])["Env"]
        self.assertIn("HOSTNAME=l5-host-fixture", env)
        item = fixtures["inspected"]("created")
        item["Config"]["Env"] = env
        calls = fixtures["trace"]()
        calls[1] = replace(calls[1], stdout=fixtures["wire_json"](item))
        result = fixtures["review"](calls)
        self.assertFalse(result.configuration_checked)
        self.assertEqual(result.issues[0], ("created", "created-config:Config.Env"))
        self.check_requests(("POST", CONTAINERS + "/create"))

    def capture_session(self, *, batch_age_ms=0):
        scripts = Path(__file__).resolve().parents[3] / "scripts"
        fixtures = runpy.run_path(str(scripts / "test-linux-host-lifecycle.py"))
        batch = fixtures["BATCH"]
        origin = time.monotonic_ns() - batch_age_ms * 1_000_000
        client = fixtures["HOST"]["ReplayCapture"](batch, self.server.socket, origin_ns=origin)
        self.addCleanup(lambda: self.assertTrue(client.reap()))
        return fixtures, client

    def batch_session(self, *, batch_age_ms=0):
        fixtures, client = self.capture_session(batch_age_ms=batch_age_ms)
        self.server.replies.append((200, {"ID": fixtures["BATCH"].daemon}))
        return fixtures, client

    def attach_replies(self, fixtures, frames, *, hold=False):
        self.server.started.clear()
        self.server.replies.extend([(200, fixtures["inspected"]("created")), ("attach-hold" if hold else "attach", frames),
                                    (200, {"StatusCode": 0}), (204, None)])

    def test_capture_exact_stream_limits_and_eof(self):
        fixtures, client = self.capture_session()
        stdout = b"A" * fixtures["HOST"]["WIRE_LIMIT"]
        stderr = b"B" * fixtures["HOST"]["STDERR_LIMIT"]
        self.attach_replies(fixtures, [(2, stderr[:40000]), (1, stdout), (2, stderr[40000:])])
        call = client.capture("start", CID)
        self.assertEqual((call.stdout, call.stderr), (stdout, stderr))
        self.assertEqual((call.problem, call.returncode, call.stdout_eof, call.stderr_eof), (None, 0, True, True))
        self.assertEqual(client.remaining_bytes, fixtures["HOST"]["BATCH_BYTES"] - len(stdout) - len(stderr))

    def test_capture_preserves_both_prefixes_on_overflow(self):
        self.server.expect_disconnect = True
        for stream, key, issue in ((1, "WIRE_LIMIT", "stdout-overflow"), (2, "STDERR_LIMIT", "stderr-overflow")):
            with self.subTest(stream=stream):
                fixtures, client = self.capture_session()
                limit = fixtures["HOST"][key]
                self.attach_replies(fixtures, [(3 - stream, b"other"), (stream, b"X" * limit + b"!")])
                call = client.capture("start", CID)
                self.assertEqual(call.problem, issue)
                self.assertEqual((call.stdout, call.stderr)[stream - 1], b"X" * limit)
                self.assertFalse((call.stdout_eof, call.stderr_eof)[stream - 1])
                # Only bytes actually read before the first fault are evidence.
                self.assertTrue(b"other".startswith((call.stderr, call.stdout)[stream - 1]))
                self.assertTrue(client.reap())

    def test_same_capture_budget_across_read_only_calls(self):
        fixtures, client = self.capture_session()
        payload = {"Id": CID, "Name": "x" * (fixtures["HOST"]["WIRE_LIMIT"] - 65536)}
        self.server.replies.extend([(200, payload)] * 5)
        for _ in range(4):
            call = client.capture("stopped", CID)
            self.assertIsNone(call.problem)
            self.assertTrue(call.stdout_eof)
        room = client.remaining_bytes
        self.assertGreater(room, 0)
        self.assertLess(room, len(call.stdout))
        self.server.expect_disconnect = True
        last = client.capture("stopped", CID)
        self.assertEqual(last.problem, "batch-byte-budget")
        self.assertEqual(last.stdout, call.stdout[:room])
        self.assertEqual(client.remaining_bytes, 0)
        self.assertTrue(client.reap())

    def test_capture_uses_remaining_batch_deadline(self):
        fixtures, client = self.capture_session(batch_age_ms=89_300)
        self.server.replies.append(("hold", None))
        call = client.capture("wait", CID)
        self.assertTrue(self.server.received.is_set())
        self.assertEqual(call.problem, "deadline")
        self.assertTrue(call.client_started)
        self.assertFalse(call.stdout_eof)
        self.assertLess(call.end_ms - call.begin_ms, 2000)
        self.server.release.set()
        self.assertTrue(client.reap())
        late = client.capture("wait", CID)
        self.assertFalse(late.client_started)
        self.assertEqual(late.problem, "deadline-before-spawn")
        self.check_requests(("POST", f"{CONTAINERS}/{CID}/wait"))

    def test_complete_report_prefix_without_eof_at_work_deadline(self):
        fixtures, client = self.capture_session(batch_age_ms=49_200)
        report = fixtures["report_stream"]()
        self.server.expect_disconnect = True
        self.attach_replies(fixtures, [(1, report)], hold=True)
        call = client.capture("start", CID)
        self.server.release.set()
        self.assertEqual((call.stdout, call.problem, call.stdout_eof), (report, "deadline", False))
        calls = fixtures["trace"]()[:2] + [call]
        result = fixtures["HOST"]["review_lifecycle"](fixtures["BATCH"], calls, elapsed_ms=client.elapsed_ms(), version=1)
        self.assertIsNone(result.report)
        self.assertIn(("start", "deadline"), result.issues)
        self.assertTrue(client.reap())

    def test_capture_expired_work_does_not_spawn(self):
        fixtures, client = self.capture_session(batch_age_ms=50_001)
        call = client.capture("create", fixtures["BATCH"].name)
        self.assertEqual((call.client_started, call.problem, call.returncode), (False, "deadline-before-spawn", None))
        result = fixtures["HOST"]["review_lifecycle"](fixtures["BATCH"], [call], elapsed_ms=client.elapsed_ms(), version=1)
        self.assertEqual(result.reviewed_steps, [])
        self.assertEqual(result.issues, [("create", "deadline-before-spawn")])
        self.check_requests()

    def assert_daemon_query_failed(self, fixtures, client, reason, stdout):
        calls, result = client.run_batch()
        self.server.release.set()
        self.assertEqual([c.step for c in calls], ["daemon-info"])
        self.assertEqual(calls[0].stdout, stdout)
        self.assertIsNone(calls[0].daemon)
        self.assertEqual((result.daemon_id, result.cid, result.candidate_cid), (None, None, None))
        self.assertEqual(result.issues, [("daemon-info", reason)])
        saved = fixtures["HOST"]["recover_batch"](self.root, fixtures["BATCH"])
        self.assertEqual((saved.calls, saved.pending, saved.end["issues"]), (calls, None, [["daemon-info", reason]]))
        self.check_requests(INFO_REQUEST)
        return calls[0]

    def test_missing_daemon_id_blocks_create(self):
        fixtures, client = self.capture_session()
        self.server.replies.append((200, {}))
        self.assert_daemon_query_failed(fixtures, client, "missing-daemon-id", b"\n")

    def test_ambiguous_daemon_id_blocks_create(self):
        fixtures, client = self.capture_session()
        daemon = fixtures["BATCH"].daemon
        multiple = f"{daemon}\n{daemon}"
        self.server.replies.append((200, {"ID": multiple}))
        self.assert_daemon_query_failed(fixtures, client, "invalid-or-ambiguous-daemon-id", (multiple + "\n").encode())

    def test_truncated_daemon_id_blocks_create(self):
        fixtures, client = self.capture_session()
        prefix = fixtures["BATCH"].daemon[:8]
        self.server.replies.append((200, {"ID": prefix}))
        self.assert_daemon_query_failed(fixtures, client, "invalid-or-ambiguous-daemon-id", (prefix + "\n").encode())

    def test_different_daemon_id_blocks_create(self):
        fixtures, client = self.capture_session()
        alternate = "01234567-89ab-4def-8012-3456789abcde"
        self.server.replies.append((200, {"ID": alternate}))
        self.assert_daemon_query_failed(fixtures, client, "daemon-id-mismatch", (alternate + "\n").encode())

    def test_daemon_info_error_blocks_create(self):
        fixtures, client = self.capture_session()
        self.server.replies.append((500, {"message": "fixture info unavailable"}))
        call = self.assert_daemon_query_failed(fixtures, client, "cli-error", b"\n")
        # This CLI renders the empty ID and exits zero even on the Engine error.
        self.assertEqual(call.returncode, 0)
        self.assertIn(b"fixture info unavailable", call.stderr)

    def test_daemon_info_timeout_blocks_create(self):
        fixtures, client = self.capture_session(batch_age_ms=49_200)
        self.server.replies.append(("hold", None))
        call = self.assert_daemon_query_failed(fixtures, client, "deadline", b"")
        self.assertTrue(self.server.received.is_set())
        self.assertFalse(call.stdout_eof)
        self.assertLess(call.end_ms - call.begin_ms, 2000)

    def test_lost_create_only_looks_up_candidate_even_with_two_callers(self):
        fixtures, client = self.batch_session()
        self.server.replies.extend([("hold", None), (200, fixtures["inspected"]("created"))])
        with ThreadPoolExecutor(max_workers=2) as pool:
            first = pool.submit(client.run_batch)
            self.assertTrue(self.server.received.wait(3))
            second = pool.submit(client.run_batch)
            self.server.release.set()
            calls, result = first.result(timeout=4)
            with self.assertRaisesRegex(ValueError, "replay-session-already-used"):
                second.result(timeout=4)
        self.assertEqual([call.step for call in calls], ["daemon-info", "create", "lookup"])
        self.assertEqual((result.cid, result.candidate_cid, result.remove_ack), (None, CID, None))
        self.assertEqual(result.issues, [("create", "cli-error")])
        with self.assertRaisesRegex(ValueError, "replay-session-already-used"):
            client.capture("create", fixtures["BATCH"].name)
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"),
                            ("GET", f"{CONTAINERS}/{fixtures['BATCH'].name}/json"))

    def test_config_drift_requires_fresh_stopped_read_before_remove(self):
        fixtures, client = self.batch_session()
        item = fixtures["inspected"]("created")
        item["HostConfig"]["Privileged"] = True
        self.server.replies.extend([(201, {"Id": CID}), (200, item), (200, item),
                                    (204, None), (404, NOT_FOUND), (200, [])])
        calls, result = client.run_batch()
        self.assertEqual([call.step for call in calls], ["daemon-info", "create", "created", "stopped", "remove",
                                                        "inspect-removed", "list-removed"])
        self.assertEqual(result.issues, [("created", "created-config:HostConfig.Privileged")])
        self.assertEqual((result.report, result.exit_code, result.remove_ack, result.view), (None, None, True, "not-listed"))
        path = f"{CONTAINERS}/{CID}"
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"), ("GET", path + "/json"), ("GET", path + "/json"),
                            ("DELETE", path), ("GET", path + "/json"), ("GET", CONTAINERS + "/json"))

    def test_missing_size_and_running_readback_block_start_and_remove(self):
        fixtures, client = self.batch_session()
        item = fixtures["inspected"]("created")
        del item["SizeRootFs"]
        running = fixtures["inspected"]("running", Running=True, Pid=123)
        self.server.replies.extend([(201, {"Id": CID}), (200, item), (200, running)])
        calls, result = client.run_batch()
        self.assertEqual([c.step for c in calls], ["daemon-info", "create", "created", "stopped"])
        self.assertTrue(result.configuration_checked)
        self.assertIsNone(result.size_baseline)
        self.assertIsNone(result.remove_ack)
        self.assertEqual(result.issues, [("created", "created-size:SizeRootFs"), ("stopped", "stop-unconfirmed")])
        read = ("GET", f"{CONTAINERS}/{CID}/json")
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"), read, read)

    def test_local_setup_failure_never_issues_create_or_lookup(self):
        _, client = self.capture_session()
        with patch.object(tempfile, "TemporaryDirectory", side_effect=OSError(errno.ENOSPC, "fixture")):
            calls, result = client.run_batch()
        self.assertEqual([c.step for c in calls], ["daemon-info"])
        self.assertFalse(calls[0].client_started)
        self.assertEqual(result.reviewed_steps, [])
        self.assertEqual(result.issues, [("daemon-info", f"client-home-os-error:{errno.ENOSPC}")])
        self.check_requests()

    def test_local_cleanup_error_keeps_completed_receipt_and_stops(self):
        fixtures, client = self.batch_session()
        self.server.replies.extend([(201, {"Id": CID}), (200, fixtures["inspected"]("created"))])
        cleanup = tempfile.TemporaryDirectory.cleanup

        def fail_after_readback(directory):
            cleanup(directory)
            if len(self.server.requests) == 3:
                raise OSError(errno.EIO, "fixture cleanup error")

        with patch.object(tempfile.TemporaryDirectory, "cleanup", fail_after_readback):
            calls, result = client.run_batch()
        self.assertEqual([c.step for c in calls], ["daemon-info", "create", "created"])
        self.assertTrue(calls[-1].stdout_eof)
        self.assertEqual(result.size_baseline, (4096, 16384))
        self.assertEqual((result.cid, result.view, result.issues),
                         (CID, "present", [("created", f"client-home-cleanup-os-error:{errno.EIO}")]))
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"), ("GET", f"{CONTAINERS}/{CID}/json"))

    def test_replacement_cid_stops_dispatch(self):
        fixtures, client = self.batch_session()
        item = fixtures["inspected"]("created")
        item["Id"] = "b" * 64
        self.server.replies.extend([(201, {"Id": CID}), (200, item)])
        calls, result = client.run_batch()
        self.assertEqual([c.step for c in calls], ["daemon-info", "create", "created"])
        self.assertEqual((result.cid, result.view, result.issues), (CID, "unknown", [("created", "inspect-identity")]))
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"), ("GET", f"{CONTAINERS}/{CID}/json"))

    def test_daemon_change_blocks_next_request(self):
        fixtures, client = self.batch_session()
        self.server.replies.extend([(201, {"Id": CID}), (200, fixtures["inspected"]("created"))])
        original_check = fixtures["HOST"]["PROFILE"]["check_created"]

        def drift_after_readback(item, batch):
            original_check(item, batch)
            client.daemon = "changed-fixture-daemon"

        with patch.dict(fixtures["HOST"]["PROFILE"], check_created=drift_after_readback):
            calls, result = client.run_batch()
        self.assertEqual(result.issues, [("start", "unbound-target")])
        self.assertFalse(calls[-1].client_started)
        self.assertEqual(result.reviewed_steps, ["daemon-info", "create", "created"])
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"), ("GET", f"{CONTAINERS}/{CID}/json"))

    def test_uncertain_start_and_lost_remove_each_sent_once(self):
        fixtures, client = self.batch_session(batch_age_ms=48_500)
        self.server.expect_disconnect = True
        self.server.replies.extend([(201, {"Id": CID}), (200, fixtures["inspected"]("created"))])
        self.attach_replies(fixtures, [(1, fixtures["report_stream"]())], hold=True)
        missing = fixtures["inspected"]("exited", ExitCode=137)
        del missing["SizeRw"]
        self.server.replies.extend([(204, None), (200, {"StatusCode": 137}),
                                    (200, fixtures["inspected"]("exited", ExitCode=137)), (200, missing),
                                    ("drop", None), (404, NOT_FOUND), (200, [])])
        calls, result = client.run_batch()
        self.server.release.set()
        self.assertEqual([c.step for c in calls], ["daemon-info", "create", "created", "start", "kill", "wait", "stopped",
                                                  "final-size", "remove", "inspect-removed", "list-removed"])
        self.assertEqual(result.issues, [("start", "deadline"), ("final-size", "final-size:SizeRw"), ("remove", "cli-error")])
        self.assertIsNone(result.size_rw_delta)
        self.assertEqual((result.report, result.kill_ack, result.exit_code, result.remove_ack, result.view),
                         (None, True, 137, None, "not-listed"))
        path = f"{CONTAINERS}/{CID}"
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"), ("GET", path + "/json"),
                            ("GET", path + "/json"), ("POST", path + "/attach"), ("POST", path + "/wait"),
                            ("POST", path + "/start"), ("POST", path + "/kill"), ("POST", path + "/wait"),
                            ("GET", path + "/json"), ("GET", path + "/json"), ("DELETE", path), ("GET", path + "/json"), ("GET", CONTAINERS + "/json"))

    def journal_worker(self, cut):
        fd = self.server.socket.fileno()
        child = subprocess.Popen([sys.executable, "-I", "-B", __file__, "--journal-worker", str(fd), cut],
                                 stdin=subprocess.DEVNULL, pass_fds=(fd,))
        def finish():
            if child.poll() is None:
                child.kill()
            child.wait(timeout=5)
        self.addCleanup(finish)
        return child

    def test_intent_synced_before_any_request(self):
        fixtures, _ = self.capture_session()
        self.assertEqual(self.journal_worker("before-daemon-info").wait(timeout=5), 23)
        saved = fixtures["HOST"]["recover_batch"](self.root, fixtures["BATCH"])
        self.assertTrue(saved.registered)
        self.assertEqual((saved.calls, saved.pending["step"], saved.end, saved.partial_tail),
                         ((), "daemon-info", None, False))
        self.assertEqual(self.journal_worker("run").wait(timeout=5), 17)
        self.check_requests()

    def test_exit_before_daemon_receipt_preserves_pending_intent(self):
        fixtures, _ = self.batch_session()
        self.assertEqual(self.journal_worker("after-daemon-info").wait(timeout=5), 23)
        saved = fixtures["HOST"]["recover_batch"](self.root, fixtures["BATCH"])
        self.assertEqual((saved.calls, saved.pending["step"], saved.end, saved.partial_tail),
                         ((), "daemon-info", None, False))
        self.assertEqual(self.journal_worker("run").wait(timeout=5), 17)
        self.check_requests(INFO_REQUEST)

    def test_incomplete_daemon_receipt_blocks_create(self):
        fixtures, client = self.batch_session()
        journal_type = fixtures["HOST"]["JOURNAL"]["Journal"]
        append = journal_type.append

        def short_receipt(journal, value, *streams):
            if value["kind"] == "receipt":
                journal.file.write(b"\x00\x00")
                raise OSError(errno.ENOSPC, "fixture")
            return append(journal, value, *streams)

        with patch.object(journal_type, "append", short_receipt):
            calls, result = client.run_batch()
        self.assertEqual([c.step for c in calls], ["daemon-info"])
        self.assertEqual(calls[0].stdout, (fixtures["BATCH"].daemon + "\n").encode())
        self.assertEqual(result.issues[0][0], "daemon-info")
        self.assertTrue(result.issues[0][1].startswith("journal-receipt:"))
        saved = fixtures["HOST"]["recover_batch"](self.root, fixtures["BATCH"])
        self.assertEqual((saved.calls, saved.pending["step"], saved.partial_tail), ((), "daemon-info", True))
        self.check_requests(INFO_REQUEST)

    def test_second_process_refused_during_create_and_after_writer_exit(self):
        fixtures, _ = self.batch_session()
        self.server.replies.append(("hold", None))
        writer = self.journal_worker("after-create")
        self.assertTrue(self.server.received.wait(4))
        read = fixtures["HOST"]["recover_batch"]
        batch = fixtures["BATCH"]
        during = read(self.root, batch)
        self.assertEqual(during.pending, fixtures["HOST"]["request_intent"](batch, "create", batch.name))
        self.assertEqual(self.journal_worker("run").wait(timeout=4), 17)
        self.server.release.set()
        self.assertEqual(writer.wait(timeout=4), 23)
        self.assertEqual(read(self.root, batch), during)
        self.assertEqual(self.journal_worker("run").wait(timeout=4), 17)
        self.assertEqual([c.step for c in during.calls], ["daemon-info"])
        self.assertIsNone(during.end)
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"))

    def test_exit_after_synced_create_receipt_before_next_intent(self):
        fixtures, _ = self.batch_session()
        self.server.replies.append((201, {"Id": CID}))
        self.assertEqual(self.journal_worker("synced-create").wait(timeout=5), 23)
        saved = fixtures["HOST"]["recover_batch"](self.root, fixtures["BATCH"])
        self.assertEqual([c.step for c in saved.calls], ["daemon-info", "create"])
        self.assertEqual(saved.calls[-1].stdout, (CID + "\n").encode())
        self.assertEqual((saved.pending, saved.end, saved.partial_tail), (None, None, False))
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"))

    def test_intent_sync_failure_sends_no_request(self):
        fixtures, client = self.capture_session()
        journal_type = fixtures["HOST"]["JOURNAL"]["Journal"]
        append = journal_type.append
        def fail_intent(journal, value, *streams):
            if value["kind"] == "intent":
                with patch.object(os, "fsync", side_effect=OSError(errno.EIO, "fixture")):
                    return append(journal, value, *streams)
            return append(journal, value, *streams)
        with patch.object(journal_type, "append", fail_intent):
            calls, result = client.run_batch()
        self.assertEqual(calls, ())
        self.assertTrue(result.issues[0][1].startswith("journal-intent:"))
        saved = fixtures["HOST"]["recover_batch"](self.root, fixtures["BATCH"])
        self.assertEqual((saved.pending["step"], saved.calls, saved.end), ("daemon-info", (), None))
        self.check_requests()

    def test_incomplete_create_receipt_stops_further_dispatch(self):
        fixtures, client = self.batch_session()
        self.server.replies.append((201, {"Id": CID}))
        journal_type = fixtures["HOST"]["JOURNAL"]["Journal"]
        append = journal_type.append
        def short_receipt(journal, value, *streams):
            if value["kind"] == "receipt" and value["call"]["step"] == "create":
                journal.file.write(b"\x00\x00")
                raise OSError(errno.ENOSPC, "fixture")
            return append(journal, value, *streams)
        with patch.object(journal_type, "append", short_receipt):
            calls, result = client.run_batch()
        self.assertEqual(calls[-1].stdout, (CID + "\n").encode())
        self.assertTrue(result.issues[0][1].startswith("journal-receipt:"))
        saved = fixtures["HOST"]["recover_batch"](self.root, fixtures["BATCH"])
        self.assertEqual((saved.calls, saved.pending["step"], saved.partial_tail), (calls[:1], "create", True))
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"))

    def test_interrupted_remove_retains_stopped_but_no_removal_receipt(self):
        fixtures, _ = self.batch_session()
        item = fixtures["inspected"]("created")
        item["HostConfig"]["Privileged"] = True
        self.server.replies.extend([(201, {"Id": CID}), (200, item), (200, item), (204, None)])
        self.assertEqual(self.journal_worker("after-remove").wait(timeout=5), 23)
        host = fixtures["HOST"]
        saved = host["recover_batch"](self.root, fixtures["BATCH"])
        self.assertEqual([c.step for c in saved.calls], ["daemon-info", "create", "created", "stopped"])
        self.assertEqual(saved.calls[1].stdout, (CID + "\n").encode())
        self.assertEqual(saved.pending, host["request_intent"](fixtures["BATCH"], "remove", CID))
        self.assertIsNone(saved.end)
        path = f"{CONTAINERS}/{CID}"
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"), ("GET", path + "/json"),
                            ("GET", path + "/json"), ("DELETE", path))

    def queue_stopped_run(self, fixtures, *, padding=0):
        created = fixtures["inspected"]("created")
        if padding:
            created["GraphDriver"] = {"Name": "overlayfs", "Data": {"fixture": "x" * padding}}
        self.server.replies.extend([(201, {"Id": CID, "Warnings": []}), (200, created)])
        self.attach_replies(fixtures, [(1, fixtures["report_stream"]())])
        self.server.replies.extend([(200, {"StatusCode": 0}), (200, fixtures["inspected"]("exited"))])

    def run_near_cleanup_reserve(self, *, ms_left):
        fixtures, client = self.batch_session()
        self.queue_stopped_run(fixtures)
        if ms_left > 0:
            self.server.replies.append(("hold", None))
        self.server.replies.extend([(204, None), (404, NOT_FOUND), (200, [])])
        # Model elapsed time up to the stopped receipt. Pipe waits and CLI calls
        # after that point use the real passage of time on the same batch clock.
        real_ns = time.monotonic_ns
        offset = 0
        capture = client._capture
        cutoff = fixtures["HOST"]["FINAL_SIZE_END_MS"]
        def advance_at_stop(step, target):
            nonlocal offset
            call = capture(step, target)
            if step == "stopped":
                offset = client._origin_ns + (cutoff - ms_left) * 1_000_000 - real_ns()
            return call

        with patch.object(time, "monotonic_ns", lambda: real_ns() + offset), patch.object(client, "_capture", advance_at_stop):
            calls, result = client.run_batch()
        self.server.release.set()
        saved = fixtures["HOST"]["recover_batch"](self.root, fixtures["BATCH"])
        self.assertEqual(saved.calls, calls)
        self.assertEqual(saved.end["issues"], [list(row) for row in result.issues])
        self.assertEqual((result.size_final, result.size_rw_delta, result.remove_ack, result.view),
                         (None, None, True, "not-listed"))
        self.assertLess(calls[-1].end_ms, fixtures["HOST"]["BATCH_MS"])
        self.assertEqual(self.server.replies, [])
        self.assertEqual([c.step for c in calls[-3:]], ["remove", "inspect-removed", "list-removed"])
        return calls, result

    def test_slow_terminal_sample_ends_before_cleanup_reserve(self):
        calls, result = self.run_near_cleanup_reserve(ms_left=750)
        sample = calls[-4]
        self.assertEqual((sample.step, sample.problem, sample.client_started), ("final-size", "deadline", True))
        self.assertEqual(self.server.requests[-4][:3], ("GET", f"{CONTAINERS}/{CID}/json", {"size": ["1"]}))
        self.assertEqual(result.issues, [("final-size", "deadline")])

    def test_late_stop_skips_terminal_request(self):
        calls, result = self.run_near_cleanup_reserve(ms_left=0)
        self.assertNotIn("final-size", [c.step for c in calls])
        self.assertEqual(sum(q.get("size") == ["1"] for _, _, q, _ in self.server.requests), 1)
        self.assertEqual(result.issues, [("final-size", "time-reserved-for-cleanup")])

    def test_log_space_reserved_for_cleanup(self):
        fixtures, client = self.batch_session()
        self.queue_stopped_run(fixtures, padding=1_950_000)
        self.server.replies.extend([(204, None), (404, NOT_FOUND), (200, [])])
        calls, result = client.run_batch()
        self.assertGreater(len(calls[2].stdout), 1_950_000)
        self.assertNotIn("final-size", [c.step for c in calls])
        self.assertEqual(result.issues, [("final-size", "bytes-reserved-for-cleanup")])
        self.assertEqual((result.size_final, result.remove_ack, result.view), (None, True, "not-listed"))
        self.assertEqual(self.server.replies, [])

    def test_terminal_growth_kept_in_replay_and_removal_proceeds(self):
        fixtures, client = self.batch_session()
        self.queue_stopped_run(fixtures)
        final = fixtures["inspected"]("exited") | {"SizeRw": 8192, "SizeRootFs": 20480}
        self.server.replies.extend([(200, final), (204, None), (404, NOT_FOUND), (200, [])])
        calls, result = client.run_batch()
        saved = fixtures["HOST"]["recover_batch"](self.root, fixtures["BATCH"])
        self.assertEqual(saved.calls, calls)
        replay = fixtures["HOST"]["review_lifecycle"](fixtures["BATCH"], saved.calls,
                                                      elapsed_ms=saved.end["elapsed_ms"], version=saved.version)
        self.assertEqual(result, replay)
        self.assertEqual((result.size_final, result.size_rw_delta, result.remove_ack), ((8192, 20480), 4096, True))
        self.assertEqual(result.issues, [("final-size", "writable-snapshot-grew")])
        self.assertEqual(self.server.replies, [])

    def test_failed_terminal_query_still_removes_stopped_cid(self):
        fixtures, client = self.batch_session()
        self.queue_stopped_run(fixtures)
        self.server.replies.extend([(500, {"message": "fixture measurement unavailable"}),
                                    (204, None), (404, NOT_FOUND), (200, [])])
        calls, result = client.run_batch()
        self.assertEqual([c.step for c in calls[-4:]], ["final-size", "remove", "inspect-removed", "list-removed"])
        self.assertEqual(result.issues, [("final-size", "cli-error")])
        self.assertEqual((result.size_rw_delta, result.remove_ack, result.view), (None, True, "not-listed"))
        self.assertEqual(self.server.replies, [])

    def test_running_terminal_read_suppresses_delete(self):
        fixtures, client = self.batch_session()
        self.queue_stopped_run(fixtures)
        self.server.replies.append((200, fixtures["inspected"]("running", Running=True, Pid=42)))
        calls, result = client.run_batch()
        self.assertEqual((calls[-1].step, result.size_final, result.remove_ack), ("final-size", None, None))
        self.assertEqual(result.issues, [("final-size", "stopped-state-changed")])
        self.assertFalse(any(method == "DELETE" for method, *_ in self.server.requests))
        self.assertEqual(self.server.replies, [])

    def test_orchestrated_cli_captures_feed_mac_review(self):
        fixtures, client = self.batch_session()
        self.assertEqual(fixtures["CID"], CID)
        self.queue_stopped_run(fixtures)
        self.server.replies.extend([(200, fixtures["inspected"]("exited")), (204, None), (404, NOT_FOUND), (200, [])])
        with patch.dict(os.environ, {"HOSTNAME": "l5-parent-fixture", "DOCKER_CONTEXT": "unused-fixture",
                                     "DOCKER_HOST": "unix:///invalid-l5-fixture"}):
            calls, result = client.run_batch()
        self.assertEqual(result, fixtures["HOST"]["review_lifecycle"](fixtures["BATCH"], calls, elapsed_ms=client.elapsed_ms()))
        self.assertEqual(result.issues, [])
        path = self.root / fixtures["HOST"]["JOURNAL"]["NAME"]
        before = path.read_bytes()
        saved = fixtures["HOST"]["recover_batch"](self.root, fixtures["BATCH"])
        self.assertEqual(saved.calls, calls)
        self.assertEqual((saved.pending, saved.partial_tail, saved.end["issues"], saved.version), (None, False, [], 2))
        self.assertEqual(path.read_bytes(), before)
        info, create_call = calls[:2]
        self.assertEqual((info.step, info.daemon, info.args), ("daemon-info", None, ("info", "--format", "{{.ID}}")))
        self.assertEqual(info.stdout, (fixtures["BATCH"].daemon + "\n").encode())
        self.assertEqual((create_call.step, create_call.daemon), ("create", fixtures["BATCH"].daemon))
        self.assertEqual(result.daemon_id, fixtures["BATCH"].daemon)
        self.assertEqual(calls[3].stdout, fixtures["report_stream"]())
        self.assertTrue(all(c.stdout_eof and c.stderr_eof and c.returncode == 0 for c in calls if c.step != "inspect-removed"))
        expected = fixtures["create_request"]()
        create, created_read = self.server.requests[1:3]
        self.assertEqual(create[2], expected["query"])
        actual = json.loads(create[3])
        # The pinned CLI rebuilds Env from a Go map. Keep duplicates observable.
        actual["Env"].sort()
        expected["body"]["Env"].sort()
        self.assertEqual(actual, expected["body"])
        self.assertEqual(created_read[2].get("size"), ["1"])
        self.assertEqual(result.size_baseline, (4096, 16384))
        self.assertEqual((result.size_final, result.size_rw_delta), ((4096, 16384), 0))
        self.assertEqual(self.server.requests[-4][2].get("size"), ["1"])
        self.assertNotIn("size", self.server.requests[-5][2])
        self.assertEqual((result.exit_code, result.remove_ack, result.view), (0, True, "not-listed"))
        path = f"{CONTAINERS}/{CID}"
        self.check_requests(INFO_REQUEST, ("POST", CONTAINERS + "/create"), ("GET", path + "/json"),
                            ("GET", path + "/json"), ("POST", path + "/attach"), ("POST", path + "/wait"),
                            ("POST", path + "/start"), ("POST", path + "/wait"), ("GET", path + "/json"),
                            ("GET", path + "/json"), ("DELETE", path), ("GET", path + "/json"), ("GET", CONTAINERS + "/json"))


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--journal-worker":
        sys.exit(run_journal_worker(int(sys.argv[2]), sys.argv[3]))
    unittest.main(verbosity=2)

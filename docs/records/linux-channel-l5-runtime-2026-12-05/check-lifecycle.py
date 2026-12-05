"""Replay the pinned Docker CLI against scripted replies on a private Unix socket."""
from dataclasses import replace
import json
import runpy
import socketserver
import subprocess
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from urllib.parse import parse_qs, urlsplit


DOCKER = "/usr/local/bin/docker"
CID = "a" * 64
NAME = "l5-receipt-fixture"
IMAGE = "example.invalid/l5-fixture:local"
CONTAINERS = "/v1.56/containers"
NOT_FOUND = {"message": "No such container: " + CID}


class EngineReply(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self):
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
        self.wfile.write(payload)

    do_HEAD = do_POST = do_GET = do_DELETE = reply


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
        self.server = socketserver.UnixStreamServer(address, EngineReply)
        self.server.requests = []
        self.server.replies = []
        self.server.received = threading.Event()
        self.server.release = threading.Event()
        thread = threading.Thread(target=self.server.serve_forever, args=(0.02,))
        thread.start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(thread.join)
        self.addCleanup(self.server.shutdown)
        self.addCleanup(self.server.release.set)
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

    def test_cli_captures_feed_mac_review(self):
        scripts = Path(__file__).resolve().parents[3] / "scripts"
        fixtures = runpy.run_path(str(scripts / "test-linux-host-lifecycle.py"))
        calls = fixtures["trace"]()
        self.assertEqual(fixtures["CID"], CID)
        self.server.replies.extend([
            (201, {"Id": CID, "Warnings": []}), (200, fixtures["inspected"]("created")),
            (200, {"StatusCode": 0}), (200, fixtures["inspected"]("exited")),
            (204, None), (404, NOT_FOUND), (200, []),
        ])
        for index, call in enumerate(calls):
            if call.step == "start":
                continue  # Retain the existing synthetic AXCHN001 stream.
            cli = self.run_cli(*call.args, text=False)
            calls[index] = replace(call, stdout=cli.stdout, stderr=cli.stderr,
                                   returncode=cli.returncode)
        result = fixtures["review"](calls)
        self.assertEqual(result.issues, [])
        expected = fixtures["create_request"]()
        create, created_read = self.server.requests[:2]
        self.assertEqual(create[2], expected["query"])
        actual = json.loads(create[3])
        # The pinned CLI rebuilds Env from a Go map. Keep duplicates observable.
        actual["Env"].sort()
        expected["body"]["Env"].sort()
        self.assertEqual(actual, expected["body"])
        self.assertEqual(created_read[2].get("size"), ["1"])
        self.assertEqual(result.size_baseline, (4096, 16384))
        self.assertEqual((result.exit_code, result.remove_ack, result.view), (0, True, "not-listed"))
        self.check_requests(("POST", CONTAINERS + "/create"), ("GET", f"{CONTAINERS}/{CID}/json"),
                            ("POST", f"{CONTAINERS}/{CID}/wait"), ("GET", f"{CONTAINERS}/{CID}/json"),
                            ("DELETE", f"{CONTAINERS}/{CID}"), ("GET", f"{CONTAINERS}/{CID}/json"),
                            ("GET", CONTAINERS + "/json"))


if __name__ == "__main__":
    unittest.main(verbosity=2)

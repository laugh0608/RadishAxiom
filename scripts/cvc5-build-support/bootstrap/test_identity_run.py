"""Exercise the fixed handoff and one-time reservation without invoking a boot entry."""

from pathlib import Path
import os
import platform
import stat
import subprocess
import tempfile
import unittest


HERE = Path(__file__).resolve().parent
LAUNCHER = Path("/private/var/db/radishaxiom/ax-b01-g0/boot/g0-first-boot")


@unittest.skipUnless(platform.system() == "Darwin" and platform.machine() == "arm64", "Darwin arm64 fixture")
class IdentityRunTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.scratch = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.scratch.cleanup)
        cls.fixture = Path(cls.scratch.name) / "identity-run-fixture"
        # Only the unprivileged fixture uses the selected SDK. build.py pins the boot inputs.
        subprocess.run(["/usr/bin/xcrun", "--sdk", "macosx", "clang", "-std=c17",
                        "-target", "arm64-apple-macos27.0", "-Wall", "-Wextra", "-Werror", "-O2",
                        HERE / "test_identity_run.c", "-Wl,-e,_fixture_main", "-o", cls.fixture], check=True)

    def invoke(self, *args):
        return subprocess.run([self.fixture, *args], capture_output=True, timeout=10)

    def test_entry_rejects_forwarded_arguments_and_ordinary_identity(self):
        for args, message in ((["--run"], b"no arguments"), ([], b"effective root")):
            with self.subTest(args=args):
                result = self.invoke("guard", *args)
                self.assertEqual(result.returncode, 2)
                self.assertIn(message, result.stderr)

    def test_exact_target_and_handoff_to_harmless_inspector(self):
        with subprocess.Popen([self.fixture, "handoff"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, env={**os.environ, "G0_TEST_INHERITED": "yes"}) as proc:
            out, err = proc.communicate(timeout=10)
            self.assertEqual(proc.returncode, 0, err)
            self.assertEqual(int(out), proc.pid)
        with tempfile.TemporaryFile() as file:
            result = subprocess.run([self.fixture, "handoff"], stdout=file, stderr=subprocess.PIPE, timeout=10)
        self.assertEqual(result.returncode, 2)
        self.assertIn(b"write-only pipes", result.stderr)

    @unittest.skipUnless(LAUNCHER.is_file(), "pinned G0 host artifact required")
    def test_deployed_digest_and_changed_inputs(self):
        self.assertEqual(self.invoke("digest", LAUNCHER).returncode, 0)
        raw = LAUNCHER.read_bytes()
        with tempfile.TemporaryDirectory() as scratch:
            path = Path(scratch) / "input"
            for data, message in ((raw[:-1], b"length"), (raw + b"x", b"length"),
                                  (bytes([raw[0] ^ 1]) + raw[1:], b"SHA-256")):
                with self.subTest(message=message, size=len(data)):
                    path.write_bytes(data)
                    result = self.invoke("digest", path)
                    self.assertEqual(result.returncode, 2)
                    self.assertIn(message, result.stderr)

    def test_only_one_concurrent_reservation_survives(self):
        with tempfile.TemporaryDirectory() as scratch:
            with subprocess.Popen([self.fixture, "claim", scratch], stderr=subprocess.PIPE) as first:
                second = self.invoke("claim", scratch)
                first.communicate(timeout=10)
                self.assertEqual(sorted([first.returncode, second.returncode]), [0, 2])
            marker = Path(scratch) / "attempt"
            self.assertEqual(stat.S_IMODE(marker.stat().st_mode), 0o400)
            self.assertEqual(self.invoke("claim", scratch).returncode, 2)

"""Exercise the storage worker's serial and stop loop using a simulated instance."""
from pathlib import Path
import subprocess
import tempfile
import unittest


class StorageVMTests(unittest.TestCase):
    def run_role(self, role, limit):
        source = Path(__file__).resolve().with_suffix(".m")
        with tempfile.TemporaryDirectory() as tmp:
            fixture = Path(tmp) / "storage-vm-fixture"
            # Compile the simulated instance with the selected SDK, independently of build_entry.py.
            subprocess.run(["/usr/bin/xcrun", "--sdk", "macosx", "clang", "-fobjc-arc", "-O2",
                            "-Wall", "-Wextra", "-Werror", "-Wno-unused-function", f'-DSTORAGE_ROLE="{role}"',
                            f"-DSTORAGE_RO={int(role in ('read', 'block-read'))}", f"-DSTORAGE_FRAME_BYTES={limit}",
                            f"-DSTORAGE_BLOCK_WRITE={int(role == 'block-write')}", "-framework", "Foundation",
                            "-framework", "Virtualization", source, "-o", fixture], check=True)
            for case, success, outcome in [
                ("success", True, "guest_stop=1 stopped=1 eof=1 forced=0"),
                ("wrong", False, "guest_stop=0 stopped=1 eof=1"),
                ("error", False, "outcome=virtualization"),
                ("cancel", False, "forced=1"),
                ("limit", True, f"frame_bytes={limit} outcome=instance-exited"),
                ("overflow", False, "outcome=frame-overflow"),
            ]:
                with self.subTest(case=case):
                    run = subprocess.run([fixture, case], capture_output=True, timeout=5)
                    self.assertEqual(run.returncode, 0 if success else 1, run.stderr)
                    self.assertIn(outcome.encode(), run.stderr)
                    self.assertEqual(run.stdout, {"cancel": b"", "limit": bytes(limit),
                                                  "overflow": bytes(limit)}.get(case, b"synthetic\n"))

    def test_prepare(self):
        self.run_role("prepare", 8192)

    def test_read(self):
        self.run_role("read", 8192)

    def test_block_write(self):
        self.run_role("block-write", 16384)

    def test_block_read(self):
        self.run_role("block-read", 16384)

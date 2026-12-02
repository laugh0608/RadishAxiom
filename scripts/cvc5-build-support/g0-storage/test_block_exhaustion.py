import errno
import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import check_block_exhaustion as review


def frame(value):
    return json.dumps(value, separators=(",", ":")).encode("utf-8") + b"\n"


class BlockExhaustionTest(unittest.TestCase):
    def setUp(self):
        self.expected = {
            "batch": "g0-block-example",
            "input_disk_sha256": "a" * 64,
            "worker_uid": 1000,
            "worker_gid": 1000,
        }
        self.receipt = {
            "format": "radishaxiom-private-g0-block-exhaustion-v1",
            "batch": self.expected["batch"],
            "boot_id": "11111111-1111-4111-8111-111111111111",
            "input_disk_sha256": self.expected["input_disk_sha256"],
            "worker": {
                "uid": 1000,
                "gid": 1000,
                "file_device": "252:1",
                "records_write_errno": errno.EACCES,
                "records_control_seen": True,
                "records_write_fd_absent": True,
                "block_device_write_denied": True,
                "remount_denied": True,
                "write_alias_absent": True,
            },
            "work": {
                "uuid": "a2b93e7a-8c40-5deb-9f88-bfc944091a04",
                "device": "252:1",
                "before": {"block_bytes": 4096, "available_blocks": 14728, "free_inodes": 4083},
                "at_failure": {"block_bytes": 4096, "available_blocks": 0, "free_inodes": 4083},
            },
            "records": {
                "uuid": "c9d9c92d-5fd1-5179-94f1-560c4f2e5c91",
                "device": "252:2",
                "before": {"block_bytes": 4096, "available_blocks": 42719, "free_inodes": 12147},
                "at_failure": {"block_bytes": 4096, "available_blocks": 42719, "free_inodes": 12147},
            },
            "first_failure": {
                "operation": "write",
                "errno": errno.ENOSPC,
                "return_value": -1,
                "offset": 60317696,
                "requested": 4096,
                "written": 0,
            },
        }
        sealed = {
            "device": 1,
            "inode": 2,
            "bytes": 268435456,
            "allocated_bytes": 268435456,
            "sha256": "b" * 64,
        }
        self.collector = {
            "batch": self.expected["batch"],
            "input_disk_sha256": self.expected["input_disk_sha256"],
            "write_boot_id": self.receipt["boot_id"],
            "read_boot_id": "22222222-2222-4222-8222-222222222222",
            "worker_exit": 2,
            "worker_reaped": True,
            "write_stopped": True,
            "read_stopped": True,
            "file_synced": True,
            "directory_synced": True,
            "read_only": True,
            "read_records_uuid": self.receipt["records"]["uuid"],
            "read_disk_sha256": sealed["sha256"],
            "sealed_before": sealed,
            "sealed_after": dict(sealed),
        }

    def check(self, published=None, readback=None):
        if published is None:
            published = frame(self.receipt)
        if readback is None:
            readback = published
        collector = dict(self.collector)
        collector.setdefault("receipt_sha256", hashlib.sha256(published).hexdigest())
        return review.check(frame(self.expected), frame(collector), published, readback)

    def test_write_and_fsync_enospc(self):
        self.assertEqual(self.check(), hashlib.sha256(frame(self.receipt)).hexdigest())
        self.receipt["first_failure"].update(operation="fsync", written=4096)
        self.assertEqual(self.check(), hashlib.sha256(frame(self.receipt)).hexdigest())

    def test_attribution_uses_first_failure_and_partition_counts(self):
        work = self.receipt["work"]["at_failure"]
        failure = self.receipt["first_failure"]
        for row, key, value, mistake in (
            (work, "available_blocks", 1, "did not exhaust"),
            (work, "free_inodes", 0, "block-only"),
            (work, "free_inodes", 4082, "block-only"),
            (work, "block_bytes", 1024, "block_bytes"),
            (failure, "errno", errno.EDQUOT, "first_failure.errno"),
            (failure, "offset", 1, "not block-aligned"),
            (failure, "written", 2048, "first_failure.written"),
        ):
            with self.subTest(key=key, value=value):
                previous = row[key]
                row[key] = value
                with self.assertRaisesRegex(ValueError, mistake):
                    self.check()
                row[key] = previous

    def test_records_write_controls_and_reserve(self):
        worker = self.receipt["worker"]
        for key, value, mistake in (
            ("records_write_errno", errno.ENOENT, "not denied by permission"),
            ("records_write_fd_absent", False, "records_write_fd_absent"),
            ("file_device", "252:2", "outside the work partition"),
        ):
            with self.subTest(key=key):
                previous = worker[key]
                worker[key] = value
                with self.assertRaisesRegex(ValueError, mistake):
                    self.check()
                worker[key] = previous
        records = self.receipt["records"]
        records["before"]["available_blocks"] = 32767
        with self.assertRaisesRegex(ValueError, "allocation changed"):
            self.check()
        records["at_failure"]["available_blocks"] = 32767
        with self.assertRaisesRegex(ValueError, "insufficient independent records reserve"):
            self.check()

    def test_collector_requires_independent_read_and_complete_shutdown(self):
        for key, value, mistake in (
            ("read_boot_id", self.receipt["boot_id"], "separate boot"),
            ("read_records_uuid", self.receipt["work"]["uuid"], "wrong partition"),
            ("read_disk_sha256", "d" * 64, "wrong disk"),
            ("worker_exit", 0, "worker_exit"),
            ("worker_reaped", False, "worker_reaped"),
            ("directory_synced", False, "directory_synced"),
            ("read_only", False, "read_only"),
        ):
            with self.subTest(key=key):
                previous = self.collector[key]
                self.collector[key] = value
                with self.assertRaisesRegex(ValueError, mistake):
                    self.check()
                self.collector[key] = previous
        self.collector["sealed_after"]["inode"] += 1
        with self.assertRaisesRegex(ValueError, "sealed disk changed"):
            self.check()

    def test_external_binding_is_required(self):
        self.expected["batch"] = "other-batch"
        with self.assertRaisesRegex(ValueError, "receipt: wrong batch"):
            self.check()
        self.expected["batch"] = self.receipt["batch"]
        self.collector["receipt_sha256"] = "c" * 64
        with self.assertRaisesRegex(ValueError, "different receipt digest"):
            self.check()

    def test_receipt_requires_exact_bounded_utf8_frame(self):
        published = frame(self.receipt)
        with self.assertRaisesRegex(ValueError, "receipt bytes differ"):
            self.check(published, b" " + published)
        with self.assertRaisesRegex(ValueError, "one LF-terminated frame"):
            self.check(published[:-1])
        with self.assertRaisesRegex(ValueError, "invalid byte length"):
            self.check(b" " * 8192 + published)
        with self.assertRaisesRegex(ValueError, "duplicate field: batch"):
            self.check(b'{"batch":"g0-block-example",' + published[1:])
        with self.assertRaises(ValueError):
            self.check(published.decode("utf-8").encode("utf-16-be"))

    def test_cli_reads_regular_files_and_rejects_symlinks(self):
        published = frame(self.receipt)
        digest = hashlib.sha256(published).hexdigest()
        self.collector["receipt_sha256"] = digest
        with tempfile.TemporaryDirectory() as temporary:
            paths = [Path(temporary) / name for name in ("expected", "collector", "published", "readback")]
            for path, payload in zip(paths, (frame(self.expected), frame(self.collector), published, published)):
                path.write_bytes(payload)
            command = [sys.executable, "-B", review.__file__, *paths]
            result = subprocess.run(command, capture_output=True, text=True, check=False)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn(digest, result.stdout)
            paths[-1].unlink()
            paths[-1].symlink_to(paths[-2])
            result = subprocess.run(command, capture_output=True, text=True, check=False)
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, "")
            self.assertIn("evidence rejected", result.stderr)


if __name__ == "__main__":
    unittest.main()

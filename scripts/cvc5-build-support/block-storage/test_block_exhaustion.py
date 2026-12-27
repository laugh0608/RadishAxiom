import base64
import errno
import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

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

    def readback_frame(self, raw):
        partitions = [
            {"label": "work", "uuid": self.receipt["work"]["uuid"], "mount_read_only": True,
             "statfs_available_blocks": 0, "statfs_free_inodes": 4083},
            {"label": "records", "uuid": self.receipt["records"]["uuid"], "mount_read_only": True,
             "statfs_available_blocks": 42718, "statfs_free_inodes": 12146},
        ]
        return {
            "format": "radishaxiom-private-g0-storage-v1",
            "role": "block-read",
            "boot_id": self.collector["read_boot_id"],
            "disk_id": "raxc-g0-sample-v1",
            "read_only": True,
            "disk_sha256": self.collector["read_disk_sha256"],
            "result": {
                "partitions": partitions,
                "receipt": {
                    "records_uuid": self.receipt["records"]["uuid"],
                    "sha256": hashlib.sha256(raw).hexdigest(),
                    "bytes_base64": base64.b64encode(raw).decode("ascii"),
                },
            },
        }

    def check(self, published=None, readback=None, *, readback_frame=False):
        if published is None:
            published = frame(self.receipt)
        if readback is None:
            readback = published
        collector = dict(self.collector)
        collector.setdefault("receipt_sha256", hashlib.sha256(published).hexdigest())
        return review.check(frame(self.expected), frame(collector), published, readback, readback_frame=readback_frame)

    def test_write_and_fsync_enospc(self):
        self.assertEqual(self.check(), hashlib.sha256(frame(self.receipt)).hexdigest())
        self.receipt["first_failure"].update(operation="fsync", written=4096)
        self.assertEqual(self.check(), hashlib.sha256(frame(self.receipt)).hexdigest())

    def segmented_fixture(self):
        # These expectations are independent of the bytes emitted by Go.
        for row in (self.expected, self.collector):
            row.update(batch="g0-block-segmented-01", worker_sha256="c" * 64)
        raw = (Path(__file__).parent / "testdata/segmented-v2.json").read_bytes()
        self.receipt = json.loads(raw)
        return raw

    def test_segmented_go_publication(self):
        raw = self.segmented_fixture()
        digest = hashlib.sha256(raw).hexdigest()
        self.assertEqual(self.check(raw), digest)
        self.assertEqual(self.check(raw, frame(self.readback_frame(raw)), readback_frame=True), digest)

    def test_segmented_all_tail_positions_require_exact_step_counts(self):
        self.segmented_fixture()
        failure = self.receipt["first_failure"]
        for tail, offset in enumerate(range(48 << 20, 64 << 20, 4096)):
            self.receipt["completed_steps"]["tail_4k"] = tail
            self.receipt["work"]["before"]["available_blocks"] = offset // 4096
            for operation, written in (("write", 0), ("fsync", 4096)):
                with self.subTest(tail=tail, operation=operation):
                    failure.update(operation=operation, written=written, offset=offset)
                    self.assertEqual(self.check(), hashlib.sha256(frame(self.receipt)).hexdigest())
                    failure["offset"] -= 4096
                    with self.assertRaisesRegex(ValueError, "offset differs from completed steps"):
                        self.check()

    def test_segmented_rejects_mixed_versions_and_worker_substitution(self):
        for extra in ({"worker_sha256": "c" * 64}, {"completed_steps": {"prefix_16k": 3072, "tail_4k": 2440}}):
            with mock.patch.dict(self.receipt, extra), self.assertRaisesRegex(ValueError, "unexpected fields"):
                self.check()
        v1 = frame(self.receipt)
        raw = self.segmented_fixture()
        with self.assertRaisesRegex(ValueError, "unexpected fields"):
            self.check(v1)
        for row, key, value, reason in (
            (self.receipt, "format", review.RECEIPT_FORMAT, "wrong private receipt format"),
            (self.receipt, "batch", "g0-block-01", "wrong batch"),
            (self.receipt, "worker_sha256", "d" * 64, "wrong worker digest"),
            (self.expected, "worker_sha256", "C" * 64, "expected worker SHA-256"),
            (self.collector, "worker_sha256", "d" * 64, "collector: wrong worker digest"),
            (self.collector, "worker_exit", 1, "worker_exit"),
            (self.receipt["work"]["at_failure"], "available_blocks", 1, "did not exhaust"),
            (self.receipt["first_failure"], "requested", 16384, "requested"),
        ):
            with self.subTest(key=key), mock.patch.dict(row, {key: value}), self.assertRaisesRegex(ValueError, reason):
                self.check()
        for row in (self.receipt, self.collector, self.expected):
            with mock.patch.dict(row), self.assertRaisesRegex(ValueError, "unexpected fields"):
                del row["worker_sha256"]
                self.check()
        with self.assertRaisesRegex(ValueError, "bytes differ"):
            self.check(raw, frame(self.readback_frame(v1)), readback_frame=True)

    def test_segmented_rejects_forged_progress_even_with_matching_readback(self):
        self.segmented_fixture()
        for steps in (
            None, {}, {"prefix_16k": 3072}, {"prefix_16k": 3071, "tail_4k": 2444},
            {"prefix_16k": 3072, "tail_4k": 2440, "extra": 0},
            *({"prefix_16k": 3072, "tail_4k": n} for n in (-1, 4096, 2441, True, 2440.0, "2440")),
        ):
            with self.subTest(steps=steps), self.assertRaisesRegex(ValueError, "completed_steps|completed steps"):
                self.receipt["completed_steps"] = steps
                raw = frame(self.receipt)
                self.check(raw, frame(self.readback_frame(raw)), readback_frame=True)

    def test_only_observation_exit_can_confirm_exhaustion(self):
        published = frame(self.receipt)
        serial = frame(self.readback_frame(published))
        for readback, framed in ((published, False), (serial, True)):
            for code in (-1, 1, 3, 125, 255, True, 2.0, "2"):
                with self.subTest(readback_frame=framed, worker_exit=code):
                    self.collector["worker_exit"] = code
                    with self.assertRaisesRegex(ValueError, r"collector\.worker_exit"):
                        self.check(published, readback, readback_frame=framed)

    def test_batches_without_block_readback_cannot_confirm_exhaustion(self):
        for batch in ("g0-block-timing-01", "storage-01", "storage-02"):
            for row in (self.expected, self.collector, self.receipt):
                row["batch"] = batch
            published = frame(self.receipt)
            serial = frame(self.readback_frame(published))
            for readback, framed in ((published, False), (serial, True)):
                with self.subTest(batch=batch, framed=framed), self.assertRaisesRegex(ValueError, "batch.*block readback"):
                    self.check(published, readback, readback_frame=framed)

    def test_records_reserve_before_and_after_publication(self):
        for segmented in (False, True):
            if segmented:
                self.segmented_fixture()
            for available in (32768, 32769, 32770):
                for stage in ("before", "at_failure"):
                    self.receipt["records"][stage]["available_blocks"] = available
                published = frame(self.receipt)
                envelope = self.readback_frame(published)
                envelope["result"]["partitions"][1]["statfs_available_blocks"] = 32768
                for readback, framed in ((published, False), (frame(envelope), True)):
                    with self.subTest(segmented=segmented, available=available, framed=framed):
                        if available < 32770:
                            with self.assertRaisesRegex(ValueError, "insufficient independent records reserve"):
                                self.check(published, readback, readback_frame=framed)
                        else:
                            self.assertEqual(self.check(published, readback, readback_frame=framed),
                                             hashlib.sha256(published).hexdigest())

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

    def test_readback_frame_rejects_wrong_boot_disk_or_bytes(self):
        published = frame(self.receipt)
        envelope = self.readback_frame(published)
        record = envelope["result"]["receipt"]
        records = envelope["result"]["partitions"][1]
        for row, key, value, reason in (
            (envelope, "boot_id", self.receipt["boot_id"], "wrong readback frame boot"),
            (envelope, "disk_sha256", "d" * 64, "wrong readback frame disk digest"),
            (envelope, "role", "read", "wrong block readback frame role"),
            (records, "mount_read_only", False, "wrong readback partition observation"),
            (records, "statfs_available_blocks", 32767, "readback records available blocks"),
            (record, "records_uuid", self.receipt["work"]["uuid"], "wrong readback capture partition"),
            (record, "sha256", "d" * 64, "capture digest differs"),
        ):
            with self.subTest(key=key):
                previous = row[key]
                row[key] = value
                with self.assertRaisesRegex(ValueError, reason):
                    self.check(published, frame(envelope), readback_frame=True)
                row[key] = previous
        with self.assertRaisesRegex(ValueError, "bytes differ"):
            self.check(published, frame(self.readback_frame(b" " + published)), readback_frame=True)
        with self.assertRaisesRegex(ValueError, "readback must be one"):
            self.check(published, frame(envelope) + frame(envelope), readback_frame=True)

    def test_cli_accepts_maximum_receipt_as_readback_frame(self):
        receipt = frame(self.receipt)
        published = b" " * (8192 - len(receipt)) + receipt
        readback = frame(self.readback_frame(published))
        self.assertGreater(len(readback), 8192)
        self.collector["receipt_sha256"] = hashlib.sha256(published).hexdigest()
        with tempfile.TemporaryDirectory() as temporary:
            paths = [Path(temporary) / name for name in ("expected", "collector", "published", "readback")]
            for path, payload in zip(paths, (frame(self.expected), frame(self.collector), published, readback)):
                path.write_bytes(payload)
            result = subprocess.run([sys.executable, "-B", review.__file__, "--readback-frame", *paths],
                                    capture_output=True, text=True, check=False)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn(self.collector["receipt_sha256"], result.stdout)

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

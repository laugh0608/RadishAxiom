import base64
import json
import unittest

from check_block_timing import read_timing_frame, timing_checkpoints


def checkpoint(steps, pwrite=0, sync=0, fstat=0, elapsed=0):
    return f"n={steps:06d} w={pwrite:08d} s={sync:08d} a={fstat:08d} e={elapsed:08d}\n".encode("ascii")


class TimingFrameTest(unittest.TestCase):
    def setUp(self):
        self.capture = checkpoint(0, elapsed=28) + checkpoint(1024, 40, 900, 6, 993)
        self.frame = {
            "format": "radishaxiom-private-g0-storage-v1",
            "role": "block-write",
            "disk_id": "raxc-g0-sample-v1",
            "boot_id": "a9bcd221-3dd9-4258-a3ee-48d739ed95b8",
            "read_only": False,
            "error": "worker did not exit with the observation status",
            "result": {"worker_reaped": True, "worker_exit": -1, "file_synced": False, "directory_synced": False,
                       "worker_stderr_base64": base64.b64encode(self.capture).decode("ascii")},
        }

    def decode(self):
        return read_timing_frame(json.dumps(self.frame).encode("ascii") + b"\n")

    def test_checkpoints_survive_an_abnormal_worker_exit(self):
        rows = self.decode()["checkpoints"]
        self.assertEqual(rows[-1], {"steps": 1024, "pwrite_us": 40, "fsync_us": 900, "fstat_us": 6, "elapsed_us": 993})
        largest = checkpoint(0) + b"".join(checkpoint(1024 * i, sync=i, elapsed=i) for i in range(1, 17))
        self.assertEqual(len(largest), 901)
        self.assertEqual(timing_checkpoints(largest)[-1]["steps"], 16384)

    def test_rejects_truncation_and_inconsistent_checkpoints(self):
        for raw in (
            b"", self.capture[:-1], self.capture + checkpoint(1024),
            checkpoint(0, pwrite=1, elapsed=1), checkpoint(0) + checkpoint(2048, elapsed=40),
            self.capture + checkpoint(2048, 39, 900, 6, 995),
            self.capture + checkpoint(2048, 900, 901, 6, 1000),
            checkpoint(0) + b"".join(checkpoint(1024 * i) for i in range(1, 18)),
        ):
            with self.subTest(raw=raw):
                with self.assertRaises(ValueError):
                    timing_checkpoints(raw)

    def test_rejects_non_diagnostic_guest_outcomes(self):
        for key, bad in (("role", "block-read"), ("error", ""), ("boot_id", "00000000-0000-0000-0000-000000000000")):
            with self.subTest(key=key):
                original = self.frame[key]
                self.frame[key] = bad
                with self.assertRaises(ValueError):
                    self.decode()
                self.frame[key] = original
        result = self.frame["result"]
        for key, value in (("published_base64", ""), ("records_after_publish", {}),
                           ("file_synced", True), ("directory_synced", True), ("file_synced", 0)):
            with self.subTest(key=key, value=value):
                self.frame["result"] = {**result, key: value}
                with self.assertRaisesRegex(ValueError, "unexpected timing worker result"):
                    self.decode()
        for key in ("file_synced", "directory_synced", "worker_exit"):
            with self.subTest(missing=key):
                self.frame["result"] = {name: value for name, value in result.items() if name != key}
                with self.assertRaises(ValueError):
                    self.decode()

    def test_reaped_exit_preserves_diagnostic_scope(self):
        for code in (-1, 0, 1, 2, 255):
            with self.subTest(code=code):
                self.frame["result"]["worker_exit"] = code
                self.assertEqual(self.decode()["scope"], "g0-block-timing-diagnostic")
        for code in (-2, 256, True, 2.0, "2"):
            with self.subTest(code=code), self.assertRaisesRegex(ValueError, "worker_exit"):
                self.frame["result"]["worker_exit"] = code
                self.decode()

    def test_interval_allows_truncated_operation_counters(self):
        # The 1,024-step checkpoint can hide 999 ns in each operation
        # counter. At 2,048 steps all three can land on exact microseconds.
        raw = self.capture + checkpoint(2048, 51, 911, 17, 1023)
        self.assertEqual(timing_checkpoints(raw)[-1]["elapsed_us"], 1023)
        with self.assertRaisesRegex(ValueError, "interval 1024.*2048"):
            timing_checkpoints(self.capture + checkpoint(2048, 51, 911, 17, 1022))

    def test_rejects_impossible_intervals_despite_consistent_totals(self):
        for raw, interval in (
            # Before the first write the three counters are exactly zero.
            (checkpoint(0, elapsed=28) + checkpoint(1024, 40, 900, 6, 973), "0.*1024"),
            # A stationary counter cannot supply another rounding allowance.
            (self.capture + checkpoint(2048, 40, 912, 6, 1003), "1024.*2048"),
            # Both adjacent intervals fit alone, but not their combined span.
            (self.capture + checkpoint(2048, 40, 911, 6, 1003)
             + checkpoint(3072, 40, 922, 6, 1013), "1024.*3072"),
        ):
            with self.subTest(interval=interval), self.assertRaisesRegex(ValueError, "interval " + interval):
                self.frame["result"]["worker_stderr_base64"] = base64.b64encode(raw).decode("ascii")
                self.decode()

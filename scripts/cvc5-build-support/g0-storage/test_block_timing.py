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
            "result": {"worker_reaped": True, "worker_exit": -1,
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
        self.frame["result"]["published_base64"] = ""
        with self.assertRaisesRegex(ValueError, "unexpected timing worker result"):
            self.decode()

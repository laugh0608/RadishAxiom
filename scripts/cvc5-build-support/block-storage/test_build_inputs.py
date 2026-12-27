import hashlib
import json
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import build_inputs
from host import build_entry


class BlockInputBuildTest(unittest.TestCase):
    def test_build_pins_the_worker_archived_only_with_the_writer(self):
        worker = b"synthetic worker executable"
        worker_sha = hashlib.sha256(worker).hexdigest()
        input_sha = "a" * 64
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            output = repo / ".tmp" / "new-block-bundle"
            output.parent.mkdir()
            base = {"sys": (stat.S_IFDIR | 0o755, b"", 0, 0)}
            modules = {"ext4.ko": build_inputs.regular(b"synthetic module")}
            with (
                mock.patch.object(build_inputs.first_boot, "REPO", repo),
                mock.patch.object(build_inputs, "storage_inputs", return_value=(b"kernel", b"", base, modules)),
                mock.patch.object(build_inputs, "build_guest", side_effect=(worker, b"writer", b"reader")) as compile_guest,
                mock.patch.object(build_inputs, "host_config") as host_config,
            ):
                build_inputs.build_block(output, "g0-test", input_sha)
            self.assertEqual(compile_guest.call_args_list, [
                mock.call(mock.ANY, mock.ANY, "g0blockworker"),
                mock.call(mock.ANY, mock.ANY, "g0blockwrite", (
                    ("blockWriteBatch", "g0-test"), ("blockWriteInputSHA", input_sha), ("blockWriteWorkerSHA", worker_sha),
                )),
                mock.call(mock.ANY, mock.ANY, "g0blockread"),
            ])
            host_config.assert_not_called()
            self.assertEqual({p.name for p in output.iterdir()}, {"Image", "build.json", "block-write.cpio.gz", "block-read.cpio.gz"})
            manifest = json.loads((output / "build.json").read_bytes())
            self.assertEqual(manifest["binding"], {"batch": "g0-test", "input_disk_sha256": input_sha, "worker_sha256": worker_sha})
            pins, roles, scope = build_entry.block_supervisor_pins(manifest)
            self.assertEqual(pins, {"blockBatch": "g0-test", "blockInputSHA": input_sha})
            self.assertEqual(roles, ("block-write", "block-read"))
            self.assertEqual(scope, "offline-unsigned-block-storage-entry")
            writer, reader = (manifest["roles"][role] for role in ("block-write", "block-read"))
            self.assertFalse(writer["read_only"])
            self.assertTrue(reader["read_only"])
            self.assertEqual(writer["members"]["block-worker"], {"mode": "0o100555", "bytes": len(worker), "sha256": worker_sha})
            self.assertNotIn("block-worker", reader["members"])
            self.assertIn("inspect", reader["members"])
            for role, info in manifest["roles"].items():
                self.assertEqual(info["archive"], build_inputs.first_boot.identity(output / (role + ".cpio.gz")))
                self.assertEqual(info["serial_frame_bytes"], 16384)

    def test_invalid_binding_is_rejected_before_creating_output(self):
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            output = repo / ".tmp" / "invalid-block-bundle"
            output.parent.mkdir()
            with mock.patch.object(build_inputs.first_boot, "REPO", repo):
                for batch, sha in (("wrong batch", "a" * 64), ("g0-test", "A" * 64), ("g0-test", "a" * 63)):
                    with self.subTest(batch=batch, sha=sha):
                        with self.assertRaisesRegex(ValueError, "invalid block batch or lowercase input disk SHA-256"):
                            build_inputs.build_block(output, batch, sha)
                        self.assertFalse(output.exists())

    def test_segmented_build_pins_worker_from_guest_through_supervisor(self):
        batch, disk = "g0-block-segmented-01", "a" * 64
        worker = b"synthetic segmented worker"
        digest = hashlib.sha256(worker).hexdigest()
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            guest = repo / ".tmp" / "guest"
            guest.parent.mkdir()
            with (
                mock.patch.object(build_inputs.first_boot, "REPO", repo),
                mock.patch.object(build_inputs, "storage_inputs", return_value=(b"kernel", b"", {}, {})),
                mock.patch.object(build_inputs, "build_guest", side_effect=(worker, b"writer", b"reader")) as build,
            ):
                for name, mode in ((batch, False), ("g0-block-01", True), (build_inputs.BLOCK_TIMING_BATCH, True)):
                    with self.assertRaisesRegex(ValueError, "reserved batch"):
                        build_inputs.build_block(guest, name, disk, segmented_v2=mode)
                    self.assertFalse(guest.exists())
                build_inputs.build_block(guest, batch, disk, segmented_v2=True)
                self.assertEqual(build.call_args_list, [
                    mock.call(mock.ANY, mock.ANY, "g0blockworker", (("blockWorkerBatch", batch),)),
                    mock.call(mock.ANY, mock.ANY, "g0blockwrite", (
                        ("blockWriteBatch", batch), ("blockWriteInputSHA", disk), ("blockWriteWorkerSHA", digest),
                    )),
                    mock.call(mock.ANY, mock.ANY, "g0blockread"),
                ])
            manifest = json.loads((guest / "build.json").read_bytes())
        self.assertEqual(manifest["scope"], build_inputs.BLOCK_SEGMENTED_SCOPE)
        self.assertEqual(manifest["binding"]["worker_sha256"], digest)
        self.assertNotIn("block-worker", manifest["roles"]["block-read"]["members"])
        pins, roles, scope = build_entry.block_supervisor_pins(manifest)
        self.assertEqual(roles, ("block-write", "block-read"))
        self.assertEqual(scope, "offline-unsigned-block-storage-v2-entry")
        self.assertEqual(pins, {"blockBatch": batch, "blockInputSHA": disk, "blockWorkerSHA": digest})
        for row, field, replacement in (
            (manifest, "scope", build_inputs.BLOCK_GUEST_SCOPE),
            (manifest["binding"], "worker_sha256", "c" * 64),
            (manifest["roles"]["block-write"]["members"]["block-worker"], "sha256", "d" * 64),
            (manifest["roles"]["block-read"], "members", {"block-worker": {}}),
        ):
            with self.subTest(field=field), mock.patch.dict(row, {field: replacement}):
                with self.assertRaisesRegex(ValueError, "binding"):
                    build_entry.block_supervisor_pins(manifest)

    def test_timing_batch_builds_only_a_diagnostic_writer(self):
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            output = repo / ".tmp" / "timing-bundle"
            output.parent.mkdir()
            batch, digest = build_inputs.BLOCK_TIMING_BATCH, "b" * 64
            with (
                mock.patch.object(build_inputs.first_boot, "REPO", repo),
                mock.patch.object(build_inputs, "storage_inputs", return_value=(b"kernel", b"", {}, {})),
                mock.patch.object(build_inputs, "build_guest", side_effect=(b"timed worker", b"writer")) as compile_guest,
            ):
                with self.assertRaisesRegex(ValueError, "reserved batch"):
                    build_inputs.build_block(output, batch, digest)
                with self.assertRaisesRegex(ValueError, "reserved batch"):
                    build_inputs.build_block(output, "g0-test", digest, timing_review=True)
                self.assertFalse(output.exists())
                build_inputs.build_block(output, batch, digest, timing_review=True)
            self.assertEqual([call.args[2] for call in compile_guest.call_args_list],
                             ["g0blockworker,g0blocktiming", "g0blockwrite"])
            manifest = json.loads((output / "build.json").read_bytes())
            self.assertEqual(manifest["scope"], build_inputs.BLOCK_TIMING_SCOPE)
            self.assertEqual(manifest["binding"]["batch"], batch)
            self.assertEqual(set(manifest["roles"]), {"block-write"})
            pins, roles, scope = build_entry.block_supervisor_pins(manifest)
            self.assertEqual(pins, {"blockBatch": batch, "blockInputSHA": digest})
            self.assertEqual(roles, ("block-write",))
            self.assertEqual(scope, "offline-unsigned-block-timing-entry")
            self.assertEqual({p.name for p in output.iterdir()}, {"Image", "build.json", "block-write.cpio.gz"})

    def test_block_arguments_cannot_select_the_legacy_builder_individually(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "incomplete-binding"
            for flag, value in (("--block-batch", "g0-test"), ("--input-disk-sha256", "a" * 64)):
                with self.subTest(flag=flag):
                    run = subprocess.run([sys.executable, "-B", build_inputs.__file__, output, flag, value],
                                         capture_output=True, text=True, check=False)
                    self.assertEqual(run.returncode, 2)
                    self.assertIn("must be provided together", run.stderr)
                    self.assertFalse(output.exists())
            for flags in (["--block-segmented-v2"], ["--block-timing-review", "--block-segmented-v2"]):
                result = subprocess.run([sys.executable, "-B", build_inputs.__file__, output, *flags],
                                        capture_output=True, text=True, check=False)
                self.assertEqual(result.returncode, 2)
                self.assertIn("--block-segmented-v2", result.stderr)
                self.assertFalse(output.exists())


if __name__ == "__main__":
    unittest.main()

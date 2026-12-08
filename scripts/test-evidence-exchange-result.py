#!/usr/bin/env python3
"""Check the offline companion read-back command with existing simulation inputs."""

import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_exchange_review as review


class EvidenceExchangeResult(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.bundle = review.DEST / "fixtures/input-only"
        bundle = cls.bundle
        cls.request = (bundle / "request.jcs").read_bytes()
        cls.evidence_pin = review.strict(cls.request)["evidence"]
        blob_root = bundle / "blobs/sha256"
        cls.evidence = (blob_root / cls.evidence_pin.removeprefix("sha256:")).read_bytes()
        cls.artifacts = [f"sha256:{path.name}" for path in sorted(blob_root.iterdir())
                         if f"sha256:{path.name}" != cls.evidence_pin]

    def launch(self, *arguments):
        script = Path(__file__).with_name("check-evidence-exchange-result.py")
        command = [sys.executable, "-I", "-B", str(script), *map(str, arguments)]
        return subprocess.run(command, capture_output=True, text=True, check=False, timeout=5)

    def run_check(self, result, evidence):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            request_path, result_path = root / "request.jcs", root / "result.jcs"
            request_path.write_bytes(self.request)
            result_path.write_bytes(result)
            arguments = ["--request", request_path, "--result", result_path]
            if evidence is not None:
                evidence_path = root / "evidence.jcs"
                evidence_path.write_bytes(evidence)
                arguments.extend(["--evidence", evidence_path])
            return self.launch(*arguments)

    def fixture(self, name):
        return (review.DEST / "fixtures/protocol-results" / f"{name}.jcs").read_bytes()

    def test_reads_existing_exact_bindings(self):
        accepted = self.fixture("accepted")
        incomplete = self.fixture("incomplete-missing-evidence")
        for result, evidence, outcome in ((accepted, self.evidence, "accepted"),
                                          (incomplete, None, "incomplete"),
                                          (self.fixture("rejected-missing-evidence"), None, "rejected")):
            with self.subTest(outcome=outcome):
                run = self.run_check(result, evidence)
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertTrue(run.stdout.strip().endswith(f": {outcome}"))
        for result, evidence in ((accepted, self.request), (accepted, None), (incomplete, self.evidence)):
            run = self.run_check(result, evidence)
            self.assertEqual(run.returncode, 1)
            self.assertIn("evidence-binding-mismatch", run.stderr)

    def test_missing_inventory_and_diagnostics_agree(self):
        first, second = self.artifacts[:2]
        for kind in ("incomplete", "rejected"):
            for listed, diagnosed, outcome, error in (
                ([first, second], [first, second], "incomplete", None),
                ([first, second], [first], "incomplete", "result-reference-mismatch"),
                ([first], [first, second], "incomplete", "result-reference-mismatch"),
                ([], [], "incomplete", "result-reference-mismatch"),
                ([first], [first], "passed", "result-aggregation"),
            ):
                with self.subTest(kind=kind, listed=listed, diagnosed=diagnosed, outcome=outcome):
                    result = review.strict(self.fixture(kind))
                    result["missing_artifacts"] = listed
                    definition = {"kind": "identity", "codes": ["artifact-missing"], "outcome": outcome,
                                  "refs": [{"kind": "artifact", "ref": content} for content in diagnosed]}
                    check_id = review.identity("check", definition)
                    result["checks"].append({"id": check_id, "definition": definition})
                    result["checks"].sort(key=lambda c: c["id"])
                    if kind == outcome == "incomplete":
                        result["result"]["refs"].append(check_id)
                        result["result"]["refs"].sort()
                    run = self.run_check(review.encode(result), self.evidence)
                    if error is None:
                        self.assertEqual(run.returncode, 0, run.stderr)
                        self.assertTrue(run.stdout.strip().endswith(f": {kind}"))
                    else:
                        self.assertEqual(run.returncode, 1)
                        self.assertIn(error, run.stderr)

    def test_pinned_bundle_matches_measured_missing_inventory(self):
        pin = json.loads((review.DEST / "input-only-authority.json").read_bytes())["request_raw"]
        with TemporaryDirectory() as directory:
            bundle = Path(directory).resolve() / "bundle"
            shutil.copytree(self.bundle, bundle)
            result = Path(directory) / "result.jcs"
            result.write_bytes(self.fixture("accepted"))
            args = ("--bundle-root", bundle, "--result", result)
            run = self.launch(*args, "--request-pin", pin)
            self.assertEqual(run.returncode, 0, run.stderr)
            for pin_args, error in (
                (("--request-pin", review.digest(b"other request")), "request-authority-mismatch"),
                (("--request-pin", pin, "--batch-pin", pin), "source-binding-mismatch"),
            ):
                run = self.launch(*args, *pin_args)
                self.assertEqual(run.returncode, 1)
                self.assertIn(error, run.stderr)

            blobs = bundle / "blobs/sha256"
            path = blobs / self.artifacts[0].removeprefix("sha256:")
            path.unlink()
            run = self.launch(*args, "--request-pin", pin)
            self.assertEqual(run.returncode, 1)
            self.assertIn("reported-missing-mismatch", run.stderr)

            path = blobs / self.evidence_pin.removeprefix("sha256:")
            path.unlink()
            result.write_bytes(self.fixture("incomplete-missing-evidence"))
            run = self.launch(*args, "--request-pin", pin)
            self.assertEqual(run.returncode, 1)
            self.assertIn("reported-missing-mismatch", run.stderr)

            missing_artifact = self.artifacts[0].removeprefix("sha256:")
            shutil.copyfile(self.bundle / "blobs/sha256" / missing_artifact, blobs / missing_artifact)
            run = self.launch(*args, "--request-pin", pin)
            self.assertEqual(run.returncode, 0, run.stderr)
            self.assertTrue(run.stdout.strip().endswith(": incomplete"))

            blob = blobs / missing_artifact
            data = blob.read_bytes()
            blob.write_bytes(bytes([data[0] ^ 1]) + data[1:])
            run = self.launch(*args, "--request-pin", pin)
            self.assertEqual(run.returncode, 1)
            self.assertIn("digest-mismatch", run.stderr)


if __name__ == "__main__":
    unittest.main()

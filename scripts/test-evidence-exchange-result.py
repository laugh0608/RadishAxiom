#!/usr/bin/env python3
"""Check the offline companion read-back command with existing simulation inputs."""

import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_exchange_review as review


def assert_binding(*arguments, outcome=None, error=None):
    script = Path(__file__).with_name("check-evidence-exchange-result.py")
    command = [sys.executable, "-I", "-B", str(script), *map(str, arguments)]
    run = subprocess.run(command, capture_output=True, text=True, check=False, timeout=5)
    if error is None:
        expected = f"Evidence simulation result binding checked: {outcome}"
        matches = run.returncode == 0 and not run.stderr and run.stdout.strip() == expected
    else:
        expected = f"Evidence result check failed: {error}"
        matches = run.returncode == 1 and not run.stdout and run.stderr.strip() == expected
    if not matches:
        raise AssertionError(f"{arguments}: expected {expected!r}, got {run!r}")


def check_backend_packet(packet):
    """Exercise the CLI on the Rust attestation packet, using only external pins."""
    pins = json.loads((review.DEST / "handoff-fingerprints.json").read_bytes())
    expected = pins["attestation"]
    other = pins["timeout-then-attestation"]
    review.require(packet["name"] == "attestation" and review.check_packet(packet, native_backend=True) == expected,
                   "handoff-fingerprint-mismatch")
    generator = runpy.run_path(str(Path(__file__).with_name("generate-evidence-exchange-review.py")))
    scratch = review.ROOT / ".tmp"
    scratch.mkdir(exist_ok=True)
    with TemporaryDirectory(dir=scratch, prefix="exchange-result-") as directory:
        root = Path(directory).resolve()
        review.export_packet(packet, root, expected, native_backend=True)
        bundle = root / "attestation/bundle"
        request = review.strict((bundle / "request.jcs").read_bytes())
        result_path = root / "result.jcs"
        args = ("--bundle-root", bundle, "--result", result_path)
        pinned = (*args, "--request-pin", expected["request_raw"])
        batch = ("--batch-pin", expected["batch_raw"])
        wrong_batch = ("--batch-pin", other["batch_raw"])

        # Bind the synthetic protocol vector to all trust entries of this packet.
        document = packet["document"]
        result = generator["protocol_result"](request, document, "accepted-with-trust")
        result["remaining_trust"] = [row["id"] for row in document["trust"]]
        trusted = next(row for row in result["checks"] if row["definition"]["outcome"] == "trusted")
        trusted["definition"]["refs"] = [{"kind": "trust", "ref": pin} for pin in result["remaining_trust"]]
        trusted["id"] = review.identity("check", trusted["definition"])
        result["checks"].sort(key=lambda row: row["id"])
        result["result"]["refs"] = [trusted["id"]]
        result_path.write_bytes(review.encode(result))
        assert_binding(*pinned, *batch, outcome="accepted-with-trust")
        assert_binding(*pinned, error="source-binding-mismatch")
        assert_binding(*pinned, *wrong_batch, error="source-binding-mismatch")
        result_path.write_bytes(review.encode({**result, "scope": "qualified"}))
        assert_binding(*pinned, *batch, error="unsupported-scope")

        blobs = bundle / "blobs/sha256"
        (blobs / expected["evidence_raw"].removeprefix("sha256:")).unlink()
        missing = generator["missing_evidence_result"](request, document)
        result_path.write_bytes(review.encode(missing))
        assert_binding(*pinned, *batch, outcome="incomplete")

        # A consistent missing report cannot hide a second, corrupt artifact.
        source = blobs / expected["batch_raw"].removeprefix("sha256:")
        raw = source.read_bytes()
        source.write_bytes(bytes([raw[0] ^ 1]) + raw[1:])
        assert_binding(*args, "--request-pin", other["request_raw"], *wrong_batch, error="request-authority-mismatch")
        assert_binding(*pinned, *wrong_batch, error="source-binding-mismatch")
        assert_binding(*pinned, *batch, error="digest-mismatch")
        source.unlink()
        assert_binding(*pinned, *batch, error="reported-missing-mismatch")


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

    def assert_receipt(self, result, evidence, *, outcome=None, error=None):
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
            assert_binding(*arguments, outcome=outcome, error=error)

    def fixture(self, name):
        return (review.DEST / "fixtures/protocol-results" / f"{name}.jcs").read_bytes()

    def test_result_cannot_upgrade_simulation_scope(self):
        for name, evidence in (("accepted", self.evidence), ("incomplete-missing-evidence", None),
                               ("rejected-missing-evidence", None)):
            with self.subTest(name=name):
                result = review.strict(self.fixture(name))
                result["scope"] = "qualified"
                self.assert_receipt(review.encode(result), evidence, error="unsupported-scope")

    def test_reads_existing_exact_bindings(self):
        accepted = self.fixture("accepted")
        incomplete = self.fixture("incomplete-missing-evidence")
        for result, evidence, outcome in ((accepted, self.evidence, "accepted"),
                                          (incomplete, None, "incomplete"),
                                          (self.fixture("rejected-missing-evidence"), None, "rejected")):
            with self.subTest(outcome=outcome):
                self.assert_receipt(result, evidence, outcome=outcome)
        for result, evidence in ((accepted, self.request), (accepted, None), (incomplete, self.evidence)):
            self.assert_receipt(result, evidence, error="evidence-binding-mismatch")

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
                    self.assert_receipt(review.encode(result), self.evidence, outcome=kind, error=error)

    def test_pinned_bundle_matches_measured_missing_inventory(self):
        pin = json.loads((review.DEST / "input-only-authority.json").read_bytes())["request_raw"]
        with TemporaryDirectory() as directory:
            bundle = Path(directory).resolve() / "bundle"
            shutil.copytree(self.bundle, bundle)
            result = Path(directory) / "result.jcs"
            result.write_bytes(self.fixture("accepted"))
            args = ("--bundle-root", bundle, "--result", result)
            pinned = (*args, "--request-pin", pin)
            assert_binding(*pinned, outcome="accepted")
            assert_binding(*args, "--request-pin", review.digest(b"other request"), error="request-authority-mismatch")
            assert_binding(*pinned, "--batch-pin", pin, error="source-binding-mismatch")

            blobs = bundle / "blobs/sha256"
            path = blobs / self.artifacts[0].removeprefix("sha256:")
            path.unlink()
            assert_binding(*pinned, error="reported-missing-mismatch")

            path = blobs / self.evidence_pin.removeprefix("sha256:")
            path.unlink()
            result.write_bytes(self.fixture("incomplete-missing-evidence"))
            assert_binding(*pinned, error="reported-missing-mismatch")

            missing_artifact = self.artifacts[0].removeprefix("sha256:")
            shutil.copyfile(self.bundle / "blobs/sha256" / missing_artifact, blobs / missing_artifact)
            assert_binding(*pinned, outcome="incomplete")

            blob = blobs / missing_artifact
            data = blob.read_bytes()
            blob.write_bytes(bytes([data[0] ^ 1]) + data[1:])
            assert_binding(*pinned, error="digest-mismatch")


if __name__ == "__main__":
    if sys.argv[1:] == ["--backend-packet"]:
        check_backend_packet(json.load(sys.stdin))
    else:
        unittest.main()

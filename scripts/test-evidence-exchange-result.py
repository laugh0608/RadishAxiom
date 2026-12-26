#!/usr/bin/env python3
"""Check the offline companion read-back command with existing simulation inputs."""

from contextlib import nullcontext
import copy
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_exchange_review as review


def assert_binding(*arguments, outcome=None, error=None, contains=()):
    script = Path(__file__).with_name("check-evidence-exchange-result.py")
    command = [sys.executable, "-I", "-B", str(script), *map(str, arguments)]
    run = subprocess.run(command, capture_output=True, text=True, check=False, timeout=5)
    if error is None:
        expected = f"Evidence simulation result binding checked: {outcome}"
        if contains:
            matches = (run.returncode == 0 and not run.stderr and run.stdout.strip().endswith(expected)
                       and all(phrase in run.stdout for phrase in contains))
        else:
            matches = run.returncode == 0 and not run.stderr and run.stdout.strip() == expected
    else:
        expected = f"Evidence result check failed: {error}"
        matches = run.returncode == 1 and not run.stdout and run.stderr.strip() == expected
    if not matches:
        raise AssertionError(f"{arguments}: expected {expected!r}, got {run!r}")


def attestation_checks(document, evidence_pin):
    """Synthetic checks for the pinned AX-B01 packet, not a Checker invocation."""
    runs = {row["id"]: row["definition"] for row in document["executions"]}
    core = [row for row in document["obligations"] if row["definition"]["kind"] != "trust-boundary"]
    reconstruction = [{"kind": "obligation", "ref": row["id"]} for row in core]
    reconstruction += [{"kind": "artifact", "ref": item["content_digest"]} for item in document["artifacts"]
                       if item["format"] in {"axiom-ir", "axiom-obligation-set"}]
    checks = [
        {"kind": "strict-parse", "outcome": "passed", "codes": ["verification-checked"],
         "refs": [{"kind": "artifact", "ref": evidence_pin}]},
        {"kind": "subject", "outcome": "passed", "codes": ["verification-checked"],
         "refs": [{"kind": "artifact", "ref": document["subject"]["ir_artifact"]}]},
        {"kind": "obligation-reconstruction", "outcome": "passed", "codes": ["verification-checked"],
         "refs": reconstruction},
        {"kind": "conclusion-recompute", "outcome": "passed", "codes": ["result-aggregation"],
         "refs": [{"kind": "artifact", "ref": evidence_pin}]},
    ]
    for row in core:
        claim = row["result"]
        support = claim.get("support", claim)
        run = runs[support["execution"]]
        kind = "concrete-check-replay" if claim["kind"] == "checked" else "proof-support"
        attested = support["kind"] == "backend-attestation"
        if attested:
            artifacts = [item["artifact"] for item in run["inputs"] + run["outputs"]
                         if item["role"] in {"query", "request", "response"}]
        else:
            artifacts = [run["rule"], *(item["artifact"] for item in run["outputs"])]
            if claim["kind"] == "proved":
                artifacts.append(document["subject"]["ir_artifact"])
        refs = [{"kind": "obligation", "ref": row["id"]}]
        refs += [{"kind": "artifact", "ref": artifact} for artifact in artifacts]
        refs += [{"kind": "trust", "ref": trust} for trust in claim["assumptions"]]
        checks.append({"kind": kind, "outcome": "trusted" if attested else "passed",
                       "codes": ["verification-checked"], "refs": refs})
    review.require(len(core) == 13 and sum(c["outcome"] == "trusted" for c in checks) == 9,
                   "unexpected-attestation-fixture")
    return checks


def write_attestation_result(path, result, definitions):
    # Recompute every affected identity so mutations reach the coverage checks.
    checks = []
    for definition in definitions:
        definition["refs"].sort(key=lambda ref: (ref["kind"], ref["ref"]))
        checks.append({"id": review.identity("check", definition), "definition": definition})
    checks.sort(key=lambda row: row["id"])
    trusted = [c["id"] for c in checks if c["definition"]["outcome"] == "trusted"]
    path.write_bytes(review.encode({**result, "checks": checks, "result": {"kind": "accepted-with-trust", "refs": trusted}}))


def check_rebound_evidence(root, packet, generator, definitions, target):
    """Even fully rebound input identities cannot justify a different program conclusion."""
    for case in ("conclusion", "obligations", "executions"):
        document = copy.deepcopy(packet["document"])
        if case == "conclusion":
            document["conclusion"] = {"kind": "inconclusive", "refs": [target]}
            error = "check-coverage"
        else:
            # A dict keyed by ID would silently drop the first, conflicting row.
            rows = document[case]
            if case == "obligations":
                index = next(i for i, row in enumerate(rows) if row["id"] == target)
                shadow = {**rows[index], "result": {"kind": "unknown", "attempts": []}}
            else:
                index = next(i for i, row in enumerate(rows) if row["definition"]["obligation"] == target)
                shadow = copy.deepcopy(rows[index])
                shadow["definition"]["result"] = {"kind": "unknown"}
            rows.insert(index, shadow)
            error = "noncanonical-order"
        request, _, _ = review.wrap_packet({**packet, "document": document}, native_backend=True)
        result = generator["protocol_result"](request, document, "accepted-with-trust")
        result["remaining_trust"] = [row["id"] for row in document["trust"]]
        changed = copy.deepcopy(definitions)
        for check in changed:
            if check["kind"] in {"strict-parse", "conclusion-recompute"}:
                check["refs"][0]["ref"] = request["evidence"]
            if check["kind"] == "conclusion-recompute" and case == "conclusion":
                check["refs"].append({"kind": "obligation", "ref": target})
        evidence_path = root / f"{case}-evidence.jcs"
        request_path = root / f"{case}-request.jcs"
        result_path = root / f"{case}-result.jcs"
        evidence_path.write_bytes(review.encode(document))
        request_path.write_bytes(review.encode(request))
        write_attestation_result(result_path, result, changed)
        assert_binding("--result", result_path, "--request", request_path, "--evidence", evidence_path, error=error)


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
        blobs = bundle / "blobs/sha256"
        request = review.strict((bundle / "request.jcs").read_bytes())
        result_path = root / "result.jcs"
        args = ("--bundle-root", bundle, "--result", result_path)
        direct = ("--result", result_path, "--evidence", blobs / expected["evidence_raw"].removeprefix("sha256:"))
        pinned = (*args, "--request-pin", expected["request_raw"])
        batch = ("--batch-pin", expected["batch_raw"])
        wrong_batch = ("--batch-pin", other["batch_raw"])

        # Bind the synthetic protocol vector to all trust entries of this packet.
        document = packet["document"]
        result = generator["protocol_result"](request, document, "accepted-with-trust")
        result["remaining_trust"] = [row["id"] for row in document["trust"]]
        trusted = next(row for row in result["checks"] if row["definition"]["outcome"] == "trusted")
        trusted["definition"]["refs"] = [{"kind": "trust", "ref": pin} for pin in result["remaining_trust"]]
        shape = [row["definition"] for row in result["checks"]]
        write_attestation_result(result_path, result, shape)
        assert_binding(*pinned, *batch, error="check-coverage")
        bindings = attestation_checks(document, expected["evidence_raw"])
        replaced = {d["kind"] for d in bindings}
        definitions = [d for d in shape if d["kind"] not in replaced] + bindings
        write_attestation_result(result_path, result, definitions)
        assert_binding(*pinned, *batch, outcome="accepted-with-trust")
        ir = document["subject"]["ir_artifact"]
        p2 = packet["batch"]["obligation_set"]
        explain = ("--explain", ir, p2, expected["evidence_raw"])
        assert_binding(*pinned, *batch, *explain, outcome="accepted-with-trust",
                       contains=("程序结论 satisfied", "Checker 报告 accepted-with-trust",
                                 "反例独立重放 0/0", "依赖后端声明 9/12", "独立规则或证书验证 3/12",
                                 *[r["id"] for r in document["obligations"]
                                   if r["definition"]["kind"] != "trust-boundary"]))
        for index, replacement, error in ((1, p2, "explanation-ir-mismatch"),
                                          (2, ir, "explanation-p2-mismatch"),
                                          (3, other["evidence_raw"], "explanation-evidence-mismatch")):
            changed = list(explain)
            changed[index] = replacement
            assert_binding(*pinned, *batch, *changed, error=error)
        assert_binding(*direct, "--request", bundle / "request.jcs", outcome="accepted-with-trust")
        assert_binding(*pinned, error="source-binding-mismatch")
        assert_binding(*pinned, *wrong_batch, error="source-binding-mismatch")
        write_attestation_result(result_path, {**result, "scope": "qualified"}, definitions)
        assert_binding(*pinned, *batch, error="unsupported-scope")

        proof = next(d for d in bindings if d["kind"] == "proof-support" and d["outcome"] == "trusted")
        target = next(ref for ref in proof["refs"] if ref["kind"] == "obligation")
        trust = next(ref for ref in proof["refs"] if ref["kind"] == "trust")
        for kind, wrong_pin, negative in (
            ("strict-parse", ir, "invalid-json"),
            ("subject", expected["evidence_raw"], "subject-mismatch"),
            ("conclusion-recompute", ir, "conclusion-mismatch"),
        ):
            original = next(d for d in bindings if d["kind"] == kind)
            swapped = {**original, "refs": [{"kind": "artifact", "ref": wrong_pin}]}
            for case, mutation in (
                ("marker", {"refs": [], "codes": ["verification-checked"]}),
                ("swapped", swapped),
                ("negative", {"codes": [negative]}),
                ("trusted", {"outcome": "trusted", "refs": [*original["refs"], trust]}),
            ):
                changed = [{**d, **mutation} if d is original else d for d in definitions]
                path = root / f"{kind}-{case}.jcs"
                write_attestation_result(path, result, changed)
                assert_binding("--result", path, "--bundle-root", bundle,
                               "--request-pin", expected["request_raw"], *batch, error="check-coverage")

            # A correct check cannot hide a second, conflicting report.
            write_attestation_result(result_path, result, [*definitions, swapped])
            assert_binding(*direct, "--request", bundle / "request.jcs", error="check-coverage")

        conclusion = next(d for d in bindings if d["kind"] == "conclusion-recompute")
        for extra in ({**conclusion, "refs": [*conclusion["refs"], target]},
                      {**conclusion, "codes": ["conclusion-mismatch", "result-aggregation"]}):
            write_attestation_result(result_path, result, [*definitions, extra])
            assert_binding(*direct, "--request", bundle / "request.jcs", error="check-coverage")
        check_rebound_evidence(root, packet, generator, definitions, target["ref"])

        for case in ("missing-proof", "missing-all-attestations", "missing-structure", "missing-kernel",
                     "partial-reconstruction", "merged-targets", "target-swap", "artifact-swap",
                     "trust-swap", "trusted-as-passed"):
            changed = copy.deepcopy(definitions)
            proofs = [d for d in changed if d["kind"] == "proof-support" and d["outcome"] == "trusted"]
            if case == "missing-proof":
                changed.remove(proofs[0])
            elif case == "missing-all-attestations":
                changed = [d for d in changed if d not in proofs]
            elif case == "missing-structure":
                next(d for d in changed if d["kind"] == "concrete-check-replay")["refs"] = []
            elif case == "missing-kernel":
                changed.remove(next(d for d in changed if d["kind"] == "proof-support" and d["outcome"] == "passed"))
            elif case == "partial-reconstruction":
                refs = next(d for d in changed if d["kind"] == "obligation-reconstruction")["refs"]
                refs.remove(next(ref for ref in refs if ref["kind"] == "obligation"))
            elif case == "merged-targets":
                combined = proofs[0]["refs"]
                combined.extend(ref for ref in proofs[1]["refs"] if ref not in combined)
                changed.remove(proofs[1])
            elif case == "trusted-as-passed":
                proofs[0]["outcome"] = "passed"
            else:
                kind = {"target-swap": "obligation", "artifact-swap": "artifact", "trust-swap": "trust"}[case]
                a, b = [d["refs"] for d in proofs[:2]]
                first = next(ref for ref in a if ref["kind"] == kind and ref not in b)
                second = next(ref for ref in b if ref["kind"] == kind and ref not in a)
                first["ref"], second["ref"] = second["ref"], first["ref"]
            changed_path = root / f"{case}.jcs"
            write_attestation_result(changed_path, result, changed)
            assert_binding("--result", changed_path, "--bundle-root", bundle,
                           "--request-pin", expected["request_raw"], *batch, error="check-coverage")

        # The direct mode has no manifest. Rebinding the request and its
        # identity check must not let a backend document opt out of coverage.
        disguised = {**request, "source_binding": {"kind": "no-backend", "scope": "simulation"}}
        disguised_path = root / "no-backend.jcs"
        disguised_path.write_bytes(review.encode(disguised))
        rebound = generator["protocol_result"](disguised, document, "accepted-with-trust")
        rebound["remaining_trust"] = result["remaining_trust"]
        checks = [row["definition"] for row in rebound["checks"] if row["definition"]["outcome"] != "trusted"]
        write_attestation_result(result_path, rebound, [*checks, trusted["definition"]])
        assert_binding(*direct, "--request", disguised_path, error="source-binding-mismatch")

        (blobs / expected["evidence_raw"].removeprefix("sha256:")).unlink()
        missing = generator["missing_evidence_result"](request, document)
        result_path.write_bytes(review.encode(missing))
        assert_binding(*pinned, *batch, outcome="incomplete")
        assert_binding(*pinned, *batch, *explain, outcome="incomplete",
                       contains=("回执未接受，不计覆盖", f"缺少原件 {expected['evidence_raw']}"))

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
        consumer = runpy.run_path(str(Path(__file__).with_name("check-evidence-exchange-result.py")))
        cls.consume = staticmethod(consumer["check_bundle_result"])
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

    def test_backend_conclusion_selects_all_targets_at_the_highest_priority(self):
        script = Path(__file__).with_name("check-evidence-exchange-result.py")
        aggregate = runpy.run_path(str(script))["backend_conclusion"]
        for states, kind, refs in (
            ({"a": "checked", "b": "proved"}, "satisfied", []),
            ({"c": "unknown", "b": "proved", "a": "unknown"}, "inconclusive", ["a", "c"]),
            ({"d": "failed", "c": "unknown", "b": "failed", "a": "checked"}, "violated", ["b", "d"]),
        ):
            with self.subTest(kind=kind):
                core = {target: {"result": {"kind": state}} for target, state in states.items()}
                self.assertEqual(aggregate(core), {"kind": kind, "refs": refs})

    def test_replay_credit_requires_one_exact_target_world_observation_check(self):
        script = Path(__file__).with_name("check-evidence-exchange-result.py")
        bindings = runpy.run_path(str(script))["replay_bindings"]
        target = {"kind": "obligation", "ref": "target"}
        world = {"kind": "artifact", "ref": "world"}
        observation = {"kind": "artifact", "ref": "observation"}
        exact = (frozenset(["target"]), frozenset(["world", "observation"]))
        check = {"kind": "counterexample-replay", "codes": ["verification-checked"], "outcome": "passed"}

        def selected(*cases):
            return bindings({"checks": [{"definition": {**check, **case}} for case in cases]})

        refs = [target, world, observation]
        self.assertIn(exact, selected({"refs": refs}))
        self.assertNotIn(exact, selected({"refs": [target, world]}, {"refs": [target, observation]},
                                         {"refs": [target, observation, {**world, "ref": "previous"}]},
                                         {"refs": refs, "outcome": "incomplete"},
                                         {"refs": refs, "kind": "concrete-check-replay"}))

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

    def test_last_declaration_over_limit_stops_before_enumeration(self):
        with TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            (root / "blobs/sha256").mkdir(parents=True)
            for case in ("artifact", "total", "receiver", "receiver-total", "count"):
                with self.subTest(case=case):
                    request = review.strict(self.request)
                    manifest = review.strict((self.bundle / "manifest.jcs").read_bytes())
                    rows = manifest["artifacts"]
                    limits = {item["name"]: item for item in request["limits"]}
                    maximum = 1024**2
                    if case == "count":
                        limits["collection-items"]["value"] = str(len(rows) - 1)
                    elif case == "total":
                        self.assertGreater(int(rows[-1]["byte_length"]), 0)
                        limits["bundle-bytes"]["value"] = str(sum(int(r["byte_length"]) for r in rows) - 1)
                    elif case == "receiver-total":
                        limits["artifact-bytes"]["value"] = str(maximum)
                        limits["bundle-bytes"]["value"] = str(8 * maximum + 1)
                        for index, row in enumerate(rows):
                            row["byte_length"] = str(maximum if index < 8 else 0)
                        rows[-1]["byte_length"] = "1"
                    else:
                        limits["artifact-bytes"]["value"] = str(maximum + (case == "receiver"))
                        limits["bundle-bytes"]["value"] = str(8 * maximum)
                        rows[-1]["byte_length"] = str(maximum + 1)
                    request["bundle_manifest"] = review.identity("manifest", manifest)
                    (root / "manifest.jcs").write_bytes(review.encode(manifest))
                    raw = review.encode(request)
                    (root / "request.jcs").write_bytes(raw)
                    with patch.object(os, "scandir", side_effect=AssertionError("premature scan")):
                        with self.assertRaisesRegex(review.Error, "^review-input-limit$"):
                            self.consume(b"", root, review.digest(raw), None)

    def test_enumerate_before_opening_and_read_once_in_manifest_order(self):
        blob_root = self.bundle / "blobs/sha256"
        scan = os.scandir
        with scan(blob_root) as directory:
            entries = sorted(directory, key=lambda e: e.name)
        with scan(self.bundle) as directory:
            extra = next(e for e in directory if e.name == "request.jcs")
        receipt = self.fixture("accepted")
        pin = review.digest(self.request)
        read = self.consume.__globals__["read_bundle_file"]
        opened = []

        def excess(directory, unexpected):
            with scan(directory) as items:
                yield from sorted(items, key=lambda e: e.name)
            yield unexpected
            self.fail("read beyond the first extra directory entry")

        def record(path, *args):
            opened.append(Path(path).name)
            return read(path, *args)

        headers = ["request.jcs", "manifest.jcs"]
        with patch.dict(self.consume.__globals__, read_bundle_file=record):
            for target, unexpected in [(self.bundle, entries[0]), (self.bundle / "blobs", extra),
                                       (blob_root, extra), (blob_root, entries[-1])]:
                opened.clear()

                def late_error(path):
                    return nullcontext(excess(path, unexpected)) if path == target else scan(path)

                with patch.object(os, "scandir", late_error):
                    with self.assertRaisesRegex(review.Error, "^unlisted-artifact$"):
                        self.consume(receipt, self.bundle, pin, None)
                self.assertEqual(opened, headers)

            def reverse_blobs(path):
                return nullcontext(reversed(entries)) if path == blob_root else scan(path)

            for _ in range(2):
                opened.clear()
                with patch.object(os, "scandir", reverse_blobs):
                    self.assertEqual(self.consume(receipt, self.bundle, pin, None), "accepted")
                self.assertEqual(opened, headers + [entry.name for entry in entries])

    def test_declared_name_cannot_be_a_directory_or_symlink(self):
        with TemporaryDirectory() as directory:
            root = Path(directory).resolve() / "bundle"
            shutil.copytree(self.bundle, root)
            last = max((root / "blobs/sha256").iterdir())
            last.unlink()
            last.mkdir()
            with self.assertRaisesRegex(review.Error, "^not-regular-file$"):
                self.consume(b"", root, review.digest(self.request), None)
            last.rmdir()
            last.symlink_to("missing")
            with self.assertRaisesRegex(review.Error, "^not-regular-file$"):
                self.consume(b"", root, review.digest(self.request), None)


if __name__ == "__main__":
    if sys.argv[1:] == ["--backend-packet"]:
        check_backend_packet(json.load(sys.stdin))
    else:
        unittest.main()

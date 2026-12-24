#!/usr/bin/env python3
"""Run the independent checker's process test helper against pinned simulations."""

import argparse
import os
from pathlib import Path
import runpy
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
exporter = runpy.run_path(str(HERE / "check-evidence-stdin-exchange.py"))
review = exporter["review"]
check_bundle_result = runpy.run_path(str(HERE / "check-evidence-exchange-result.py"))["check_bundle_result"]

VALID = {"stdin-complete", "stdin-prefix", "stdin-empty-prefix", "stdin-full-prefix"}
OMIT = {"stdin-prefix", "stdin-wrong-format", "stdin-false-complete"}


def blob(bundle, pin):
    return review.strict((bundle / "blobs/sha256" / pin[7:]).read_bytes())


def check_stderr(name, omit, outcome, checks, target, provenance):
    # An omitted capture severs the link to the observation. An omitted
    # observation leaves the primary cause and the stream descriptor visible.
    missing = [("identity", "incomplete", ["artifact-missing"])] if omit else []
    expected = []
    if omit != "capture":
        if name in {"stderr-short", "stderr-complete"}:
            expected = [("state-support", "rejected", ["invalid-state-support"])]
        elif omit not in {"observation", "both"}:
            if name == "stderr-wrong-invocation":
                expected = [("identity", "rejected", ["source-binding-mismatch"])]
            elif name in {"stderr-at-limit", "stderr-reversed", "stderr-wrong-first"}:
                expected = [("state-support", "rejected", ["invalid-state-support"])]
    if not expected and not omit:
        expected = [("state-support", "incomplete", ["source-unavailable"])]
        review.require(any(c["codes"] == ["source-unavailable"]
                           and {x["ref"] for x in c["refs"]} == {provenance, target} for c in checks),
                       "stderr-unverified-target")
    failures = [(c["kind"], c["outcome"], c["codes"]) for c in checks
                if c["outcome"] in ("incomplete", "rejected")]
    review.require(sorted(failures) == sorted(missing + expected)
                   and outcome == ("rejected" if any(e[1] == "rejected" for e in expected) else "incomplete"),
                   "stderr-rejection-order")


def check_case(args, name, pins, identity, omit=None):
    bundle = args.packets / name / "bundle"
    row = blob(bundle, pins["batch_raw"])["executions"][0]
    capture = blob(bundle, row["provenance"])
    observation = capture["observation"]
    missing = []
    accepted = name in VALID
    label = name
    if omit:
        obs = blob(bundle, observation)
        stream = capture["stderr"].get("artifact")
        missing = sorted({
            "prefix": [obs["stdin"].get("artifact")],
            "query": [blob(bundle, row["request"])["query"]["raw_digest"]],
            "stderr": [stream], "observation": [observation], "source": [obs["source"]],
            "both": [stream, observation], "capture": [row["provenance"]],
        }[omit])
        label += "-missing-" + omit
        # Never modify the pinned input. The request and manifest stay identical.
        ignore = shutil.ignore_patterns(*(pin[7:] for pin in missing))
        bundle = Path(shutil.copytree(bundle, args.results / label, ignore=ignore))
    contract = review.digest((review.DEST / "contract.json").read_bytes())
    proc = subprocess.run(
        [str(args.checker_test), "-test.run=^TestCLIProcessHelper$", "--", "check-v0.2",
         "--bundle-root=" + str(bundle), "--request-pin=" + pins["request_raw"],
         "--contract-pin=" + contract, "--batch-pin=" + pins["batch_raw"]],
        env={**os.environ, "RADISHAXIOM_CHECKERCLI_PROCESS_HELPER": "1"},
        cwd=args.checker_root / "internal/checkercli", input=b"", capture_output=True, check=True,
    )
    review.require(not proc.stderr, "unexpected-stderr")
    outcome = check_bundle_result(proc.stdout, bundle, pins["request_raw"], pins["batch_raw"])
    result = review.strict(proc.stdout)
    review.require(all(result["checker"][key] == value for key, value in identity.items()), "checker-identity")
    review.require(result["evidence"]["content_digest"] == pins["evidence_raw"]
                   and result["missing_artifacts"] == missing and len(result["remaining_trust"]) == 18,
                   "stream-companion-binding")
    checks = [check["definition"] for check in result["checks"]]
    if args.stderr:
        target, = blob(bundle, pins["evidence_raw"])["conclusion"]["refs"]
        check_stderr(name, omit, outcome, checks, target, row["provenance"])
    elif accepted and not omit:
        target, = blob(bundle, pins["evidence_raw"])["conclusion"]["refs"]
        review.require(outcome == "accepted-with-trust" and any(
            c["kind"] == "state-support" and c["outcome"] == "passed" and c["codes"] == ["state-support-checked"]
            and {x["ref"] for x in c["refs"]} == {observation, target} for c in checks), "stdin-timeout-support")
    else:
        expected = [("identity", "incomplete", ["artifact-missing"])] if omit else []
        if not accepted:
            expected.append(("identity", "rejected", ["source-binding-mismatch"]))
        failures = [(c["kind"], c["outcome"], c["codes"]) for c in checks
                    if c["outcome"] in ("incomplete", "rejected")]
        review.require(outcome == ("incomplete" if accepted else "rejected")
                       and sorted(failures) == expected and all(c["kind"] != "conclusion-recompute" for c in checks),
                       "stdin-rejection-order")
    (args.results / (label + ".jcs")).write_bytes(proc.stdout)
    print(label, outcome, len(checks))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("packets", "checker-root", "checker-test", "results"):
        parser.add_argument("--" + option, type=lambda path: Path(path).resolve(), required=True)
    parser.add_argument("--stderr", action="store_true", help="run the stderr matrix instead of stdin")
    args = parser.parse_args()
    tmp = review.ROOT / ".tmp"
    for path in (args.packets, args.results):
        review.require(path != tmp and path.is_relative_to(tmp), "outside-task-temp")
    pins = exporter["fingerprints"](args.stderr)
    identity = {"source": review.digest((args.checker_root / "source-identity/checker-source-v0.1.jcs").read_bytes()),
                "artifact": review.digest(args.checker_test.read_bytes()), "version": "0.1-test"}
    args.results.mkdir()
    for name, binding in pins.items():
        check_case(args, name, binding, identity)
        omissions = ("stderr", "observation", "query", "source", "both", "capture") if args.stderr else (
            ("prefix", "query") if name in OMIT else ())
        for omitted in omissions:
            check_case(args, name, binding, identity, omit=omitted)


if __name__ == "__main__":
    main()

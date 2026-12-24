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


def check_stdout(name, omit, outcome, checks, document, observation):
    # Only a directly referenced response can contradict a descriptor without
    # the capture. A digest swap needs both sides of the comparison.
    rejection = None
    capture = omit != "capture"
    observation_visible = capture and omit not in {"observation", "both"}
    response_visible = omit not in {"response", "response-stdout"}
    bad_length = name in {"stdout-response-short", "stdout-response-leading-zero", "stdout-response-stderr"}
    bad_terminal = name in {"stdout-primary", "stdout-complete"}
    bad_observation = name in {"stdout-secondary", "stdout-underreported", "stdout-false-event"}
    if response_visible and (bad_length or (name == "stdout-response-pin" and capture)):
        rejection = ("identity", "rejected", ["source-binding-mismatch"])
    elif (capture and bad_terminal) or (observation_visible and bad_observation):
        rejection = ("state-support", "rejected", ["invalid-state-support"])
    check_output_result(omit, rejection, outcome, checks)
    if not omit and not rejection:
        review.require(name in {"stdout-response-valid", "stdout-deadline"}, "stdout-control")
        if name == "stdout-deadline":
            target, = document["conclusion"]["refs"]
            check_timeout(checks, observation, target)


def check_retry(name, omit, outcome, checks, document, observations):
    # The prior capture never fills a gap in the retry. When both captures
    # reference one observation, its absence cannot hide the contradiction.
    capture = omit != "capture"
    both_captures = capture and omit not in {"prior", "prior-observation"}
    observed = capture and omit not in {"observation", "both", "prior-observation"}
    rejection = None
    if name == "owner-dual-over" and capture:
        rejection = ("state-support", "rejected", ["invalid-state-support"])
    elif (name == "owner-response" or (name == "owner-peer" and observed)
          or (name == "owner-policy" and capture)
          or (name == "owner-observation" and (observed or both_captures))):
        rejection = ("identity", "rejected", ["source-binding-mismatch"])
    check_output_result(omit, rejection, outcome, checks)
    if not omit and not rejection:
        review.require(name in {"owner-shared", "owner-dual"}, "retry-control")
        target, = document["conclusion"]["refs"]
        for observation in observations:
            check_timeout(checks, observation, target)


def check_output_result(omit, rejection, outcome, checks):
    expected = [("identity", "incomplete", ["artifact-missing"])] if omit else []
    if rejection:
        expected.append(rejection)
    failures = [(c["kind"], c["outcome"], c["codes"]) for c in checks
                if c["outcome"] in ("incomplete", "rejected")]
    review.require(sorted(failures) == sorted(expected), "stdout-failure-list")
    if expected:
        review.require(outcome == ("rejected" if rejection else "incomplete")
                       and all(c["kind"] != "conclusion-recompute" for c in checks), "stdout-rejection-order")
        return
    review.require(outcome == "accepted-with-trust"
                   and any(c["kind"] == "conclusion-recompute" and c["outcome"] == "passed" for c in checks),
                   "stdout-control")


def check_timeout(checks, observation, target):
    review.require(any(c["kind"] == "state-support" and c["outcome"] == "passed"
                       and c["codes"] == ["state-support-checked"]
                       and {x["ref"] for x in c["refs"]} == {observation, target} for c in checks),
                   "stream-timeout-support")


def check_case(args, name, pins, identity, omit=None):
    bundle = args.packets / name / "bundle"
    rows = blob(bundle, pins["batch_raw"])["executions"]
    retry = args.stream == "owner"
    row = rows[1 if retry else 0]
    prior = rows[0]["provenance"]
    prior_observation = blob(bundle, prior)["observation"] if retry else None
    capture = blob(bundle, row["provenance"])
    observation = capture["observation"]
    document = blob(bundle, pins["evidence_raw"])
    completed = name.startswith("stdout-response-")
    missing = []
    accepted = name in VALID
    label = name
    if omit:
        obs = blob(bundle, observation)
        stream = obs["stdin"] if args.stream == "stdin" else capture["stdout" if retry else args.stream]
        pin = stream.get("artifact")
        response = exporter["response_pin"](document, row) if completed else None
        missing = sorted({
            "prefix": [pin],
            "query": [blob(bundle, row["request"])["query"]["raw_digest"]],
            "stderr": [pin], "stdout": [pin], "observation": [observation], "source": [obs["source"]],
            "response": [response], "response-stdout": [pin, response],
            "both": [pin, observation], "capture": [row["provenance"]],
            "prior": [prior], "prior-observation": [prior, observation],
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
                   and result["missing_artifacts"] == missing
                   and len(result["remaining_trust"]) == (19 if completed or retry else 18), "stream-companion-binding")
    checks = [check["definition"] for check in result["checks"]]
    if retry:
        check_retry(name, omit, outcome, checks, document, (prior_observation, observation))
    elif args.stream == "stdout":
        check_stdout(name, omit, outcome, checks, document, observation)
    elif args.stream == "stderr":
        target, = document["conclusion"]["refs"]
        check_stderr(name, omit, outcome, checks, target, row["provenance"])
    elif accepted and not omit:
        target, = document["conclusion"]["refs"]
        review.require(outcome == "accepted-with-trust", "stdin-control")
        check_timeout(checks, observation, target)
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
    group = parser.add_mutually_exclusive_group()
    parser.set_defaults(stream="stdin")
    group.add_argument("--ownership", action="store_const", const="owner", dest="stream",
                       help="check stdout ownership across two attempts of one request")
    for stream in ("stderr", "stdout"):
        group.add_argument("--" + stream, action="store_const", const=stream, dest="stream",
                           help=f"run the {stream} matrix instead of stdin")
    args = parser.parse_args()
    tmp = review.ROOT / ".tmp"
    for path in (args.packets, args.results):
        review.require(path != tmp and path.is_relative_to(tmp), "outside-task-temp")
    pins = exporter["fingerprints"](args.stream)
    identity = {"source": review.digest((args.checker_root / "source-identity/checker-source-v0.1.jcs").read_bytes()),
                "artifact": review.digest(args.checker_test.read_bytes()), "version": "0.1-test"}
    args.results.mkdir()
    for name, binding in pins.items():
        check_case(args, name, binding, identity)
        if args.stream == "owner":
            omissions = ("stdout", "observation", "capture", "prior", "both", "prior-observation")
        elif args.stream == "stdout":
            omissions = ("stdout", "observation", "capture", "both")
            if name.startswith("stdout-response-"):
                omissions += ("response", "response-stdout")
        elif args.stream == "stderr":
            omissions = ("stderr", "observation", "query", "source", "both", "capture")
        else:
            omissions = ("prefix", "query") if name in OMIT else ()
        for omitted in omissions:
            check_case(args, name, binding, identity, omit=omitted)


if __name__ == "__main__":
    main()

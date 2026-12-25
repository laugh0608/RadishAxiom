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


def invoke_checker(args, bundle, pins):
    contract = review.digest((review.DEST / "contract.json").read_bytes())
    return subprocess.run(
        [str(args.checker_test), "-test.run=^TestCLIProcessHelper$", "--", "check-v0.2",
         "--bundle-root=" + str(bundle), "--request-pin=" + pins["request_raw"],
         "--contract-pin=" + contract, "--batch-pin=" + pins["batch_raw"]],
        env={**os.environ, "RADISHAXIOM_CHECKERCLI_PROCESS_HELPER": "1"},
        cwd=args.checker_root / "internal/checkercli", input=b"", capture_output=True, check=False,
    )


def launch_omissions(document, rows, capture):
    row = rows[0]
    run = exporter["solve"](document, row)
    cli, = [tool["definition"]["artifact"] for tool in document["tools"] if tool["id"] == run["tool"]]
    launch = capture["launch"]
    return {
        "capture": [row["provenance"]], "other": [rows[1]["provenance"]], "request": [row["request"]],
        "observation": [capture["observation"]], "archive": [launch["archive"]], "acceptance": [launch["acceptance"]],
        "cli": [cli], "supervisor": [launch["supervisor"]], "cli-request": [cli, row["request"]],
        "capture-request": [row["provenance"], row["request"]],
    }


def check_launch(name, omit, outcome, checks):
    capture = omit not in {"capture", "capture-request"}
    request = omit not in {"request", "cli-request", "capture-request"}
    mismatch = name.endswith("-cli") or (request and name in {"launch-archive", "launch-acceptance"})
    rejection = ("identity", "rejected", ["source-binding-mismatch"]) if capture and mismatch else None
    check_output_result(omit, rejection, outcome, checks)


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
    launch = args.stream == "launch"
    completed = name.startswith("stdout-response-") or (launch and name != "launch-deadline-cli")
    missing = []
    accepted = name in VALID
    label = name
    if omit:
        if launch:
            choices = launch_omissions(document, rows, capture)
        else:
            obs = blob(bundle, observation)
            stream = obs["stdin"] if args.stream == "stdin" else capture["stdout" if retry else args.stream]
            pin = stream.get("artifact")
            response = exporter["response_pin"](document, row) if completed else None
            choices = {
                "prefix": [pin],
                "query": [blob(bundle, row["request"])["query"]["raw_digest"]],
                "stderr": [pin], "stdout": [pin], "observation": [observation], "source": [obs["source"]],
                "response": [response], "response-stdout": [pin, response],
                "both": [pin, observation], "capture": [row["provenance"]],
                "prior": [prior], "prior-observation": [prior, observation],
            }
        missing = sorted(choices[omit])
        label += "-missing-" + omit
        # Never modify the pinned input. The request and manifest stay identical.
        ignore = shutil.ignore_patterns(*(pin[7:] for pin in missing))
        bundle = Path(shutil.copytree(bundle, args.results / label, ignore=ignore))
    proc = invoke_checker(args, bundle, pins)
    proc.check_returncode()
    review.require(not proc.stderr, "unexpected-stderr")
    outcome = check_bundle_result(proc.stdout, bundle, pins["request_raw"], pins["batch_raw"])
    result = review.strict(proc.stdout)
    review.require(all(result["checker"][key] == value for key, value in identity.items()), "checker-identity")
    review.require(result["evidence"]["content_digest"] == pins["evidence_raw"]
                   and result["missing_artifacts"] == missing
                   and len(result["remaining_trust"]) == (19 if completed or retry else 18), "stream-companion-binding")
    checks = [check["definition"] for check in result["checks"]]
    if launch:
        review.require(result["remaining_trust"] == [row["id"] for row in document["trust"]], "launch-trust")
        check_launch(name, omit, outcome, checks)
    elif retry:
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


def set_batch_items(bundle, request, manifest, items):
    # Keep Evidence intact. Empty execution records isolate parser precedence,
    # and remain independently detectable by the whole-bundle consumer.
    old = request["source_binding"]["batch"]
    batch = blob(bundle, old)
    review.require(len(batch) == 8 and all(isinstance(v, str) for k, v in batch.items()
                                           if k != "executions"), "budget-batch")
    batch["executions"] = [{}] * (items - len(batch))
    raw = review.encode(batch)
    pin = review.digest(raw)
    directory = bundle / "blobs/sha256"
    review.require(not (directory / pin[7:]).exists(), "budget-batch-collision")
    (directory / old[7:]).rename(directory / pin[7:])
    (directory / pin[7:]).write_bytes(raw)
    rows = manifest["artifacts"]
    row, = [r for r in rows if r["content_digest"] == old]
    row.update(content_digest=pin, byte_length=str(len(raw)))
    rows.sort(key=lambda r: r["content_digest"])
    (bundle / "manifest.jcs").write_bytes(review.encode(manifest))
    request["bundle_manifest"] = review.identity("manifest", manifest)
    request["source_binding"]["batch"] = pin
    limit, = [r for r in request["limits"] if r["name"] == "bundle-bytes"]
    limit["value"] = str(sum(int(r["byte_length"]) for r in rows))


def prepare_budget_case(args, name, base, label, items):
    source = args.packets / name / "bundle"
    request = (source / "request.jcs").read_bytes()
    manifest = (source / "manifest.jcs").read_bytes()
    review.require(review.digest(request) == base["request_raw"]
                   and review.digest(manifest) == base["manifest_raw"]
                   and len(review.strict(manifest)["artifacts"]) == 104, "budget-input")
    evidence = base["evidence_raw"]
    ignore = shutil.ignore_patterns(evidence[7:]) if label == "missing" else None
    bundle = Path(shutil.copytree(source, args.results / label, ignore=ignore))
    request = review.strict(request)
    limit, = [row for row in request["limits"] if row["name"] == "collection-items"]
    limit["value"] = str(items)
    conflicting_pin = None
    if label.startswith("batch-"):
        manifest = review.strict(manifest)
        set_batch_items(bundle, request, manifest, 10000 if label == "batch-at" else 10001)
        if label == "batch-conflict":
            last = manifest["artifacts"][-1]
            review.require(last["format"] == "host-qualification", "budget-last")
            conflicting_pin = last["content_digest"]
            target = bundle / "blobs/sha256" / conflicting_pin[7:]
            target.write_bytes(b"!" + target.read_bytes()[1:])
    raw = review.encode(request)
    (bundle / "request.jcs").write_bytes(raw)
    path = bundle / "blobs/sha256" / evidence[7:]
    if label == "malformed":
        path.write_bytes(b"!" + path.read_bytes()[1:])
    elif label == "unmeasurable":
        path.write_bytes(b"x" * (2**20 + 1))
    return bundle, request, raw, path, conflicting_pin


def check_budget(args, identity):
    # Only the fixed owner fixtures have these measured item boundaries.
    # The two outcomes are independent: the consumer may stop before it can
    # bind a genuine companion. Never substitute a direct-mode result.
    pins = exporter["fingerprints"]("owner")
    for label, items, expected, consumer, count in [
        ("below-count", 103, "incomplete", "review-input-limit", 6),
        ("at-count", 104, "incomplete", "incomplete", 6),
        ("below-activation", 776, "incomplete", "incomplete", 6),
        ("at-activation", 777, "incomplete", "incomplete", 6),
        ("below-completion", 3748, "incomplete", "incomplete", 12),
        ("at-completion", 3749, "accepted-with-trust", "accepted-with-trust", 23),
        ("missing", 104, "incomplete", "incomplete", 2),
        ("conflict", 104, "rejected", "rejected", 3),
        ("malformed", 104, "rejected", "digest-mismatch", 3),
        ("unmeasurable", 104, None, "length-mismatch", 0),
        ("batch-at", 20000, "rejected", "batch-inventory-mismatch", 2),
        ("batch-over", 20000, "incomplete", "batch-inventory-mismatch", 2),
        ("batch-conflict", 104, "rejected", "digest-mismatch", 3),
    ]:
        name = "owner-dual-over" if label == "conflict" else "owner-shared"
        base = pins[name]
        bundle, request, raw, path, conflicting_pin = prepare_budget_case(args, name, base, label, items)
        evidence = base["evidence_raw"]
        batch = request["source_binding"]["batch"]
        pin = review.digest(raw)
        proc = invoke_checker(args, bundle, {"request_raw": pin, "batch_raw": batch})
        if expected is None:
            review.require(proc.returncode == 1 and not proc.stdout
                           and b": length-mismatch:" in proc.stderr, "budget-invocation")
            print(label, "no-companion", "length-mismatch")
            continue
        proc.check_returncode()
        review.require(not proc.stderr, "unexpected-stderr")
        result = review.strict(proc.stdout)
        review.result_binding(result, raw, None if label == "missing" else path.read_bytes())
        review.require(all(result["checker"][k] == v for k, v in identity.items())
                       and result["request"]["content_digest"] == pin
                       and result["request"]["document_digest"] == {
                           "kind": "available", "value": review.identity("request", request)}
                       and result["result"]["kind"] == expected, "budget-result")
        if label not in ("missing", "malformed"):
            review.require(result["evidence"]["content_digest"] == evidence, "budget-evidence")
        checks = [row["definition"] for row in result["checks"]]
        failures = [(c["kind"], c["outcome"], c["codes"], len(c["refs"])) for c in checks
                    if c["outcome"] in ("incomplete", "rejected")]
        wanted = [("state-support", "incomplete", ["source-unavailable"], 0)]
        if label == "missing":
            wanted.append(("identity", "incomplete", ["artifact-missing"], 1))
        elif label == "conflict":
            wanted.append(("state-support", "rejected", ["invalid-state-support"], 1))
        elif label == "malformed":
            wanted.extend([("identity", "rejected", ["digest-mismatch"], 1),
                           ("strict-parse", "rejected", ["invalid-json"], 1)])
        elif label == "batch-at":
            wanted = [("strict-parse", "rejected", ["missing-required-member"], 1)]
        elif label == "batch-conflict":
            wanted.append(("identity", "rejected", ["digest-mismatch"], 1))
            review.require(review.identity_check(result, "rejected", "digest-mismatch", conflicting_pin),
                           "budget-last-identity")
        elif expected == "incomplete" and label != "batch-over":
            wanted.append(("proof-support", "incomplete", ["proof-support-unsupported"], 1))
            if label == "below-completion":
                wanted.append(("state-support", "incomplete", ["source-unavailable"], 2))
        elif expected == "accepted-with-trust":
            wanted.clear()
        review.require(len(checks) == count and sorted(failures) == sorted(wanted)
                       and result["missing_artifacts"] == ([evidence] if label == "missing" else [])
                       and len(result["remaining_trust"]) == (0 if label in ("missing", "malformed") else 19)
                       and any(c["kind"] == "conclusion-recompute" for c in checks) == (label == "at-completion"),
                       "budget-diagnostics")
        try:
            actual = check_bundle_result(proc.stdout, bundle, pin, batch)
        except review.Error as error:
            review.require(consumer != expected, "unexpected-consumer-error")
            actual = str(error)
        else:
            review.require(actual == expected, "budget-aggregation")
        review.require(actual == consumer, "budget-consumption")
        (args.results / (label + ".jcs")).write_bytes(proc.stdout)
        print(label, expected, actual)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("packets", "checker-root", "checker-test", "results"):
        parser.add_argument("--" + option, type=lambda path: Path(path).resolve(), required=True)
    group = parser.add_mutually_exclusive_group()
    parser.set_defaults(stream="stdin")
    group.add_argument("--ownership", action="store_const", const="owner", dest="stream",
                       help="check stdout ownership across two attempts of one request")
    group.add_argument("--launch", action="store_const", const="launch", dest="stream",
                       help="check launch identity with and without each binding endpoint")
    group.add_argument("--budget", action="store_const", const="budget", dest="stream",
                       help="compare Checker results and whole-bundle consumption at item limits")
    for stream in ("stderr", "stdout"):
        group.add_argument("--" + stream, action="store_const", const=stream, dest="stream",
                           help=f"run the {stream} matrix instead of stdin")
    args = parser.parse_args()
    tmp = review.ROOT / ".tmp"
    for path in (args.packets, args.results):
        review.require(path != tmp and path.is_relative_to(tmp), "outside-task-temp")
    identity = {"source": review.digest((args.checker_root / "source-identity/checker-source-v0.1.jcs").read_bytes()),
                "artifact": review.digest(args.checker_test.read_bytes()), "version": "0.1-test"}
    args.results.mkdir()
    if args.stream == "budget":
        check_budget(args, identity)
        return
    pins = exporter["fingerprints"](args.stream)
    for name, binding in pins.items():
        check_case(args, name, binding, identity)
        if args.stream == "launch":
            omissions = ("capture", "other", "request", "observation", "archive", "acceptance",
                         "cli", "supervisor", "cli-request", "capture-request")
        elif args.stream == "owner":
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

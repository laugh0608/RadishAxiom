#!/usr/bin/env python3
"""Read back a local Evidence v0.2 simulation companion and its inputs."""

import argparse
import os
from pathlib import Path
import stat
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_exchange_review as review

MAX_ARTIFACT_BYTES = 1024**2
MAX_BUNDLE_BYTES = 8 * MAX_ARTIFACT_BYTES


def check_refs(definition, kind):
    return frozenset(ref["ref"] for ref in definition["refs"] if ref["kind"] == kind)


def backend_conclusion(core):
    """Aggregate the reported states, independently of the companion's acceptance status."""
    for state, conclusion in (("failed", "violated"), ("unknown", "inconclusive")):
        targets = sorted(target for target, row in core.items() if row["result"]["kind"] == state)
        if targets:
            return {"kind": conclusion, "refs": targets}
    return {"kind": "satisfied", "refs": []}


def backend_result_coverage(result, document):
    """Bind the companion to the selected Evidence, IR, support and conclusion.

    The independent checker still has to derive the obligation set, replay the
    rules and decide which execution supports each target.
    """
    # A repeated ID must never hide an earlier result or execution in the maps.
    for field in ("executions", "obligations"):
        review.ordered([row["id"] for row in document[field]])
    runs = {row["id"]: row["definition"] for row in document["executions"]}
    core = {row["id"]: row for row in document["obligations"] if row["definition"]["kind"] != "trust-boundary"}
    ir = document["subject"]["ir_artifact"]
    obligation_sets = {ref["artifact"] for run in runs.values() for ref in run["inputs"]
                       if ref["role"] == "obligation-set"}
    review.require(core and len(obligation_sets) == 1, "check-coverage")
    evidence = result["evidence"]["content_digest"]
    conclusion = backend_conclusion(core)
    review.require(document["conclusion"] == conclusion, "check-coverage")
    conclusion_targets = set(conclusion["refs"])
    reconstructed = set()
    supports = set()
    proofs = set()
    for row in result["checks"]:
        check = row["definition"]
        kind, outcome = check["kind"], check["outcome"]
        targets = check_refs(check, "obligation")
        artifacts = check_refs(check, "artifact")
        if kind in {"strict-parse", "subject"}:
            expected = ir if kind == "subject" else evidence
            review.require(outcome == "passed" and check["codes"] == ["verification-checked"]
                           and artifacts == {expected}, "check-coverage")
            continue
        if kind == "conclusion-recompute":
            review.require(outcome == "passed" and set(check["codes"]) <= {"result-aggregation", "verification-checked"}
                           and artifacts == {evidence} and targets == conclusion_targets, "check-coverage")
            continue
        if kind == "obligation-reconstruction":
            review.require(outcome == "passed" and check["codes"] == ["verification-checked"]
                           and (obligation_sets | {ir}) <= artifacts, "check-coverage")
            reconstructed.update(targets)
            continue
        if kind == "proof-support" and targets:
            review.require(len(targets) == 1 and proofs.isdisjoint(targets), "check-coverage")
            proofs.update(targets)
        # A category marker or a union of multiple targets' materials cannot
        # establish which individual target a given check supports.
        if len(targets) == 1 and check["codes"] in (["verification-checked"], ["state-support-checked"]):
            supports.add((kind, outcome, next(iter(targets)), artifacts, check_refs(check, "trust")))
    review.require(reconstructed == set(core), "check-coverage")
    proved = {target for target, row in core.items() if row["result"]["kind"] == "proved"}
    review.require(proofs == proved, "check-coverage")

    def covered(kind, outcome, target, artifacts, trust=()):
        review.require((kind, outcome, target, frozenset(artifacts), frozenset(trust)) in supports, "check-coverage")

    for target, row in core.items():
        claim = row["result"]
        state = claim["kind"]
        if state == "unknown":
            attempts = claim["attempts"]
            review.require(attempts and all(runs[attempt]["obligation"] == target for attempt in attempts),
                           "check-coverage")
            covered("state-support", "passed", target, [evidence])
            continue
        support = claim["support"] if state == "proved" else claim
        run = runs[support["execution"]]
        review.require(run["obligation"] == target and run["result"]["kind"] == "completed", "check-coverage")
        inputs = {item["role"]: item["artifact"] for item in run["inputs"]}
        outputs = {item["role"]: item["artifact"] for item in run["outputs"]}
        if state == "proved" and support["kind"] == "backend-attestation":
            review.require(run["mode"] == "p4-solver-response-v0.2" and inputs["query"] == support["query"]
                           and outputs["response"] == support["response"] and support["trust"] in claim["assumptions"],
                           "check-coverage")
            covered("proof-support", "trusted", target,
                    [inputs["request"], support["query"], support["response"]], claim["assumptions"])
        elif state == "proved" and support["kind"] == "kernel-replay":
            review.require(inputs["canonical-ir"] == ir, "check-coverage")
            covered("proof-support", "passed", target, [ir, run["rule"], outputs["derivation"]])
        elif state == "checked":
            review.require(run["mode"] == "strict-ir-v0.2" and outputs["canonical-ir"] == ir
                           and set(claim["artifacts"]) == set(outputs.values()), "check-coverage")
            covered("concrete-check-replay", "passed", target, [run["rule"], *claim["artifacts"]])
        elif state == "failed":
            review.require(run["mode"] == "p4-target-replay-v0.1", "check-coverage")
            covered("counterexample-replay", "passed", target, [inputs["world"], outputs["target-replay"]])
            covered("state-support", "passed", target, [outputs["target-replay"]])
        else:
            raise review.Error("check-coverage")


def check_result(result_raw, request_raw, evidence_raw, *, observed_missing=None):
    result = review.strict(result_raw)
    review.result_binding(result, request_raw, evidence_raw)

    diagnosed_missing = set()
    for row in result["checks"]:
        definition = row["definition"]
        if "artifact-missing" in definition["codes"]:
            review.require(definition["outcome"] == "incomplete", "result-aggregation")
            refs = check_refs(definition, "artifact")
            review.require(refs, "result-reference-mismatch")
            diagnosed_missing.update(refs)
    review.require(diagnosed_missing == set(result["missing_artifacts"]), "result-reference-mismatch")
    if observed_missing is not None:
        review.require(result["missing_artifacts"] == observed_missing, "reported-missing-mismatch")
    outcome = result["result"]["kind"]
    if outcome in {"accepted", "accepted-with-trust"}:
        # Direct request/Evidence read-back has no manifest to enforce C2.
        # Both inputs have already passed strict digest and policy checks.
        source = review.strict(request_raw)["source_binding"]
        document = review.strict(evidence_raw)
        try:
            backend = any(row["definition"]["mode"] not in review.VECTORS["SPEC"]["modes"]
                          for row in document["executions"])
            review.require(backend == (source["kind"] == "backend-batch"), "source-binding-mismatch")
            if backend:
                backend_result_coverage(result, document)
        except (KeyError, TypeError) as error:
            raise review.Error("check-coverage") from error
    return outcome


def read_bundle_file(path, maximum, size_error):
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as stream:
        review.require(stat.S_ISREG(os.fstat(stream.fileno()).st_mode), "not-regular-file")
        raw = stream.read(maximum + 1)
    review.require(len(raw) <= maximum, size_error)
    return raw


def replay_bindings(result):
    """Only a single check referencing this target, world and observation can count."""
    matches = set()
    for row in result["checks"]:
        check = row["definition"]
        if (check["kind"] == "counterexample-replay" and check["outcome"] == "passed"
                and check["codes"] in (["verification-checked"], ["state-support-checked"])
                and not check_refs(check, "trust")):
            matches.add((check_refs(check, "obligation"), check_refs(check, "artifact")))
    return matches


def explain_companion(result_raw, request, blobs, expected):
    """Only after bundle, result and individual support binding. No Checker execution."""
    ir, p2, evidence = expected
    result = review.strict(result_raw)
    outcome = result["result"]["kind"]
    batch = request["source_binding"]["batch"]
    review.require(evidence == request["evidence"], "explanation-evidence-mismatch")
    document = review.strict(blobs[evidence]) if evidence in blobs else None
    if document is not None:
        review.require(document["subject"]["ir_artifact"] == ir, "explanation-ir-mismatch")
    if batch in blobs:
        review.require(review.strict(blobs[batch])["obligation_set"] == p2, "explanation-p2-mismatch")
    checker = result["checker"]
    lines = [
        f"合成回执 v0.2 {review.digest(result_raw)}，批次 {batch}，Evidence 原件 {evidence}",
        f"消费策略 {request['assurance_policy']['proof_support']}，Checker 报告 {outcome}",
        f"工具声明 {checker['name']} {ascii(checker['version'])} {checker['artifact']}",
        "仅说明回执引用和报告的覆盖。未认证执行来源，不计入本机直接输入或实际证明。",
    ]
    accepted = outcome in {"accepted", "accepted-with-trust"}
    if not accepted:
        lines.append("回执未接受，不计覆盖。")
        lines.extend(f"缺少原件 {pin}" for pin in result["missing_artifacts"])
        reasons = {code for c in result["checks"] if c["definition"]["outcome"] in {"incomplete", "rejected"}
                   for code in c["definition"]["codes"]}
        lines.append(f"未接受原因 {sorted(reasons)}")
        if result["missing_artifacts"] or outcome == "rejected":
            return "\n".join(lines)
    review.require(not result["missing_artifacts"], "check-coverage")
    targets = review.strict(blobs[p2])
    core = [r for r in document["obligations"] if r["definition"]["kind"] != "trust-boundary"]
    review.require(targets["format"] == "axiom-obligation-set" and targets["format_version"] == "0.2"
                   and targets["ir_artifact"] == ir and targets["ir_document_digest"] == document["subject"]["ir_document_digest"]
                   and targets["obligations"] == [{"id": r["id"], "definition": r["definition"]} for r in core],
                   "explanation-p2-mismatch")
    lines.append(f"IR {ir}，P2 {p2}，Evidence 文档 {result['evidence']['document_digest']['value']}")
    review.require(document["conclusion"] == backend_conclusion({r["id"]: r for r in core}), "check-coverage")
    lines.append(f"Evidence 程序结论 {document['conclusion']['kind']}，回执列出剩余信任 {len(result['remaining_trust'])} 项")
    trust = {r["id"]: r["definition"]["category"] for r in document["trust"]}
    lines.extend(f"  trust {pin} {ascii(trust[pin])}" for pin in result["remaining_trust"])
    runs = {r["id"]: r["definition"] for r in document["executions"]}
    # Count only selected, completed replay attempts. A generic category check,
    # a previous attempt or a passing structure check cannot cover an input.
    replay_checks = replay_bindings(result)
    proofs = attested = rules = concrete = replayed = 0
    for row in core:
        target, definition, claim = row["id"], row["definition"], row["result"]
        kind, state = definition["kind"], claim["kind"]
        proofs += definition["expectation"] == "prove"
        if state in {"failed", "unknown"}:
            attempts = claim["attempts"] if state == "unknown" else [claim["execution"]]
            review.ordered(attempts)
            lines.append(f"{target} {kind} {state}，" + ("有反例，未证明" if state == "failed" else "未决，缺证明或反例"))
            for execution in attempts:
                run = runs[execution]
                review.require(run["obligation"] == target, "check-coverage")
                if run["mode"] != "p4-target-replay-v0.1" or run["result"]["kind"] != "completed":
                    lines.append(f"  {execution} 无完整输入重放")
                    continue
                refs = {r["role"]: r["artifact"] for r in run["inputs"] + run["outputs"]}
                world, observation = refs["world"], refs["target-replay"]
                check = (frozenset([target]), frozenset([world, observation]))
                credit = accepted and check in replay_checks
                replayed += credit
                concrete += 1
                reason = "回执逐项匹配" if credit else ("缺逐项引用" if accepted else "回执未接受")
                lines.append(f"  {reason}，执行 {execution}，工具 {run['tool']}，world {world} target-replay {observation}")
            continue
        support = claim.get("support", claim)
        execution = support["execution"]
        run = runs[execution]
        refs = {r["role"]: r["artifact"] for r in run["inputs"] + run["outputs"]}
        if state == "checked":
            detail = "仅结构检查，不计输入或证明"
        elif support["kind"] == "backend-attestation":
            attested += accepted
            detail = f"依赖 backend-attestation，未独立证明，query {support['query']} response {support['response']}"
        else:
            review.require((kind, run["mode"]) in {("field-origin", "core-field-origin-v0.1"),
                                                  ("effect-empty", "core-empty-effects-v0.1")}
                           and support["kind"] == "kernel-replay" and not claim["assumptions"], "check-coverage")
            rules += accepted
            detail = f"kernel-replay {run['rule']} derivation {refs['derivation']}"
        lines.append(f"{target} {kind} {detail}，执行 {execution}，工具 {run['tool']}")
        lines.extend(f"  假设 {review.pin(pin)}" for pin in claim["assumptions"])
    lines.append(f"具体输入或反例独立重放 {replayed}/{concrete}，依赖后端声明 {attested}/{proofs}，"
                 f"独立规则或证书验证 {rules}/{proofs}。零分母表示不适用。")
    return "\n".join(lines)


def check_directory(directory, expected, *, payloads=False):
    # Each expected name can occur once. Stop at the first violation, so
    # even an invalid directory costs at most len(expected) + 1 entries.
    present = set()
    with os.scandir(directory) as entries:
        for entry in entries:
            name = f"sha256:{entry.name}" if payloads else entry.name
            review.require(name in expected and name not in present, "unlisted-artifact")
            if payloads:
                review.require(entry.is_file(follow_symlinks=False), "not-regular-file")
            present.add(name)
    if not payloads:
        review.require(present == expected, "noncanonical-bundle-path")
    return present


def check_bundle_result(result_raw, bundle_root, request_pin, batch_pin, *, explain=None):
    bundle_root = bundle_root.absolute()
    blob_root = bundle_root / "blobs/sha256"
    review.require(blob_root.resolve(strict=True) == blob_root, "noncanonical-bundle-path")
    request_raw = read_bundle_file(bundle_root / "request.jcs", 64 * 1024, "review-input-limit")
    review.require(review.digest(request_raw) == request_pin, "request-authority-mismatch")
    manifest_raw = read_bundle_file(bundle_root / "manifest.jcs", MAX_ARTIFACT_BYTES, "review-input-limit")
    # Validate the pinned envelope and the declared inventory before opening its blobs.
    review.bundle_binding(request_raw, manifest_raw, {}, request_pin, batch_pin)
    manifest = review.strict(manifest_raw)
    sizes = {row["content_digest"]: int(row["byte_length"]) for row in manifest["artifacts"]}
    review.require(sum(sizes.values()) <= MAX_BUNDLE_BYTES and max(sizes.values()) <= MAX_ARTIFACT_BYTES,
                   "review-input-limit")
    check_directory(bundle_root, {"request.jcs", "manifest.jcs", "blobs"})
    check_directory(bundle_root / "blobs", {"sha256"})
    present = check_directory(blob_root, sizes, payloads=True)
    blobs = {pin: read_bundle_file(blob_root / pin.removeprefix("sha256:"), size, "length-mismatch")
             for pin, size in sizes.items() if pin in present}
    missing = review.bundle_binding(request_raw, manifest_raw, blobs, request_pin, batch_pin)
    request = review.strict(request_raw)
    outcome = check_result(result_raw, request_raw, blobs.get(request["evidence"]), observed_missing=missing)
    if explain is not None:
        review.require(request["source_binding"]["kind"] == "backend-batch", "source-binding-mismatch")
        try:
            print(explain_companion(result_raw, request, blobs, explain))
        except (KeyError, TypeError) as error:
            raise review.Error("check-coverage") from error
    return outcome


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--result", type=Path, required=True)
    inputs = parser.add_mutually_exclusive_group(required=True)
    inputs.add_argument("--request", type=Path)
    inputs.add_argument("--bundle-root", type=Path)
    parser.add_argument("--evidence", type=Path, help="omit if the companion reports missing Evidence")
    parser.add_argument("--request-pin", help="caller-supplied raw request digest for --bundle-root")
    parser.add_argument("--batch-pin", help="caller-supplied raw batch digest for a backend bundle")
    parser.add_argument("--explain", nargs=3, metavar=("IR", "P2", "EVIDENCE"),
                        help="explain a simulation bundle bound to these three external raw digests")
    args = parser.parse_args()
    if args.explain and (args.bundle_root is None or args.batch_pin is None):
        parser.error("--explain requires --bundle-root and --batch-pin")
    if args.bundle_root is not None:
        if args.request_pin is None or args.evidence is not None:
            parser.error("--bundle-root requires --request-pin and reads Evidence from the bundle")
    elif args.request_pin is not None or args.batch_pin is not None:
        parser.error("--request-pin and --batch-pin require --bundle-root")

    try:
        if args.bundle_root is not None:
            result_raw = read_bundle_file(args.result, MAX_ARTIFACT_BYTES, "review-input-limit")
            outcome = check_bundle_result(result_raw, args.bundle_root, args.request_pin, args.batch_pin, explain=args.explain)
        else:
            evidence_raw = None if args.evidence is None else args.evidence.read_bytes()
            outcome = check_result(args.result.read_bytes(), args.request.read_bytes(), evidence_raw)
    except (OSError, ValueError) as error:
        print(f"Evidence result check failed: {error}", file=sys.stderr)
        return 1
    print(f"Evidence simulation result binding checked: {outcome}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

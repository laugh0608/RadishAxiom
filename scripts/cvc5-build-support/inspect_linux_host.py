"""Review one private L5 lifecycle transcript in memory. No Docker transport."""
from dataclasses import dataclass, field
import json
from pathlib import Path
import re
import runpy

REPORT = runpy.run_path(str(Path(__file__).with_name("channel_report.py")))
PROFILE = runpy.run_path(str(Path(__file__).with_name("linux_host_config.py")))
Batch = PROFILE["Batch"]
STEPS = ("create", "lookup", "created", "start", "kill", "wait", "stopped",
         "remove", "inspect-removed", "list-removed")
CID = re.compile(rb"[0-9a-f]{64}\n")
WIRE_LIMIT = REPORT["BUDGETS"]["wire_bytes"]
STDERR_LIMIT = REPORT["BUDGETS"]["stderr_bytes"]


@dataclass(frozen=True)
class Call:
    """Transport records the requested operation/target and freshly bound daemon.

    Times are milliseconds since the same monotonic batch origin. A partial
    capture (including missing EOF) must carry a problem even if it has a code.
    """
    step: str
    daemon: str
    target: str
    begin_ms: int
    end_ms: int
    returncode: int | None
    stdout: bytes = b""
    stderr: bytes = b""
    problem: str | None = None
    args: tuple[str, ...] = ()       # Captured container subcommand and arguments.


@dataclass
class Review:
    cid: str | None = None             # From the create receipt only.
    candidate_cid: str | None = None   # From a later read by name only.
    report: dict | None = None
    wait_code: int | None = None
    exit_code: int | None = None       # Requires matching wait and inspected exit.
    created_seen: bool = False
    configuration_checked: bool = False
    size_baseline: tuple[int, int] | None = None  # SizeRw and SizeRootFs after configuration readback.
    stopped_state: dict | None = None
    kill_ack: bool | None = None
    not_found_hint: bool = False
    remove_ack: bool | None = None
    view: str = "unknown"
    last_observation: tuple[str, int, str, str | None] | None = None  # step, elapsed ms, view, Docker status
    reviewed_steps: list[str] = field(default_factory=list)
    issues: list[tuple[str, str]] = field(default_factory=list)

    def observe(self, call, view, status=None):
        self.view = view
        self.last_observation = (call.step, call.end_ms, view, status)


def management_args(step, target):
    if step == "created":
        return ("inspect", "--size", "--format", "{{json .}}", target)
    if step in ("lookup", "stopped", "inspect-removed"):
        return ("inspect", "--format", "{{json .}}", target)
    if step == "list-removed":
        return ("ls", "--all", "--no-trunc", "--filter", "id=" + target, "--format", "{{.ID}}")
    prefixes = {"start": ("start", "--attach"), "kill": ("kill",), "wait": ("wait",), "remove": ("rm",)}
    return prefixes[step] + (target,)


class InvalidSnapshot(ValueError):
    """An unbound or unreadable inspect result ends review of the transcript."""


def distinct_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise InvalidSnapshot("duplicate-inspect-field")
        result[key] = value
    return result


def invalid_number(_):
    raise InvalidSnapshot("invalid-inspect-number")


def snapshot(raw, batch, cid):
    """Read the object from container inspect --format '{{json .}}'."""
    try:
        item = json.loads(raw.decode("utf-8"), object_pairs_hook=distinct_keys, parse_constant=invalid_number)
        identity = (item["Name"], item["Image"], item["Config"]["Labels"][batch.label_key])
        actual = item["Id"]
        state = item["State"]
        if (not isinstance(actual, str) or not re.fullmatch("[0-9a-f]{64}", actual)
                or (cid is not None and actual != cid)
                or identity != ("/" + batch.name, batch.image, batch.report_binding["run_id"])):
            raise InvalidSnapshot("inspect-identity")
        if (not isinstance(state["Status"], str) or not isinstance(state["Error"], str)
                or any(type(state[k]) is not bool for k in ("Running", "Paused", "Restarting", "Dead", "OOMKilled"))
                or type(state["Pid"]) is not int or type(state["ExitCode"]) is not int):
            raise InvalidSnapshot("inspect-state")
        return item
    except InvalidSnapshot:
        raise
    except (TypeError, KeyError, ValueError, RecursionError) as exc:
        raise InvalidSnapshot("invalid-inspect") from exc


def inactive(state):
    return state["Pid"] == 0 and not any(state[k] for k in ("Running", "Paused", "Restarting", "Dead"))


def reconcile_exit(result, state):
    if state["Status"] != "exited":
        raise ValueError("run-exit-unobserved")
    if state["OOMKilled"] or state["Error"]:
        raise ValueError("runtime-state-error")
    if result.wait_code is not None and state["ExitCode"] != result.wait_code:
        raise ValueError("wait-inspect-disagree")
    result.exit_code = result.wait_code
    if result.report and state["ExitCode"] != result.report["final"]["selected_exit_code"]:
        raise ValueError("report-inspect-disagree")
    if result.wait_code is None:
        raise ValueError("wait-unavailable")


def record_reply(result, batch, call):
    op, target = call.step, call.target
    if op == "inspect-removed" and call.returncode == 1 and call.stdout == b"\n":
        message = f"Error response from daemon: No such container: {target}\n".encode()
        if call.stderr == message:
            result.not_found_hint = True
            return
    if op != "start" and (call.returncode != 0 or call.stderr):
        raise ValueError("cli-error")

    if op == "create":
        if not CID.fullmatch(call.stdout):
            raise ValueError("invalid-create-cid")
        result.cid = call.stdout[:-1].decode("ascii")
    elif op in ("lookup", "created", "stopped", "inspect-removed"):
        item = snapshot(call.stdout, batch, result.cid)
        state = item["State"]
        if op == "lookup":
            result.candidate_cid = item["Id"]
            return
        result.observe(call, "present", state["Status"])
        if op == "created":
            result.created_seen = state["Status"] == "created" and inactive(state)
            if not result.created_seen:
                raise ValueError("expected-created")
            PROFILE["check_created"](item, batch)
            result.configuration_checked = True
            result.size_baseline = PROFILE["size_baseline"](item)
        elif op == "stopped":
            expected_status = ("created", "exited") if "start" in result.reviewed_steps else ("created",)
            if state["Status"] not in expected_status or not inactive(state):
                raise ValueError("stop-unconfirmed")
            result.stopped_state = state
            if "start" in result.reviewed_steps:
                reconcile_exit(result, state)
        elif result.remove_ack:
            result.view = "unknown"
            raise ValueError("present-after-remove-ack")
    elif op == "start":
        decoder = REPORT["Decoder"](batch.report_binding)
        decoder.feed(call.stdout)
        result.report = decoder.finish()
        if call.returncode or call.stderr:
            raise ValueError("attach-cli-error")
    elif op == "wait":
        if not re.fullmatch(rb"(0|[1-9][0-9]{0,2})\n", call.stdout) or int(call.stdout) > 255:
            raise ValueError("invalid-wait-code")
        result.wait_code = int(call.stdout)
    elif op in ("kill", "remove"):
        if call.stdout != target.encode("ascii") + b"\n":
            raise ValueError("missing-cid-ack")
        if op == "remove":
            result.remove_ack = True
        else:
            result.kill_ack = True
    elif op == "list-removed":
        if result.not_found_hint and call.stdout == b"":
            result.observe(call, "not-listed")
        elif call.stdout == target.encode("ascii") + b"\n" and not result.not_found_hint and not result.remove_ack:
            result.observe(call, "present")
        else:
            raise ValueError("inconclusive-object-views")


def review_lifecycle(batch, calls, *, elapsed_ms):
    """Review ordered, serialized calls; the caller retains original captures."""
    if type(batch) is not Batch:
        raise ValueError("invalid-batch")
    REPORT["binding"](batch.report_binding)
    if type(elapsed_ms) is not int or elapsed_ms < 0:
        raise ValueError("invalid-elapsed-time")

    result = Review()
    last_end = last_index = -1
    total = 0
    for call in calls:
        op = call.step
        result.reviewed_steps.append(op)
        if op not in STEPS or STEPS.index(op) <= last_index:
            result.issues.append((op, "unknown-repeated-or-out-of-order-step"))
            result.view = "unknown"
            break
        last_index = STEPS.index(op)
        if (type(call.begin_ms) is not int or type(call.end_ms) is not int
                or not 0 <= call.begin_ms <= call.end_ms <= elapsed_ms or call.begin_ms < last_end):
            result.issues.append((op, "invalid-monotonic-time"))
            result.view = "unknown"
            break
        last_end = call.end_ms
        target = batch.name if op in ("create", "lookup") else result.cid
        if not target or (call.daemon, call.target) != (batch.daemon, target):
            result.issues.append((op, "unbound-target"))
            result.view = "unknown"
            break
        expected_args = batch.create_args if op == "create" else management_args(op, target)
        if call.args != expected_args:
            result.issues.append((op, "unexpected-management-args"))
            result.view = "unknown"
            break
        if (op == "lookup" and ("create" not in result.reviewed_steps or result.cid is not None)
                or op == "start" and (not result.configuration_checked or result.size_baseline is None)
                or op in ("kill", "wait") and "start" not in result.reviewed_steps
                or op == "remove" and result.stopped_state is None
                or op in ("inspect-removed", "list-removed") and "remove" not in result.reviewed_steps):
            result.issues.append((op, "missing-prerequisite"))
            result.view = "unknown"
            break
        # A mutation may have taken effect even if its response never arrives.
        if op in ("start", "kill", "stopped", "remove", "inspect-removed", "list-removed"):
            result.view = "unknown"
        deadline = 50000 if op in ("create", "created", "start") else 90000
        limit = 20000 if op == "start" else 8000
        if call.begin_ms >= deadline:
            result.issues.append((op, "dispatched-after-deadline"))
            break
        if type(call.stdout) is not bytes or type(call.stderr) is not bytes:
            result.issues.append((op, "invalid-capture"))
            break
        total += len(call.stdout) + len(call.stderr)
        if total > 8 * 1024 * 1024:
            result.view = "unknown"
            result.issues.append((op, "batch-byte-budget"))
            break
        if call.end_ms >= min(deadline, call.begin_ms + limit):
            result.issues.append((op, "deadline"))
            continue
        if (len(call.stdout) > WIRE_LIMIT or len(call.stderr) > STDERR_LIMIT
                or call.problem is not None or type(call.returncode) is not int):
            result.issues.append((op, call.problem or "incomplete-or-oversize-capture"))
            continue
        try:
            record_reply(result, batch, call)
        except InvalidSnapshot as exc:
            result.view = "unknown"
            result.issues.append((op, str(exc)))
            break
        except ValueError as exc:
            result.issues.append((op, str(exc)))

    if elapsed_ms >= 90000 and not (result.remove_ack and result.view == "not-listed"):
        result.issues.append(("batch", "deadline"))
    return result


if __name__ == "__main__":
    raise SystemExit("Offline module only. Run scripts/test-linux-host-lifecycle.py to replay synthetic receipts.")

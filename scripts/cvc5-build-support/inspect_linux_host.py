"""Capture and recover private L5 fixture batches and review their lifecycle receipts."""
from dataclasses import dataclass, field, fields, replace
import json
from pathlib import Path
import re
import runpy
import socket
import subprocess
import tempfile
import threading
import time

REPORT = runpy.run_path(str(Path(__file__).with_name("channel_report.py")))
PROFILE = runpy.run_path(str(Path(__file__).with_name("linux_host_config.py")))
read_pipes = runpy.run_path(str(Path(__file__).with_name("linux_host_capture.py")))["read_pipes"]
JOURNAL = runpy.run_path(str(Path(__file__).with_name("linux_host_journal.py")))
Batch = PROFILE["Batch"]
PREBOUND_VERSION = 1
LIFECYCLE_VERSION = 2
CLEANUP_AFTER_SAMPLE = ("remove", "inspect-removed", "list-removed")
STEPS = ("daemon-info", "create", "lookup", "created", "start", "kill", "wait", "stopped",
         "final-size", *CLEANUP_AFTER_SAMPLE)
CID = re.compile(rb"[0-9a-f]{64}\n")
DAEMON_ID = re.compile(rb"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}\n")
WIRE_LIMIT = REPORT["BUDGETS"]["wire_bytes"]
STDERR_LIMIT = REPORT["BUDGETS"]["stderr_bytes"]
BATCH_BYTES = JOURNAL["LIMIT"]
BATCH_MS = 90_000
BATCH_DEADLINE_ISSUE = ("batch", "deadline")
MANAGEMENT_MS = 8_000
CLIENT_REAP_MS = 1_000
FINAL_SIZE_END_MS = BATCH_MS - len(CLEANUP_AFTER_SAMPLE) * MANAGEMENT_MS - CLIENT_REAP_MS
# Each remaining CLI may consume both streams and one intent/receipt pair.
CLEANUP_BYTES = len(CLEANUP_AFTER_SAMPLE) * (WIRE_LIMIT + STDERR_LIMIT + 2 * JOURNAL["META_FRAME_LIMIT"])
NS_PER_MS = 1_000_000
DOCKER = "/usr/local/bin/docker"


@dataclass(frozen=True)
class Call:
    """Transport records the requested operation/target and freshly bound daemon.

    Times are milliseconds since the same monotonic batch origin. A partial
    capture (including missing EOF) must carry a problem even if it has a code.
    """
    step: str
    daemon: str | None             # The identity query itself is unbound until its reply is checked.
    target: str
    begin_ms: int
    end_ms: int
    returncode: int | None
    stdout: bytes = b""
    stderr: bytes = b""
    problem: str | None = None
    args: tuple[str, ...] = ()       # Captured subcommand and arguments.
    stdout_eof: bool | None = None   # Older synthetic transcripts use problem for incomplete capture.
    stderr_eof: bool | None = None
    client_started: bool | None = None
    cleanup_problem: str | None = None
    home_cleanup_problem: str | None = None


@dataclass
class Review:
    daemon_id: str | None = None      # From the complete pre-create CLI reply only.
    cid: str | None = None             # From the create receipt only.
    candidate_cid: str | None = None   # From a later read by name only.
    report: dict | None = None
    wait_code: int | None = None
    exit_code: int | None = None       # Requires matching wait and inspected exit.
    created_seen: bool = False
    configuration_checked: bool = False
    size_baseline: tuple[int, int] | None = None  # SizeRw and SizeRootFs after configuration readback.
    size_final: tuple[int, int] | None = None
    stopped_state: dict | None = None
    kill_ack: bool | None = None
    not_found_hint: bool = False
    remove_ack: bool | None = None
    view: str = "unknown"
    last_observation: tuple[str, int, str, str | None] | None = None  # step, elapsed ms, view, Docker status
    reviewed_steps: list[str] = field(default_factory=list)
    issues: list[tuple[str, str]] = field(default_factory=list)

    @property
    def size_rw_delta(self):
        if self.size_final is None or self.size_baseline is None:
            return None
        return self.size_final[0] - self.size_baseline[0]

    def observe(self, call, view, status=None):
        self.view = view
        self.last_observation = (call.step, call.end_ms, view, status)


def management_args(step, target):
    if step == "daemon-info":
        return ("info", "--format", "{{.ID}}")
    if step in ("created", "final-size"):
        return ("inspect", "--size", "--format", "{{json .}}", target)
    if step in ("lookup", "stopped", "inspect-removed"):
        return ("inspect", "--format", "{{json .}}", target)
    if step == "list-removed":
        return ("ls", "--all", "--no-trunc", "--filter", "id=" + target, "--format", "{{.ID}}")
    prefixes = {"start": ("start", "--attach"), "kill": ("kill",), "wait": ("wait",), "remove": ("rm",)}
    return prefixes[step] + (target,)


def step_target(batch, step, cid):
    if step == "daemon-info":
        return batch.daemon
    if step in ("create", "lookup"):
        return batch.name
    return cid


def complete_eof(call):
    if call.client_started is None and call.stdout_eof is None and call.stderr_eof is None:
        return True  # Legacy synthetic observations marked partial captures via problem.
    return call.stdout_eof is True and call.stderr_eof is True


def phase_end_ms(step):
    if step == "final-size":
        return FINAL_SIZE_END_MS
    return 50_000 if step in ("daemon-info", "create", "created", "start") else BATCH_MS


def call_deadline_ms(step, begin_ms):
    return min(phase_end_ms(step), begin_ms + (20_000 if step == "start" else MANAGEMENT_MS))


def registration(batch, *, version=LIFECYCLE_VERSION):
    return dict(kind="registration", version=version, daemon=batch.daemon, name=batch.name,
                image=batch.image, manifest=PROFILE["MANIFEST"], binding=batch.report_binding,
                create_args=list(batch.create_args))


def request_intent(batch, step, target):
    args = batch.create_args if step == "create" else management_args(step, target)
    return dict(kind="intent", step=step, target=target, args=list(args))


def receipt_metadata(call):
    return {f.name: getattr(call, f.name) for f in fields(call) if f.name not in ("stdout", "stderr")}


class ReplayCapture:
    """Run fixed CLI operations against a caller-owned, listening Unix test socket."""

    def __init__(self, batch, listener, *, origin_ns=None):
        if (listener.family != socket.AF_UNIX or listener.type != socket.SOCK_STREAM
                or not Path(listener.getsockname()).is_absolute()):
            raise ValueError("expected-bound-unix-fixture")
        if type(batch) is not Batch:
            raise ValueError("invalid-batch")
        self.batch = batch
        self.listener = listener
        self.daemon = None
        now = time.monotonic_ns()
        self._origin_ns = now if origin_ns is None else origin_ns
        if type(self._origin_ns) is not int or not 0 <= self._origin_ns <= now:
            raise ValueError("invalid-batch-clock")
        self.remaining_bytes = BATCH_BYTES
        self._lock = threading.Lock()
        self._mode = None
        self._child = None

    def elapsed_ms(self):
        return (time.monotonic_ns() - self._origin_ns) // NS_PER_MS

    def reap(self):
        """Teardown only: reap the local child, without changing any completed Call."""
        with self._lock:
            if self._child is not None:
                try:
                    # SIGKILL may still be pending at the batch deadline. Local reaping
                    # has its own bounded wait and cannot extend any request or receipt.
                    self._child.wait(timeout=CLIENT_REAP_MS / 1000)
                except subprocess.TimeoutExpired:
                    return False
                self._child = None
            return True

    def capture(self, step, target):
        """Capture a single raw fixture call, apart from orchestrated batches."""
        with self._lock:
            if self._mode == "batch":
                raise ValueError("replay-session-already-used")
            if self._mode is None:
                self._mode = "raw"
                self.daemon = self.batch.daemon  # Pre-bound transcript fixtures only.
        return self._capture(step, target)

    def run_batch(self):
        """Consume this fresh fixture session once and keep the serial receipts."""
        with self._lock:
            if self._mode is not None:
                raise ValueError("replay-session-already-used")
            self._mode = "batch"

        directory = Path(self.listener.getsockname()).parent
        with JOURNAL["claim"](directory, registration(self.batch)) as journal:
            return self._run_claimed(journal)

    def _run_claimed(self, journal):
        transcript = _Transcript(self.batch)
        result = transcript.result
        calls = []
        journal_ok = True
        sample_omission = None
        for step in STEPS:
            target = step_target(self.batch, step, result.cid)
            if target is None or not transcript.prerequisites_met(step):
                continue
            # A clean attachment proceeds to wait. An uncertain start may need
            # one kill against the already verified CID, even without a report.
            if step == "kill" and not any(op == "start" for op, _ in result.issues):
                continue
            if step == "list-removed" and not (result.not_found_hint or result.view == "present"):
                continue
            optional_sample = step == "final-size"
            if optional_sample and self.elapsed_ms() >= FINAL_SIZE_END_MS:
                sample_omission = "time-reserved-for-cleanup"
                continue
            try:
                room = journal.begin(request_intent(self.batch, step, target),
                                     reserve_bytes=CLEANUP_BYTES if optional_sample else 0)
            except (OSError, ValueError) as exc:
                result.issues.append((step, "journal-intent:" + str(exc)))
                journal_ok = False
                break
            if room == 0:
                if optional_sample:
                    sample_omission = "bytes-reserved-for-cleanup"
                    continue
                result.issues.append(("batch", "batch-byte-budget"))
                break
            # The journal accounts for all previous raw bytes on every call.
            self.remaining_bytes = room
            try:
                call = self._capture(step, target)
            except OSError as exc:
                # The CLI may already have sent this request. Keep prior receipts
                # and close the session without inferring its outcome or retrying.
                result.issues.append((step, f"client-io-os-error:{exc.errno}"))
                result.view = "unknown"
                if not self.reap():
                    result.issues.append((step, "local-client-unreaped"))
                break
            calls.append(call)
            receipt_error = None
            try:
                journal.append(dict(kind="receipt", call=receipt_metadata(call)), call.stdout, call.stderr)
            except (OSError, ValueError) as exc:
                receipt_error = "journal-receipt:" + str(exc)
                journal_ok = False
            can_continue = transcript.record(call, self.elapsed_ms())
            if receipt_error:
                result.issues.append((step, receipt_error))
            if not self.reap():
                result.issues.append((step, "local-client-unreaped"))
                break
            if not journal_ok or not can_continue or self.elapsed_ms() >= BATCH_MS:
                break
            if step == "daemon-info":
                self.daemon = result.daemon_id
        elapsed = self.elapsed_ms()
        result = transcript.finish(elapsed)
        if sample_omission:
            # This is a dispatch decision recorded at close, after receipt faults.
            result.issues.append(("final-size", sample_omission))
        if journal_ok:
            try:
                journal.append(dict(kind="end", elapsed_ms=elapsed, issues=result.issues))
            except (OSError, ValueError) as exc:
                result.issues.append(("batch", "journal-end:" + str(exc)))
        return tuple(calls), result

    def _capture(self, step, target):
        with self._lock:
            if step not in STEPS:
                raise ValueError("unknown-step")
            if step in ("daemon-info", "create", "lookup"):
                valid_target = target == step_target(self.batch, step, None)
            else:
                valid_target = isinstance(target, str) and re.fullmatch("[0-9a-f]{64}", target)
            if not valid_target:
                raise ValueError("unbound-replay-target")
            if self._child is not None and self._child.poll() is None:
                raise ValueError("previous-client-unreaped")
            self._child = None
            args = self.batch.create_args if step == "create" else management_args(step, target)
            begin = self.elapsed_ms()
            deadline_ns = self._origin_ns + call_deadline_ms(step, begin) * NS_PER_MS
            daemon = None if step == "daemon-info" else self.daemon
            call = dict(step=step, daemon=daemon, target=target, begin_ms=begin, args=args)
            if step != "daemon-info" and daemon != self.batch.daemon:
                return Call(**call, end_ms=self.elapsed_ms(), returncode=None, problem="unbound-target",
                            stdout_eof=False, stderr_eof=False, client_started=False)
            try:
                home_dir = tempfile.TemporaryDirectory(prefix="ax-l5-cli-")
            except OSError as exc:
                return Call(**call, end_ms=self.elapsed_ms(), returncode=None, problem=f"client-home-os-error:{exc.errno}",
                            stdout_eof=False, stderr_eof=False, client_started=False)
            receipt = None
            try:
                with home_dir as home:
                    receipt = self._invoke_cli(call, home, deadline_ns)
            except OSError as exc:
                if receipt is None:
                    raise
                receipt = replace(receipt, home_cleanup_problem=f"client-home-cleanup-os-error:{exc.errno}")
            end = self.elapsed_ms()
            problem = receipt.problem
            if problem is None and end >= call_deadline_ms(step, begin):
                problem = "deadline"
            return replace(receipt, end_ms=end, problem=problem)

    def _invoke_cli(self, call, home, deadline_ns):
        prefix = () if call["step"] == "daemon-info" else ("container",)
        argv = (DOCKER, "--config", home, "--host", "unix://" + self.listener.getsockname(), *prefix, *call["args"])
        env = {"HOME": home, "PATH": "/usr/bin:/bin", "LC_ALL": "C",
               "DOCKER_API_VERSION": "1.56", "DOCKER_CLI_HINTS": "false"}
        if time.monotonic_ns() >= deadline_ns:
            return Call(**call, end_ms=self.elapsed_ms(), returncode=None, problem="deadline-before-spawn",
                        stdout_eof=False, stderr_eof=False, client_started=False)
        try:
            child = subprocess.Popen(argv, cwd=home, env=env, stdin=subprocess.DEVNULL,
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                     close_fds=True, start_new_session=True)
        except OSError as exc:
            return Call(**call, end_ms=self.elapsed_ms(), returncode=None, problem=f"spawn-os-error:{exc.errno}",
                        stdout_eof=False, stderr_eof=False, client_started=False)
        self._child = child
        cleanup_problem = None
        with child.stdout, child.stderr:
            try:
                pipes = read_pipes(child, deadline_ns, WIRE_LIMIT, STDERR_LIMIT, self.remaining_bytes)
            finally:
                # Signal only the owned CLI, before closing a pipe it might still write.
                try:
                    if child.poll() is None:
                        child.kill()
                except OSError as exc:
                    cleanup_problem = f"client-kill-os-error:{exc.errno}"
                if child.poll() is not None:
                    self._child = None
        self.remaining_bytes -= len(pipes.stdout) + len(pipes.stderr)
        return Call(**call, end_ms=self.elapsed_ms(), returncode=child.returncode, stdout=pipes.stdout, stderr=pipes.stderr,
                    problem=pipes.problem, stdout_eof=pipes.stdout_eof, stderr_eof=pipes.stderr_eof,
                    client_started=True, cleanup_problem=cleanup_problem)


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

    if op == "daemon-info":
        if call.stdout in (b"", b"\n"):
            raise ValueError("missing-daemon-id")
        if not DAEMON_ID.fullmatch(call.stdout):
            raise ValueError("invalid-or-ambiguous-daemon-id")
        daemon_id = call.stdout[:-1].decode("ascii")
        if daemon_id != batch.daemon:
            raise ValueError("daemon-id-mismatch")
        result.daemon_id = daemon_id
    elif op == "create":
        if not CID.fullmatch(call.stdout):
            raise ValueError("invalid-create-cid")
        result.cid = call.stdout[:-1].decode("ascii")
    elif op in ("lookup", "created", "stopped", "final-size", "inspect-removed"):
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
            if state["Error"] or state["OOMKilled"] or state["ExitCode"] != 0:
                raise ValueError("unexpected-created-state")
            PROFILE["check_created"](item, batch)
            result.configuration_checked = True
            result.size_baseline = PROFILE["snapshot_sizes"](item, "created")
        elif op == "stopped":
            expected_status = ("created", "exited") if "start" in result.reviewed_steps else ("created",)
            if state["Status"] not in expected_status or not inactive(state):
                raise ValueError("stop-unconfirmed")
            result.stopped_state = state
            if "start" in result.reviewed_steps:
                reconcile_exit(result, state)
        elif op == "final-size":
            stopped_fields = ("Status", "ExitCode", "Error", "OOMKilled")
            if not inactive(state) or any(state[k] != result.stopped_state[k] for k in stopped_fields):
                raise InvalidSnapshot("stopped-state-changed")
            result.size_final = PROFILE["snapshot_sizes"](item, "final")
            if result.size_rw_delta > 0:
                raise ValueError("writable-snapshot-grew")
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


class _Transcript:
    """Apply each receipt once, whether it came from replay or a saved transcript."""

    def __init__(self, batch, *, version=LIFECYCLE_VERSION):
        if type(batch) is not Batch:
            raise ValueError("invalid-batch")
        if type(version) is not int or version not in (PREBOUND_VERSION, LIFECYCLE_VERSION):
            raise ValueError("unsupported-lifecycle-version")
        REPORT["binding"](batch.report_binding)
        self.batch = batch
        self.version = version
        self.result = Review()
        self.last_end = self.last_index = -1
        self.total = 0

    def prerequisites_met(self, op):
        result = self.result
        if op == "daemon-info":
            return self.version == LIFECYCLE_VERSION
        if op == "create":
            return self.version == PREBOUND_VERSION or result.daemon_id is not None
        if op == "lookup":
            return "create" in result.reviewed_steps and result.cid is None
        if op == "start":
            return result.configuration_checked and result.size_baseline is not None
        if op in ("kill", "wait"):
            return "start" in result.reviewed_steps
        if op == "final-size":
            return result.stopped_state is not None and result.size_baseline is not None
        if op == "remove":
            return result.stopped_state is not None
        if op in ("inspect-removed", "list-removed"):
            return "remove" in result.reviewed_steps
        return True

    def record(self, call, elapsed_ms):
        """Return False when a binding, transcript or local cleanup error bars dispatch."""
        can_continue = self._record_call(call, elapsed_ms)
        if call.home_cleanup_problem:
            self.result.issues.append((call.step, call.home_cleanup_problem))
            return False
        return can_continue and (call.step != "daemon-info" or self.result.daemon_id is not None)

    def _record_call(self, call, elapsed_ms):
        result = self.result
        op = call.step
        if call.client_started is not None and type(call.client_started) is not bool:
            result.issues.append((op, "invalid-client-start-state"))
            result.view = "unknown"
            return False
        if call.client_started is not False:
            result.reviewed_steps.append(op)
        if op not in STEPS or STEPS.index(op) <= self.last_index:
            result.issues.append((op, "unknown-repeated-or-out-of-order-step"))
            result.view = "unknown"
            return False
        self.last_index = STEPS.index(op)
        if (type(call.begin_ms) is not int or type(call.end_ms) is not int
                or not 0 <= call.begin_ms <= call.end_ms <= elapsed_ms or call.begin_ms < self.last_end):
            result.issues.append((op, "invalid-monotonic-time"))
            result.view = "unknown"
            return False
        self.last_end = call.end_ms
        target = step_target(self.batch, op, result.cid)
        expected_daemon = None if op == "daemon-info" else self.batch.daemon
        if not target or (call.daemon, call.target) != (expected_daemon, target):
            result.issues.append((op, "unbound-target"))
            result.view = "unknown"
            return False
        expected_args = self.batch.create_args if op == "create" else management_args(op, target)
        if call.args != expected_args:
            result.issues.append((op, "unexpected-management-args"))
            result.view = "unknown"
            return False
        if not self.prerequisites_met(op):
            result.issues.append((op, "missing-prerequisite"))
            result.view = "unknown"
            return False
        if call.client_started is False:
            if (call.returncode is not None or call.stdout != b"" or call.stderr != b""
                    or call.stdout_eof is not False or call.stderr_eof is not False):
                result.issues.append((op, "inconsistent-unstarted-client"))
                result.view = "unknown"
                return False
            result.issues.append((op, call.problem or "client-not-started"))
            return True
        # A mutation may have taken effect even if its response never arrives.
        if op in ("start", "kill", "stopped", "remove", "inspect-removed", "list-removed"):
            result.view = "unknown"
        if call.begin_ms >= phase_end_ms(op):
            result.issues.append((op, "dispatched-after-deadline"))
            return False
        if type(call.stdout) is not bytes or type(call.stderr) is not bytes:
            result.issues.append((op, "invalid-capture"))
            return False
        self.total += len(call.stdout) + len(call.stderr)
        if self.total > BATCH_BYTES:
            result.view = "unknown"
            result.issues.append((op, "batch-byte-budget"))
            return False
        transport_issues = [issue for issue in (call.problem, call.cleanup_problem) if issue]
        if call.end_ms >= call_deadline_ms(op, call.begin_ms) and "deadline" not in transport_issues:
            transport_issues.append("deadline")
        if transport_issues:
            result.issues.extend((op, issue) for issue in transport_issues)
            return True
        if (len(call.stdout) > WIRE_LIMIT or len(call.stderr) > STDERR_LIMIT
                or type(call.returncode) is not int or not complete_eof(call)
                or (op == "daemon-info" and call.client_started is not True)):
            result.issues.append((op, "incomplete-or-oversize-capture"))
            return True
        try:
            record_reply(result, self.batch, call)
        except InvalidSnapshot as exc:
            result.view = "unknown"
            result.issues.append((op, str(exc)))
            return False
        except ValueError as exc:
            result.issues.append((op, str(exc)))
        return True

    def batch_deadline_missed(self, elapsed_ms):
        result = self.result
        return elapsed_ms >= BATCH_MS and not (result.remove_ack and result.view == "not-listed")

    def finish(self, elapsed_ms):
        if self.batch_deadline_missed(elapsed_ms):
            self.result.issues.append(BATCH_DEADLINE_ISSUE)
        return self.result


def review_lifecycle(batch, calls, *, elapsed_ms, version=LIFECYCLE_VERSION):
    """Review ordered calls. Version 1 is for historical pre-bound fixtures only."""
    transcript = _Transcript(batch, version=version)
    if type(elapsed_ms) is not int or elapsed_ms < 0:
        raise ValueError("invalid-elapsed-time")
    for call in calls:
        if not transcript.record(call, elapsed_ms):
            break
    return transcript.finish(elapsed_ms)


@dataclass(frozen=True)
class RecoveredBatch:
    registered: bool
    calls: tuple[Call, ...]
    pending: dict | None   # Registered intent with no fully recorded receipt.
    end: dict | None       # Writer's closing observation, independent of any pending intent.
    partial_tail: bool
    version: int | None


def decode_receipt(data, stdout, stderr, pending, last_end):
    keys = {f.name for f in fields(Call)} - {"stdout", "stderr"}
    daemon_type = type(None) if pending["step"] == "daemon-info" else str
    if (set(data) != keys or any(data[k] != pending[k] for k in ("step", "target", "args"))
            or type(data["daemon"]) is not daemon_type
            or not all(type(data[k]) is bool for k in ("stdout_eof", "stderr_eof", "client_started"))
            or not all(type(data[k]) is int for k in ("begin_ms", "end_ms"))
            or not 0 <= data["begin_ms"] <= data["end_ms"] or data["begin_ms"] < last_end
            or data["returncode"] is not None and type(data["returncode"]) is not int
            or any(data[k] is not None and not isinstance(data[k], str)
                   for k in ("problem", "cleanup_problem", "home_cleanup_problem"))
            or len(stdout) > WIRE_LIMIT or len(stderr) > STDERR_LIMIT):
        raise ValueError("unbound-journal-receipt")
    return Call(**(data | {"args": tuple(data["args"])}), stdout=stdout, stderr=stderr)


def recover_batch(directory, batch):
    """Read one fixed journal prefix. No transport, lock acquisition or writable open."""
    transcript = _Transcript(batch)
    registered = False
    pending = end = None
    can_continue = True
    partial_tail = False
    calls = []
    try:
        for entry, stdout, stderr in JOURNAL["frames"](directory):
            kind = entry.get("kind")
            if end is not None or (kind != "receipt" and (stdout or stderr)):
                raise ValueError("unexpected-journal-frame")
            if not registered:
                version = entry.get("version")
                if (type(version) is not int or version not in (PREBOUND_VERSION, LIFECYCLE_VERSION)
                        or entry != registration(batch, version=version)):
                    raise ValueError("unbound-journal")
                transcript.version = version
                registered = True
            elif kind == "intent":
                step = entry.get("step")
                if (not can_continue or pending or step not in STEPS
                        or STEPS.index(step) <= transcript.last_index or not transcript.prerequisites_met(step)):
                    raise ValueError("unexpected-journal-intent")
                target = step_target(batch, step, transcript.result.cid)
                if target is None or entry != request_intent(batch, step, target):
                    raise ValueError("unbound-journal-intent")
                pending = entry
            elif kind == "receipt":
                if not pending or set(entry) != {"kind", "call"} or not isinstance(entry["call"], dict):
                    raise ValueError("unexpected-journal-receipt")
                call = decode_receipt(entry["call"], stdout, stderr, pending, transcript.last_end)
                can_continue = transcript.record(call, call.end_ms)
                calls.append(call)
                pending = None
            elif kind == "end":
                if (set(entry) != {"kind", "elapsed_ms", "issues"} or type(entry["elapsed_ms"]) is not int
                        or entry["elapsed_ms"] < max(0, transcript.last_end) or not isinstance(entry["issues"], list)
                        or not all(isinstance(row, list) and len(row) == 2 and all(isinstance(x, str) for x in row)
                                   for row in entry["issues"])):
                    raise ValueError("invalid-journal-end")
                prior = [list(issue) for issue in transcript.result.issues]
                expected_deadline_count = int(transcript.batch_deadline_missed(entry["elapsed_ms"]))
                if (entry["issues"][:len(prior)] != prior
                        or entry["issues"].count(list(BATCH_DEADLINE_ISSUE)) != expected_deadline_count
                        or pending and not any(row[0] == pending["step"] for row in entry["issues"])):
                    raise ValueError("inconsistent-journal-end")
                end = entry
            else:
                raise ValueError("unexpected-journal-frame")
    except JOURNAL["PartialFrame"]:
        if end is not None:
            raise ValueError("data-after-journal-end") from None
        partial_tail = True
    return RecoveredBatch(registered, tuple(calls), pending, end, partial_tail or not registered,
                          transcript.version if registered else None)


if __name__ == "__main__":
    raise SystemExit("Offline module only. Run scripts/test-linux-host-lifecycle.py to replay synthetic receipts.")

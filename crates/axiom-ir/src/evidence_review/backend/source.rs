use super::*;
use crate::solver::ProcessExit;

pub(super) struct Entry {
    pub execution: String,
    pub invocation: String,
    pub request: String,
    pub upstream: Option<String>,
}

pub(super) struct Batch {
    pub policy: ProofPolicy,
    pub entries: Vec<Entry>,
}

impl Batch {
    pub fn read(
        context: BackendReviewContext<'_>,
        subject: &Subject<'_>,
        executions: &BTreeMap<&str, Execution<'_>>,
        limits: ReviewLimits,
        contract: BackendContract,
    ) -> Result<Self> {
        if context.batch.len() > limits.evidence_json.max_input_bytes {
            return Err(ReviewError::Limit("backend batch bytes"));
        }
        if !digest(context.expected_batch_digest)
            || raw_digest(context.batch) != context.expected_batch_digest
        {
            return Err(invalid("backend source", "batch authority"));
        }
        let value = strict(context.batch, limits.evidence_json, "backend batch")?;
        let batch = shape(
            &value,
            "backend batch",
            &[
                "format",
                "version",
                "scope",
                "contract",
                "subject",
                "obligation_set",
                "proof_policy",
                "executions",
            ],
        )?;
        if text(batch, "format")? != "axiom-evidence-backend-batch"
            || text(batch, "version")? != contract.version()
        {
            return Err(ReviewError::Version);
        }
        let document = subject
            .document
            .as_ref()
            .ok_or(invalid("backend source", "legal subject required"))?;
        let p2 = subject
            .p2
            .as_ref()
            .ok_or(invalid("backend source", "P2 required"))?;
        if text(batch, "scope")? != "simulation"
            || text(batch, "contract")? != raw_digest(contract.bytes())
            || text(batch, "subject")? != document.document_id()
            || text(batch, "obligation_set")? != p2.artifact_digest()
        {
            return Err(invalid("backend source", "batch scope or binding"));
        }
        let policy = ProofPolicy::read(text(batch, "proof_policy")?)?;
        let mut expected: Vec<_> = executions
            .iter()
            .filter(|(_, run)| run.mode.is_backend())
            .collect();
        expected.sort_by_key(|(_, run)| run.ordinal);
        let rows = items(batch, "executions")?;
        if rows.len() != expected.len() || rows.len() > limits.max_executions {
            return Err(invalid("backend source", "complete execution inventory"));
        }
        let mut invocations = BTreeSet::new();
        let mut entries: Vec<Entry> = Vec::new();
        for (row, (id, run)) in rows.iter().zip(expected) {
            let row = shape(
                row,
                "batch entry",
                &[
                    "execution",
                    "invocation",
                    "provenance",
                    "request",
                    "upstream",
                ],
            )?;
            let invocation = text(row, "invocation")?;
            let request = text(row, "request")?;
            if text(row, "execution")? != *id
                || text(row, "provenance")? != run.provenance
                || !digest(invocation)
                || !invocations.insert(invocation.to_owned())
                || run.inputs.get("request").copied() != Some(request)
            {
                return Err(invalid(
                    "backend source",
                    "entry binding or repeated invocation",
                ));
            }
            let upstream = member(row, "upstream");
            let upstream = match run.mode {
                Mode::Solve => {
                    let upstream = shape(upstream, "upstream", &["kind"])?;
                    if text(upstream, "kind")? != "none" {
                        return Err(invalid("backend source", "solve upstream"));
                    }
                    None
                }
                Mode::Replay => {
                    let upstream = shape(upstream, "upstream", &["kind", "execution"])?;
                    let parent = text(upstream, "execution")?;
                    if text(upstream, "kind")? != "solve"
                        || entries.last().is_none_or(|last| {
                            last.execution != parent
                                || last.upstream.is_some()
                                || last.request != request
                        })
                        || executions.get(parent).is_none_or(|solve| {
                            solve.mode != Mode::Solve || solve.target != run.target
                        })
                    {
                        return Err(invalid("backend source", "serial replay upstream"));
                    }
                    Some(parent.to_owned())
                }
                _ => return Err(invalid("backend source", "non-backend entry")),
            };
            entries.push(Entry {
                execution: (*id).to_owned(),
                invocation: invocation.to_owned(),
                request: request.to_owned(),
                upstream,
            });
        }
        Ok(Self { policy, entries })
    }
}

pub(super) struct Capture<'a> {
    pub stdout: &'a [u8],
    pub stderr: &'a [u8],
    pub exit: ProcessExit,
    pub stdout_complete: bool,
    pub stderr_complete: bool,
    pub interruption: Option<&'static str>,
    pub terminal: Vec<u8>,
}

pub(super) fn capture<'a>(
    run: &Execution<'_>,
    entry: &Entry,
    batch: &Batch,
    materials: Materials<'_, '_, 'a>,
    tool: &Tool<'_>,
    request: &crate::solver::SolverRequest,
) -> Result<Capture<'a>> {
    let Materials {
        artifacts, limits, ..
    } = materials;
    let value = record(
        artifacts,
        run.provenance,
        "axiom-evidence-backend-capture",
        limits.evidence_json,
    )?;
    let envelope = capture_envelope(&value, entry, batch)?;
    let launch = check_launch(envelope, |pin, fmt| {
        artifacts.get(pin, Some((fmt, "0.1"))).map(|_| ())
    })?;
    check_launch_identity(
        launch,
        tool,
        Some((
            request.tool().payload_digest(),
            request.tool().acceptance_record_digest(),
        )),
    )?;
    inspect_streams(run, entry, envelope, materials, Some(request.stdin_bytes()))
}

// A launch names the executable selected by this execution even when the
// request is missing. Only that request can supply the other two identities.
fn check_launch_identity(
    launch: &Members,
    tool: &Tool<'_>,
    requested: Option<(&str, &str)>,
) -> Result<()> {
    let cli = text(launch, "cli")?;
    let archive = text(launch, "archive")?;
    let acceptance = text(launch, "acceptance")?;
    if cli != tool.artifact
        || cli == archive
        || requested.is_some_and(|pair| pair != (archive, acceptance))
    {
        return Err(invalid("backend source", "launch identity"));
    }
    Ok(())
}

fn check_launch(
    envelope: &Members,
    mut check: impl FnMut(&str, &str) -> Result<()>,
) -> Result<&Members> {
    let launch = shape(
        member(envelope, "launch"),
        "launch",
        &[
            "acceptance",
            "archive",
            "cli",
            "dependencies",
            "host",
            "policy",
            "qualification",
            "supervisor",
        ],
    )?;
    for (role, fmt) in [
        ("acceptance", "tool-acceptance"),
        ("archive", "tool-archive"),
        ("cli", "tool-executable"),
        ("dependencies", "tool-dependencies"),
        ("host", "host-qualification"),
        ("policy", "execution-policy"),
        ("qualification", "tool-qualification"),
        ("supervisor", "tool-executable"),
    ] {
        check(text(launch, role)?, fmt)?;
    }
    Ok(launch)
}

fn capture_envelope<'a>(value: &'a Value, entry: &Entry, batch: &Batch) -> Result<&'a Members> {
    let envelope = shape(
        value,
        "capture",
        &[
            "format",
            "version",
            "scope",
            "invocation",
            "launch",
            "observation",
            "proof_policy",
            "request",
            "stdout",
            "stderr",
            "terminal",
        ],
    )?;
    format(envelope, "axiom-evidence-backend-capture")?;
    if text(envelope, "scope")? != "simulation"
        || text(envelope, "invocation")? != entry.invocation
        || text(envelope, "request")? != entry.request
        || ProofPolicy::read(text(envelope, "proof_policy")?)? != batch.policy
    {
        return Err(invalid("backend source", "capture binding"));
    }
    Ok(envelope)
}

// Check all facts reachable from the pinned capture before demanding raw
// bytes. A missing observation hides its counts, not the stream descriptors.
fn inspect_streams<'a>(
    run: &Execution<'_>,
    entry: &Entry,
    envelope: &Members,
    materials: Materials<'_, '_, 'a>,
    query: Option<&[u8]>,
) -> Result<Capture<'a>> {
    let Materials {
        artifacts, limits, ..
    } = materials;
    let terminal = member(envelope, "terminal");
    let code = match kind(terminal)? {
        "completed" => {
            let row = shape(terminal, "terminal", &["kind", "status"])?;
            if !matches!(text(row, "status")?, "sat" | "unsat" | "unknown") {
                return Err(invalid("backend source", "capture terminal"));
            }
            None
        }
        "interrupted" => Some(text(
            shape(terminal, "terminal", &["kind", "code"])?,
            "code",
        )?),
        _ => return Err(invalid("backend source", "capture terminal")),
    };
    execution_terminal(run, code)?;
    let stdout = Stream::read(
        member(envelope, "stdout"),
        artifacts,
        STDOUT_LIMIT,
        code,
        "stdout-limit",
    )?;
    let stderr = Stream::read(
        member(envelope, "stderr"),
        artifacts,
        STDERR_LIMIT,
        code,
        "stderr-limit",
    )?;
    let observed = record(
        artifacts,
        text(envelope, "observation")?,
        "axiom-evidence-capture-observation",
        limits.evidence_json,
    )?;
    let observation = bound_observation(&observed, entry, envelope)?;
    let started = boolean(observation, "started")?;
    let exit = process_exit(member(observation, "exit"))?;
    let cleanup = text(observation, "cleanup")?;
    if !matches!(cleanup, "confirmed-empty" | "incomplete") {
        return Err(invalid("backend source", "cleanup kind"));
    }
    let primary = check_failures(observation, &stdout, &stderr, started, exit)?;
    if primary.is_some()
        || matches!(
            code,
            Some("stdout-limit" | "stderr-limit" | "deadline" | "memory" | "tool-unavailable")
        )
    {
        execution_terminal(run, primary)?;
    }
    // Either input can be withheld. Check both declarations before
    // retrieving the remaining bytes, including when the query is missing.
    let source = text(observation, "source")?;
    artifacts.checked_descriptor(source, Some(("captured-source", "0.1")))?;
    let stdin_complete = check_stdin(
        member(observation, "stdin"),
        started,
        run,
        artifacts,
        materials.contract,
        query,
    )?;
    artifacts.get(source, None)?;
    let interruption = primary.or_else(|| {
        if exit != ProcessExit::Exited(0) {
            Some("exit")
        } else if cleanup != "confirmed-empty" {
            Some("cleanup")
        } else if !stdout.complete || !stderr.complete {
            Some("streams-incomplete")
        } else if !stdin_complete {
            Some("protocol")
        } else {
            None
        }
    });
    Ok(Capture {
        stdout: stdout.bytes(artifacts)?,
        stderr: stderr.bytes(artifacts)?,
        stdout_complete: stdout.complete,
        stderr_complete: stderr.complete,
        exit,
        interruption,
        terminal: encode(terminal),
    })
}

fn bound_observation<'a>(
    observed: &'a Value,
    entry: &Entry,
    envelope: &Members,
) -> Result<&'a Members> {
    let observation = shape(
        observed,
        "capture observation",
        &[
            "format",
            "version",
            "scope",
            "invocation",
            "request",
            "source",
            "scheduled",
            "started",
            "stdin",
            "stdout",
            "stderr",
            "stdout_observed",
            "stderr_observed",
            "exit",
            "cleanup",
            "failures",
            "elapsed_ms",
        ],
    )?;
    format(observation, "axiom-evidence-capture-observation")?;
    if text(observation, "scope")? != "simulation"
        || text(observation, "invocation")? != entry.invocation
        || text(observation, "request")? != entry.request
        || !boolean(observation, "scheduled")?
        || encode(member(observation, "stdout")) != encode(member(envelope, "stdout"))
        || encode(member(observation, "stderr")) != encode(member(envelope, "stderr"))
    {
        return Err(invalid(
            "backend source",
            "observation binding or unscheduled",
        ));
    }
    Ok(observation)
}

// Simulation ordering only. A canonical tie-break does not establish when
// a pipe read happened relative to a physical deadline.
fn check_failures(
    observation: &Members,
    stdout: &Stream<'_>,
    stderr: &Stream<'_>,
    started: bool,
    exit: ProcessExit,
) -> Result<Option<&'static str>> {
    let elapsed = decimal(text(observation, "elapsed_ms")?, "elapsed_ms")?;
    let out_count = decimal(text(observation, "stdout_observed")?, "stdout_observed")?;
    let err_count = decimal(text(observation, "stderr_observed")?, "stderr_observed")?;
    stdout.check_count(out_count)?;
    stderr.check_count(err_count)?;
    let mut primary = None;
    let mut seen = BTreeSet::new();
    let mut previous = None;
    for failure in items(observation, "failures")? {
        let failure = shape(failure, "failure", &["at_ms", "code"])?;
        let at = decimal(text(failure, "at_ms")?, "failure time")?;
        let code = failure_code(text(failure, "code")?)?;
        let rank = failure_rank(code);
        ordered(&mut previous, (at, rank), "failure ordering")?;
        if at > elapsed || (code == "deadline" && at < 6_000) {
            return Err(invalid("backend source", "failure time"));
        }
        if primary.is_none() {
            primary = Some(code);
        }
        seen.insert(code);
    }
    if (elapsed >= 6_000 && !seen.contains("deadline"))
        || (out_count > STDOUT_LIMIT && !seen.contains("stdout-limit"))
        || (err_count > STDERR_LIMIT && !seen.contains("stderr-limit"))
        || (seen.contains("stdout-limit") && (out_count <= STDOUT_LIMIT || stdout.complete))
        || (seen.contains("stderr-limit") && (err_count <= STDERR_LIMIT || stderr.complete))
        || (started && seen.contains("tool-unavailable"))
    {
        return Err(invalid("backend source", "resource or start facts"));
    }
    if !started
        && (primary != Some("tool-unavailable")
            || seen.contains("memory")
            || exit != ProcessExit::Unavailable
            || kind(member(observation, "stdin"))? != "absent"
            || kind(member(observation, "stdout"))? != "absent"
            || kind(member(observation, "stderr"))? != "absent")
    {
        return Err(invalid("backend source", "unstarted attempt"));
    }
    Ok(primary)
}

// Inspect available declarations before reporting missing bytes. In particular,
// a missing query cannot make a different pin a valid complete stdin.
pub(super) fn partial_capture(
    run: &Execution<'_>,
    tool: &Tool<'_>,
    entry: &Entry,
    batch: &Batch,
    materials: Materials<'_, '_, '_>,
    solve_records: &mut BTreeSet<String>,
) -> Result<()> {
    let artifacts = materials.artifacts;
    let limits = materials.limits.evidence_json;
    let query = *run
        .inputs
        .get("query")
        .ok_or(invalid("backend", "missing query"))?;
    let desc = artifacts.descriptor(query)?;
    if (desc.format, desc.version) != ("axiom-smtlib2-qf-uflia-query0.3", "0.3")
        || desc.length > 1_048_576
    {
        return Err(invalid("backend source", "query descriptor"));
    }
    let request = artifacts
        .checked_descriptor(&entry.request, Some(("axiom-p4-solver-request", "0.2")))?
        .bytes
        .map(|raw| strict(raw, limits, "backend request"))
        .transpose()?;
    if let Some(request) = &request {
        let binding = named(request, "query")?;
        if string(named(binding, "raw_digest")?, "query")? != query
            || string(named(binding, "byte_length")?, "query length")? != desc.length.to_string()
        {
            return Err(invalid("backend source", "query binding"));
        }
    }
    if !solve_records.insert(run.provenance.to_owned()) {
        return Err(invalid("backend source", "reused capture"));
    }
    let capture = artifacts
        .descriptor(run.provenance)?
        .bytes
        .map(|raw| strict(raw, limits, "backend artifact"))
        .transpose()?;
    let envelope = capture
        .as_ref()
        .map(|value| capture_envelope(value, entry, batch))
        .transpose()?;
    if matches!(run.attempt, Attempt::Completed) {
        partial_response(run, entry, materials, envelope)?;
    }
    if let Some(envelope) = envelope {
        if !solve_records.insert(text(envelope, "observation")?.to_owned()) {
            return Err(invalid("backend source", "reused observation"));
        }
        let launch = check_launch(envelope, |pin, fmt| {
            artifacts
                .checked_descriptor(pin, Some((fmt, "0.1")))
                .map(|_| ())
        })?;
        let requested = if let Some(request) = &request {
            let declared = named(request, "tool")?;
            Some((
                string(named(declared, "payload_digest")?, "archive")?,
                string(named(declared, "acceptance_record_digest")?, "acceptance")?,
            ))
        } else {
            None
        };
        check_launch_identity(launch, tool, requested)?;
        inspect_streams(run, entry, envelope, materials, desc.bytes)?;
    }
    Ok(())
}

// The execution binds the response independently of the capture. Only the
// full path in solve::rebuild can parse a result and rebuild the response.
fn partial_response(
    run: &Execution<'_>,
    entry: &Entry,
    materials: Materials<'_, '_, '_>,
    envelope: Option<&Members>,
) -> Result<()> {
    solve::roles(&run.outputs, &["response"])?;
    let format_name = "axiom-p4-solver-response-observation";
    let response = materials
        .artifacts
        .checked_descriptor(run.outputs["response"], Some((format_name, "0.1")))?;
    let Some(raw) = response.bytes else {
        return Ok(());
    };
    let value = strict(raw, materials.limits.evidence_json, "response")?;
    let row = shape(
        &value,
        "response",
        &[
            "format",
            "version",
            "request",
            "stdout",
            "stderr",
            "exit",
            "outer_termination",
        ],
    )?;
    format(row, format_name)?;
    if text(row, "request")? != entry.request || text(row, "outer_termination")? != "none" {
        return Err(invalid("backend source", "response binding"));
    }
    for (name, limit) in [("stdout", STDOUT_LIMIT), ("stderr", STDERR_LIMIT)] {
        let stream = shape(
            member(row, name),
            "response stream",
            &["raw_digest", "byte_length", "complete"],
        )?;
        let pin = text(stream, "raw_digest")?;
        let desc = materials
            .artifacts
            .checked_descriptor(pin, Some(("raw-stream", "0.1")))?;
        if !boolean(stream, "complete")?
            || desc.length > limit
            || text(stream, "byte_length")? != desc.length.to_string()
        {
            return Err(invalid("backend source", "response stream descriptor"));
        }
        if let Some(capture) = envelope
            && string(named(member(capture, name), "artifact")?, "stream")? != pin
        {
            return Err(invalid("backend source", "response stream binding"));
        }
    }
    Ok(())
}

fn check_stdin(
    stdin: &Value,
    started: bool,
    run: &Execution<'_>,
    artifacts: &Artifacts<'_, '_>,
    contract: BackendContract,
    query: Option<&[u8]>,
) -> Result<bool> {
    let tag = kind(stdin)?;
    let structured = contract == BackendContract::StructuredV02;
    if tag == "absent" {
        shape(stdin, "stdin", &["kind"])?;
        if structured && started {
            return Err(invalid("backend source", "started without stdin"));
        }
        return Ok(false);
    }
    if !matches!(tag, "complete" | "prefix") {
        return Err(invalid("backend source", "stdin kind"));
    }
    let row = shape(stdin, "stdin", &["kind", "artifact"])?;
    let pin = text(row, "artifact")?;
    let complete = tag == "complete";
    let query_pin = run.inputs["query"];
    let mut format = None;
    if structured {
        if !started {
            return Err(invalid("backend source", "unstarted attempt"));
        }
        if !complete && matches!(run.attempt, Attempt::Completed) {
            return Err(invalid("backend source", "completed with stdin prefix"));
        }
        // Writing the last byte and confirming EOF are separate events. Both
        // full-length observations share the already verified query descriptor.
        if pin != query_pin {
            if complete {
                return Err(invalid("backend source", "stdin completeness"));
            }
            if artifacts.descriptor(pin)?.length >= artifacts.descriptor(query_pin)?.length {
                return Err(invalid("backend source", "stdin prefix length"));
            }
            format = Some(("raw-stream", "0.1"));
        }
    }
    let raw = artifacts.get(pin, format)?;
    let query = query.ok_or_else(|| ReviewError::MissingArtifact(query_pin.to_owned()))?;
    if raw.len() > 1_048_576 || !query.starts_with(raw) {
        return Err(invalid("backend source", "actual stdin"));
    }
    if complete && raw != query {
        return Err(invalid("backend source", "stdin completeness"));
    }
    Ok(complete)
}

fn boolean(row: &Members, key: &str) -> Result<bool> {
    match member(row, key) {
        Value::Bool(value) => Ok(*value),
        _ => Err(invalid("backend source", "boolean")),
    }
}

const STDOUT_LIMIT: usize = 4_194_304;
const STDERR_LIMIT: usize = 65_536;

struct Stream<'a> {
    pin: Option<&'a str>,
    length: usize,
    maximum: usize,
    complete: bool,
}

impl<'a> Stream<'a> {
    fn read(
        value: &'a Value,
        artifacts: &Artifacts<'_, '_>,
        maximum: usize,
        code: Option<&str>,
        limit_code: &str,
    ) -> Result<Self> {
        let tag = kind(value)?;
        let (pin, length) = match tag {
            "absent" => {
                shape(value, "stream", &["kind"])?;
                (None, 0)
            }
            "complete" | "prefix" => {
                let row = shape(value, "stream", &["kind", "artifact"])?;
                let pin = text(row, "artifact")?;
                let desc = artifacts.checked_descriptor(pin, Some(("raw-stream", "0.1")))?;
                (Some(pin), desc.length)
            }
            _ => return Err(invalid("backend source", "stream kind")),
        };
        if length > maximum
            || (code == Some(limit_code) && (tag != "prefix" || length != maximum))
            || (code.is_none() && tag != "complete")
        {
            return Err(invalid("backend source", "stream declaration"));
        }
        Ok(Self {
            pin,
            length,
            maximum,
            complete: tag == "complete",
        })
    }

    fn check_count(&self, observed: usize) -> Result<()> {
        if (self.pin.is_none() && observed != 0)
            || observed < self.length
            || (self.complete && observed != self.length)
            || (observed > self.maximum && self.length != self.maximum)
        {
            return Err(invalid("backend source", "stream length"));
        }
        Ok(())
    }

    fn bytes<'b>(&self, artifacts: &Artifacts<'_, 'b>) -> Result<&'b [u8]> {
        match self.pin {
            None => Ok(&[]),
            Some(pin) => artifacts.get(pin, None),
        }
    }
}

fn process_exit(value: &Value) -> Result<ProcessExit> {
    let tag = kind(value)?;
    if tag == "unavailable" {
        shape(value, "exit", &["kind"])?;
        return Ok(ProcessExit::Unavailable);
    }
    let row = shape(value, "exit", &["kind", "code"])?;
    let code = u32::try_from(decimal(text(row, "code")?, "exit code")?)
        .map_err(|_| ReviewError::Limit("exit code"))?;
    match tag {
        "exited" => Ok(ProcessExit::Exited(code)),
        "signaled" => Ok(ProcessExit::Signaled(code)),
        _ => Err(invalid("backend source", "exit kind")),
    }
}

fn failure_code(code: &str) -> Result<&'static str> {
    match code {
        "deadline" => Ok("deadline"),
        "memory" => Ok("memory"),
        "stdout-limit" => Ok("stdout-limit"),
        "stderr-limit" => Ok("stderr-limit"),
        "exit" => Ok("exit"),
        "protocol" => Ok("protocol"),
        "cleanup" => Ok("cleanup"),
        "tool-unavailable" => Ok("tool-unavailable"),
        _ => Err(invalid("backend source", "failure code")),
    }
}

fn failure_rank(code: &str) -> usize {
    [
        "deadline",
        "memory",
        "stdout-limit",
        "stderr-limit",
        "exit",
        "protocol",
        "cleanup",
        "tool-unavailable",
    ]
    .iter()
    .position(|candidate| *candidate == code)
    .expect("validated failure code")
}

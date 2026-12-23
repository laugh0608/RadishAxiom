//! ADR 0037 的双世界 `noninterference` 具体输入重放；不调用 SMT、进程或 Evidence gate。
use super::{
    Budget, ReplayError, ReplayLimits, ReplayProfile, ReplayResource as R, ReplayStage,
    ReplayUsage, Result, array, difference,
    engine::{Engine, Observation, Val},
    flat::Json,
    get, observe, scan, string, text,
};
use crate::{
    declarations::{Label, RecordType, ValueType},
    document::CanonicalDocument,
    json,
    obligations::{ObligationKind, ObligationSet, raw_digest},
    query::GeneratorIdentity,
    version::IrVersion,
};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

pub const NONINTERFERENCE_REPLAY_PROFILE: &str = "axiom-p4-noninterference-replay-v0.1";
pub const NONINTERFERENCE_REPLAY_ARTIFACT: &str = "axiom-p4-noninterference-replay-observation";
const RULE_NONINTERFERENCE_V0_1: &[u8] =
    include_bytes!("../../../../docs/query/p4-noninterference-replay-v0.1.md");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoninterferenceReplayProfile {
    PairV0_1,
}

impl NoninterferenceReplayProfile {
    pub fn from_id(id: &str) -> Result<Self> {
        match id {
            NONINTERFERENCE_REPLAY_PROFILE => Ok(Self::PairV0_1),
            _ => Err(ReplayError::UnsupportedProfile),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PairV0_1 => NONINTERFERENCE_REPLAY_PROFILE,
        }
    }

    pub(crate) fn observation_version(self) -> &'static str {
        match self {
            Self::PairV0_1 => "0.1",
        }
    }

    pub(crate) fn rule_bytes(self) -> &'static [u8] {
        match self {
            Self::PairV0_1 => RULE_NONINTERFERENCE_V0_1,
        }
    }
}

#[derive(Clone, Copy)]
pub struct NoninterferenceReplayInput<'a> {
    pub document: &'a CanonicalDocument,
    pub obligations: &'a ObligationSet,
    pub obligation_id: &'a str,
    pub generator: &'a GeneratorIdentity,
    pub world_left: &'a [u8],
    pub world_right: &'a [u8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoninterferenceReplayOutcome {
    InputRejected,
    PreRejected,
    PairNotPublicEquivalent,
    TargetNotViolated,
    TargetViolated,
}

pub struct NoninterferenceReplayObservation {
    bytes: Vec<u8>,
    result: Vec<u8>,
    digest: String,
    usage: ReplayUsage,
    outcome: NoninterferenceReplayOutcome,
    pub(crate) summary: PairSummary,
}

// 本机文本只读固定原因、方向与计数。即使规范观察含公开键、路径和字段值，
// 也不把这些由输入决定的字符串传给终端。该视图不参与规范编码或缩减比较。
#[derive(Clone, Copy)]
pub(crate) enum PairSummary {
    Rejected {
        side: &'static str,
        reason: &'static str,
    },
    NotEquivalent {
        reason: &'static str,
    },
    Termination {
        left_ok: bool,
        right_ok: bool,
    },
    Presence {
        left_present: bool,
        right_present: bool,
    },
    Value {
        values_redacted: bool,
    },
    Compared {
        program_ok: bool,
        changed_locations: usize,
    },
}

impl NoninterferenceReplayObservation {
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn result_bytes(&self) -> &[u8] {
        &self.result
    }

    pub fn artifact_digest(&self) -> &str {
        &self.digest
    }

    pub fn usage(&self) -> &ReplayUsage {
        &self.usage
    }

    pub fn outcome(&self) -> NoninterferenceReplayOutcome {
        self.outcome
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

struct ChangedSensitive<'a> {
    interface: &'a str,
    key: Vec<usize>,
    path: Vec<String>,
}

struct PublicMismatch<'a> {
    interface: &'a str,
    reason: &'static str,
    key: Vec<usize>,
    path: Vec<String>,
}

enum PairResult<'a> {
    InputRejected {
        side: Side,
        observation: Observation<'a>,
    },
    PreRejected {
        side: Side,
        observation: Observation<'a>,
    },
    NotPublicEquivalent(PublicMismatch<'a>),
    TerminationMismatch {
        contract: &'a str,
        left_ok: bool,
        right_ok: bool,
        cause_side: Side,
        cause: usize,
    },
    RowPresenceMismatch {
        contract: &'a str,
        output: &'a str,
        key_side: Side,
        key: Vec<usize>,
        left_present: bool,
        right_present: bool,
    },
    FieldValueMismatch {
        contract: &'a str,
        output: &'a str,
        key: Vec<usize>,
        path: Vec<String>,
        field_label: &'static str,
        values_redacted: bool,
        left_value: Option<usize>,
        right_value: Option<usize>,
    },
    BothFailed {
        contract: &'a str,
        left_cause: usize,
        right_cause: usize,
        changed_sensitive: Vec<ChangedSensitive<'a>>,
    },
    Holds {
        contract: &'a str,
        outputs_checked: Vec<&'a str>,
        changed_sensitive: Vec<ChangedSensitive<'a>>,
    },
}

impl PairResult<'_> {
    fn summary(&self) -> Result<PairSummary> {
        Ok(match self {
            Self::InputRejected { side, observation } | Self::PreRejected { side, observation } => {
                PairSummary::Rejected {
                    side: side.as_str(),
                    reason: observation
                        .reason()
                        .ok_or(ReplayError::Internal("missing rejection reason"))?,
                }
            }
            Self::NotPublicEquivalent(diff) => PairSummary::NotEquivalent {
                reason: diff.reason,
            },
            Self::TerminationMismatch {
                left_ok, right_ok, ..
            } => PairSummary::Termination {
                left_ok: *left_ok,
                right_ok: *right_ok,
            },
            Self::RowPresenceMismatch {
                left_present,
                right_present,
                ..
            } => PairSummary::Presence {
                left_present: *left_present,
                right_present: *right_present,
            },
            Self::FieldValueMismatch {
                values_redacted, ..
            } => PairSummary::Value {
                values_redacted: *values_redacted,
            },
            Self::BothFailed {
                changed_sensitive, ..
            }
            | Self::Holds {
                changed_sensitive, ..
            } => PairSummary::Compared {
                program_ok: matches!(self, Self::Holds { .. }),
                changed_locations: changed_sensitive.len(),
            },
        })
    }
}

pub fn replay_noninterference(
    profile: NoninterferenceReplayProfile,
    input: NoninterferenceReplayInput<'_>,
    limits: ReplayLimits,
) -> Result<NoninterferenceReplayObservation> {
    match profile {
        NoninterferenceReplayProfile::PairV0_1 => {}
    }
    if input.document.version() != IrVersion::V0_2 {
        return Err(ReplayError::UnsupportedIrVersion(input.document.version()));
    }
    let ir_raw = raw_digest(input.document.canonical_bytes());
    if input.obligations.ir_artifact() != ir_raw
        || input.obligations.ir_document_digest() != input.document.document_id()
    {
        return Err(ReplayError::BindingMismatch);
    }
    let target = input
        .obligations
        .obligations()
        .iter()
        .find(|o| o.id() == input.obligation_id)
        .ok_or_else(|| ReplayError::UnknownObligation(input.obligation_id.into()))?;
    if target.kind().expectation() != "prove" {
        return Err(ReplayError::NotProve(target.id().into()));
    }
    if target.kind() != ObligationKind::Noninterference {
        return Err(ReplayError::UnsupportedKind(target.kind()));
    }
    let ir =
        json::parse(input.document.canonical_bytes(), limits.ir_json).map_err(ReplayError::Json)?;
    let definition =
        json::parse(target.canonical_definition(), limits.ir_json).map_err(ReplayError::Json)?;
    let mut b = Budget::new(limits);
    scan(&ir, ReplayProfile::MapFilterJoinGroupV0_3, &mut b)?;

    let contract_id = text(get(&definition, "subject"), "id");
    let contract_def = array(get(&ir, "contracts"))
        .iter()
        .find(|c| text(c, "id") == contract_id)
        .map(|c| get(c, "definition"))
        .ok_or(ReplayError::Internal("P2 noninterference contract"))?;
    let raw_inputs = array(get(contract_def, "inputs"));
    let raw_outputs = array(get(contract_def, "outputs"));
    b.charge(
        R::ValueCells,
        raw_inputs
            .len()
            .checked_add(raw_outputs.len())
            .ok_or_else(|| b.error(R::ValueCells))?,
    )?;
    let contract_inputs: BTreeSet<&str> = raw_inputs.iter().map(string).collect();
    let contract_outputs: Vec<&str> = raw_outputs.iter().map(string).collect();

    b.stage = ReplayStage::World;
    b.charge(R::WorldBytes, input.world_left.len())?;
    b.charge(R::WorldBytes, input.world_right.len())?;
    let (left_world_json, left_root) = Json::parse(input.world_left, &mut b)?;
    let (right_world_json, right_root) = Json::parse(input.world_right, &mut b)?;

    b.stage = ReplayStage::Input;
    let mut left = Engine::new(input.document, &ir, &definition, target.kind(), &mut b)?;
    let mut right = Engine::new(input.document, &ir, &definition, target.kind(), &mut b)?;

    let (pair_result, outcome) = evaluate_pair(
        &mut left,
        &left_world_json,
        left_root,
        &mut right,
        &right_world_json,
        right_root,
        contract_id,
        &contract_inputs,
        &contract_outputs,
        &mut b,
    )?;
    drop(left_world_json);
    drop(right_world_json);

    let mut out = Json::new();
    b.stage = ReplayStage::Output;
    let result_id = pair_result_json(&pair_result, &left, &right, &mut out, &mut b)?;
    let source = out.str_object(&[("kind", "provided-world-pair")], &mut b)?;
    let binding = out.str_object(
        &[
            ("ir_artifact", &ir_raw),
            ("ir_document_digest", input.document.document_id()),
            (
                "obligation_set_artifact",
                input.obligations.artifact_digest(),
            ),
            ("obligation", input.obligation_id),
            (
                "semantics_digest",
                &format!("sha256:{}", input.document.version().semantics_sha256()),
            ),
            ("generator", input.generator.source_digest()),
        ],
        &mut b,
    )?;
    let fields = vec![
        ("format", out.s(NONINTERFERENCE_REPLAY_ARTIFACT, &mut b)?),
        ("version", out.s(profile.observation_version(), &mut b)?),
        ("profile", out.s(profile.as_str(), &mut b)?),
        (
            "rule_digest",
            out.s(&raw_digest(profile.rule_bytes()), &mut b)?,
        ),
        ("binding", binding),
        ("source", source),
        (
            "left_world_raw_digest",
            out.s(&raw_digest(input.world_left), &mut b)?,
        ),
        (
            "right_world_raw_digest",
            out.s(&raw_digest(input.world_right), &mut b)?,
        ),
    ];
    let (bytes, result, digest, usage) = observe::finish_envelope(out, result_id, fields, &mut b)?;
    Ok(NoninterferenceReplayObservation {
        bytes,
        result,
        digest,
        usage,
        outcome,
        summary: pair_result.summary()?,
    })
}

pub fn check_noninterference_replay(
    bytes: &[u8],
    profile: NoninterferenceReplayProfile,
    input: NoninterferenceReplayInput<'_>,
    limits: ReplayLimits,
) -> Result<NoninterferenceReplayObservation> {
    if bytes.len() > limits.output_bytes {
        return Err(ReplayError::ResourceLimit {
            stage: ReplayStage::Output,
            resource: R::OutputBytes,
        });
    }
    let observed = replay_noninterference(profile, input, limits)?;
    if bytes != observed.canonical_bytes() {
        return Err(ReplayError::NonCanonicalObservation {
            offset: difference(bytes, observed.canonical_bytes()),
        });
    }
    Ok(observed)
}

#[allow(clippy::too_many_arguments)]
fn evaluate_pair<'a>(
    left: &mut Engine<'a>,
    left_world: &Json,
    left_root: usize,
    right: &mut Engine<'a>,
    right_world: &Json,
    right_root: usize,
    contract_id: &'a str,
    contract_inputs: &BTreeSet<&'a str>,
    contract_outputs: &[&'a str],
    b: &mut Budget,
) -> Result<(PairResult<'a>, NoninterferenceReplayOutcome)> {
    b.stage = ReplayStage::Input;
    if let Some(observation) = left.read_inputs(left_world, left_root, b)? {
        return Ok((
            PairResult::InputRejected {
                side: Side::Left,
                observation,
            },
            NoninterferenceReplayOutcome::InputRejected,
        ));
    }
    if let Some(observation) = right.read_inputs(right_world, right_root, b)? {
        return Ok((
            PairResult::InputRejected {
                side: Side::Right,
                observation,
            },
            NoninterferenceReplayOutcome::InputRejected,
        ));
    }

    if let Some(observation) = left.check_pre(b)? {
        return Ok((
            PairResult::PreRejected {
                side: Side::Left,
                observation,
            },
            NoninterferenceReplayOutcome::PreRejected,
        ));
    }
    if let Some(observation) = right.check_pre(b)? {
        return Ok((
            PairResult::PreRejected {
                side: Side::Right,
                observation,
            },
            NoninterferenceReplayOutcome::PreRejected,
        ));
    }

    b.stage = ReplayStage::Evaluation;
    let changed_sensitive = match check_public_equivalence(left, right, contract_inputs, b)? {
        Ok(changed) => changed,
        Err(mismatch) => {
            return Ok((
                PairResult::NotPublicEquivalent(mismatch),
                NoninterferenceReplayOutcome::PairNotPublicEquivalent,
            ));
        }
    };

    left.eval_nodes(b)?;
    right.eval_nodes(b)?;

    let left_fault = left.first_program_fault();
    let right_fault = right.first_program_fault();
    match (left_fault, right_fault) {
        (Some(cause), None) => Ok((
            PairResult::TerminationMismatch {
                contract: contract_id,
                left_ok: false,
                right_ok: true,
                cause_side: Side::Left,
                cause,
            },
            NoninterferenceReplayOutcome::TargetViolated,
        )),
        (None, Some(cause)) => Ok((
            PairResult::TerminationMismatch {
                contract: contract_id,
                left_ok: true,
                right_ok: false,
                cause_side: Side::Right,
                cause,
            },
            NoninterferenceReplayOutcome::TargetViolated,
        )),
        (Some(left_cause), Some(right_cause)) => Ok((
            PairResult::BothFailed {
                contract: contract_id,
                left_cause,
                right_cause,
                changed_sensitive,
            },
            NoninterferenceReplayOutcome::TargetNotViolated,
        )),
        (None, None) => {
            if let Some(violation) = compare_outputs(left, right, contract_id, contract_outputs, b)?
            {
                return Ok((violation, NoninterferenceReplayOutcome::TargetViolated));
            }
            Ok((
                PairResult::Holds {
                    contract: contract_id,
                    outputs_checked: contract_outputs.to_vec(),
                    changed_sensitive,
                },
                NoninterferenceReplayOutcome::TargetNotViolated,
            ))
        }
    }
}

fn values_equal_across(
    left: &Engine<'_>,
    a: usize,
    right: &Engine<'_>,
    c: usize,
    b: &mut Budget,
) -> Result<bool> {
    b.charge(R::ValueCells, 1)?;
    let mut stack = vec![(a, c)];
    while let Some((lv, rv)) = stack.pop() {
        b.step()?;
        match (&left.values[lv], &right.values[rv]) {
            (Val::None, Val::None) => {}
            (Val::Some(x), Val::Some(y)) => {
                b.charge(R::ValueCells, 1)?;
                stack.push((*x, *y));
            }
            (Val::None, Val::Some(_)) | (Val::Some(_), Val::None) => return Ok(false),
            (Val::Record(lt, lf), Val::Record(rt, rf)) if lt == rt && lf.len() == rf.len() => {
                b.charge(R::ValueCells, lf.len())?;
                for (&x, &y) in lf.iter().zip(rf.iter()).rev() {
                    stack.push((x, y));
                }
            }
            _ => {
                if left.scalar_cmp_across(lv, right, rv, b)? != Ordering::Equal {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

fn type_contains_sensitive(
    root: &ValueType,
    records: &BTreeMap<&str, &RecordType>,
    b: &mut Budget,
) -> Result<bool> {
    b.charge(R::ValueCells, 1)?;
    let mut stack = vec![root];
    while let Some(ty) = stack.pop() {
        b.step()?;
        match ty {
            ValueType::Option { inner } => {
                b.charge(R::ValueCells, 1)?;
                stack.push(inner);
            }
            ValueType::Record { record_type } => {
                let fields = &records[record_type.as_str()].fields;
                b.charge(R::ValueCells, fields.len())?;
                for f in fields {
                    if f.label == Label::Sensitive {
                        return Ok(true);
                    }
                    stack.push(&f.value_type);
                }
            }
            _ => {}
        }
    }
    Ok(false)
}

fn first_raw_field_diff(
    left: &Engine<'_>,
    left_row: usize,
    right: &Engine<'_>,
    right_row: usize,
    record_type: &str,
    b: &mut Budget,
) -> Result<Option<Vec<String>>> {
    enum Task<'a> {
        Record(usize, usize, &'a str),
        Value(usize, usize, &'a ValueType),
        Push(&'a str),
        Pop,
    }
    b.charge(R::ValueCells, 1)?;
    let mut stack = vec![Task::Record(left_row, right_row, record_type)];
    let mut path: Vec<&str> = Vec::new();
    while let Some(task) = stack.pop() {
        b.step()?;
        match task {
            Task::Push(name) => {
                b.charge(R::ValueCells, 1)?;
                path.push(name);
            }
            Task::Pop => {
                path.pop();
            }
            Task::Record(lv, rv, rty) => {
                let (Val::Record(_, lf), Val::Record(_, rf)) =
                    (&left.values[lv], &right.values[rv])
                else {
                    return Err(ReplayError::Internal("record pair"));
                };
                let decl = &left.records[rty].fields;
                b.charge(
                    R::ValueCells,
                    decl.len()
                        .checked_mul(3)
                        .ok_or_else(|| b.error(R::ValueCells))?,
                )?;
                for ((&l_id, &r_id), f) in lf.iter().zip(rf.iter()).zip(decl.iter()).rev() {
                    stack.push(Task::Pop);
                    stack.push(Task::Value(l_id, r_id, &f.value_type));
                    stack.push(Task::Push(&f.name));
                }
            }
            Task::Value(lv, rv, ty) => match ty {
                ValueType::Record { record_type } => {
                    b.charge(R::ValueCells, 1)?;
                    stack.push(Task::Record(lv, rv, record_type));
                }
                ValueType::Option { inner } => match (&left.values[lv], &right.values[rv]) {
                    (Val::None, Val::None) => {}
                    (Val::Some(x), Val::Some(y)) => {
                        b.charge(R::ValueCells, 1)?;
                        stack.push(Task::Value(*x, *y, inner));
                    }
                    (Val::None, Val::Some(_)) | (Val::Some(_), Val::None) => {
                        return Ok(Some(copy_path(&path, b)?));
                    }
                    _ => return Err(ReplayError::Internal("option pair")),
                },
                _ => {
                    if left.scalar_cmp_across(lv, right, rv, b)? != Ordering::Equal {
                        return Ok(Some(copy_path(&path, b)?));
                    }
                }
            },
        }
    }
    Ok(None)
}

fn check_public_equivalence<'a>(
    left: &Engine<'a>,
    right: &Engine<'a>,
    contract_inputs: &BTreeSet<&'a str>,
    b: &mut Budget,
) -> Result<std::result::Result<Vec<ChangedSensitive<'a>>, PublicMismatch<'a>>> {
    let mut changed_sensitive = Vec::new();
    for (&(kind, port), &node_id) in &left.interfaces {
        if kind != "input" {
            continue;
        }
        b.step()?;
        let in_scope = contract_inputs.contains(port);
        let table = left.table_type(node_id);
        let left_rows = &left.computed[node_id].rows;
        let right_rows = &right.computed[node_id].rows;
        if left_rows.len() != right_rows.len() {
            return Ok(Err(PublicMismatch {
                interface: port,
                reason: if in_scope {
                    "row-count"
                } else {
                    "undeclared-input-mismatch"
                },
                key: Vec::new(),
                path: Vec::new(),
            }));
        }
        for (&l_row, &r_row) in left_rows.iter().zip(right_rows.iter()) {
            b.step()?;
            let left_key = left.key(l_row, table, b)?;
            let right_key = right.key(r_row, table, b)?;
            if left.key_cmp_across(&left_key, right, &right_key, b)? != Ordering::Equal {
                return Ok(Err(PublicMismatch {
                    interface: port,
                    reason: if in_scope {
                        "key-mismatch"
                    } else {
                        "undeclared-input-mismatch"
                    },
                    key: left_key,
                    path: Vec::new(),
                }));
            }
            if !in_scope {
                if let Some(path) =
                    first_raw_field_diff(left, l_row, right, r_row, table.record_type.as_str(), b)?
                {
                    return Ok(Err(PublicMismatch {
                        interface: port,
                        reason: "undeclared-input-mismatch",
                        key: left_key,
                        path,
                    }));
                }
                continue;
            }
            enum Task<'a> {
                Record(usize, usize, &'a str),
                PublicValue(usize, usize, &'a ValueType),
                SensitiveValue(usize, usize),
                Push(&'a str),
                Pop,
            }
            b.charge(R::ValueCells, 1)?;
            let mut stack = vec![Task::Record(l_row, r_row, table.record_type.as_str())];
            let mut path: Vec<&str> = Vec::new();
            while let Some(task) = stack.pop() {
                b.step()?;
                match task {
                    Task::Push(name) => {
                        b.charge(R::ValueCells, 1)?;
                        path.push(name);
                    }
                    Task::Pop => {
                        path.pop();
                    }
                    Task::Record(lv, rv, rty) => {
                        let (Val::Record(_, lf), Val::Record(_, rf)) =
                            (&left.values[lv], &right.values[rv])
                        else {
                            return Err(ReplayError::Internal("record pair"));
                        };
                        let decl = &left.records[rty].fields;
                        b.charge(
                            R::ValueCells,
                            decl.len()
                                .checked_mul(3)
                                .ok_or_else(|| b.error(R::ValueCells))?,
                        )?;
                        for ((&l_id, &r_id), f) in lf.iter().zip(rf.iter()).zip(decl.iter()).rev() {
                            stack.push(Task::Pop);
                            if f.label == Label::Sensitive {
                                stack.push(Task::SensitiveValue(l_id, r_id));
                            } else {
                                stack.push(Task::PublicValue(l_id, r_id, &f.value_type));
                            }
                            stack.push(Task::Push(&f.name));
                        }
                    }
                    Task::SensitiveValue(lv, rv) => {
                        if !values_equal_across(left, lv, right, rv, b)? {
                            let owned_path = copy_path(&path, b)?;
                            b.charge(R::ValueCells, left_key.len().saturating_add(1))?;
                            changed_sensitive.push(ChangedSensitive {
                                interface: port,
                                key: left_key.clone(),
                                path: owned_path,
                            });
                        }
                    }
                    Task::PublicValue(lv, rv, ty) => match ty {
                        ValueType::Record { record_type } => {
                            b.charge(R::ValueCells, 1)?;
                            stack.push(Task::Record(lv, rv, record_type));
                        }
                        ValueType::Option { inner } => {
                            match (&left.values[lv], &right.values[rv]) {
                                (Val::None, Val::None) => {}
                                (Val::Some(x), Val::Some(y)) => {
                                    b.charge(R::ValueCells, 1)?;
                                    stack.push(Task::PublicValue(*x, *y, inner));
                                }
                                (Val::None, Val::Some(_)) | (Val::Some(_), Val::None) => {
                                    return Ok(Err(PublicMismatch {
                                        interface: port,
                                        reason: "public-field-mismatch",
                                        key: left_key,
                                        path: copy_path(&path, b)?,
                                    }));
                                }
                                _ => return Err(ReplayError::Internal("option pair")),
                            }
                        }
                        _ => {
                            if left.scalar_cmp_across(lv, right, rv, b)? != Ordering::Equal {
                                return Ok(Err(PublicMismatch {
                                    interface: port,
                                    reason: "public-field-mismatch",
                                    key: left_key,
                                    path: copy_path(&path, b)?,
                                }));
                            }
                        }
                    },
                }
            }
        }
    }
    Ok(Ok(changed_sensitive))
}

fn compare_outputs<'a>(
    left: &Engine<'a>,
    right: &Engine<'a>,
    contract_id: &'a str,
    contract_outputs: &[&'a str],
    b: &mut Budget,
) -> Result<Option<PairResult<'a>>> {
    for &output_name in contract_outputs {
        b.step()?;
        let node_id = left.interfaces[&("output", output_name)];
        let table = left.table_type(node_id);
        let left_rows = &left.computed[node_id].rows;
        let right_rows = &right.computed[node_id].rows;

        // Pass 1: 规范主键归并核对行存在性。
        let (mut li, mut ri) = (0usize, 0usize);
        while li < left_rows.len() && ri < right_rows.len() {
            b.step()?;
            let lk = left.key(left_rows[li], table, b)?;
            let rk = right.key(right_rows[ri], table, b)?;
            match left.key_cmp_across(&lk, right, &rk, b)? {
                Ordering::Less => {
                    return Ok(Some(PairResult::RowPresenceMismatch {
                        contract: contract_id,
                        output: output_name,
                        key_side: Side::Left,
                        key: lk,
                        left_present: true,
                        right_present: false,
                    }));
                }
                Ordering::Greater => {
                    return Ok(Some(PairResult::RowPresenceMismatch {
                        contract: contract_id,
                        output: output_name,
                        key_side: Side::Right,
                        key: rk,
                        left_present: false,
                        right_present: true,
                    }));
                }
                Ordering::Equal => {
                    li += 1;
                    ri += 1;
                }
            }
        }
        if li < left_rows.len() {
            let lk = left.key(left_rows[li], table, b)?;
            return Ok(Some(PairResult::RowPresenceMismatch {
                contract: contract_id,
                output: output_name,
                key_side: Side::Left,
                key: lk,
                left_present: true,
                right_present: false,
            }));
        }
        if ri < right_rows.len() {
            let rk = right.key(right_rows[ri], table, b)?;
            return Ok(Some(PairResult::RowPresenceMismatch {
                contract: contract_id,
                output: output_name,
                key_side: Side::Right,
                key: rk,
                left_present: false,
                right_present: true,
            }));
        }

        // Pass 2: 对全部共有主键按规范字段序深度优先核对全字段值（含脱敏）。
        for (&l_row, &r_row) in left_rows.iter().zip(right_rows.iter()) {
            b.step()?;
            enum Task<'a> {
                Record(usize, usize, &'a str),
                PublicValue(usize, usize, &'a ValueType),
                SensitiveValue(usize, usize),
                Push(&'a str),
                Pop,
            }
            b.charge(R::ValueCells, 1)?;
            let mut stack = vec![Task::Record(l_row, r_row, table.record_type.as_str())];
            let mut path: Vec<&str> = Vec::new();
            while let Some(task) = stack.pop() {
                b.step()?;
                match task {
                    Task::Push(name) => {
                        b.charge(R::ValueCells, 1)?;
                        path.push(name);
                    }
                    Task::Pop => {
                        path.pop();
                    }
                    Task::Record(lv, rv, rty) => {
                        let (Val::Record(_, lf), Val::Record(_, rf)) =
                            (&left.values[lv], &right.values[rv])
                        else {
                            return Err(ReplayError::Internal("output record pair"));
                        };
                        let decl = &left.records[rty].fields;
                        b.charge(
                            R::ValueCells,
                            decl.len()
                                .checked_mul(3)
                                .ok_or_else(|| b.error(R::ValueCells))?,
                        )?;
                        for ((&l_id, &r_id), f) in lf.iter().zip(rf.iter()).zip(decl.iter()).rev() {
                            stack.push(Task::Pop);
                            if f.label == Label::Sensitive {
                                stack.push(Task::SensitiveValue(l_id, r_id));
                            } else {
                                stack.push(Task::PublicValue(l_id, r_id, &f.value_type));
                            }
                            stack.push(Task::Push(&f.name));
                        }
                    }
                    Task::SensitiveValue(lv, rv) => {
                        if !values_equal_across(left, lv, right, rv, b)? {
                            let key = left.key(l_row, table, b)?;
                            return Ok(Some(PairResult::FieldValueMismatch {
                                contract: contract_id,
                                output: output_name,
                                key,
                                path: copy_path(&path, b)?,
                                field_label: "sensitive",
                                values_redacted: true,
                                left_value: None,
                                right_value: None,
                            }));
                        }
                    }
                    Task::PublicValue(lv, rv, ty) => match ty {
                        ValueType::Record { record_type } => {
                            b.charge(R::ValueCells, 1)?;
                            stack.push(Task::Record(lv, rv, record_type));
                        }
                        ValueType::Option { inner } => {
                            match (&left.values[lv], &right.values[rv]) {
                                (Val::None, Val::None) => {}
                                (Val::Some(x), Val::Some(y)) => {
                                    b.charge(R::ValueCells, 1)?;
                                    stack.push(Task::PublicValue(*x, *y, inner));
                                }
                                (Val::None, Val::Some(_)) | (Val::Some(_), Val::None) => {
                                    let key = left.key(l_row, table, b)?;
                                    let redacted = type_contains_sensitive(ty, &left.records, b)?;
                                    return Ok(Some(PairResult::FieldValueMismatch {
                                        contract: contract_id,
                                        output: output_name,
                                        key,
                                        path: copy_path(&path, b)?,
                                        field_label: "public",
                                        values_redacted: redacted,
                                        left_value: if redacted { None } else { Some(lv) },
                                        right_value: if redacted { None } else { Some(rv) },
                                    }));
                                }
                                _ => return Err(ReplayError::Internal("output option pair")),
                            }
                        }
                        _ => {
                            if left.scalar_cmp_across(lv, right, rv, b)? != Ordering::Equal {
                                let key = left.key(l_row, table, b)?;
                                return Ok(Some(PairResult::FieldValueMismatch {
                                    contract: contract_id,
                                    output: output_name,
                                    key,
                                    path: copy_path(&path, b)?,
                                    field_label: "public",
                                    values_redacted: false,
                                    left_value: Some(lv),
                                    right_value: Some(rv),
                                }));
                            }
                        }
                    },
                }
            }
        }
    }
    Ok(None)
}

fn copy_path(path: &[&str], b: &mut Budget) -> Result<Vec<String>> {
    let bytes = path
        .iter()
        .try_fold(0usize, |n, s| n.checked_add(s.len()))
        .ok_or_else(|| b.error(R::PathBytes))?;
    b.charge(R::PathBytes, bytes)?;
    b.charge(R::ValueCells, path.len())?;
    path.iter().map(|s| b.copy(s)).collect()
}

fn changed_sensitive_json(
    items: &[ChangedSensitive<'_>],
    left: &Engine<'_>,
    j: &mut Json,
    b: &mut Budget,
) -> Result<usize> {
    b.charge(R::ValueCells, items.len())?;
    let mut entries = Vec::with_capacity(items.len());
    for item in items {
        b.step()?;
        let iface = j.s(item.interface, b)?;
        let key = left.values_json(&item.key, j, b)?;
        let path = observe::strings(&item.path, j, b)?;
        entries.push(j.obj(vec![("interface", iface), ("key", key), ("path", path)], b)?);
    }
    j.arr(entries, b)
}

fn pair_result_json(
    result: &PairResult<'_>,
    left: &Engine<'_>,
    right: &Engine<'_>,
    j: &mut Json,
    b: &mut Budget,
) -> Result<usize> {
    let fields = match result {
        PairResult::InputRejected { side, observation } => {
            let Observation::Input {
                interface,
                rows,
                path,
                reason,
            } = observation
            else {
                return Err(ReplayError::Internal("input rejected observation"));
            };
            vec![
                ("kind", j.s("input-rejected", b)?),
                ("side", j.s(side.as_str(), b)?),
                ("interface", j.s(interface, b)?),
                ("rows", observe::numbers(rows, j, b)?),
                ("path", observe::strings(path, j, b)?),
                ("reason", j.s(reason, b)?),
            ]
        }
        PairResult::PreRejected { side, observation } => {
            let Observation::Pre {
                contract,
                reason,
                location,
                ..
            } = observation
            else {
                return Err(ReplayError::Internal("pre rejected observation"));
            };
            let engine = match side {
                Side::Left => left,
                Side::Right => right,
            };
            vec![
                ("kind", j.s("pre-rejected", b)?),
                ("side", j.s(side.as_str(), b)?),
                ("contract", j.s(contract, b)?),
                ("reason", j.s(reason, b)?),
                ("location", engine.location_json(*location, j, b)?),
            ]
        }
        PairResult::NotPublicEquivalent(m) => vec![
            ("kind", j.s("pair-not-public-equivalent", b)?),
            ("interface", j.s(m.interface, b)?),
            ("reason", j.s(m.reason, b)?),
            ("key", left.values_json(&m.key, j, b)?),
            ("path", observe::strings(&m.path, j, b)?),
        ],
        PairResult::TerminationMismatch {
            contract,
            left_ok,
            right_ok,
            cause_side,
            cause,
        } => {
            let engine = match cause_side {
                Side::Left => left,
                Side::Right => right,
            };
            let wf = vec![
                ("kind", j.s("noninterference", b)?),
                ("contract", j.s(contract, b)?),
                ("reason", j.s("termination-mismatch", b)?),
                ("left_ok", j.boolean(*left_ok, b)?),
                ("right_ok", j.boolean(*right_ok, b)?),
                ("cause", engine.cause_json(*cause, j, b)?),
            ];
            let witness = j.obj(wf, b)?;
            vec![("kind", j.s("target-violated", b)?), ("witness", witness)]
        }
        PairResult::RowPresenceMismatch {
            contract,
            output,
            key_side,
            key,
            left_present,
            right_present,
        } => {
            let engine = match key_side {
                Side::Left => left,
                Side::Right => right,
            };
            let wf = vec![
                ("kind", j.s("noninterference", b)?),
                ("contract", j.s(contract, b)?),
                ("reason", j.s("row-presence-mismatch", b)?),
                ("output", j.s(output, b)?),
                ("key", engine.values_json(key, j, b)?),
                ("left_present", j.boolean(*left_present, b)?),
                ("right_present", j.boolean(*right_present, b)?),
            ];
            let witness = j.obj(wf, b)?;
            vec![("kind", j.s("target-violated", b)?), ("witness", witness)]
        }
        PairResult::FieldValueMismatch {
            contract,
            output,
            key,
            path,
            field_label,
            values_redacted,
            left_value,
            right_value,
        } => {
            let mut wf = vec![
                ("kind", j.s("noninterference", b)?),
                ("contract", j.s(contract, b)?),
                ("reason", j.s("field-value-mismatch", b)?),
                ("output", j.s(output, b)?),
                ("key", left.values_json(key, j, b)?),
                ("path", observe::strings(path, j, b)?),
                ("field_label", j.s(field_label, b)?),
                ("values_redacted", j.boolean(*values_redacted, b)?),
            ];
            if !values_redacted {
                let lv = left_value.ok_or(ReplayError::Internal("left value witness"))?;
                let rv = right_value.ok_or(ReplayError::Internal("right value witness"))?;
                wf.push(("left_value", left.any_value_json(lv, j, b)?));
                wf.push(("right_value", right.any_value_json(rv, j, b)?));
            }
            let witness = j.obj(wf, b)?;
            vec![("kind", j.s("target-violated", b)?), ("witness", witness)]
        }
        PairResult::BothFailed {
            contract,
            left_cause,
            right_cause,
            changed_sensitive,
        } => {
            let of = vec![
                ("kind", j.s("noninterference", b)?),
                ("contract", j.s(contract, b)?),
                ("program_ok", j.boolean(false, b)?),
                ("left_cause", left.cause_json(*left_cause, j, b)?),
                ("right_cause", right.cause_json(*right_cause, j, b)?),
                (
                    "changed_sensitive_locations",
                    changed_sensitive_json(changed_sensitive, left, j, b)?,
                ),
            ];
            let obs = j.obj(of, b)?;
            vec![
                ("kind", j.s("target-not-violated", b)?),
                ("observation", obs),
            ]
        }
        PairResult::Holds {
            contract,
            outputs_checked,
            changed_sensitive,
        } => {
            b.charge(R::ValueCells, outputs_checked.len())?;
            let outs = outputs_checked
                .iter()
                .map(|o| j.s(o, b))
                .collect::<Result<Vec<_>>>()?;
            let outs_arr = j.arr(outs, b)?;
            let of = vec![
                ("kind", j.s("noninterference", b)?),
                ("contract", j.s(contract, b)?),
                ("program_ok", j.boolean(true, b)?),
                ("outputs_checked", outs_arr),
                (
                    "changed_sensitive_locations",
                    changed_sensitive_json(changed_sensitive, left, j, b)?,
                ),
            ];
            let obs = j.obj(of, b)?;
            vec![
                ("kind", j.s("target-not-violated", b)?),
                ("observation", obs),
            ]
        }
    };
    j.obj(fields, b)
}

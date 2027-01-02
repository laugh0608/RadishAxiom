//! ADR 0026 的有限具体目标重放；不调用 SMT、进程或 Evidence gate。
mod arithmetic;
mod budget;
pub(crate) mod conflict;
pub(crate) mod diagnosis;
mod engine;
mod flat;
mod group;
pub(crate) mod handoff;
mod input;
mod join;
mod noninterference;
mod observe;
pub(crate) mod original_guarantees;
pub(crate) mod preview;
mod reduction;
mod target;
#[cfg(test)]
pub(crate) mod tests;

use crate::{
    document::CanonicalDocument,
    json::{self, JsonError, JsonLimits, Value},
    obligations::{ObligationKind, ObligationSet, raw_digest},
    query::{GeneratorIdentity, QueryProfile},
    solver::{
        BoundModelWorldCandidate, BoundRequest, BoundSatModel, ModelWorldCandidate, SatModel,
        SlotModelWorldCandidate, SlotSatModel, SlotSolverRequest, SolverError, SolverRequest,
        check_candidate,
    },
    version::IrVersion,
};
pub(crate) use budget::Budget;
pub use diagnosis::{
    DiagnosedReplay, OutputReference, ReferenceState, RowDiagnosis, RowIssue, RowViolation,
};
use flat::Json;
pub(crate) use noninterference::PairSummary;
pub use noninterference::{
    NONINTERFERENCE_REPLAY_ARTIFACT, NONINTERFERENCE_REPLAY_PROFILE, NoninterferenceReplayInput,
    NoninterferenceReplayObservation, NoninterferenceReplayOutcome, NoninterferenceReplayProfile,
    check_noninterference_replay, replay_noninterference,
};
pub use reduction::{
    NoninterferenceWitnessReduction, ReducedNoninterferenceWitness, ReducedWitness, ReductionError,
    ReductionLimits, WitnessReduction, reduce_noninterference_witness, reduce_witness,
};
use std::fmt;

pub const REPLAY_PROFILE: &str = "axiom-p4-map-filter-replay-v0.1";
pub const REPLAY_PROFILE_V0_2: &str = "axiom-p4-map-filter-join-replay-v0.2";
pub const REPLAY_PROFILE_V0_3: &str = "axiom-p4-map-filter-join-group-replay-v0.3";
pub const REPLAY_ARTIFACT: &str = "axiom-p4-target-replay-observation";
const RULE: &[u8] = include_bytes!("../../../docs/query/p4-concrete-target-replay-v0.1.md");
const RULE_V0_2: &[u8] = include_bytes!("../../../docs/query/p4-concrete-target-replay-v0.2.md");
const RULE_V0_3: &[u8] = include_bytes!("../../../docs/query/p4-concrete-target-replay-v0.3.md");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayProfile {
    MapFilterV0_1,
    MapFilterJoinV0_2,
    MapFilterJoinGroupV0_3,
}
impl ReplayProfile {
    pub fn from_id(id: &str) -> Result<Self> {
        match id {
            REPLAY_PROFILE => Ok(Self::MapFilterV0_1),
            REPLAY_PROFILE_V0_2 => Ok(Self::MapFilterJoinV0_2),
            REPLAY_PROFILE_V0_3 => Ok(Self::MapFilterJoinGroupV0_3),
            _ => Err(ReplayError::UnsupportedProfile),
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MapFilterV0_1 => REPLAY_PROFILE,
            Self::MapFilterJoinV0_2 => REPLAY_PROFILE_V0_2,
            Self::MapFilterJoinGroupV0_3 => REPLAY_PROFILE_V0_3,
        }
    }
    pub(crate) fn observation_version(self) -> &'static str {
        match self {
            Self::MapFilterV0_1 => "0.1",
            Self::MapFilterJoinV0_2 => "0.2",
            Self::MapFilterJoinGroupV0_3 => "0.3",
        }
    }
    pub(crate) fn rule_bytes(self) -> &'static [u8] {
        match self {
            Self::MapFilterV0_1 => RULE,
            Self::MapFilterJoinV0_2 => RULE_V0_2,
            Self::MapFilterJoinGroupV0_3 => RULE_V0_3,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct ReplayLimits {
    pub ir_json: JsonLimits,
    pub world_bytes: usize,
    pub world_nodes: usize,
    pub world_depth: usize,
    pub type_items: usize,
    pub rows: usize,
    pub value_cells: usize,
    pub evaluation_steps: usize,
    pub comparisons: usize,
    pub integer_digits: usize,
    pub digit_work: usize,
    pub text_bytes: usize,
    pub path_bytes: usize,
    pub output_bytes: usize,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayResource {
    WorldBytes,
    WorldNodes,
    WorldDepth,
    TypeItems,
    Rows,
    ValueCells,
    EvaluationSteps,
    Comparisons,
    IntegerDigits,
    DigitWork,
    TextBytes,
    PathBytes,
    OutputBytes,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayStage {
    Binding,
    World,
    Input,
    Pre,
    Evaluation,
    Output,
    /// 仅用于可选的本机诊断，不写入 P4-B 观察。
    Diagnosis,
    /// 仅用于本机缩减的输入准备，不属于原目标重放。
    Reduction,
}
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReplayUsage {
    pub world_bytes: usize,
    pub world_nodes: usize,
    pub world_depth: usize,
    pub type_items: usize,
    pub rows: usize,
    pub value_cells: usize,
    pub evaluation_steps: usize,
    pub comparisons: usize,
    pub integer_digits: usize,
    pub digit_work: usize,
    pub text_bytes: usize,
    pub path_bytes: usize,
    pub output_bytes: usize,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReplayError {
    UnsupportedProfile,
    UnsupportedIrVersion(IrVersion),
    BindingMismatch,
    UnknownObligation(String),
    NotProve(String),
    UnsupportedKind(ObligationKind),
    UnsupportedFeature {
        anchor: String,
        feature: String,
    },
    Json(JsonError),
    Model(SolverError),
    WorldFormat {
        offset: usize,
        reason: &'static str,
    },
    NonCanonicalWorld {
        offset: usize,
    },
    NonCanonicalObservation {
        offset: usize,
    },
    ResourceLimit {
        stage: ReplayStage,
        resource: ReplayResource,
    },
    Internal(&'static str),
}
impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "P4 replay: {self:?}")
    }
}
impl std::error::Error for ReplayError {}
type Result<T> = std::result::Result<T, ReplayError>;

#[derive(Clone, Copy)]
pub enum ReplayWorldInput<'a> {
    Provided(&'a [u8]),
    ModelCandidate {
        request: &'a SolverRequest,
        model: &'a SatModel,
        candidate: &'a ModelWorldCandidate,
    },
}
pub type ReplayInput<'a> = BoundReplayInput<'a, ReplayWorldInput<'a>>;

/// 请求 0.3 的模型来源。调用者独立指定预期的查询生成器，和重放生成器分别核对。
///
/// ```compile_fail,E0308
/// use radishaxiom_ir::replay::{SlotReplayInput, ReplayLimits, ReplayProfile, replay_target};
/// fn reject(input: SlotReplayInput<'_>, limits: ReplayLimits) {
///     let _ = replay_target(ReplayProfile::MapFilterV0_1, input, limits);
/// }
/// ```
pub type SlotReplayInput<'a> = BoundReplayInput<'a, SlotModelInput<'a>>;

#[derive(Clone, Copy)]
pub struct SlotModelInput<'a> {
    pub query_generator: &'a GeneratorIdentity,
    pub request: &'a SlotSolverRequest,
    pub model: &'a SlotSatModel,
    pub candidate: &'a SlotModelWorldCandidate,
}

#[derive(Clone, Copy)]
pub struct BoundReplayInput<'a, W> {
    pub document: &'a CanonicalDocument,
    pub obligations: &'a ObligationSet,
    pub obligation_id: &'a str,
    pub generator: &'a GeneratorIdentity,
    pub world: W,
}

impl<'a, W> BoundReplayInput<'a, W> {
    fn map_world<T>(self, f: impl FnOnce(W) -> T) -> BoundReplayInput<'a, T> {
        BoundReplayInput {
            document: self.document,
            obligations: self.obligations,
            obligation_id: self.obligation_id,
            generator: self.generator,
            world: f(self.world),
        }
    }
}

#[derive(Clone, Copy)]
enum Source<'a> {
    Legacy(ReplayWorldInput<'a>),
    Slot(SlotModelInput<'a>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayOutcome {
    InputRejected,
    PreRejected,
    TargetNotViolated,
    TargetViolated,
}
pub struct TargetReplayObservation {
    bytes: Vec<u8>,
    result: Vec<u8>,
    digest: String,
    usage: ReplayUsage,
    outcome: ReplayOutcome,
}
impl TargetReplayObservation {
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
    pub fn outcome(&self) -> ReplayOutcome {
        self.outcome
    }
}

pub fn replay_target(
    profile: ReplayProfile,
    input: ReplayInput<'_>,
    limits: ReplayLimits,
) -> Result<TargetReplayObservation> {
    Ok(run(profile, input, limits, Trace::Off)?.observation)
}

/// 重放同一精确目标，并为支持的契约违例提供本机逐行解释。
/// 原观察与诊断共用显式预算。任何阶段超限均不返回部分结果。
pub fn diagnose_target(
    profile: ReplayProfile,
    input: ReplayInput<'_>,
    limits: ReplayLimits,
) -> Result<DiagnosedReplay> {
    run(profile, input, limits, Trace::First)
}

enum Trace<'a> {
    Off,
    First,
    Recheck(&'a mut original_guarantees::Probe),
    Preview(&'a mut String, Option<preview::Source<'a>>),
    Handoff {
        port: Option<&'a str>,
        precheck: usize,
        output: &'a mut Result<Option<Vec<handoff::Row>>>,
    },
    Comparison {
        lookup: diagnosis::KeyLookup<'a>,
        table: &'a mut diagnosis::ComparedTable,
        review: diagnosis::TableReview,
    },
}

fn run(
    profile: ReplayProfile,
    input: ReplayInput<'_>,
    limits: ReplayLimits,
    trace: Trace<'_>,
) -> Result<DiagnosedReplay> {
    run_bound(profile, input.map_world(Source::Legacy), limits, trace)
}

/// 只允许 map/filter v0.1 的原 IR 具体求值，不接入预览、诊断或批次。
pub fn replay_slot_target(
    input: SlotReplayInput<'_>,
    limits: ReplayLimits,
) -> Result<TargetReplayObservation> {
    Ok(run_bound(
        ReplayProfile::MapFilterV0_1,
        input.map_world(Source::Slot),
        limits,
        Trace::Off,
    )?
    .observation)
}

type WorldSource<'a> = (&'a [u8], Vec<(&'static str, &'a str)>);

fn checked_model<'a, P: Copy>(
    input: &BoundReplayInput<'_, Source<'_>>,
    request: &'a BoundRequest<P>,
    model: &'a BoundSatModel<P>,
    candidate: &'a BoundModelWorldCandidate<P>,
) -> Result<WorldSource<'a>> {
    let binding = request.query().binding();
    if !binding.matches_target(input.document, input.obligations, input.obligation_id) {
        return Err(ReplayError::BindingMismatch);
    }
    check_candidate(candidate.canonical_bytes(), request, model).map_err(ReplayError::Model)?;
    Ok((
        candidate.world_bytes(),
        vec![
            ("kind", "model-candidate"),
            ("request", request.artifact_digest()),
            ("response", model.response_digest()),
            ("candidate", candidate.artifact_digest()),
            ("query", request.query().artifact_digest()),
            ("query_profile", binding.encoding_profile()),
            ("query_generator", binding.generator().source_digest()),
        ],
    ))
}

fn run_bound(
    profile: ReplayProfile,
    input: BoundReplayInput<'_, Source<'_>>,
    limits: ReplayLimits,
    mut trace: Trace<'_>,
) -> Result<DiagnosedReplay> {
    #[cfg(test)]
    tests::preview_conflict::entered();
    #[cfg(test)]
    let _opportunities = tests::opportunities::new_request();
    match profile {
        ReplayProfile::MapFilterV0_1
        | ReplayProfile::MapFilterJoinV0_2
        | ReplayProfile::MapFilterJoinGroupV0_3 => {}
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
    let kind_supported = match profile {
        ReplayProfile::MapFilterV0_1 | ReplayProfile::MapFilterJoinV0_2 => matches!(
            target.kind(),
            ObligationKind::NumericRange
                | ObligationKind::Totality
                | ObligationKind::KeyCardinality
                | ObligationKind::RowCoverage
                | ObligationKind::ContractGuarantee
        ),
        ReplayProfile::MapFilterJoinGroupV0_3 => matches!(
            target.kind(),
            ObligationKind::NumericRange
                | ObligationKind::Totality
                | ObligationKind::KeyCardinality
                | ObligationKind::RowCoverage
                | ObligationKind::GroupConservation
                | ObligationKind::ContractGuarantee
        ),
    };
    if !kind_supported {
        return Err(ReplayError::UnsupportedKind(target.kind()));
    }
    let ir =
        json::parse(input.document.canonical_bytes(), limits.ir_json).map_err(ReplayError::Json)?;
    let definition =
        json::parse(target.canonical_definition(), limits.ir_json).map_err(ReplayError::Json)?;
    let mut b = Budget::new(limits);
    scan(&ir, profile, &mut b)?;
    let (world, source) = match input.world {
        Source::Legacy(ReplayWorldInput::Provided(world)) => {
            (world, vec![("kind", "provided-world")])
        }
        Source::Legacy(ReplayWorldInput::ModelCandidate {
            request,
            model,
            candidate,
        }) => checked_model(&input, request, model, candidate)?,
        Source::Slot(slot) => {
            let binding = slot.request.query().binding();
            if binding.encoding_profile() != QueryProfile::MapFilterV0_6.as_str()
                || binding.generator() != slot.query_generator
            {
                return Err(ReplayError::BindingMismatch);
            }
            checked_model(&input, slot.request, slot.model, slot.candidate)?
        }
    };
    b.stage = ReplayStage::World;
    b.observe(ReplayResource::WorldBytes, world.len())?;
    let (world_json, root) = Json::parse(world, &mut b)?;
    b.stage = ReplayStage::Input;
    let mut engine = engine::Engine::new(input.document, &ir, &definition, target.kind(), &mut b)?;
    let origin = match (&mut trace, input.world) {
        (Trace::Recheck(probe), Source::Legacy(world))
            if target.kind() == ObligationKind::ContractGuarantee =>
        {
            probe.begin(profile, input.map_world(|_| world), &engine)
        }
        _ => None,
    };
    if let Trace::Preview(_, Some(src)) = &trace {
        engine.precondition = src.precondition.map(preview::PreTrace::new);
    }
    let diagnose = !matches!(trace, Trace::Off);
    if diagnose && target.kind() == ObligationKind::ContractGuarantee {
        engine.trace = Some(diagnosis::RowTrace::new(matches!(
            trace,
            Trace::Comparison {
                review: diagnosis::TableReview::InputRows
                    | diagnosis::TableReview::OutputRows { .. },
                ..
            }
        )));
    }
    let (result, outcome) = engine.run(&world_json, root, &mut b)?;
    #[cfg(test)]
    tests::metering::record(|m| m.target = Some(b.usage.value_cells));
    drop(world_json);
    let mut out = Json::new();
    b.stage = ReplayStage::Output;
    let result_id = engine.result_json(&result, &mut out, &mut b)?;
    let source = out.str_object(&source, &mut b)?;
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
    let observation = observe::finish(
        profile,
        out,
        result_id,
        outcome,
        binding,
        source,
        &raw_digest(world),
        &mut b,
    )?;
    // finish 已固定规范观察及其 usage。额外的本机解释只可使用剩余预算。
    let (diagnosis, excluded_by_filter) = if diagnose && outcome == ReplayOutcome::TargetViolated {
        let diagnosis = engine.diagnose(&result, input.obligation_id, &mut b)?;
        let filter = engine.excluded_by_filter(&diagnosis, &mut b)?;
        (diagnosis, filter)
    } else {
        (RowDiagnosis::NotApplicable, None)
    };
    let precondition = engine.precondition_failure(&result, &mut b)?;
    let preview_binding = if let Trace::Preview(_, Some(src)) = &trace
        && (precondition.is_some() || matches!(diagnosis, RowDiagnosis::Explained(_)))
    {
        // 诊断字段可由调用方换入。保留引用合取的完整首错，避免同一子句
        // 换到另一行。额外副本按规范观察完成后诊断已用的值与文本量计费。
        let reference_clause = if let Some(row) = diagnosis.reference_clause() {
            b.charge(
                ReplayResource::ValueCells,
                b.usage.value_cells - observation.usage.value_cells,
            )?;
            b.charge(
                ReplayResource::TextBytes,
                b.usage.text_bytes - observation.usage.text_bytes,
            )?;
            b.charge(
                ReplayResource::ValueCells,
                input.generator.source_digest().len(),
            )?;
            Some((Box::new(row.clone()), input.generator.clone()))
        } else {
            None
        };
        Some(Box::new(preview::Binding {
            source_digest: b.copy(src.digest)?,
            observation_digest: b.copy(observation.artifact_digest())?,
            reference_clause,
        }))
    } else {
        None
    };
    if let Trace::Preview(ref mut output, _) = trace
        && outcome == ReplayOutcome::TargetNotViolated
    {
        b.stage = ReplayStage::Diagnosis;
        preview::render(&engine, output, &mut b)?;
    }
    if let Trace::Handoff {
        port,
        precheck,
        ref mut output,
    } = trace
    {
        b.stage = ReplayStage::Diagnosis;
        // 观察已固定。先扣声明预检费用再取表，失败仍保留观察身份和实际用量。
        **output = b
            .charge(ReplayResource::TypeItems, precheck)
            .and_then(|()| match (port, outcome) {
                (Some(name), ReplayOutcome::TargetNotViolated) => {
                    handoff::capture(&engine, name, &mut b).map(Some)
                }
                _ => Ok(None),
            });
    }
    // 先完成执行首错、源码绑定与原有输出。只借用这一轮已校验的材料。
    let conflict = if let Trace::Preview(_, Some(src)) = &trace
        && src.check_conflict
        && outcome == ReplayOutcome::TargetViolated
        && result.reason() == Some("false")
    {
        Some(Box::new(conflict::Report::check(
            &engine,
            &b,
            src.digest,
            input.obligation_id,
            observation.artifact_digest(),
        )?))
    } else {
        None
    };
    if let Trace::Comparison {
        lookup,
        ref mut table,
        review,
    } = trace
        && matches!(
            outcome,
            ReplayOutcome::TargetViolated | ReplayOutcome::TargetNotViolated
        )
    {
        table.keys = engine.output_keys(lookup, review, &mut b)?;
        if review == diagnosis::TableReview::InputRows && table.keys.is_some() {
            engine.compared_rows(lookup, &mut table.rows, &mut b)?;
        }
    }
    let replay = DiagnosedReplay {
        observation,
        preview_binding,
        conflict,
        precondition,
        has_input_rows: engine.has_input_rows,
        rejected_assumption: match result {
            engine::Observation::Pre { contract_index, .. } => Some(contract_index),
            _ => None,
        },
        range_instances: match result {
            engine::Observation::Holds {
                detail: engine::Detail::RangeHolds,
            } => Some(engine.instances),
            _ => None,
        },
        reason: result.reason(),
        join_matches: result.join_matches(&engine.causes),
        excluded_by_filter,
        diagnosis,
        usage: b.usage,
    };
    if let Some(origin) = origin
        && let Trace::Recheck(probe) = trace
    {
        probe.finish(origin, engine, &replay);
    }
    Ok(replay)
}
pub fn check_target_replay(
    bytes: &[u8],
    profile: ReplayProfile,
    input: ReplayInput<'_>,
    limits: ReplayLimits,
) -> Result<TargetReplayObservation> {
    check_observation(bytes, limits, || replay_target(profile, input, limits))
}

pub fn check_slot_target_replay(
    bytes: &[u8],
    input: SlotReplayInput<'_>,
    limits: ReplayLimits,
) -> Result<TargetReplayObservation> {
    check_observation(bytes, limits, || replay_slot_target(input, limits))
}

fn check_observation(
    bytes: &[u8],
    limits: ReplayLimits,
    rebuild: impl FnOnce() -> Result<TargetReplayObservation>,
) -> Result<TargetReplayObservation> {
    if bytes.len() > limits.output_bytes {
        return Err(ReplayError::ResourceLimit {
            stage: ReplayStage::Output,
            resource: ReplayResource::OutputBytes,
        });
    }
    let observed = rebuild()?;
    if bytes != observed.canonical_bytes() {
        return Err(ReplayError::NonCanonicalObservation {
            offset: difference(bytes, observed.canonical_bytes()),
        });
    }
    Ok(observed)
}
fn difference(a: &[u8], b: &[u8]) -> usize {
    a.iter()
        .zip(b)
        .position(|(x, y)| x != y)
        .unwrap_or(a.len().min(b.len()))
}
fn scan(ir: &Value, profile: ReplayProfile, b: &mut Budget) -> Result<()> {
    for group in ["nodes", "contracts"] {
        for entry in array(get(ir, group)) {
            let anchor = text(entry, "id");
            let def = get(entry, "definition");
            let node_supported = match profile {
                ReplayProfile::MapFilterV0_1 => {
                    matches!(text(def, "kind"), "input" | "filter" | "map")
                }
                ReplayProfile::MapFilterJoinV0_2 => {
                    matches!(
                        text(def, "kind"),
                        "input" | "filter" | "map" | "lookup_join"
                    )
                }
                ReplayProfile::MapFilterJoinGroupV0_3 => {
                    matches!(
                        text(def, "kind"),
                        "input" | "filter" | "map" | "lookup_join" | "group"
                    )
                }
            };
            if group == "nodes" && !node_supported {
                return Err(ReplayError::UnsupportedFeature {
                    anchor: anchor.into(),
                    feature: text(def, "kind").into(),
                });
            }
            b.charge(ReplayResource::ValueCells, 1)?;
            let mut stack = vec![def];
            while let Some(v) = stack.pop() {
                b.step()?;
                match v {
                    Value::Object(m) => {
                        if let Some((_, Value::String(op), _)) =
                            m.iter().find(|(k, _, _)| k == "op")
                        {
                            let op_rejected = match profile {
                                ReplayProfile::MapFilterV0_1 | ReplayProfile::MapFilterJoinV0_2 => {
                                    matches!(
                                        op.as_str(),
                                        "exists_rows" | "count_where" | "sum_where"
                                    )
                                }
                                ReplayProfile::MapFilterJoinGroupV0_3 => {
                                    op.as_str() == "exists_rows"
                                }
                            };
                            if op_rejected {
                                return Err(ReplayError::UnsupportedFeature {
                                    anchor: anchor.into(),
                                    feature: op.clone(),
                                });
                            }
                        }
                        b.charge(ReplayResource::ValueCells, m.len())?;
                        stack.extend(m.iter().map(|(_, v, _)| v));
                    }
                    Value::Array(a) => {
                        b.charge(ReplayResource::ValueCells, a.len())?;
                        stack.extend(a);
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
pub(crate) fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    let Value::Object(m) = v else {
        unreachable!("P1/P2 object")
    };
    &m.iter().find(|(k, _, _)| k == key).expect("P1/P2 member").1
}
pub(crate) fn string(v: &Value) -> &str {
    let Value::String(s) = v else {
        unreachable!("P1/P2 string")
    };
    s
}
pub(crate) fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    string(get(v, key))
}
pub(crate) fn array(v: &Value) -> &[Value] {
    let Value::Array(a) = v else {
        unreachable!("P1/P2 array")
    };
    a
}

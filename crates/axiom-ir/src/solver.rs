//! ADR 0025 / 0027 / 0039 的 P4-A 纯组件。请求身份是声明，解析不认证来源，世界候选尚未重放。

mod encoding;
mod layout;
mod order;
mod protocol;
mod request;
#[cfg(test)]
pub(crate) mod tests;
mod world;

use crate::{
    document::CanonicalDocument,
    obligations::ObligationSet,
    query::{
        CompactQueryLimits, EncodedQuery, GeneratorIdentity, QueryBudgets, QueryError, QueryLimits,
        QueryProfile,
    },
};
use std::{collections::BTreeMap, fmt, sync::Arc};

pub const PROFILE: &str = "axiom-p4-cvc5-1.3.4-query0.2-model-v0.1";
pub const COMPACT_PROFILE: &str = "axiom-p4-cvc5-1.3.4-query0.3-model-v0.1";
pub const SLOT_PROFILE: &str = "axiom-p4-cvc5-1.3.4-query0.4-model-v0.1";
const SLOT_RULES: &[u8] = include_bytes!("../../../docs/query/p4-request-response-model-v0.3.md");
const COMPACT_RULES: &[u8] =
    include_bytes!("../../../docs/query/p4-request-response-model-v0.2.md");
const RULES: &[u8] = include_bytes!("../../../docs/query/p4-request-response-model-v0.1.md");
const BASE: &[u8] = include_bytes!(
    "../../../contracts/execution-profiles/v0.1/fixtures/positive/cvc5-1.3.4-qf-uflia-v0.1.jcs"
);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SolverProfile {
    Cvc5Query0_2ModelV0_1,
    Cvc5Query0_3ModelV0_1,
}
impl SolverProfile {
    pub fn from_id(id: &str) -> Result<Self> {
        if id == PROFILE {
            Ok(Self::Cvc5Query0_2ModelV0_1)
        } else if id == COMPACT_PROFILE {
            Ok(Self::Cvc5Query0_3ModelV0_1)
        } else {
            Err(SolverError::UnsupportedProfile)
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cvc5Query0_2ModelV0_1 => PROFILE,
            Self::Cvc5Query0_3ModelV0_1 => COMPACT_PROFILE,
        }
    }
}

/// 只用于请求 0.3。旧 SolverProfile 的解析和消费者不接受这个身份。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotSolverProfile {
    Cvc5Query0_4ModelV0_1,
}
impl SlotSolverProfile {
    pub fn from_id(id: &str) -> Result<Self> {
        match id {
            SLOT_PROFILE => Ok(Self::Cvc5Query0_4ModelV0_1),
            _ => Err(SolverError::UnsupportedProfile),
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cvc5Query0_4ModelV0_1 => SLOT_PROFILE,
        }
    }
}

/// 没有隐式无限值；解析与解码使用请求里绑定的同一组限制。
#[derive(Clone, Copy, Debug)]
pub struct SolverLimits {
    pub query: QueryLimits,
    pub request_bytes: usize,
    pub response_bytes: usize,
    pub symbol_bytes: usize,
    pub layout_bytes: usize,
    pub tokens: usize,
    pub token_bytes: usize,
    pub syntax_nodes: usize,
    pub syntax_depth: usize,
    pub integer_digits: usize,
    pub definitions: usize,
    pub alias_edges: usize,
    pub layout_items: usize,
    pub input_slots: usize,
    pub value_cells: usize,
    pub decode_steps: usize,
    pub text_bytes: usize,
    pub world_bytes: usize,
    pub candidate_bytes: usize,
}
/// 新查询必须由调用方显式给齐 compact 预算；旧入口不补缺省限制。
#[derive(Clone, Copy, Debug)]
pub struct SolverBudgets {
    pub base: SolverLimits,
    pub compact: Option<CompactQueryLimits>,
}
impl SolverLimits {
    pub fn with_compact(self, compact: CompactQueryLimits) -> SolverBudgets {
        SolverBudgets {
            base: self,
            compact: Some(compact),
        }
    }
}
impl From<SolverLimits> for SolverBudgets {
    fn from(base: SolverLimits) -> Self {
        Self {
            base,
            compact: None,
        }
    }
}
impl SolverBudgets {
    fn query(self) -> QueryBudgets {
        QueryBudgets {
            base: self.base.query,
            compact: self.compact,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SolverStage {
    Request,
    Response,
    Decode,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum SolverResource {
    RequestBytes,
    ResponseBytes,
    SymbolBytes,
    LayoutBytes,
    Tokens,
    TokenBytes,
    SyntaxNodes,
    SyntaxDepth,
    IntegerDigits,
    Definitions,
    AliasEdges,
    LayoutItems,
    InputSlots,
    ValueCells,
    DecodeSteps,
    TextBytes,
    WorldBytes,
    CandidateBytes,
    StdinBytes,
    StdoutBytes,
    StderrBytes,
}
impl SolverLimits {
    fn maximum(self, r: SolverResource) -> usize {
        use SolverResource::*;
        match r {
            RequestBytes => self.request_bytes,
            ResponseBytes => self.response_bytes,
            SymbolBytes => self.symbol_bytes,
            LayoutBytes => self.layout_bytes,
            Tokens => self.tokens,
            TokenBytes => self.token_bytes,
            SyntaxNodes => self.syntax_nodes,
            SyntaxDepth => self.syntax_depth,
            IntegerDigits => self.integer_digits,
            Definitions => self.definitions,
            AliasEdges => self.alias_edges,
            LayoutItems => self.layout_items,
            InputSlots => self.input_slots,
            ValueCells => self.value_cells,
            DecodeSteps => self.decode_steps,
            TextBytes => self.text_bytes,
            WorldBytes => self.world_bytes,
            CandidateBytes => self.candidate_bytes,
            StdinBytes => PROCESS_LIMITS.stdin_bytes,
            StdoutBytes => PROCESS_LIMITS.stdout_bytes,
            StderrBytes => PROCESS_LIMITS.stderr_bytes,
        }
    }
}
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SolverUsage {
    counts: [usize; 21],
}
impl SolverUsage {
    pub fn get(&self, r: SolverResource) -> usize {
        self.counts[r as usize]
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SolverError {
    UnsupportedProfile,
    ProfileMismatch,
    InvalidToolIdentity,
    BindingMismatch,
    Query(QueryError),
    ResourceLimit {
        stage: SolverStage,
        resource: SolverResource,
    },
    Transport(TransportSummary),
    Protocol {
        offset: usize,
        reason: &'static str,
        reported_status: Option<SolverStatus>,
    },
    Model {
        offset: usize,
        reason: &'static str,
        reported_status: SolverStatus,
        symbol: String,
    },
    LiteralClassConflict,
    InvalidInput {
        interface: String,
        slot: usize,
        path: Vec<String>,
        reason: &'static str,
    },
    NonCanonical {
        artifact: &'static str,
        offset: usize,
    },
    Internal(&'static str),
}
impl fmt::Display for SolverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "P4-A: {self:?}")
    }
}
impl std::error::Error for SolverError {}
type Result<T> = std::result::Result<T, SolverError>;

struct Budget {
    limits: SolverLimits,
    usage: SolverUsage,
    stage: SolverStage,
}
impl Budget {
    fn new(limits: SolverLimits, stage: SolverStage) -> Self {
        Self {
            limits,
            stage,
            usage: SolverUsage::default(),
        }
    }
    fn error(&self, r: SolverResource) -> SolverError {
        SolverError::ResourceLimit {
            stage: self.stage,
            resource: r,
        }
    }
    fn charge(&mut self, r: SolverResource, n: usize) -> Result<()> {
        let at = r as usize;
        self.usage.counts[at] = self.usage.counts[at]
            .checked_add(n)
            .filter(|v| *v <= self.limits.maximum(r))
            .ok_or_else(|| self.error(r))?;
        Ok(())
    }
    fn observe(&mut self, r: SolverResource, n: usize) -> Result<()> {
        if n > self.limits.maximum(r) {
            return Err(self.error(r));
        }
        self.usage.counts[r as usize] = self.usage.counts[r as usize].max(n);
        Ok(())
    }
    fn step(&mut self) -> Result<()> {
        self.charge(SolverResource::DecodeSteps, 1)
    }
    fn copy(&mut self, s: &str) -> Result<String> {
        self.charge(SolverResource::ValueCells, s.len())?;
        Ok(s.to_owned())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SolverToolIdentity {
    platform: String,
    payload: String,
    acceptance: String,
}
impl SolverToolIdentity {
    pub fn platform(&self) -> &str {
        &self.platform
    }
    pub fn payload_digest(&self) -> &str {
        &self.payload
    }
    pub fn acceptance_record_digest(&self) -> &str {
        &self.acceptance
    }
    pub fn new(
        platform: &str,
        payload_digest: &str,
        acceptance_record_digest: &str,
    ) -> Result<Self> {
        if !matches!(
            platform,
            "macos-arm64"
                | "macos-amd64"
                | "linux-arm64"
                | "linux-amd64"
                | "windows-arm64"
                | "windows-amd64"
        ) || !digest(payload_digest)
            || !digest(acceptance_record_digest)
        {
            return Err(SolverError::InvalidToolIdentity);
        }
        Ok(Self {
            platform: platform.into(),
            payload: payload_digest.into(),
            acceptance: acceptance_record_digest.into(),
        })
    }
}
fn digest(v: &str) -> bool {
    v.strip_prefix("sha256:").is_some_and(|s| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

pub struct SolverRequestInput<'a> {
    pub document: &'a CanonicalDocument,
    pub obligations: &'a ObligationSet,
    pub obligation_id: &'a str,
    pub query_profile: QueryProfile,
    pub query: &'a EncodedQuery,
    pub generator: &'a GeneratorIdentity,
    pub tool: &'a SolverToolIdentity,
}

pub type SolverRequest = BoundRequest<SolverProfile>;

/// 只读的 0.3 请求。没有向旧请求的转换，不能进入旧模型解析器。
///
/// ```compile_fail,E0308
/// use radishaxiom_ir::solver::{SlotSolverRequest, SolverResponseInput, parse_solver_response};
/// fn reject(r: &SlotSolverRequest, input: SolverResponseInput<'_>) {
///     let _ = parse_solver_response(r, input);
/// }
/// ```
pub type SlotSolverRequest = BoundRequest<SlotSolverProfile>;

/// 由规划器构造。类型参数区分可进入各消费路径的请求，字段不向调用者开放。
pub struct BoundRequest<P> {
    bytes: Vec<u8>,
    raw_digest: String,
    symbol_bytes: Vec<u8>,
    layout_bytes: Vec<u8>,
    query: EncodedQuery,
    layout: layout::InputLayout,
    catalogue: BTreeMap<String, Sort>,
    limits: SolverLimits,
    budgets: SolverBudgets,
    profile: P,
    usage: SolverUsage,
    tool: SolverToolIdentity,
}
/// 固定进程参数的只读元数据，不认证工具或执行宿主。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SolverProcessLimits {
    pub stdin_bytes: usize,
    pub stdout_bytes: usize,
    pub stderr_bytes: usize,
    pub wall_clock_ms: u64,
    pub working_memory_bytes: usize,
    pub semantic_steps: u64,
    pub internal_wall_clock_ms: u64,
}
pub const PROCESS_LIMITS: SolverProcessLimits = SolverProcessLimits {
    stdin_bytes: 1_048_576,
    stdout_bytes: 4_194_304,
    stderr_bytes: 65_536,
    wall_clock_ms: 6_000,
    working_memory_bytes: 134_217_728,
    semantic_steps: 1_000_000,
    internal_wall_clock_ms: 5_000,
};
pub const ARGUMENT_TOKENS: [&str; 12] = [
    "--safe-mode=safe",
    "--strict-parsing",
    "--force-logic=QF_UFLIA",
    "--lang=smt2",
    "--no-incremental",
    "--produce-models",
    "--dump-models",
    "--check-models",
    "--produce-proofs",
    "--check-proofs",
    "--rlimit-per=1000000",
    "--tlimit-per=5000",
];
impl<P: Copy> BoundRequest<P> {
    pub fn tool(&self) -> &SolverToolIdentity {
        &self.tool
    }
    pub fn argument_tokens(&self) -> &'static [&'static str] {
        &ARGUMENT_TOKENS
    }
    pub fn process_limits(&self) -> SolverProcessLimits {
        PROCESS_LIMITS
    }
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn artifact_digest(&self) -> &str {
        &self.raw_digest
    }
    pub fn stdin_bytes(&self) -> &[u8] {
        self.query.bytes()
    }
    pub fn symbol_bytes(&self) -> &[u8] {
        &self.symbol_bytes
    }
    pub fn layout_bytes(&self) -> &[u8] {
        &self.layout_bytes
    }
    pub fn query(&self) -> &EncodedQuery {
        &self.query
    }
    pub fn usage(&self) -> &SolverUsage {
        &self.usage
    }
    pub fn profile(&self) -> P {
        self.profile
    }
    pub fn budgets(&self) -> SolverBudgets {
        self.budgets
    }
}

impl SlotSolverRequest {
    /// 原件由本次严格规划产生。两个摘要均不能代替逐字节核对。
    pub fn check_symbols_and_layout(&self, symbols: &[u8], layout: &[u8]) -> Result<()> {
        compare(symbols, self.symbol_bytes(), "symbols")?;
        compare(layout, self.layout_bytes(), "layout")
    }
}

pub fn plan_solver_request(
    profile: SolverProfile,
    input: SolverRequestInput<'_>,
    limits: impl Into<SolverBudgets>,
) -> Result<SolverRequest> {
    request::plan(profile, input, limits.into())
}
/// 导出的内部请求必须由原始输入重建，不提供任意反序列化后信任的入口。
pub fn check_solver_request(
    bytes: &[u8],
    profile: SolverProfile,
    input: SolverRequestInput<'_>,
    limits: impl Into<SolverBudgets>,
) -> Result<SolverRequest> {
    check_request(bytes, profile, input, limits.into())
}

/// 仅允许 map/filter v0.6 与 query0.4，使用独立请求类型，不支持执行。
pub fn plan_slot_solver_request(
    profile: SlotSolverProfile,
    input: SolverRequestInput<'_>,
    limits: impl Into<SolverBudgets>,
) -> Result<SlotSolverRequest> {
    request::plan(profile, input, limits.into())
}

/// 先限外来请求正文，再从同一组原件、身份和显式预算重建。
pub fn check_slot_solver_request(
    bytes: &[u8],
    profile: SlotSolverProfile,
    input: SolverRequestInput<'_>,
    limits: impl Into<SolverBudgets>,
) -> Result<SlotSolverRequest> {
    check_request(bytes, profile, input, limits.into())
}

fn check_request<P: Copy + Into<request::Schema>>(
    bytes: &[u8],
    profile: P,
    input: SolverRequestInput<'_>,
    limits: SolverBudgets,
) -> Result<BoundRequest<P>> {
    if bytes.len() > limits.base.request_bytes {
        return Err(SolverError::ResourceLimit {
            stage: SolverStage::Request,
            resource: SolverResource::RequestBytes,
        });
    }
    let request = request::plan(profile, input, limits)?;
    compare(bytes, request.canonical_bytes(), "request")?;
    Ok(request)
}
fn compare(actual: &[u8], expected: &[u8], artifact: &'static str) -> Result<()> {
    if actual == expected {
        return Ok(());
    }
    Err(SolverError::NonCanonical {
        artifact,
        offset: actual
            .iter()
            .zip(expected)
            .position(|(a, b)| a != b)
            .unwrap_or(actual.len().min(expected.len())),
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessExit {
    Exited(u32),
    Signaled(u32),
    Unavailable,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OuterTermination {
    None,
    Deadline,
    Memory,
    StdoutLimit,
    StderrLimit,
    Crash,
    Unavailable,
}
impl OuterTermination {
    fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Deadline => "deadline",
            Self::Memory => "memory",
            Self::StdoutLimit => "stdout-limit",
            Self::StderrLimit => "stderr-limit",
            Self::Crash => "crash",
            Self::Unavailable => "unavailable",
        }
    }
}
pub struct SolverResponseInput<'a> {
    pub request_digest: &'a str,
    pub stdout: &'a [u8],
    pub stderr: &'a [u8],
    pub stdout_complete: bool,
    pub stderr_complete: bool,
    pub exit: ProcessExit,
    pub outer_termination: OuterTermination,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransportSummary {
    pub exit: ProcessExit,
    pub outer_termination: OuterTermination,
    pub stdout_complete: bool,
    pub stderr_complete: bool,
    pub stdout_bytes: usize,
    pub stderr_bytes: usize,
    pub stdout_exceeded: bool,
    pub stderr_exceeded: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransportReason {
    Outer(OuterTermination),
    Exit(ProcessExit),
    StdoutLimit,
    StderrLimit,
    IncompleteStreams,
}
impl TransportSummary {
    pub fn primary_reason(&self) -> Option<TransportReason> {
        if self.outer_termination != OuterTermination::None {
            Some(TransportReason::Outer(self.outer_termination))
        } else if self.exit != ProcessExit::Exited(0) {
            Some(TransportReason::Exit(self.exit))
        } else if self.stdout_exceeded {
            Some(TransportReason::StdoutLimit)
        } else if self.stderr_exceeded {
            Some(TransportReason::StderrLimit)
        } else if !self.stdout_complete || !self.stderr_complete {
            Some(TransportReason::IncompleteStreams)
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SolverStatus {
    Sat,
    Unsat,
    Unknown,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Sort {
    Bool,
    Int,
    Text,
}
impl Sort {
    fn parse(v: &str) -> Result<Self> {
        match v {
            "Bool" => Ok(Self::Bool),
            "Int" => Ok(Self::Int),
            "Text" => Ok(Self::Text),
            _ => Err(SolverError::Internal("query sort")),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Bool => "Bool",
            Self::Int => "Int",
            Self::Text => "Text",
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
enum ModelValue {
    Bool(bool),
    Int(crate::integer::Integer),
    Text(String),
}
struct ResponseRecord {
    bytes: Vec<u8>,
    digest: String,
    request: String,
}
pub type SatModel = BoundSatModel<SolverProfile>;

/// 只能从 0.3 请求的完整 sat 响应取得。旧解码器不能消费此模型。
///
/// ```compile_fail,E0308
/// use radishaxiom_ir::solver::{SolverRequest, SlotSatModel, decode_model_world};
/// fn reject(r: &SolverRequest, model: &SlotSatModel) {
///     let _ = decode_model_world(r, model);
/// }
/// ```
pub type SlotSatModel = BoundSatModel<SlotSolverProfile>;

pub struct BoundSatModel<P> {
    profile: P,
    record: Arc<ResponseRecord>,
    values: BTreeMap<String, Arc<ModelValue>>,
    usage: SolverUsage,
}
impl<P: Copy> BoundSatModel<P> {
    pub fn profile(&self) -> P {
        self.profile
    }
    pub fn response_bytes(&self) -> &[u8] {
        &self.record.bytes
    }
    pub fn response_digest(&self) -> &str {
        &self.record.digest
    }
    pub fn usage(&self) -> &SolverUsage {
        &self.usage
    }
}
pub type SolverResponse = BoundSolverResponse<SolverProfile>;
pub type SlotSolverResponse = BoundSolverResponse<SlotSolverProfile>;

pub struct BoundSolverResponse<P> {
    status: SolverStatus,
    record: Arc<ResponseRecord>,
    model: Option<BoundSatModel<P>>,
    usage: SolverUsage,
    model_present: bool,
}
impl<P> BoundSolverResponse<P> {
    pub fn status(&self) -> SolverStatus {
        self.status
    }
    pub fn sat_model(&self) -> Option<&BoundSatModel<P>> {
        self.model.as_ref()
    }
    pub fn model_present(&self) -> bool {
        self.model_present
    }
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.record.bytes
    }
    pub fn artifact_digest(&self) -> &str {
        &self.record.digest
    }
    pub fn usage(&self) -> &SolverUsage {
        &self.usage
    }
}
pub fn parse_solver_response(
    request: &SolverRequest,
    input: SolverResponseInput<'_>,
) -> Result<SolverResponse> {
    protocol::parse(request, input)
}

/// 仅解析 0.3 请求的合成响应。裸流不认证来源，也不意味着模型满足断言。
pub fn parse_slot_solver_response(
    request: &SlotSolverRequest,
    input: SolverResponseInput<'_>,
) -> Result<SlotSolverResponse> {
    protocol::parse(request, input)
}

/// 从本次请求、原始流及终止信息重建响应观察，不从观察反序列化模型。
pub fn check_slot_solver_response(
    bytes: &[u8],
    request: &SlotSolverRequest,
    input: SolverResponseInput<'_>,
) -> Result<SlotSolverResponse> {
    if bytes.len() > request.limits.response_bytes {
        return Err(SolverError::ResourceLimit {
            stage: SolverStage::Response,
            resource: SolverResource::ResponseBytes,
        });
    }
    let response = parse_slot_solver_response(request, input)?;
    compare(bytes, response.canonical_bytes(), "response")?;
    Ok(response)
}

pub type ModelWorldCandidate = BoundModelWorldCandidate<SolverProfile>;

/// 世界字节可以独立提供，但不能把 0.3 候选交给旧的模型来源入口。
///
/// ```compile_fail,E0308
/// use radishaxiom_ir::solver::{SolverRequest, SatModel, SlotModelWorldCandidate};
/// use radishaxiom_ir::replay::ReplayWorldInput;
/// fn reject(request: &SolverRequest, model: &SatModel, candidate: &SlotModelWorldCandidate) {
///     let _ = ReplayWorldInput::ModelCandidate { request, model, candidate };
/// }
/// ```
pub type SlotModelWorldCandidate = BoundModelWorldCandidate<SlotSolverProfile>;

pub struct BoundModelWorldCandidate<P> {
    profile: P,
    bytes: Vec<u8>,
    world: Vec<u8>,
    classes: Vec<u8>,
    digest: String,
    usage: SolverUsage,
}
impl<P: Copy> BoundModelWorldCandidate<P> {
    pub fn profile(&self) -> P {
        self.profile
    }
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn world_bytes(&self) -> &[u8] {
        &self.world
    }
    pub fn text_class_bytes(&self) -> &[u8] {
        &self.classes
    }
    pub fn artifact_digest(&self) -> &str {
        &self.digest
    }
    pub fn usage(&self) -> &SolverUsage {
        &self.usage
    }
}
pub fn decode_model_world(
    request: &SolverRequest,
    model: &SatModel,
) -> Result<ModelWorldCandidate> {
    world::decode(request, model)
}
pub fn check_model_world(
    bytes: &[u8],
    request: &SolverRequest,
    model: &SatModel,
) -> Result<ModelWorldCandidate> {
    check_candidate(bytes, request, model)
}

pub fn decode_slot_model_world(
    request: &SlotSolverRequest,
    model: &SlotSatModel,
) -> Result<SlotModelWorldCandidate> {
    world::decode(request, model)
}

pub fn check_slot_model_world(
    bytes: &[u8],
    request: &SlotSolverRequest,
    model: &SlotSatModel,
) -> Result<SlotModelWorldCandidate> {
    check_candidate(bytes, request, model)
}

pub(crate) fn check_candidate<P: Copy>(
    bytes: &[u8],
    request: &BoundRequest<P>,
    model: &BoundSatModel<P>,
) -> Result<BoundModelWorldCandidate<P>> {
    if bytes.len() > request.limits.candidate_bytes {
        return Err(SolverError::ResourceLimit {
            stage: SolverStage::Decode,
            resource: SolverResource::CandidateBytes,
        });
    }
    let candidate = world::decode(request, model)?;
    compare(bytes, candidate.canonical_bytes(), "world-candidate")?;
    Ok(candidate)
}

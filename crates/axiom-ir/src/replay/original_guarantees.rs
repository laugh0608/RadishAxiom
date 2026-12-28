//! 在同次候选预览的完整表上求原保证。额外判断不参与 P4-B 观察与归因。
pub(super) mod binding;
pub(super) mod section;

use super::*;
use crate::{
    obligations::{Obligation, ObligationSubject},
    verification::{
        ExplanationError, PreviewError, PreviewLimits, VerificationPreview, preview_verification,
    },
};
use ReplayResource as R;
use binding::{Binding, Goal};
use engine::Engine;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Stop {
    Binding,
    NoMaterial,
    Interface,
    NonPublic,
    InvalidInput,
    OriginalExcluded,
    CandidateExcluded,
    PreFault,
    ProgramFault,
    Empty,
    MaterialLimit,
    ReportLimit,
    JsonLimit(json::ResourceLimit),
    Work(R),
}

pub(super) type Review<T> = std::result::Result<T, Stop>;

impl From<ReplayError> for Stop {
    fn from(error: ReplayError) -> Self {
        match error {
            ReplayError::ResourceLimit { resource, .. } => Self::Work(resource),
            _ => Self::Binding,
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Finding {
    Holds,
    False(RowDiagnosis),
    FormulaFault,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Checked {
    pub(super) source: Binding,
    pub(super) finding: Finding,
}

#[derive(Debug)]
pub(super) struct Report {
    pub(super) entries: Vec<Checked>,
    pub(super) candidate: Binding,
    pub(super) other_guarantees: Vec<Binding>,
    pub(super) limits: ReplayLimits,
    pub(super) material: usize,
    pub(super) work: ReplayUsage,
}

#[derive(Clone, Copy)]
pub(super) struct Caps {
    pub(super) material: usize,
    pub(super) work: ReplayLimits,
}

pub(super) struct Task {
    original: Vec<Binding>,
    document: CanonicalDocument,
    world: Vec<u8>,
    material: usize,
    cap: Caps,
}

impl Task {
    pub(super) fn prepare(old: &VerificationPreview<'_>, cap: Caps) -> Review<Self> {
        let mut remaining = cap.material;
        for bytes in [
            old.document().canonical_bytes(),
            old.obligations().canonical_bytes(),
            old.world_bytes(),
        ] {
            remaining = remaining
                .checked_sub(bytes.len())
                .ok_or(Stop::MaterialLimit)?;
        }
        for (_, pending) in binding::targets(old) {
            admit(&pending.replay, Stop::OriginalExcluded)?;
            remaining = remaining
                .checked_sub(pending.replay.observation.canonical_bytes().len())
                .ok_or(Stop::MaterialLimit)?;
        }
        Ok(Self {
            original: binding::goals(old, cap.work.ir_json)?,
            document: old.document().clone(),
            world: old.world_bytes().to_owned(),
            material: cap.material - remaining,
            cap,
        })
    }

    fn review(
        self,
        profile: ReplayProfile,
        input: ReplayInput<'_>,
        engine: Engine<'_>,
        replay: &DiagnosedReplay,
    ) -> Review<Report> {
        let ReplayWorldInput::Provided(world) = input.world else {
            return Err(Stop::Binding);
        };
        if profile != ReplayProfile::MapFilterV0_1
            || world != self.world
            || self
                .original
                .iter()
                .any(|g| g.generator != input.generator.source_digest())
        {
            return Err(Stop::Binding);
        }
        let mut material = self.material;
        for bytes in [
            input.document.canonical_bytes(),
            input.obligations.canonical_bytes(),
            replay.observation.canonical_bytes(),
        ] {
            material = material
                .checked_add(bytes.len())
                .filter(|&n| n <= self.cap.material)
                .ok_or(Stop::MaterialLimit)?;
        }
        let candidate = Binding::from_run(input, replay, self.cap.work.ir_json)?;
        if candidate.goal.contract != engine.target_anchor {
            return Err(Stop::Binding);
        }
        let mut b = Budget::new(self.cap.work);
        b.stage = ReplayStage::Diagnosis;
        let old = self.document.components().analysis().graph();
        let new = input.document.components().analysis().graph();
        // 先计两图的端口扫描及类型声明，再构建比较集合。
        for graph in [old, new] {
            let types = graph.types();
            b.charge(R::EvaluationSteps, graph.nodes().len())?;
            b.charge(R::EvaluationSteps, graph.outputs().len())?;
            b.charge(R::TypeItems, types.table_types().len())?;
            b.charge(R::TypeItems, types.enum_types().len())?;
            b.charge(R::TypeItems, types.record_types().len())?;
            for r in types.record_types() {
                b.charge(R::TypeItems, r.definition().fields.len())?;
            }
        }
        if old.types() != new.types() || old.interface_types() != new.interface_types() {
            return Err(Stop::Interface);
        }
        if !engine.public_fields(&mut b)? {
            return Err(Stop::NonPublic);
        }
        admit(replay, Stop::CandidateExcluded)?;
        if replay.reason == Some("program-fault") {
            return Err(Stop::ProgramFault);
        }
        if !engine.has_input_rows {
            return Err(Stop::Empty);
        }
        for node in &engine.nodes {
            b.step()?;
            let table = engine
                .computed
                .get(text(node, "id"))
                .ok_or(Stop::NoMaterial)?;
            if !table.ok || !table.ready {
                return Err(Stop::NoMaterial);
            }
            b.charge(R::Rows, table.rows.len())?;
        }
        let ir = json::parse(self.document.canonical_bytes(), self.cap.work.ir_json)
            .map_err(binding::parse_error)?;
        let findings = evaluate(engine, &ir, &self.original, &mut b)?;
        Ok(Report {
            entries: self
                .original
                .into_iter()
                .zip(findings)
                .map(|(source, finding)| Checked { source, finding })
                .collect(),
            candidate,
            other_guarantees: Vec::new(),
            limits: self.cap.work,
            material,
            work: b.usage,
        })
    }
}

fn admit(r: &DiagnosedReplay, excluded: Stop) -> Review<()> {
    match (r.observation.outcome(), r.reason) {
        (ReplayOutcome::InputRejected, _) => Err(Stop::InvalidInput),
        (ReplayOutcome::PreRejected, Some("false")) => Err(excluded),
        (ReplayOutcome::PreRejected, Some("fault")) => Err(Stop::PreFault),
        (ReplayOutcome::PreRejected, _) => Err(Stop::Binding),
        _ => Ok(()),
    }
}

// 原结果已固定。消费引擎以缩短引用生命周期，表、值池和端口仍属于候选。
// target 对 ContractGuarantee 只查公式，不再执行输入检查、前提或节点。
fn evaluate<'a>(
    mut engine: Engine<'a>,
    ir: &'a Value,
    original: &'a [Binding],
    b: &mut Budget,
) -> Review<Vec<Finding>> {
    engine.ir = ir;
    engine.precondition = None;
    let mut all = Vec::new();
    for binding in original {
        let Goal { target, contract } = &binding.goal;
        // target 顺序核对候选节点故障并查原契约。按两张清单全长计上界。
        b.charge(R::EvaluationSteps, engine.nodes.len())?;
        b.charge(R::EvaluationSteps, array(get(ir, "contracts")).len())?;
        b.charge(R::ValueCells, 1)?;
        engine.trace = Some(crate::replay::diagnosis::RowTrace::new(false));
        engine.target_anchor = contract;
        let (observation, outcome) = engine.target(b)?;
        let finding = match (outcome, observation.reason()) {
            (ReplayOutcome::TargetNotViolated, None) => Finding::Holds,
            (ReplayOutcome::TargetViolated, Some("false")) => {
                Finding::False(engine.diagnose(&observation, target, b)?)
            }
            (ReplayOutcome::TargetViolated, Some("formula-fault")) => Finding::FormulaFault,
            _ => return Err(Stop::Binding),
        };
        all.push(finding);
    }
    Ok(all)
}

// 每次 run 都单独解析 IR。指针只在该调用内比较，不把地址写入结果。
// 即使两个程序共享同一契约或两次调用的 IR 字节完全相同，也不能混用引擎。
pub(super) struct Origin<'a> {
    profile: ReplayProfile,
    input: ReplayInput<'a>,
    ir: &'a Value,
}

impl<'a> Origin<'a> {
    pub(super) fn new(profile: ReplayProfile, input: ReplayInput<'a>, engine: &Engine<'a>) -> Self {
        Self {
            profile,
            input,
            ir: engine.ir,
        }
    }

    pub(super) fn consume(
        self,
        task: Task,
        engine: Engine<'_>,
        replay: &DiagnosedReplay,
    ) -> Review<Report> {
        if !std::ptr::eq(self.ir, engine.ir) {
            return Err(Stop::Binding);
        }
        task.review(self.profile, self.input, engine, replay)
    }
}

// 由单次预览独占。只从首个保证取表，后续保证也逐项记录观察身份和材料用量。
pub(super) struct Probe {
    pub(super) task: Option<Task>,
    result: Review<Report>,
    material_limit: usize,
}

impl Probe {
    pub(super) fn new(left: &VerificationPreview<'_>, cap: Caps) -> Self {
        let (task, stop) = match Task::prepare(left, cap) {
            Ok(task) => (Some(task), Stop::NoMaterial),
            Err(stop) => (None, stop),
        };
        Self {
            task,
            result: Err(stop),
            material_limit: cap.material,
        }
    }

    pub(super) fn begin<'a>(
        &self,
        profile: ReplayProfile,
        input: ReplayInput<'a>,
        engine: &Engine<'a>,
    ) -> Option<Origin<'a>> {
        (self.task.is_some() || self.result.is_ok()).then(|| Origin::new(profile, input, engine))
    }

    pub(super) fn finish(
        &mut self,
        origin: Origin<'_>,
        engine: Engine<'_>,
        replay: &DiagnosedReplay,
    ) {
        if let Some(task) = self.task.take() {
            self.result = origin.consume(task, engine, replay);
        } else if let Err(stop) = self.record(origin, engine, replay) {
            self.result = Err(stop);
        }
    }

    fn record(
        &mut self,
        origin: Origin<'_>,
        engine: Engine<'_>,
        replay: &DiagnosedReplay,
    ) -> Review<()> {
        let report = self.result.as_mut().map_err(|stop| stop.clone())?;
        report.material = report
            .material
            .checked_add(replay.observation.canonical_bytes().len())
            .filter(|&n| n <= self.material_limit)
            .ok_or(Stop::MaterialLimit)?;
        let bound = Binding::from_run(origin.input, replay, report.limits.ir_json)?;
        if !std::ptr::eq(origin.ir, engine.ir)
            || bound.goal.contract != engine.target_anchor
            || bound.generator != report.candidate.generator
        {
            return Err(Stop::Binding);
        }
        report.other_guarantees.push(bound);
        Ok(())
    }

    pub(super) fn complete(
        self,
        left: &VerificationPreview<'_>,
        right: &VerificationPreview<'_>,
    ) -> Review<Report> {
        let report = self.result?;
        report.validate(left, right)?;
        Ok(report)
    }
}

pub(super) fn probe<'a>(
    left: &VerificationPreview<'_>,
    ir: &[u8],
    world: &'a [u8],
    g: &GeneratorIdentity,
    preview: PreviewLimits,
    cap: Caps,
) -> std::result::Result<(VerificationPreview<'a>, Review<Report>), PreviewError> {
    let mut probe = Probe::new(left, cap);
    let right = crate::verification::preview_with(
        ir,
        world,
        g,
        None,
        preview,
        |profile, input, limits| run(profile, input, limits, Trace::Recheck(&mut probe)),
    )?;
    let result = probe.complete(left, &right);
    Ok((right, result))
}

/// 仓内单世界对照。两个预览与复核结果始终由同一次比较持有。
pub struct ComparisonPreview<'a> {
    original: &'a VerificationPreview<'a>,
    candidate: VerificationPreview<'a>,
    review: Option<Review<Report>>,
}

impl<'a> ComparisonPreview<'a> {
    pub(crate) fn new(
        original: &'a VerificationPreview<'a>,
        ir: &[u8],
        generator: &GeneratorIdentity,
        limits: PreviewLimits,
        original_material_bytes: Option<usize>,
    ) -> std::result::Result<Self, PreviewError> {
        let world = original.world_bytes();
        let (candidate, review) = match original_material_bytes {
            Some(material) => {
                let cap = Caps {
                    material,
                    work: limits.replay,
                };
                let (right, review) = probe(original, ir, world, generator, limits, cap)?;
                (right, Some(review))
            }
            None => (
                preview_verification(ir, world, generator, None, limits)?,
                None,
            ),
        };
        Ok(Self {
            original,
            candidate,
            review,
        })
    }

    pub fn candidate(&self) -> &VerificationPreview<'a> {
        &self.candidate
    }

    /// 先完成原报告。复核缺少依据或额度不足时，原报告仍逐字保留。
    pub fn explain_change(&self, limit: usize) -> std::result::Result<String, ExplanationError> {
        // 停止原因只供内部核对。受保护的输入和未完成的复核均不增加任何文字。
        self.render(limit).map(|(text, _)| text)
    }

    pub(super) fn render(
        &self,
        limit: usize,
    ) -> std::result::Result<(String, Option<Review<ReplayUsage>>), ExplanationError> {
        let mut text = self.original.explain_change(&self.candidate, limit)?;
        let extra = self.review.as_ref().map(|review| {
            section::append(&mut text, limit, self.original, &self.candidate, review)
        });
        Ok((text, extra))
    }
}

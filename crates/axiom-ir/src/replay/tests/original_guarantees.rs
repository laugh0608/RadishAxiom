//! 原保证在同次预览的候选表上重查。仅测试，不向预览或报告增加字段。
mod binding;
mod cases;
mod comparison;
mod failures;
mod isolation;
mod trips;

use super::*;
use crate::{
    nodes::NodeGraphAnalysis,
    obligations::{Obligation, ObligationSubject},
    surface::compile,
    verification::{
        PreviewError, PreviewLimits, VerificationPreview, preview_verification,
        tests::limits as preview_limits,
    },
};
use ReplayResource as R;
use binding::{Binding, Goal};
use engine::Engine;
use std::cell::Cell;
use trips::{rows, source};

#[derive(Clone, Debug, Eq, PartialEq)]
enum Stop {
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

type Review<T> = std::result::Result<T, Stop>;

impl From<ReplayError> for Stop {
    fn from(error: ReplayError) -> Self {
        match error {
            ReplayError::ResourceLimit { resource, .. } => Self::Work(resource),
            other => panic!("unexpected recheck error: {other:?}"),
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
enum Finding {
    Holds,
    False(RowDiagnosis),
    FormulaFault,
}

#[derive(Debug, PartialEq, Eq)]
struct Checked {
    source: Binding,
    finding: Finding,
}

#[derive(Debug)]
struct Report {
    entries: Vec<Checked>,
    candidate: Binding,
    other_guarantees: Vec<Binding>,
    limits: ReplayLimits,
    material: usize,
    work: ReplayUsage,
}

#[derive(Clone, Copy)]
struct Caps {
    material: usize,
    work: ReplayLimits,
}

fn caps() -> Caps {
    Caps {
        material: 1 << 20,
        work: limits(),
    }
}

struct Task {
    original: Vec<Binding>,
    document: CanonicalDocument,
    world: Vec<u8>,
    material: usize,
    cap: Caps,
}

impl Task {
    fn prepare(old: &VerificationPreview<'_>, cap: Caps) -> Review<Self> {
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
        if old.types() != new.types() || ports(old) != ports(new) {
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

fn ports(graph: &NodeGraphAnalysis) -> std::collections::BTreeSet<(&str, &str, &str)> {
    let inputs = graph
        .nodes()
        .iter()
        .filter_map(|n| Some(("input", n.input_port()?, n.table_type())));
    let outputs = graph.outputs().iter().map(|o| {
        (
            "output",
            o.name.as_str(),
            graph.nodes()[o.node].table_type(),
        )
    });
    inputs.chain(outputs).collect()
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

// 只统计转换次数。计数不参与任务选择或结果传递。
thread_local! {
    static EVALUATIONS: Cell<usize> = const { Cell::new(0) };
}

pub(in crate::replay) fn count_evaluation() {
    EVALUATIONS.set(EVALUATIONS.get() + 1);
}

// 每次 run 都单独解析 IR。指针只在该调用内比较，不把地址写入结果。
// 即使两个程序共享同一契约或两次调用的 IR 字节完全相同，也不能混用引擎。
pub(in crate::replay) struct Origin<'a> {
    profile: ReplayProfile,
    input: ReplayInput<'a>,
    ir: &'a Value,
}

impl<'a> Origin<'a> {
    pub(in crate::replay) fn new(
        profile: ReplayProfile,
        input: ReplayInput<'a>,
        engine: &Engine<'a>,
    ) -> Self {
        Self {
            profile,
            input,
            ir: engine.ir,
        }
    }

    fn consume(self, task: Task, engine: Engine<'_>, replay: &DiagnosedReplay) -> Review<Report> {
        if !std::ptr::eq(self.ir, engine.ir) {
            return Err(Stop::Binding);
        }
        task.review(self.profile, self.input, engine, replay)
    }
}

// 由单次预览独占。只从首个保证取表，后续保证也逐项记录观察身份和材料用量。
pub(in crate::replay) struct Probe {
    task: Option<Task>,
    result: Review<Report>,
    material_limit: usize,
}

impl Probe {
    fn new(left: &VerificationPreview<'_>, cap: Caps) -> Self {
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

    pub(in crate::replay) fn begin<'a>(
        &self,
        profile: ReplayProfile,
        input: ReplayInput<'a>,
        engine: &Engine<'a>,
    ) -> Option<Origin<'a>> {
        (self.task.is_some() || self.result.is_ok()).then(|| Origin::new(profile, input, engine))
    }

    pub(in crate::replay) fn finish(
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
        let report = self.result.as_mut().expect("首项复核已完成");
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

    fn complete(
        self,
        left: &VerificationPreview<'_>,
        right: &VerificationPreview<'_>,
    ) -> Review<Report> {
        let report = self.result?;
        report.validate(left, right)?;
        Ok(report)
    }
}

fn probe<'a>(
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

//! 受限的仓内表交接。回调只读本次原件，暂存结果须在整次调用成功后才能交付。
//! 每段只重放一次。没有进程、文件或终端解析，也不接受外部观察。
pub use super::handoff::{Error, FromField, Mapping, Shape};
use super::{
    Compiled, GeneratorIdentity, ObligationKind, ReplayLimits, compile,
    handoff::{Delivery, ROW_LIMIT, Request},
    raw_digest,
};
use crate::replay::{
    Budget, DiagnosedReplay, ReplayOutcome, ReplayProfile, ReplayUsage, TargetReplayObservation,
};
#[cfg(test)]
mod metering;
#[cfg(test)]
mod tests;

/// 精确目标不兼容其他程序。登记模式只允许变更后的实际保证报告失败。
#[derive(Clone, Copy)]
pub enum Target<'a> {
    Exact(&'a str),
    Registered {
        source: &'a str,
        ir: &'a str,
        p2: &'a str,
        guarantee: &'a str,
        profile: ReplayProfile,
        accepts: fn(Shape<'_>, Shape<'_>) -> bool,
    },
}

#[derive(Clone, Copy)]
pub struct Program<'a> {
    pub source: &'a str,
    pub input: &'a str,
    pub output: &'a str,
    pub target: Target<'a>,
    pub limits: ReplayLimits,
}

/// 从同一编译实例和即将执行的世界借用。编译实例与请求本身不外借。
#[derive(Clone, Copy)]
pub struct Meta<'a> {
    pub source_digest: &'a str,
    pub document_id: &'a str,
    pub ir: &'a [u8],
    pub p2: &'a [u8],
    pub world: &'a [u8],
    pub target: &'a str,
    pub profile: ReplayProfile,
    pub generator: &'a GeneratorIdentity,
    pub limits: ReplayLimits,
    pub input: &'a str,
    pub output: &'a str,
    pub input_shape: Shape<'a>,
    pub output_shape: Shape<'a>,
    pub diagnostic_only: bool,
}

/// 以实际端口为键的紧凑行对象。第一段的 usage 尚不含后续绑定。
pub struct Output<'a> {
    pub meta: Meta<'a>,
    pub rows: &'a [u8],
    pub observation: &'a TargetReplayObservation,
    pub usage: &'a ReplayUsage,
}

/// 接收方声明顺序中的实际映射。usage 为上游含绑定的最终用量。
pub struct Bound<'a> {
    pub meta: Meta<'a>,
    pub rows: &'a [u8],
    pub mapping: Mapping<'a>,
    pub usage: &'a ReplayUsage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    First,
    Prepare,
    Bind,
    Approve,
    Second,
    Finish,
}

#[derive(Debug)]
pub struct Failure {
    pub step: Step,
    pub error: Error,
    pub trace: Option<Box<FailureTrace>>,
}

/// 只保留可核对的身份和计量，不把表、源码、路径和原始诊断带出失败分支。
#[derive(Debug)]
pub struct FailureTrace {
    pub source: String,
    pub document: String,
    pub ir: String,
    pub p2: String,
    pub target: String,
    pub profile: ReplayProfile,
    pub world: String,
    pub generator: String,
    pub diagnostic_only: bool,
    pub record: Option<FailureRecord>,
}

#[derive(Debug)]
pub struct FailureRecord {
    pub outcome: ReplayOutcome,
    pub reason: Option<&'static str>,
    pub observation: String,
    pub usage: ReplayUsage,
    pub total: ReplayUsage,
}

impl FailureRecord {
    fn from_replay(replay: &DiagnosedReplay) -> Self {
        Self {
            outcome: replay.observation.outcome(),
            reason: replay.reason,
            observation: replay.observation.artifact_digest().into(),
            usage: replay.observation.usage().clone(),
            total: replay.usage.clone(),
        }
    }
}

impl Step {
    fn fail(self, error: Error) -> Failure {
        Failure {
            step: self,
            error,
            trace: None,
        }
    }
}

impl Meta<'_> {
    fn failure(&self, step: Step, error: Error, record: Option<FailureRecord>) -> Failure {
        Failure {
            step,
            error,
            trace: Some(Box::new(FailureTrace {
                source: self.source_digest.into(),
                document: self.document_id.into(),
                ir: raw_digest(self.ir),
                p2: raw_digest(self.p2),
                target: self.target.into(),
                profile: self.profile,
                world: raw_digest(self.world),
                generator: self.generator.source_digest().into(),
                diagnostic_only: self.diagnostic_only,
                record,
            })),
        }
    }
}

struct Stage<'a> {
    spec: Program<'a>,
    compiled: Compiled,
    diagnostic_only: bool,
}

fn valid_digest(text: &str) -> bool {
    text.strip_prefix("sha256:").is_some_and(|hex| {
        hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

impl<'a> Stage<'a> {
    fn build(spec: Program<'a>) -> Result<Self, Error> {
        let compiled = compile(spec.source).map_err(|_| Error::Compile)?;
        let set = compiled.obligations();
        let mut guarantees = set
            .obligations()
            .iter()
            .filter(|item| item.kind() == ObligationKind::ContractGuarantee);
        let id = guarantees.next().ok_or(Error::Binding)?.id();
        if guarantees.next().is_some() {
            return Err(Error::Binding);
        }
        let diagnostic_only = match spec.target {
            Target::Exact(wanted) if wanted == id => false,
            Target::Registered {
                source,
                ir,
                p2,
                guarantee,
                profile,
                ..
            } if compiled.profile == profile
                && [source, ir, p2, guarantee].into_iter().all(valid_digest) =>
            {
                if id == guarantee && ir == set.ir_artifact() && p2 == set.artifact_digest() {
                    false
                } else if id != guarantee
                    && source != compiled.source_digest()
                    && ir != set.ir_artifact()
                    && p2 != set.artifact_digest()
                {
                    true
                } else {
                    return Err(Error::Binding);
                }
            }
            _ => return Err(Error::Binding),
        };
        Ok(Self {
            spec,
            compiled,
            diagnostic_only,
        })
    }

    fn meta<'s>(
        &'s self,
        world: &'s [u8],
        generator: &'s GeneratorIdentity,
        input_shape: Shape<'s>,
        output_shape: Shape<'s>,
    ) -> Result<Meta<'s>, Error> {
        if let Target::Registered { accepts, .. } = self.spec.target
            && !accepts(input_shape, output_shape)
        {
            return Err(Error::Binding);
        }
        let program = &self.compiled;
        Ok(Meta {
            source_digest: program.source_digest(),
            document_id: program.document().document_id(),
            ir: program.document().canonical_bytes(),
            p2: program.obligations().canonical_bytes(),
            world,
            target: program.guarantee()?.id(),
            profile: program.profile,
            generator,
            limits: self.spec.limits,
            input: self.spec.input,
            output: self.spec.output,
            input_shape,
            output_shape,
            diagnostic_only: self.diagnostic_only,
        })
    }

    fn request<'s>(&'s self, meta: Meta<'s>) -> Request<'s> {
        Request {
            program: &self.compiled,
            source: self.spec.source,
            target: meta.target,
            world: meta.world,
            generator: meta.generator,
            port: meta.output,
            limits: meta.limits,
        }
    }
}

fn execute<'a>(
    step: Step,
    meta: Meta<'a>,
    request: &'a Request<'a>,
    inspected: Option<usize>,
) -> Result<(Delivery<'a>, Vec<u8>), Failure> {
    let mut record = None;
    let mut result = request
        .execute(
            meta.diagnostic_only,
            inspected.map(|cost| (meta.output_shape, cost)),
            |r| {
                record = Some(FailureRecord::from_replay(r));
            },
        )
        .map_err(|e| meta.failure(step, e, record))?;
    let rows = result.export(request).map_err(|e| {
        meta.failure(
            step,
            e,
            Some(FailureRecord {
                observation: result.observation().artifact_digest().into(),
                outcome: result.observation().outcome(),
                reason: None,
                usage: result.observation().usage().clone(),
                total: result.usage().clone(),
            }),
        )
    })?;
    Ok((result, rows))
}

fn initial<T>(
    spec: Program<'_>,
    rows: &[u8],
    generator: &GeneratorIdentity,
    consume: impl FnOnce(&Request<'_>, Meta<'_>, &mut Delivery<'_>, &[u8]) -> Result<T, Failure>,
) -> Result<T, Failure> {
    let fail = |error| Step::First.fail(error);
    if rows.len() > ROW_LIMIT {
        return Err(fail(Error::RowLimit));
    }
    let stage = Stage::build(spec).map_err(fail)?;
    // 预检只能消费类型项。把所计项数全额扣回同次重放的剩额，观察本身不变。
    let mut check = Budget::new(spec.limits);
    let input = Shape::get(&stage.compiled, true, spec.input, &mut check).map_err(fail)?;
    let output = Shape::get(&stage.compiled, false, spec.output, &mut check).map_err(fail)?;
    let world = stage
        .compiled
        .input_world(rows)
        .map_err(|_| fail(Error::Input))?;
    let meta = stage.meta(&world, generator, input, output).map_err(fail)?;
    let request = stage.request(meta);
    let (mut result, bytes) = execute(Step::First, meta, &request, Some(check.usage.type_items))?;
    consume(&request, meta, &mut result, &bytes)
}

fn view<'a>(meta: Meta<'a>, delivery: &'a Delivery<'_>, rows: &'a [u8]) -> Output<'a> {
    Output {
        meta,
        rows,
        observation: delivery.observation(),
        usage: delivery.usage(),
    }
}

/// 运行一次，成功时临时借出完整表。返回 None 表示调用方核对失败。
pub fn single<T>(
    program: Program<'_>,
    rows: &[u8],
    generator: &GeneratorIdentity,
    finish: impl FnOnce(Output<'_>) -> Option<T>,
) -> Result<T, Failure> {
    initial(program, rows, generator, |_, meta, result, bytes| {
        finish(view(meta, result, bytes)).ok_or_else(|| Step::Finish.fail(Error::Rejected))
    })
}

/// 实收汇总获准后才编译下一段。批准只作用于已经展开的同一世界。
pub fn pair<'next, T>(
    first: Program<'_>,
    rows: &[u8],
    generator: &GeneratorIdentity,
    prepare: impl FnOnce(Output<'_>) -> Option<(Program<'next>, Mapping<'next>)>,
    approve: impl FnOnce(Bound<'_>) -> bool,
    finish: impl FnOnce(Output<'_>) -> Option<T>,
) -> Result<T, Failure> {
    initial(first, rows, generator, |origin, meta, result, summary| {
        let (program, map) = prepare(view(meta, result, summary))
            .ok_or_else(|| Step::Prepare.fail(Error::Rejected))?;
        let next = Stage::build(program).map_err(|e| Step::Prepare.fail(e))?;
        let fail = |e| Step::Bind.fail(e);
        let bound = result
            .bind(origin, &next.compiled, program.input, map)
            .map_err(fail)?;
        let output = result
            .inspect(&next.compiled, false, program.output)
            .map_err(fail)?;
        let world = bound.world(&next.compiled).map_err(fail)?;
        let meta = next
            .meta(&world, generator, *bound.shape(), output)
            .map_err(fail)?;
        if !approve(Bound {
            meta,
            rows: bound.bytes(),
            mapping: &bound.mapping,
            usage: result.usage(),
        }) {
            return Err(Step::Approve.fail(Error::Rejected));
        }
        let request = next.request(meta);
        let (delivery, bytes) = execute(Step::Second, meta, &request, None)?;
        finish(view(meta, &delivery, &bytes)).ok_or_else(|| Step::Finish.fail(Error::Rejected))
    })
}

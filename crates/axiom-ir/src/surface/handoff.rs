//! 仓内单进程交接。请求借用本次原件，结果不能脱离请求或重新贴上另一窗口的身份。
mod mapping;
use mapping::check_mapping;
pub use mapping::{FromField, Mapping};

use super::{
    Compiled, GeneratorIdentity, ReplayError, ReplayInput, ReplayLimits, ReplayWorldInput,
    raw_digest,
};
use crate::{
    declarations::{Field, Label, TableType, ValueType},
    json,
    replay::{
        Budget, ReplayOutcome, ReplayResource as R, ReplayStage, ReplayUsage,
        TargetReplayObservation,
        handoff::{self, Cell, Row},
    },
};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Compile,
    Input,
    RowLimit,
    Rejected,
    Binding,
    Outcome(ReplayOutcome),
    Replay(ReplayError),
}

impl From<ReplayError> for Error {
    fn from(e: ReplayError) -> Self {
        Self::Replay(e)
    }
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy)]
pub struct Shape<'a> {
    pub table: &'a TableType,
    pub fields: &'a [Field],
}

impl<'a> Shape<'a> {
    pub(super) fn get(
        program: &'a Compiled,
        input: bool,
        port: &str,
        budget: &mut Budget,
    ) -> Result<Self> {
        let graph = program.document().components().analysis().graph();
        let types = graph.types();
        for cost in [
            graph.nodes().len(),
            graph.outputs().len(),
            types.record_types().len(),
            types.table_types().len(),
        ] {
            budget.charge(R::TypeItems, cost)?;
        }
        for record in types.record_types() {
            let fields = &record.definition().fields;
            budget.charge(R::TypeItems, fields.len())?;
            if fields.iter().any(|f| f.label != Label::Public) {
                return Err(Error::Binding);
            }
        }
        let id = if input {
            let mut inputs = graph
                .nodes()
                .iter()
                .filter_map(|n| Some((n.input_port()?, n.table_type())));
            let Some((name, id)) = inputs.next() else {
                return Err(Error::Binding);
            };
            if inputs.next().is_some() || name != port {
                return Err(Error::Binding);
            }
            id
        } else {
            let [output] = graph.outputs() else {
                return Err(Error::Binding);
            };
            if output.name != port {
                return Err(Error::Binding);
            }
            graph.nodes()[output.node].table_type()
        };
        let table = types
            .table_types()
            .iter()
            .find(|t| t.id() == id)
            .ok_or(Error::Binding)?
            .definition();
        let fields = &types
            .record_types()
            .iter()
            .find(|r| r.id() == table.record_type)
            .ok_or(Error::Binding)?
            .definition()
            .fields;
        if fields
            .iter()
            .any(|f| !matches!(f.value_type, ValueType::Text | ValueType::Int { .. }))
        {
            return Err(Error::Binding);
        }
        Ok(Self { table, fields })
    }
}

pub(super) struct Request<'a> {
    pub program: &'a Compiled,
    pub source: &'a str,
    pub target: &'a str,
    pub world: &'a [u8],
    pub generator: &'a GeneratorIdentity,
    pub port: &'a str,
    pub limits: ReplayLimits,
}

pub(super) struct Delivery<'a> {
    origin: &'a Request<'a>,
    shape: Shape<'a>,
    rows: Vec<Row>,
    observation: TargetReplayObservation,
    budget: Budget,
}

impl Request<'_> {
    #[cfg(test)]
    pub fn run(&self) -> Result<Delivery<'_>> {
        self.execute(false, None, |_| {})
    }

    pub(super) fn execute<'a>(
        &'a self,
        diagnostic_only: bool,
        inspected: Option<(Shape<'a>, usize)>,
        rejected: impl FnOnce(&crate::replay::DiagnosedReplay),
    ) -> Result<Delivery<'a>> {
        if self.source.len() > super::SOURCE_LIMIT
            || raw_digest(self.source.as_bytes()) != self.program.source_digest()
            || self.program.guarantee()?.id() != self.target
        {
            return Err(Error::Binding);
        }
        let outputs = self
            .program
            .document()
            .components()
            .analysis()
            .graph()
            .outputs();
        if !matches!(outputs,[out] if out.name==self.port) {
            return Err(Error::Binding);
        }
        let input = ReplayInput {
            document: self.program.document(),
            obligations: self.program.obligations(),
            obligation_id: self.target,
            world: ReplayWorldInput::Provided(self.world),
            generator: self.generator,
        };
        let handoff::Report { mut replay, rows } = handoff::evaluate(
            self.program.profile,
            input,
            (!diagnostic_only).then_some(self.port),
            self.limits,
            inspected.map_or(0, |(_, cost)| cost),
        )?;
        let rows = match rows {
            Ok(Some(rows)) => rows,
            Err(error) => {
                rejected(&replay);
                return Err(error.into());
            }
            Ok(None) => {
                rejected(&replay);
                return Err(match replay.observation.outcome() {
                    ReplayOutcome::TargetNotViolated => Error::Binding,
                    outcome => Error::Outcome(outcome),
                });
            }
        };
        let mut budget = Budget {
            limits: self.limits,
            stage: ReplayStage::Diagnosis,
            usage: std::mem::take(&mut replay.usage),
        };
        let shape = match inspected {
            Some((shape, _)) => shape,
            None => Shape::get(self.program, false, self.port, &mut budget).inspect_err(|_| {
                replay.usage = std::mem::take(&mut budget.usage);
                rejected(&replay);
            })?,
        };
        Ok(Delivery {
            shape,
            origin: self,
            observation: replay.observation,
            rows,
            budget,
        })
    }
}

pub(super) const ROW_LIMIT: usize = 64 * 1024;

// 绑定与导出共用编码。先收重放开销，再在分配之前限制实际转义后的行字节。
struct Writer<'a> {
    bytes: Vec<u8>,
    budget: &'a mut Budget,
}
impl Writer<'_> {
    fn push(&mut self, bytes: &[u8]) -> Result<()> {
        self.budget.charge(R::OutputBytes, bytes.len())?;
        if bytes.len() > ROW_LIMIT - self.bytes.len() {
            return Err(Error::RowLimit);
        }
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
    fn string(&mut self, text: &str) -> Result<()> {
        self.budget.step()?;
        self.budget.charge(R::TextBytes, text.len())?;
        let mut status = Ok(());
        json::emit_string(text, &mut |chunk| {
            if status.is_ok() {
                status = self.push(chunk);
            }
        });
        status
    }
}

/// 行字节只能通过这次绑定的接收程序展开。诊断或展示字符串不进入这里。
pub(super) struct BoundInput<'a> {
    receiver: &'a Compiled,
    pub(super) mapping: Vec<(&'a str, FromField<'a>)>,
    shape: Shape<'a>,
    bytes: Vec<u8>,
}
impl BoundInput<'_> {
    pub fn shape(&self) -> &Shape<'_> {
        &self.shape
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn world(&self, program: &Compiled) -> Result<Vec<u8>> {
        if !std::ptr::eq(self.receiver, program) {
            return Err(Error::Binding);
        }
        self.receiver
            .input_world(&self.bytes)
            .map_err(|_| Error::Binding)
    }
}

impl<'origin> Delivery<'origin> {
    pub fn shape(&self) -> &Shape<'origin> {
        &self.shape
    }
    // 一个请求实例只对应一个调用上下文。即使所有字节相同也拒绝跨调用替换。
    pub fn rows(&self, request: &Request<'_>) -> Result<&[Row]> {
        if !std::ptr::eq(self.origin, request) {
            return Err(Error::Binding);
        }
        Ok(&self.rows)
    }
    pub fn observation(&self) -> &TargetReplayObservation {
        &self.observation
    }
    pub fn usage(&self) -> &ReplayUsage {
        &self.budget.usage
    }

    pub fn bind<'a>(
        &mut self,
        request: &Request<'_>,
        receiver: &'a Compiled,
        port: &str,
        map: Mapping<'a>,
    ) -> Result<BoundInput<'a>> {
        self.rows(request)?;
        let input = Shape::get(receiver, true, port, &mut self.budget)?;
        let sources = check_mapping(&self.shape, &input, map, &mut self.budget)?;
        let bytes = Writer::table(&mut self.budget, port, &self.rows, &input, Some(&sources))?;
        Ok(BoundInput {
            receiver,
            mapping: sources,
            shape: input,
            bytes,
        })
    }

    pub(super) fn export(&mut self, request: &Request<'_>) -> Result<Vec<u8>> {
        self.rows(request)?;
        let shape = *self.shape();
        Writer::table(&mut self.budget, request.port, &self.rows, &shape, None)
    }

    pub(super) fn inspect<'a>(
        &mut self,
        program: &'a Compiled,
        input: bool,
        port: &str,
    ) -> Result<Shape<'a>> {
        Shape::get(program, input, port, &mut self.budget)
    }
}

impl<'a> Writer<'a> {
    fn table(
        budget: &'a mut Budget,
        port: &str,
        rows: &[Row],
        shape: &Shape<'_>,
        mapping: Option<Mapping<'_>>,
    ) -> Result<Vec<u8>> {
        let mut out = Writer {
            bytes: Vec::new(),
            budget,
        };
        out.push(b"{")?;
        out.string(port)?;
        out.push(b":[")?;
        for (i, row) in rows.iter().enumerate() {
            out.budget.charge(R::Rows, 1)?;
            if mapping.is_none() {
                // 新增导出逐行访问已有单元。绑定沿用原版映射和字符串费用。
                out.budget.charge(R::ValueCells, shape.fields.len())?;
                out.budget.step()?;
                out.budget.charge(R::Comparisons, shape.fields.len())?;
            }
            if i > 0 {
                out.push(b",")?;
            }
            out.push(b"{")?;
            for (j, field) in shape.fields.iter().enumerate() {
                if j > 0 {
                    out.push(b",")?;
                }
                out.string(&field.name)?;
                out.push(b":")?;
                let source = match mapping {
                    Some(resolved) => resolved.get(j).ok_or(Error::Binding)?.1,
                    None => FromField::Same(&field.name),
                };
                let value = match source {
                    FromField::Constant(n) => n,
                    FromField::Same(name) | FromField::Rename(name) => {
                        match row.get(name).ok_or(Error::Binding)? {
                            Cell::Text(s) => s,
                            Cell::Int(n) => n.as_str(),
                        }
                    }
                };
                out.string(value)?;
            }
            out.push(b"}")?;
        }
        out.push(b"]}")?;
        Ok(out.bytes)
    }
}

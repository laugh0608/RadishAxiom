//! 仓内单进程交接。请求借用本次原件，结果不能脱离请求或重新贴上另一窗口的身份。
use super::{
    Compiled, GeneratorIdentity, ReplayError, ReplayInput, ReplayLimits, ReplayWorldInput,
    raw_digest,
};
use crate::{
    declarations::{Field, Label, TableType, ValueType},
    integer::Integer,
    json,
    replay::{
        Budget, ReplayOutcome, ReplayResource as R, ReplayStage, ReplayUsage,
        TargetReplayObservation,
        handoff::{self, Cell, Row},
    },
};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Error {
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

pub(super) struct Shape<'a> {
    pub table: &'a TableType,
    pub fields: &'a [Field],
}

impl<'a> Shape<'a> {
    fn get(program: &'a Compiled, input: bool, port: &str, budget: &mut Budget) -> Result<Self> {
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
    pub fn run(&self) -> Result<Delivery<'_>> {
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
        let (replay, rows) =
            handoff::evaluate(self.program.profile, input, self.port, self.limits)?;
        let rows = rows.ok_or(Error::Outcome(replay.observation.outcome()))?;
        let mut budget = Budget {
            limits: self.limits,
            stage: ReplayStage::Diagnosis,
            usage: replay.usage,
        };
        let shape = Shape::get(self.program, false, self.port, &mut budget)?;
        Ok(Delivery {
            shape,
            origin: self,
            observation: replay.observation,
            rows,
            budget,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FromField<'a> {
    Same(&'a str),
    Constant(&'a str),
}

pub(super) type Mapping<'a> = &'a [(&'a str, FromField<'a>)];

/// 只支持同名、同类型的完整传递和额外的有界整数常量。空表同样先检查全体字段。
fn check_mapping<'a>(
    from: &Shape<'_>,
    to: &Shape<'_>,
    map: Mapping<'a>,
    b: &mut Budget,
) -> Result<Vec<FromField<'a>>> {
    if from.table.capacity != to.table.capacity
        || from.table.primary_key != to.table.primary_key
        || map.len() != to.fields.len()
    {
        return Err(Error::Binding);
    }
    let mut copied = 0;
    b.charge(R::ValueCells, map.len())?;
    let mut sources = Vec::with_capacity(map.len());
    for field in to.fields {
        b.step()?;
        let name = field.name.as_str();
        b.charge(R::Comparisons, map.len())?;
        let (_, src) = map
            .iter()
            .find(|(dest, _)| *dest == name)
            .ok_or(Error::Binding)?;
        b.charge(R::Comparisons, from.fields.len())?;
        let old = from.fields.iter().find(|f| f.name == name);
        match (old, *src, &field.value_type) {
            (Some(previous), FromField::Same(key), _) if key == name && previous == field => {
                copied += 1
            }
            (None, FromField::Constant(n), ValueType::Int { lower, upper }) => {
                b.observe(R::IntegerDigits, n.trim_start_matches('-').len())?;
                b.charge(R::DigitWork, n.len())?;
                b.charge(R::ValueCells, n.len())?;
                let i = Integer::parse(n).ok_or(Error::Binding)?;
                if &i < lower || &i > upper {
                    return Err(Error::Binding);
                }
            }
            _ => return Err(Error::Binding),
        }
        sources.push(*src);
    }
    if copied != from.fields.len() {
        return Err(Error::Binding);
    }
    Ok(sources)
}

// 只在进入已有 input_world 时使用行输入字节。逐块计量转义后的 UTF-8，失败丢弃整个缓冲。
struct Writer<'a> {
    bytes: Vec<u8>,
    budget: &'a mut Budget,
}
impl Writer<'_> {
    fn push(&mut self, bytes: &[u8]) -> Result<()> {
        self.budget.charge(R::OutputBytes, bytes.len())?;
        if bytes.len() > super::JSON.max_input_bytes - self.bytes.len() {
            return Err(self.budget.error(R::WorldBytes).into());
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

impl Delivery<'_> {
    pub fn shape(&self) -> &Shape<'_> {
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
        map: Mapping<'_>,
    ) -> Result<BoundInput<'a>> {
        self.rows(request)?;
        let input = Shape::get(receiver, true, port, &mut self.budget)?;
        let sources = check_mapping(&self.shape, &input, map, &mut self.budget)?;
        let mut out = Writer {
            bytes: Vec::new(),
            budget: &mut self.budget,
        };
        out.push(b"{")?;
        out.string(port)?;
        out.push(b":[")?;
        for (i, row) in self.rows.iter().enumerate() {
            out.budget.charge(R::Rows, 1)?;
            if i > 0 {
                out.push(b",")?;
            }
            out.push(b"{")?;
            for (j, (field, source)) in input.fields.iter().zip(&sources).enumerate() {
                if j > 0 {
                    out.push(b",")?;
                }
                out.string(&field.name)?;
                out.push(b":")?;
                let value = match *source {
                    FromField::Constant(n) => n,
                    FromField::Same(name) => match row.get(name).ok_or(Error::Binding)? {
                        Cell::Text(s) => s,
                        Cell::Int(n) => n.as_str(),
                    },
                };
                out.string(value)?;
            }
            out.push(b"}")?;
        }
        out.push(b"]}")?;
        Ok(BoundInput {
            receiver,
            shape: input,
            bytes: out.bytes,
        })
    }
}

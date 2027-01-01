//! 原型的本机展示。只从本次求值读取事实，不改变规范观察或再次解释表达式。
mod precondition;
use super::{
    Budget, DiagnosedReplay, ReplayError, ReplayInput, ReplayLimits, ReplayProfile, ReplayResource,
    Result, Trace,
    engine::{Engine, Val},
};
use crate::declarations::{Field, Label, TableType};
pub(super) use precondition::PreTrace;
pub(crate) use precondition::{PreIssue, PreRejection, Precondition, PreconditionKind};
use std::fmt::{self, Write};

#[derive(Clone, Copy)]
pub(crate) struct Source<'a> {
    pub digest: &'a str,
    pub check_conflict: bool,
    pub precondition: Option<Precondition<'a>>,
}

/// 仅绑定带源码的本机展示。缩减在同一规范目标内比较完整行诊断。
pub(crate) struct Binding {
    pub source_digest: String,
    pub observation_digest: String,
    /// 引用行合取的规范首错及原生成器。仅供本机源码回指和缩减末轮重新预览。
    pub reference_clause: Option<(Box<super::RowViolation>, super::GeneratorIdentity)>,
}

pub(crate) fn evaluate(
    profile: ReplayProfile,
    input: ReplayInput<'_>,
    limits: ReplayLimits,
    source: Option<Source<'_>>,
) -> Result<(DiagnosedReplay, String)> {
    let mut output = String::new();
    let replay = super::run(profile, input, limits, Trace::Preview(&mut output, source))?;
    Ok((replay, output))
}

fn scalar(engine: &Engine<'_>, value: usize, writer: &mut DisplayBudget<'_>) -> Result<()> {
    match &engine.values[value] {
        Val::Text(s) => write!(writer, "{s:?}"),
        Val::Bool(v) => write!(writer, "{v}"),
        Val::Int(v) => writer.write_str(v.as_str()),
        Val::Enum(ty, n) => writer.write_str(&engine.enums[ty].members[*n]),
        _ => return Err(ReplayError::Internal("unsupported display type")),
    }
    .map_err(|_| writer.budget.error(ReplayResource::OutputBytes))
}

struct DisplayBudget<'a> {
    text: &'a mut String,
    budget: &'a mut Budget,
}
impl Write for DisplayBudget<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.budget
            .charge(ReplayResource::OutputBytes, s.len())
            .map_err(|_| fmt::Error)?;
        self.text.push_str(s);
        Ok(())
    }
}

pub(super) struct Output<'a> {
    pub table: &'a TableType,
    pub fields: &'a [Field],
    pub rows: &'a [usize],
}

/// 终端与内部交接共用公开性和唯一就绪端口检查。空表也必须经过同一路径。
pub(super) fn public_output<'a>(engine: &'a Engine<'_>) -> Result<(&'a str, Output<'a>)> {
    if engine
        .records
        .values()
        .flat_map(|r| &r.fields)
        .any(|f| f.label != Label::Public)
    {
        return Err(ReplayError::Internal("preview requires public fields"));
    }
    let mut ports = engine
        .interfaces
        .iter()
        .filter(|((kind, _), _)| *kind == "output");
    let Some(((_, port), &node)) = ports.next() else {
        return Err(ReplayError::Internal("no output"));
    };
    let rows = engine
        .computed
        .get(node)
        .ok_or(ReplayError::Internal("missing output"))?;
    if ports.next().is_some() || !rows.ok || !rows.ready {
        return Err(ReplayError::Internal("expected one ready output"));
    }
    let table = engine.table_type(node);
    let fields = &engine.records[table.record_type.as_str()].fields;
    Ok((
        port,
        Output {
            table,
            fields,
            rows: &rows.rows,
        },
    ))
}

pub(super) fn render(engine: &Engine<'_>, out: &mut String, b: &mut Budget) -> Result<()> {
    let (
        _,
        Output {
            table,
            fields,
            rows,
        },
    ) = public_output(engine)?;
    let cap = b.error(ReplayResource::OutputBytes);
    let mut writer = DisplayBudget {
        text: out,
        budget: b,
    };
    for &row in rows {
        let Val::Record(_, values) = &engine.values[row] else {
            return Err(ReplayError::Internal("output row"));
        };
        // The one-row text view depends on shape alone, never a name or known greeting.
        if rows.len() == 1
            && fields.len() == 2
            && table.primary_key.len() == 1
            && let Some(i) = fields.iter().position(|f| f.name != table.primary_key[0])
            && let Val::Text(s) = &engine.values[values[i]]
            && s.chars().all(|ch| {
                !ch.is_control() && !matches!(ch,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
        {
            writeln!(writer, "{s}").map_err(|_| cap)?;
            return Ok(());
        }
        for (i, (f, &value)) in fields.iter().zip(values).enumerate() {
            writer.budget.step()?;
            write!(writer, "{}{}=", if i == 0 { "" } else { "  " }, f.name)
                .map_err(|_| writer.budget.error(ReplayResource::OutputBytes))?;
            scalar(engine, value, &mut writer)?;
        }
        writeln!(writer).map_err(|_| writer.budget.error(ReplayResource::OutputBytes))?;
    }
    Ok(())
}

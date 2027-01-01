//! 仓内 A 类源码原型。只接收公开合成材料。仅表转换进入 IR v0.2。
mod ast;
mod check;
pub mod composition;
mod handoff;
mod locations;
mod lower;
mod parser;
mod pure_text;
mod rows;
#[cfg(test)]
mod tests;

use crate::{
    document::{CanonicalDocument, check_canonical_document},
    json::JsonLimits,
    obligations::{
        Obligation, ObligationKind, ObligationLimits, ObligationProfile, ObligationSet,
        generate_obligations, raw_digest,
    },
    query::GeneratorIdentity,
    replay::{
        self, DiagnosedReplay, ReplayError, ReplayInput, ReplayLimits, ReplayProfile,
        ReplayWorldInput,
    },
};
use ast::Error;
pub use locations::{
    FailureLocations, Location, PreconditionDiagnostic, PreconditionFailure, TerminalPreview,
};
pub use pure_text::{TextComparison, TextEntry, TextGoal, TextOutcome, TextTarget};
use std::fmt;

pub const SOURCE_LIMIT: usize = parser::SOURCE_LIMIT;

fn check_empty_effects(empty: bool) -> Result<(), &'static str> {
    if empty {
        Ok(())
    } else {
        Err("原型仅支持空效果")
    }
}

#[derive(Debug)]
pub struct Diagnostic {
    pub line: usize,
    pub column: usize,
    pub bytes: std::ops::Range<usize>,
    pub message: &'static str,
}

fn position(source: &str, offset: usize) -> (usize, usize) {
    let prefix = &source[..source.floor_char_boundary(offset)];
    (
        prefix.bytes().filter(|b| *b == b'\n').count() + 1,
        prefix
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count()
            + 1,
    )
}

impl Diagnostic {
    fn at(source: &str, error: Error) -> Self {
        let (line, column) = position(source, error.span.start);
        Self {
            line,
            column,
            bytes: error.span,
            message: error.message,
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{} {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for Diagnostic {}

const JSON: JsonLimits = JsonLimits {
    max_input_bytes: 1 << 20,
    max_values: 100_000,
    max_nesting: 128,
};

#[derive(Debug)]
pub struct Compiled {
    source_digest: String,
    document: CanonicalDocument,
    obligations: ObligationSet,
    locations: locations::Locations,
    profile: ReplayProfile,
}

impl Compiled {
    pub fn source_digest(&self) -> &str {
        &self.source_digest
    }
    pub fn document(&self) -> &CanonicalDocument {
        &self.document
    }
    pub fn obligations(&self) -> &ObligationSet {
        &self.obligations
    }
}

/// 驱动先选择入口。标量没有表文档、世界或 P2，不得隐式转换。
#[derive(Debug)]
pub enum Entry {
    Transform(Box<Compiled>),
    Text(TextEntry),
}

pub fn compile_entry(source: &str) -> Result<Entry, Box<dyn std::error::Error>> {
    match parser::parse_entry(source).map_err(|e| Diagnostic::at(source, e))? {
        parser::ParsedEntry::Transform(program) => compile_table(source, &program)
            .map(Box::new)
            .map(Entry::Transform),
        parser::ParsedEntry::Text(entry) => Ok(Entry::Text(entry)),
    }
}

/// 保留原表入口。只生成规范 IR 与完整派生集合，不接受外部填入的 ID 或状态。
pub fn compile(source: &str) -> Result<Compiled, Box<dyn std::error::Error>> {
    let program = parser::parse(source).map_err(|e| Diagnostic::at(source, e))?;
    compile_table(source, &program)
}

fn compile_table(
    source: &str,
    program: &ast::Program,
) -> Result<Compiled, Box<dyn std::error::Error>> {
    let typed = check::check(program).map_err(|e| Diagnostic::at(source, e))?;
    let (bytes, mut locations) = lower::lower(&typed);
    let document = check_canonical_document(&bytes, JSON)?;
    let obligations = generate_obligations(
        &document,
        ObligationProfile::VerificationV0_2,
        ObligationLimits {
            ir_json: JSON,
            max_obligations: 256,
            max_definition_bytes: 1 << 20,
            max_path_bytes: 1 << 20,
            max_output_bytes: 2 << 20,
        },
    )?;
    let profile = match program.body {
        ast::Body::Map { .. } => ReplayProfile::MapFilterV0_1,
        ast::Body::Join(_) => ReplayProfile::MapFilterJoinV0_2,
        ast::Body::Group { .. } => ReplayProfile::MapFilterJoinGroupV0_3,
    };
    locations.index_conflict_positions(source);
    Ok(Compiled {
        profile,
        source_digest: raw_digest(source.as_bytes()),
        document,
        obligations,
        locations,
    })
}

impl Compiled {
    pub fn guarantee(&self) -> Result<&Obligation, ReplayError> {
        self.obligations
            .obligations()
            .iter()
            .find(|o| o.kind() == ObligationKind::ContractGuarantee)
            .ok_or(ReplayError::Internal("missing guarantee"))
    }

    /// 只重放当前程序的一个保证。输入、前提或保证拒绝时不展示结果表。
    pub fn preview(
        &self,
        world: &[u8],
        generator: &GeneratorIdentity,
        limits: ReplayLimits,
    ) -> Result<(DiagnosedReplay, String), ReplayError> {
        let target = self.guarantee()?.id();
        let (mut replay, output) = self.preview_target(world, generator, limits, target, true)?;
        self.present_conflict(&mut replay, target, limits)?;
        Ok((replay, output))
    }

    #[cfg(test)]
    pub(crate) fn preview_base(
        &self,
        world: &[u8],
        generator: &GeneratorIdentity,
        limits: ReplayLimits,
        check_conflict: bool,
    ) -> Result<(DiagnosedReplay, String), ReplayError> {
        self.preview_target(
            world,
            generator,
            limits,
            self.guarantee()?.id(),
            check_conflict,
        )
    }

    fn preview_target(
        &self,
        world: &[u8],
        generator: &GeneratorIdentity,
        limits: ReplayLimits,
        obligation_id: &str,
        check_conflict: bool,
    ) -> Result<(DiagnosedReplay, String), ReplayError> {
        let input = ReplayInput {
            document: &self.document,
            obligations: &self.obligations,
            obligation_id,
            generator,
            world: ReplayWorldInput::Provided(world),
        };
        let unique = |id: &str, issue: &_| self.locations.unique_rejection(id, issue);
        let pre = self
            .locations
            .traced_assumption
            .as_ref()
            .map(|(contract, kind)| replay::preview::Precondition {
                contract,
                kind: *kind,
                unique: &unique,
            });
        let source = replay::preview::Source {
            digest: self.source_digest(),
            check_conflict,
            precondition: pre,
        };
        replay::preview::evaluate(self.profile, input, limits, Some(source))
    }
}

/// 只展示重放实际记录的匹配数，不把其他求值故障归到连接条件。
pub fn join_match_count(replay: &DiagnosedReplay) -> Option<usize> {
    replay.join_matches
}

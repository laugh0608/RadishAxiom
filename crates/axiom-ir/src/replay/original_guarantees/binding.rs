//! 从预览原件和逐目标观察独立核对身份，不以目标在数组中的位置跨候选配对。
use super::*;
use crate::{obligations::GenerationError, verification::PendingTarget};

pub(super) fn parse_error(e: JsonError) -> Stop {
    match e.kind {
        json::JsonErrorKind::ResourceLimit(r) => Stop::JsonLimit(r),
        _ => Stop::Binding,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::replay) struct Goal {
    pub target: String,
    pub contract: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::replay) struct Binding {
    pub ir: String,
    pub obligations: String,
    pub goal: Goal,
    pub observation: String,
    pub world: String,
    pub generator: String,
}

pub(in crate::replay) fn targets<'a>(
    p: &'a VerificationPreview<'a>,
) -> impl Iterator<Item = (&'a Obligation, &'a PendingTarget<'a>)> {
    p.pending_targets()
        .filter(|(o, _)| o.kind() == ObligationKind::ContractGuarantee)
}

// 封套格式或字段缺失时撤回复核，不对可选诊断使用强制取值。
fn member<'a>(v: &'a Value, key: &str) -> Review<&'a Value> {
    let Value::Object(members) = v else {
        return Err(Stop::Binding);
    };
    members
        .iter()
        .find(|(k, _, _)| k == key)
        .map(|(_, value, _)| value)
        .ok_or(Stop::Binding)
}

fn field<'a>(v: &'a Value, key: &str) -> Review<&'a str> {
    match member(v, key)? {
        Value::String(value) => Ok(value),
        _ => Err(Stop::Binding),
    }
}

impl Binding {
    pub(in crate::replay) fn from_run(
        input: ReplayInput<'_>,
        r: &DiagnosedReplay,
        parser: JsonLimits,
    ) -> Review<Self> {
        let ReplayWorldInput::Provided(world) = input.world else {
            return Err(Stop::Binding);
        };
        let target = input
            .obligations
            .obligations()
            .iter()
            .find(|o| o.id() == input.obligation_id)
            .ok_or(Stop::Binding)?;
        let bound = Self::checked(input.document, input.obligations, world, target, r, parser)?;
        if input.generator.source_digest() != bound.generator {
            return Err(Stop::Binding);
        }
        Ok(bound)
    }

    fn checked(
        doc: &CanonicalDocument,
        set: &ObligationSet,
        world: &[u8],
        target: &Obligation,
        replay: &DiagnosedReplay,
        parser: JsonLimits,
    ) -> Review<Self> {
        let ObligationSubject::Contract { id, path } =
            target.subject(parser).map_err(|e| match e {
                GenerationError::Json(reason) => parse_error(reason),
                _ => Stop::Binding,
            })?
        else {
            return Err(Stop::Binding);
        };
        let observation = &replay.observation;
        let bytes = observation.canonical_bytes();
        let body = json::parse(bytes, parser).map_err(parse_error)?;
        let stamp = member(&body, "binding")?;
        let ir = raw_digest(doc.canonical_bytes());
        let obligations = raw_digest(set.canonical_bytes());
        let world = raw_digest(world);
        let profile = ReplayProfile::MapFilterV0_1;
        if target.kind() != ObligationKind::ContractGuarantee
            || !path.is_empty()
            || set.ir_artifact() != ir
            || set.ir_document_digest() != doc.document_id()
            || set.artifact_digest() != obligations
            || raw_digest(bytes) != observation.artifact_digest()
            || field(&body, "profile")? != profile.as_str()
            || field(&body, "rule_digest")? != raw_digest(profile.rule_bytes())
            || field(member(&body, "source")?, "kind")? != "provided-world"
            || field(&body, "world_raw_digest")? != world
            || field(stamp, "ir_artifact")? != ir
            || field(stamp, "ir_document_digest")? != doc.document_id()
            || field(stamp, "obligation_set_artifact")? != obligations
            || field(stamp, "obligation")? != target.id()
            || field(stamp, "semantics_digest")?
                != format!("sha256:{}", doc.version().semantics_sha256())
        {
            return Err(Stop::Binding);
        }
        Ok(Self {
            ir,
            obligations,
            world,
            goal: Goal {
                target: target.id().into(),
                contract: id,
            },
            observation: observation.artifact_digest().into(),
            generator: field(stamp, "generator")?.into(),
        })
    }
}

pub(in crate::replay) fn goals(
    p: &VerificationPreview<'_>,
    parser: JsonLimits,
) -> Review<Vec<Binding>> {
    use crate::contracts::{ContractKind, FormulaRole};
    let mut expected: std::collections::BTreeSet<_> = p
        .document()
        .components()
        .analysis()
        .contracts()
        .iter()
        .filter(|c| {
            c.kind()
                == &ContractKind::Formula {
                    role: FormulaRole::Guarantee,
                }
        })
        .map(|c| c.supplied_id())
        .collect();
    let mut goals = Vec::new();
    for (target, pending) in targets(p) {
        let binding = Binding::checked(
            p.document(),
            p.obligations(),
            p.world_bytes(),
            target,
            &pending.replay,
            parser,
        )?;
        if !expected.remove(binding.goal.contract.as_str()) || binding.world != p.world_digest() {
            return Err(Stop::Binding);
        }
        goals.push(binding);
    }
    if !expected.is_empty() {
        return Err(Stop::Binding);
    }
    if goals.is_empty() {
        return Err(Stop::NoMaterial);
    }
    Ok(goals)
}

impl Report {
    pub(in crate::replay) fn validate(
        &self,
        left: &VerificationPreview<'_>,
        right: &VerificationPreview<'_>,
    ) -> Review<()> {
        let original = goals(left, self.limits.ir_json)?;
        let captured = std::iter::once(&self.candidate).chain(&self.other_guarantees);
        if left.world_bytes() != right.world_bytes()
            || !goals(right, self.limits.ir_json)?.iter().eq(captured)
            || original.len() != self.entries.len()
        {
            return Err(Stop::Binding);
        }
        for (verified, entry) in original.iter().zip(&self.entries) {
            if verified != &entry.source
                || verified.generator != self.candidate.generator
                || matches!(entry.finding, Finding::False(RowDiagnosis::NotApplicable))
            {
                return Err(Stop::Binding);
            }
            if let Finding::False(RowDiagnosis::Explained(row)) = &entry.finding
                && (row.obligation != verified.goal.target
                    || row.contract != verified.goal.contract)
            {
                return Err(Stop::Binding);
            }
        }
        Ok(())
    }
}

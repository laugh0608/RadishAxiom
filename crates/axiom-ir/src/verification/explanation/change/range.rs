//! 每次只关联一份预览的原观察。不同目标可能各自保留不同的首个故障。
use super::*;
use ObligationKind::{ContractGuarantee, KeyCardinality, NumericRange, RowCoverage, Totality};
use ReplayOutcome::{TargetNotViolated, TargetViolated};

pub(super) struct RangeFault<'a> {
    pub(super) target: &'a str,
    pub(super) digest: &'a str,
    pub(super) key: String,
    // 仅包含本侧原观察明确指向这一完整位置的目标。
    pub(super) linked: Vec<&'a str>,
}

fn location_key(location: &Value) -> Vec<u8> {
    // 完整位置包含锚点、路径及上下文中每个节点和有类型的键，不能只按字段或行号合并。
    let mut key = Vec::new();
    json::encode(location, &mut key);
    key
}

impl VerificationPreview<'_> {
    pub(super) fn read_result(
        &self,
        o: &Obligation,
        replay: &DiagnosedReplay,
    ) -> Result<Value, ExplanationError> {
        json::parse(
            replay.observation.result_bytes(),
            self.replay_limits.ir_json,
        )
        .map_err(|error| ExplanationError::Replay {
            obligation: o.id().into(),
            source: crate::replay::ReplayError::Json(error),
        })
    }

    pub(super) fn write_range_faults(
        &self,
        out: &mut Report,
    ) -> Result<Vec<RangeFault<'_>>, ExplanationError> {
        let mut witnesses = BTreeMap::new();
        for (o, t) in self.pending_targets() {
            if o.kind() != NumericRange || t.replay.observation.outcome() != TargetViolated {
                continue;
            }
            let result = self.read_result(o, &t.replay)?;
            let witness = get(&result, "witness");
            let ty = get(witness, "result_type");
            let loc = get(witness, "location");
            // 只展开一层单文本键的整数运算。其他形状保留逐目标观察，不猜测行或单位。
            let [frame] = array(get(loc, "context")) else {
                continue;
            };
            let [key] = array(get(frame, "key")) else {
                continue;
            };
            if text(key, "kind") != "text" || text(ty, "kind") != "int" {
                continue;
            }
            let [a, b] = array(get(witness, "operands")) else {
                return Err(ExplanationError::Binding("range operands"));
            };
            let digest = t.replay.observation.artifact_digest();
            let fault = RangeFault {
                target: o.id(),
                digest,
                key: text(key, "value").to_owned(),
                linked: Vec::new(),
            };
            if witnesses.insert(location_key(loc), fault).is_some() {
                return Err(ExplanationError::Binding("duplicate range location"));
            }
            write!(
                out,
                "    范围见证来自观察 {digest} · numeric-range {} · {}",
                o.id(),
                text(loc, "anchor")
            )?;
            for part in array(get(loc, "path")) {
                write!(out, "/{}", string(part))?;
            }
            writeln!(
                out,
                " · 来源节点 {}，行键 {:?}，操作数 {} 和 {}，数学结果 {} 超出 [{}, {}]。",
                text(frame, "node"),
                text(key, "value"),
                text(a, "value"),
                text(b, "value"),
                text(get(witness, "mathematical_value"), "value"),
                text(ty, "lower"),
                text(ty, "upper")
            )?;
        }
        if witnesses.is_empty() {
            return Ok(Vec::new());
        }

        for (o, t) in self.pending_targets() {
            let r = &t.replay;
            let outcome = r.observation.outcome();
            let status = match (o.kind(), outcome, r.reason) {
                (Totality, TargetViolated, _) => "总性违反",
                (
                    ContractGuarantee,
                    TargetViolated,
                    Some(reason @ ("program-fault" | "formula-fault")),
                ) => reason,
                (KeyCardinality | RowCoverage, TargetNotViolated, _) => "不适用",
                _ => continue,
            };
            let result = self.read_result(o, r)?;
            let detail = if outcome == TargetViolated {
                get(&result, "witness")
            } else {
                let obs = get(&result, "observation");
                if !matches!(get(obs, "ready"), Value::Bool(false)) {
                    continue;
                }
                obs
            };
            let mut cause = get(detail, "cause");
            let loc = if r.reason == Some("formula-fault") {
                cause
            } else {
                while text(cause, "kind") == "dependency" {
                    cause = get(cause, "cause");
                }
                if text(cause, "kind") != "range" {
                    continue;
                }
                get(cause, "location")
            };
            if let Some(fault) = witnesses.get_mut(&location_key(loc)) {
                fault.linked.push(o.id());
                let digest = fault.digest;
                writeln!(
                    out,
                    "      {} {} · {status}，指向范围见证所在的观察 {digest}。",
                    o.kind().as_str(),
                    o.id()
                )?;
            }
        }
        Ok(witnesses.into_values().collect())
    }
}

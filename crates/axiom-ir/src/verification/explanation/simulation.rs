//! 合成 Evidence 和直接输入分区呈现。不能把可自行构造的 Readback 当作读回凭据。
use super::*;
use crate::evidence_review::{BackendReviewContext, ReviewLimits, reviewed_simulation};
use std::collections::BTreeMap;

impl VerificationPreview<'_> {
    /// 调用方分别固定 Evidence 原件和外部批次。只读回候选 v0.2，不认证执行或回执来源。
    pub fn explain_with_simulation<'a>(
        &self,
        max_output_bytes: usize,
        expected_evidence_digest: &str,
        bytes: &[u8],
        resolve: impl FnMut(&str) -> Option<&'a [u8]>,
        limits: ReviewLimits,
        context: BackendReviewContext<'_>,
    ) -> Result<String, ExplanationError> {
        // 先守住原读回的大小限制，再核对原件，避免按错绑文档中的引用读取制品。
        if bytes.len() > limits.evidence_json.max_input_bytes {
            return Err(ExplanationError::Review(ReviewError::Limit(
                "evidence bytes",
            )));
        }
        if crate::obligations::raw_digest(bytes) != expected_evidence_digest {
            return Err(ExplanationError::Binding("Evidence raw digest"));
        }
        let reviewed = reviewed_simulation(bytes, resolve, limits, context)
            .map_err(ExplanationError::Review)?;
        let summary = reviewed.summary;
        if reviewed.obligations.as_ref() != Some(self.obligations()) {
            return Err(ExplanationError::Binding("candidate IR / P2"));
        }
        let backend = summary
            .backend
            .ok_or(ExplanationError::Binding("backend batch"))?;
        let mut out = self.local_report(max_output_bytes)?;
        let doc = &reviewed.document;
        writeln!(
            out,
            "\n合成材料 · {} · Evidence v0.2 原件 {}，文档 {}，批次 {}，契约 {}",
            backend.scope,
            summary.artifact_digest,
            summary.document_digest,
            backend.batch_digest,
            backend.contract_digest
        )?;
        writeln!(
            out,
            "合成程序结论 {}，消费策略 {:?} 得到 {:?}。仅本仓读回，未附同摘要独立 Checker 回执，不计入本次实际覆盖。",
            text(get(doc, "conclusion"), "kind"),
            context.consumer_policy,
            backend.policy
        )?;
        for row in array(get(doc, "tools")) {
            let tool = get(row, "definition");
            writeln!(
                out,
                "工具声明 {} {:?} {:?}，原件 {}",
                text(row, "id"),
                text(tool, "name"),
                text(tool, "version"),
                text(tool, "artifact")
            )?;
        }
        let runs: BTreeMap<_, _> = array(get(doc, "executions"))
            .iter()
            .map(|r| (text(r, "id"), get(r, "definition")))
            .collect();
        let mut proofs = 0;
        let mut claims = 0;
        let mut concrete = 0;
        for row in array(get(doc, "obligations")) {
            let def = get(row, "definition");
            if text(def, "kind") == "trust-boundary" {
                continue;
            }
            let result = get(row, "result");
            let state = text(result, "kind");
            let id = text(row, "id");
            proofs += usize::from(text(def, "expectation") == "prove");
            write!(out, "{id} {} {state}", text(def, "kind"))?;
            if state == "unknown" {
                writeln!(
                    out,
                    "，原因 {:?}，未取得支持结论的结果",
                    text(result, "reason")
                )?;
                for attempt in array(get(result, "attempts")) {
                    let pin = string(attempt);
                    concrete += execution(&mut out, pin, runs[pin], self.world_digest())?;
                }
                continue;
            }
            let support = if state == "proved" {
                let s = get(result, "support");
                claims += usize::from(text(s, "kind") == "backend-attestation");
                write!(out, " 依据 {}", text(s, "kind"))?;
                s
            } else {
                result
            };
            for assumption in array(get(result, "assumptions")) {
                write!(out, " 信任 {}", string(assumption))?;
            }
            writeln!(out)?;
            let pin = text(support, "execution");
            concrete += execution(&mut out, pin, runs[pin], self.world_digest())?;
        }
        writeln!(
            out,
            "剩余信任 {} 项（含历史执行）",
            backend.remaining_trust.len()
        )?;
        for row in array(get(doc, "trust")) {
            let d = get(row, "definition");
            let scope = get(d, "scope");
            let category = text(d, "category");
            let allowed = context.allowed_trust_categories.contains(&category);
            writeln!(
                out,
                "  {} {category} {} {}，策略允许 {allowed}",
                text(row, "id"),
                text(scope, "kind"),
                text(scope, "ref")
            )?;
        }
        writeln!(
            out,
            "合成包内具体输入或反例独立复核 0/{concrete}，依赖 backend-attestation 的声明 {claims}/{proofs}，独立规则或证书验证 0/{proofs}。仅统计上列选定支持，kernel-replay 仍缺独立回执。"
        )?;
        Ok(out.body)
    }
}

fn execution(out: &mut Report, pin: &str, run: &Value, world: &str) -> Result<usize, fmt::Error> {
    writeln!(
        out,
        "  执行 {pin} {}，工具 {}，规则 {}",
        text(run, "mode"),
        text(run, "tool"),
        text(run, "rule")
    )?;
    for side in ["inputs", "outputs"] {
        for item in array(get(run, side)) {
            let role = text(item, "role");
            let artifact = text(item, "artifact");
            if role == "world" {
                let comparison = if world == artifact {
                    "与直接输入同摘要，来源仍为合成批次"
                } else {
                    "与直接输入不同，禁止替换"
                };
                writeln!(out, "    world {artifact}（{comparison}）")?;
            } else if matches!(
                role,
                "request"
                    | "query"
                    | "response"
                    | "derivation"
                    | "target-replay"
                    | "generator-source"
                    | "structure-observation"
            ) {
                writeln!(out, "    {role} {artifact}")?;
            }
        }
    }
    Ok(usize::from(
        text(run, "mode") == "p4-target-replay-v0.1"
            && text(get(run, "result"), "kind") == "completed",
    ))
}

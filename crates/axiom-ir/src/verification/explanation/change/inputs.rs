//! 同一程序的直接输入按提供顺序排列。不同输入之间只比较观察，不推断实现变化。
use super::*;

impl VerificationPreview<'_> {
    /// 各份预览须独立重建相同 IR 与 P2。输入可来自删行或手选，不从观察反推缩减来源。
    pub fn explain_input_changes(
        &self,
        additional: &[&VerificationPreview<'_>],
        max_output_bytes: usize,
    ) -> Result<String, ExplanationError> {
        for p in additional {
            if !self.same_program(p) {
                return Err(ExplanationError::Binding("input comparison IR / P2"));
            }
            if self.generator != p.generator {
                return Err(ExplanationError::Binding("input comparison generator"));
            }
        }
        let mut out = self.input_report("同一程序的逐目标观察", max_output_bytes)?;
        if self.pending_targets().next().is_none() {
            self.write_targets_and_coverage(&mut out, self.public_fields())?;
            return Ok(out.body);
        }
        if !self.public_fields() {
            writeln!(
                out,
                "含非公开字段，省略输入、表达式与逐项观察，不作变化判断。"
            )?;
            return Ok(out.body);
        }
        if additional.is_empty() {
            writeln!(out, "只提供了一份直接输入，不作变化判断。")?;
        } else {
            writeln!(
                out,
                "程序、前提、保证和接口未变。按给定顺序核对直接输入，换输入后未再违反不能说明代码已修复。"
            )?;
        }
        let ir = json::parse(self.document().canonical_bytes(), self.ir_limits)
            .map_err(ExplanationError::Json)?;
        claims::write(&ir, &mut out, "本程序")?;
        writeln!(
            out,
            "\n仅在输入合法且前提成立时检查转换目标。非空表示至少一张输入表有行。"
        )?;
        let mut previous = None;
        for (index, p) in std::iter::once(self)
            .chain(additional.iter().copied())
            .enumerate()
        {
            write!(out, "输入 {} · {}", index + 1, p.world_digest())?;
            if previous == Some(p.world_bytes()) {
                write!(out, " · 与上次输入相同")?;
            }
            previous = Some(p.world_bytes());
            let (_, t) = p
                .pending_targets()
                .next()
                .ok_or(ExplanationError::Binding("missing input observation"))?;
            let status = preconditions::admission(&t.replay);
            writeln!(out, " · {}", status.description())?;
            if matches!(
                status,
                preconditions::Admission::Invalid | preconditions::Admission::Rejected
            ) {
                preconditions::write_rejection(&ir, &t.replay, &mut out)?;
            }
            p.write_observations(&mut out, true)?;
            p.write_range_faults(&mut out)?;
        }

        // 契约只解析一次。每个输入按 P2 目标 ID 取自己的观察，不按首个失败或列表位置配对。
        for (contract, g) in guarantees(self, &ir)? {
            let kind = ObligationKind::ContractGuarantee;
            writeln!(
                out,
                "\n保证 {contract} · 目标 {} · {}  {}",
                g.target,
                kind.as_str(),
                requirement(kind)
            )?;
            self.write_input_series(additional, g.target, Some(g.definition), &mut out)?;
        }
        writeln!(out, "\n其余义务与结构材料")?;
        for (target, step) in self.steps() {
            if target.kind() == ObligationKind::ContractGuarantee {
                continue;
            }
            self.write_target_requirement(target, true, &mut out)?;
            if matches!(step, PreviewStep::Solve(_)) {
                writeln!(out, "目标 {} · {}", target.id(), target.kind().as_str())?;
                self.write_input_series(additional, target.id(), None, &mut out)?;
            } else {
                self.write_step(&mut out, target, step)?;
            }
        }
        writeln!(
            out,
            "\n共 {} 项义务，仍缺 {} 项实际后端结果。以下覆盖按每份输入分别计算，重复重放不增加覆盖。",
            self.steps().len(),
            self.pending_targets().count()
        )?;
        self.write_missing_coverage(&mut out)?;
        Ok(out.body)
    }

    fn write_input_series(
        &self,
        additional: &[&VerificationPreview<'_>],
        target: &str,
        definition: Option<&Value>,
        out: &mut Report,
    ) -> Result<(), ExplanationError> {
        let mut previous = None;
        let mut before = None;
        for (index, p) in std::iter::once(self)
            .chain(additional.iter().copied())
            .enumerate()
        {
            let Some((_, PreviewStep::Solve(t))) = p.step(target) else {
                return Err(ExplanationError::Binding("input comparison target"));
            };
            let replay = &t.replay;
            let obs = &replay.observation;
            write!(
                out,
                "  输入 {} · {}",
                index + 1,
                preview::observation_description(obs.outcome())
            )?;
            if let Some(reason) = replay.reason {
                write!(out, "，{}", describe_reason(reason))?;
            }
            if let Some(n) = replay.range_instances {
                write!(out, "，到达该表达式 {n} 次")?;
                if n == 0 {
                    write!(out, "（本次未执行）")?;
                }
            }
            if let Some(old) = previous {
                write_transition(old, replay, out)?;
            }
            writeln!(out, " · 观察 {}", obs.artifact_digest())?;
            if let Some(request) = t.request {
                writeln!(out, "    所附待执行请求 {}", request.artifact_digest())?;
            }
            previous = Some(replay);
            if let Some(definition) = definition {
                let g = Guarantee {
                    preview: p,
                    definition,
                    target,
                    replay,
                };
                before = g.write_input_observation(before.as_ref(), out)?;
            }
        }
        Ok(())
    }
}

fn write_transition(old: &DiagnosedReplay, new: &DiagnosedReplay, out: &mut Report) -> fmt::Result {
    use ReplayOutcome::{TargetNotViolated, TargetViolated};
    match (old.observation.outcome(), new.observation.outcome()) {
        (TargetNotViolated, TargetViolated) => write!(out, "，较上次新增违反"),
        (TargetViolated, TargetNotViolated) => write!(out, "（上次违反）"),
        (TargetViolated, TargetViolated) => match (&old.diagnosis, &new.diagnosis) {
            (RowDiagnosis::Explained(a), RowDiagnosis::Explained(b)) if a == b => {
                write!(out, "，首处诊断与上次相同")
            }
            (RowDiagnosis::Explained(_), RowDiagnosis::Explained(_)) => {
                write!(out, "，首处诊断与上次不同")
            }
            _ if old.reason != new.reason => write!(out, "，违反原因与上次不同"),
            _ => write!(out, "，两次均违反"),
        },
        // 输入或前提被拒时没有执行转换，不能跨过该次观察归因。
        _ => Ok(()),
    }
}

impl Guarantee<'_> {
    pub(super) fn write_input_observation(
        &self,
        before: Option<&ComparedTable>,
        out: &mut Report,
    ) -> Result<Option<ComparedTable>, ExplanationError> {
        if let Some(rule) = claims::difference(self.definition) {
            let table = self.replay_table(rule.lookup(), TableReview::InputRows)?;
            if let Some(keys) = &table.keys {
                writeln!(
                    out,
                    "    从输入 {:?} 的 {} 行查输出 {:?}（{} 行，键来自 {:?}）。",
                    rule.input, keys.input_rows, rule.output, keys.output_rows, keys.source
                )?;
                if keys.input_rows == 0 {
                    writeln!(
                        out,
                        "    输入表 {:?} 为空，本次没有执行逐行查找。",
                        rule.input
                    )?;
                }
                if let (RowDiagnosis::Explained(first), Some(filter)) =
                    (&self.replay.diagnosis, &self.replay.excluded_by_filter)
                {
                    writeln!(
                        out,
                        "    首处缺行 · 筛选节点 {filter} 的 predicate 未选中 {:?} = {:?}。row-coverage 只核对实际选择和键映射。",
                        first.key_field, first.key
                    )?;
                }
                write_rows(before.map(|t| t.rows.as_slice()), &table.rows, &rule, out)?;
                for key in &keys.outside {
                    writeln!(
                        out,
                        "    输出键 {key:?} 不在 {:?} 中，这条保证未查此键。",
                        rule.input
                    )?;
                }
                return Ok(Some(table));
            }
        } else if let Some(rule) = self.output_lookup()
            && let Some(keys) = self.checked_output_lookup(rule, true)?
        {
            let previous = before.and_then(|t| t.keys.as_ref());
            write_lookup(previous, &keys, rule, out)?;
            return Ok(Some(ComparedTable {
                keys: Some(keys),
                ..Default::default()
            }));
        }
        match &self.replay.diagnosis {
            RowDiagnosis::Explained(row) => writeln!(out, "    首处诊断 · {row}")?,
            RowDiagnosis::Unavailable => writeln!(out, "    保证为假，无法定位到具体行。")?,
            RowDiagnosis::NotApplicable => {}
        }
        Ok(None)
    }
}

fn write_lookup(
    before: Option<&OutputKeys>,
    now: &OutputKeys,
    rule: KeyLookup<'_>,
    out: &mut Report,
) -> fmt::Result {
    writeln!(
        out,
        "    从输出 {:?} 的 {} 行查回输入 {:?}，键来自 {:?}。",
        rule.output, now.output_rows, rule.input, now.source
    )?;
    now.write_lookup_counts(out, "    ")?;
    for key in &now.outside {
        let status = match before {
            Some(old) if old.outside.binary_search(key).is_ok() => "仍查不到",
            Some(_) => "新增查找失败",
            None => "查不到",
        };
        writeln!(
            out,
            "    {status} · 输出 {:?} = {key:?} 在输入 {:?} 中不存在（expression/body/none/value）。",
            rule.key, rule.input
        )?;
    }
    if let Some(old) = before {
        for key in &old.outside {
            if now.matched.binary_search(key).is_ok() {
                writeln!(
                    out,
                    "    输出键 {key:?} 本次在输入 {:?} 中查到（expression/body/some）。",
                    rule.input
                )?;
            } else if now.outside.binary_search(key).is_err() {
                writeln!(out, "    输出键 {key:?} 本次未列出，没有执行该键的查找。")?;
            }
        }
    }
    Ok(())
}

fn row_at<'a>(rows: &'a [ComparedRow], key: &str) -> Option<&'a RowCheck> {
    let i = rows.binary_search_by(|r| r.key.as_str().cmp(key)).ok()?;
    Some(&rows[i].check)
}

pub(super) fn write_rows(
    before: Option<&[ComparedRow]>,
    now: &[ComparedRow],
    rule: &claims::Difference<'_>,
    out: &mut Report,
) -> fmt::Result {
    for row in now {
        let key = &row.key;
        let previous = before.and_then(|rows| row_at(rows, key));
        let changed = match (previous, &row.check) {
            (Some(RowCheck::Required(_)), RowCheck::Forbidden { .. }) => {
                Some("进入另一分支，本次要求缺席")
            }
            (Some(RowCheck::Forbidden { .. }), RowCheck::Required(_)) => {
                Some("进入另一分支，本次要求有行")
            }
            (Some(RowCheck::Required(None)), RowCheck::Required(Some(_))) => {
                Some("上次缺行，本次查到")
            }
            (Some(RowCheck::Required(Some(old))), RowCheck::Required(Some(new)))
                if old.expected != new.expected =>
            {
                Some("本次输入算出的期望值已变化")
            }
            _ => None,
        };
        if let Some(change) = changed {
            writeln!(out, "    {:?} = {key:?} {change}。", rule.key)?;
        }
        match &row.check {
            RowCheck::Required(None) => {
                let status = match previous {
                    Some(RowCheck::Required(None)) => "仍缺行",
                    Some(_) => "新增缺行",
                    None => "缺行",
                };
                writeln!(
                    out,
                    "    {status} · {:?} = {key:?}（expression/body/then/none）。",
                    rule.key
                )?;
            }
            RowCheck::Required(Some(c)) => {
                let status = if c.actual == c.expected {
                    "差值相符"
                } else {
                    "差值不符"
                };
                writeln!(
                    out,
                    "    {status} · {:?} = {key:?} 的 {:?} 要求 {}，实际 {}（expression/body/then/some）。",
                    rule.key,
                    rule.result,
                    c.expected.as_str(),
                    c.actual.as_str()
                )?;
            }
            RowCheck::Forbidden { present } => {
                let (status, arm) = if *present {
                    ("多余行", "some")
                } else {
                    ("按要求省略", "none")
                };
                writeln!(
                    out,
                    "    {status} · {:?} = {key:?}（expression/body/else/{arm}）。",
                    rule.key
                )?;
            }
        }
    }
    if let Some(before) = before {
        for row in before {
            if row_at(now, &row.key).is_none() {
                write!(
                    out,
                    "    {:?} = {:?} 已不在本次输入表 {:?} 中，本次未检查该键",
                    rule.key, row.key, rule.input
                )?;
                if matches!(row.check, RowCheck::Required(None)) {
                    write!(out, "，上次缺行")?;
                }
                writeln!(out, "。")?;
            }
        }
    }
    Ok(())
}

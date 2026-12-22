//! 分开核对逐输入行的原保证和逐输出行的查找保证。外部要求只用于解释遗漏。
use super::*;

/// 调用方另给的要求。输出表的每个键都必须存在于指定输入表中。
/// 只用于本机审查，不生成契约、验证义务或 Evidence。
#[derive(Clone, Copy)]
pub struct OutputKeyRequirement<'a> {
    pub input: &'a str,
    pub output: &'a str,
    pub key: &'a str,
}

impl OutputKeyRequirement<'_> {
    fn lookup(&self) -> KeyLookup<'_> {
        KeyLookup {
            input: self.input,
            output: self.output,
            key: self.key,
        }
    }

    pub(super) fn bind(
        &self,
        candidate: &BTreeMap<&str, Guarantee<'_>>,
        out: &mut Report,
    ) -> Result<(), ExplanationError> {
        if !candidate
            .values()
            .any(|g| g.output_lookup() == Some(self.lookup()))
        {
            return Err(ExplanationError::Binding("output key requirement"));
        }
        writeln!(
            out,
            "外部要求（调用方提供，来源未经认证）· 输出 {:?} 的每个 {:?} 都须存在于输入 {:?} 中。",
            self.output, self.key, self.input
        )?;
        Ok(())
    }
}

impl OutputKeys {
    pub(super) fn write_lookup_counts(&self, out: &mut Report, indent: &str) -> fmt::Result {
        if self.output_rows == 0 {
            writeln!(out, "{indent}输出为空，没有执行逐行查找。")
        } else {
            writeln!(
                out,
                "{indent}查到 {} 行（some），未查到 {} 行（none）。",
                self.output_rows - self.outside.len(),
                self.outside.len()
            )
        }
    }
}

impl Guarantee<'_> {
    pub(super) fn output_lookup(&self) -> Option<KeyLookup<'_>> {
        let rule = claims::output_lookup(self.definition)?;
        let graph = self.preview.document().components().analysis().graph();
        same_primary_key(graph, rule.input, rule.output, rule.key).then_some(rule)
    }

    pub(super) fn checked_output_lookup(
        &self,
        rule: KeyLookup<'_>,
        include_matches: bool,
    ) -> Result<Option<OutputKeys>, ExplanationError> {
        let Some(keys) = self
            .replay_table(rule, TableReview::OutputRows { include_matches })?
            .keys
        else {
            return Ok(None);
        };
        // 首个失败在普通诊断中冻结，整张表的分支由本次重放收集。二者须指向同一行。
        match (
            self.replay.observation.outcome(),
            &self.replay.diagnosis,
            keys.outside.first(),
        ) {
            (ReplayOutcome::TargetNotViolated, RowDiagnosis::NotApplicable, None) => {}
            (ReplayOutcome::TargetViolated, RowDiagnosis::Explained(row), Some(first))
                if row.issue == RowIssue::MissingInputKey
                    && row.input == rule.input
                    && row.output == rule.output
                    && row.key_field == rule.key
                    && &row.key == first => {}
            _ => return Err(ExplanationError::Binding("output key observation")),
        }
        Ok(Some(keys))
    }

    pub(super) fn review_output_lookup(
        &self,
        rule: KeyLookup<'_>,
        label: &str,
        out: &mut Report,
    ) -> Result<Option<OutputKeys>, ExplanationError> {
        let Some(keys) = self.checked_output_lookup(rule, false)? else {
            return Ok(None);
        };
        writeln!(
            out,
            "{label}从输出 {:?} 查回输入 {:?}（目标 {}）。输出 {} 行，键来自 {:?}。",
            rule.output, rule.input, self.target, keys.output_rows, keys.source
        )?;
        keys.write_lookup_counts(out, "  ")?;
        for key in &keys.outside {
            writeln!(
                out,
                "  expression/body/none · 输出 {:?} = {key:?} 在输入 {:?} 中不存在，违反这条保证。",
                rule.key, rule.input
            )?;
        }
        Ok(Some(keys))
    }
}

/// 仅接受一条原保证完整保留、单独增加或移除一条反向查找保证的对照。
pub(super) fn write_contract_change(
    left: &BTreeMap<&str, Guarantee<'_>>,
    right: &BTreeMap<&str, Guarantee<'_>>,
    delta: &Changes,
    requirement: Option<&OutputKeyRequirement<'_>>,
    out: &mut Report,
) -> Result<bool, ExplanationError> {
    if delta.implementation || delta.assumptions || delta.types || delta.interfaces {
        return Ok(false);
    }
    let (single, pair, single_label, pair_label, action) = match (left.len(), right.len()) {
        (1, 2) => (left, right, "原始", "候选", "补充"),
        (2, 1) => (right, left, "候选", "原始", "移除"),
        _ => return Ok(false),
    };
    let (&id, original) = single.first_key_value().unwrap();
    let Some(retained) = pair.get(id) else {
        return Ok(false);
    };
    let (extra_id, extra) = pair.iter().find(|&(&key, _)| key != id).unwrap();
    let (Some(forward), Some(reverse)) = (
        claims::difference(original.definition),
        extra.output_lookup(),
    ) else {
        return Ok(false);
    };
    if forward.lookup() != reverse {
        return Ok(false);
    }
    writeln!(out, "保留原保证 {id}")?;
    original.write_observation(single_label, out)?;
    retained.write_observation(pair_label, out)?;
    let table = original.review_table(&forward, single_label, false, out)?;
    writeln!(out, "单独{action}保证 {extra_id}")?;
    extra.write_observation(pair_label, out)?;
    let checked = extra.review_output_lookup(reverse, pair_label, out)?;
    let (Some(a), Some(b)) = (table.keys, checked) else {
        writeln!(out, "{UNDETERMINED}")?;
        return Ok(true);
    };
    // 前者从实际表归并，后者直接记录新保证的 none 分支，两者均须绑定本侧目标。
    if a != b
        || original.replay.observation.result_bytes() != retained.replay.observation.result_bytes()
    {
        return Err(ExplanationError::Binding(
            "retained guarantee and output keys",
        ));
    }
    if a.outside.is_empty()
        || original.replay.observation.outcome() != ReplayOutcome::TargetNotViolated
    {
        writeln!(out, "{UNDETERMINED}")?;
    } else if right.len() == 1 {
        writeln!(
            out,
            "保证削弱 · 同一输入下实现与输出未变。上述键仍在输出中，移除查回输入的保证使本次违反消失。"
        )?;
    } else {
        writeln!(
            out,
            "输入与实现未变。原保证在两侧均未违反，补充保证发现了原保证未查的输出键。"
        )?;
        if requirement.is_some_and(|req| req.lookup() == reverse) {
            writeln!(
                out,
                "对照外部要求，原保证遗漏了输出键须存在于指定输入中的约束。"
            )?;
        } else {
            writeln!(out, "缺少外部要求，是否遗漏业务约束未确定。")?;
        }
    }
    Ok(true)
}

/// 同一输入下，查不到的键从失败集合中消失，只可能是该键不再输出。
pub(super) fn write_change(
    before: &Guarantee<'_>,
    after: &Guarantee<'_>,
    rule: KeyLookup<'_>,
    out: &mut Report,
) -> Result<(), ExplanationError> {
    let old = before.review_output_lookup(rule, "原始", out)?;
    let new = after.review_output_lookup(rule, "候选", out)?;
    let (Some(old), Some(new)) = (old, new) else {
        writeln!(out, "{UNDETERMINED}")?;
        return Ok(());
    };
    if old.outside.is_empty() && new.outside.is_empty() {
        writeln!(out, "两侧均未违反输出键保证，无法据此认定修正。")?;
        return Ok(());
    }
    if new.outside.is_empty() {
        writeln!(
            out,
            "实现修正 · 前提和保证未变。候选不再违反这条输出键保证。"
        )?;
    }
    for key in &old.outside {
        if new.outside.binary_search(key).is_ok() {
            writeln!(out, "  输出键 {key:?} 仍在，仍违反该保证。")?;
        } else {
            writeln!(out, "  候选不再列出输出键 {key:?}。")?;
        }
    }
    for key in &new.outside {
        if old.outside.binary_search(key).is_err() {
            writeln!(
                out,
                "  候选新增了输入 {:?} 中不存在的输出键 {key:?}。",
                rule.input
            )?;
        }
    }
    Ok(())
}

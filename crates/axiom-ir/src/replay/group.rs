use super::{
    Budget, ReplayError, ReplayResource as R, Result, arithmetic, array,
    engine::{Cause, Context, Detail, Engine, Evaluated, Range, RangeSource, Table, Val},
    get, text,
};
use crate::{declarations::ValueType, integer::Integer, json::Value, obligations::ObligationKind};
use std::{cmp::Ordering, sync::Arc};

impl<'a> Engine<'a> {
    fn record_field_type_json(&self, record_id: &str, field_name: &str) -> &'a Value {
        let rec = array(get(self.ir, "record_types"))
            .iter()
            .find(|r| text(r, "id") == record_id)
            .expect("P1 record type");
        let field = array(get(get(rec, "definition"), "fields"))
            .iter()
            .find(|f| text(f, "name") == field_name)
            .expect("P1 record field");
        get(field, "type")
    }

    fn group_key(&self, row: usize, keys: &[Value], b: &mut Budget) -> Result<Vec<usize>> {
        b.charge(R::ValueCells, keys.len())?;
        Ok(keys
            .iter()
            .map(|k| self.field(row, text(k, "source_field")))
            .collect())
    }

    fn partition_groups(
        &self,
        source_rows: &[usize],
        keys: &[Value],
        b: &mut Budget,
    ) -> Result<Vec<(Vec<usize>, Vec<usize>)>> {
        let mut groups: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
        for &row in source_rows {
            b.step()?;
            let key = self.group_key(row, keys, b)?;
            let mut pos = 0usize;
            let mut found = false;
            while pos < groups.len() {
                b.step()?;
                match self.key_cmp(&groups[pos].0, &key, b)? {
                    Ordering::Less => pos += 1,
                    Ordering::Equal => {
                        found = true;
                        break;
                    }
                    Ordering::Greater => break,
                }
            }
            if found {
                b.charge(R::ValueCells, 1)?;
                groups[pos].1.push(row);
            } else {
                b.charge(R::ValueCells, 2)?;
                groups.insert(pos, (key, vec![row]));
            }
        }
        Ok(groups)
    }

    fn numeric_integer(&self, val_id: usize) -> Result<(&Integer, Option<&'a str>)> {
        match &self.values[val_id] {
            Val::Int(n) => Ok((n, None)),
            Val::Fixed(scale, n) => Ok((n, Some(*scale))),
            _ => Err(ReplayError::Internal("numeric aggregate field")),
        }
    }

    fn compute_aggregate_math(
        &self,
        agg: &'a Value,
        rows: &[usize],
        out_field_ty: &'a ValueType,
        b: &mut Budget,
    ) -> Result<(Integer, Option<&'a str>)> {
        if text(agg, "kind") == "count" {
            let n = arithmetic::parse(&rows.len().to_string(), b)?;
            return Ok((n, None));
        }
        let field_name = text(agg, "field");
        let scale = match out_field_ty {
            ValueType::Fixed { scale, .. } => Some(scale.as_str()),
            _ => None,
        };
        let mut acc = arithmetic::parse("0", b)?;
        for &row in rows {
            b.step()?;
            let (n, _) = self.numeric_integer(self.field(row, field_name))?;
            acc = arithmetic::calculate(&acc, n, false, b)?;
        }
        Ok((acc, scale))
    }

    fn in_declared_range(value: &Integer, ty: &ValueType, b: &mut Budget) -> Result<bool> {
        let (lower, upper) = match ty {
            ValueType::Int { lower, upper } | ValueType::Fixed { lower, upper, .. } => {
                (lower, upper)
            }
            _ => return Err(ReplayError::Internal("numeric range type")),
        };
        Ok(arithmetic::compare(value, lower, b)? != Ordering::Less
            && arithmetic::compare(value, upper, b)? != Ordering::Greater)
    }

    /// 按 ADR 0036 与 P4-B v0.3 规则执行 `group` 节点。
    pub(super) fn group_node(&mut self, id: &'a str, def: &'a Value, b: &mut Budget) -> Result<()> {
        let source = text(def, "source");
        let upstream = &self.computed[source];
        if !upstream.ok {
            let c = upstream.cause.expect("source fault");
            let cause = self.cause(
                Cause::Dependency {
                    node: id,
                    source,
                    cause: c,
                },
                b,
            )?;
            b.charge(R::ValueCells, 1)?;
            self.computed.insert(
                id,
                Table {
                    ready: false,
                    ok: false,
                    rows: Arc::new(Vec::new()),
                    selected: Arc::new(Vec::new()),
                    cause: Some(cause),
                },
            );
            return Ok(());
        }
        let source_rows = Arc::clone(&upstream.rows);
        b.charge(R::ValueCells, 1)?;
        let keys = array(get(def, "keys"));
        let aggregates = array(get(def, "aggregates"));
        let out_table = self.table_type(id);
        let out_record_id = out_table.record_type.as_str();
        let out_record = self.records[out_record_id];

        let groups = self.partition_groups(&source_rows, keys, b)?;
        let mut rows = Vec::new();
        let mut fault = None;

        for (group_key, group_rows) in groups {
            b.charge(R::ValueCells, group_key.len() + 1)?;
            self.context.push(Context {
                node: id,
                key: group_key.clone(),
            });
            let mut agg_values: Vec<(&'a str, usize)> = Vec::with_capacity(aggregates.len());
            let mut group_fault = None;

            for (agg_idx, agg) in aggregates.iter().enumerate() {
                b.step()?;
                let idx_str = agg_idx.to_string();
                let selected = self.kind == ObligationKind::NumericRange
                    && id == self.target_anchor
                    && self.target_path.len() == 2
                    && self.target_path[0] == "aggregates"
                    && self.target_path[1] == idx_str;
                if selected {
                    self.instances = self
                        .instances
                        .checked_add(1)
                        .ok_or_else(|| b.error(R::EvaluationSteps))?;
                }
                let agg_name = text(agg, "name");
                let out_field = out_record
                    .fields
                    .iter()
                    .find(|f| f.name == agg_name)
                    .expect("P1 group aggregate field");
                let (math_int, scale) =
                    self.compute_aggregate_math(agg, &group_rows, &out_field.value_type, b)?;
                let in_range = Self::in_declared_range(&math_int, &out_field.value_type, b)?;
                let val = match scale {
                    Some(s) => Val::Fixed(s, math_int),
                    None => Val::Int(math_int),
                };
                let val_id = self.push(val, b)?;
                if !in_range {
                    let path = vec![b.copy("aggregates")?, b.copy(&idx_str)?];
                    let location = self.location(id, &path, b)?;
                    if selected && self.range.is_none() {
                        let ty = self.record_field_type_json(out_record_id, agg_name);
                        self.range = Some(Range {
                            location,
                            source: RangeSource::Aggregate {
                                matched_rows: group_rows.len(),
                            },
                            value: val_id,
                            ty,
                        });
                    }
                    let c = self.cause(Cause::Range(location), b)?;
                    group_fault.get_or_insert(c);
                } else {
                    b.charge(R::ValueCells, 1)?;
                    agg_values.push((agg_name, val_id));
                }
            }
            self.context.pop();

            if let Some(c) = group_fault {
                fault.get_or_insert(c);
            } else {
                let mut fields = Vec::with_capacity(out_record.fields.len());
                b.charge(R::ValueCells, out_record.fields.len())?;
                for f in &out_record.fields {
                    let val_id =
                        if let Some(pos) = keys.iter().position(|k| text(k, "name") == f.name) {
                            group_key[pos]
                        } else {
                            agg_values
                                .iter()
                                .find(|(name, _)| *name == f.name)
                                .expect("P1 group field value")
                                .1
                        };
                    fields.push(val_id);
                }
                let rec_id = self.push(Val::Record(out_record_id, fields), b)?;
                b.charge(R::Rows, 1)?;
                rows.push(rec_id);
            }
        }

        let ready = fault.is_none();
        if !ready {
            rows.clear();
        } else {
            self.sort_rows(&mut rows, out_table, b)?;
        }
        let capacity = out_table.capacity.as_str();
        let count = arithmetic::parse(&rows.len().to_string(), b)?;
        let cap_ok = arithmetic::compare(&count, &out_table.capacity, b)? != Ordering::Greater;
        let cause = if let Some(c) = fault {
            Some(c)
        } else if !cap_ok {
            Some(self.cause(
                Cause::Capacity {
                    node: id,
                    actual: rows.len(),
                    capacity,
                },
                b,
            )?)
        } else {
            None
        };
        b.charge(R::ValueCells, 3)?;
        self.computed.insert(
            id,
            Table {
                ready,
                ok: ready && cap_ok,
                rows: Arc::new(rows),
                selected: source_rows,
                cause,
            },
        );
        Ok(())
    }

    /// 按 ADR 0036 G3 求值 `count_where` 与 `sum_where`。
    pub(super) fn eval_aggregate(
        &mut self,
        e: &'a Value,
        env: &mut Vec<usize>,
        anchor: &'a str,
        path: &mut Vec<String>,
        selected: bool,
        b: &mut Budget,
    ) -> Result<Evaluated> {
        #[cfg(test)]
        let before = b.usage.value_cells;
        let op = text(e, "op");
        let table = get(e, "table");
        let node = self.interfaces[&(text(table, "kind"), text(table, "name"))];
        #[cfg(test)]
        let mut trial = super::tests::opportunities::enter(self, e, env, anchor, path, b);
        let computed = &self.computed[node];
        if !computed.ok {
            return Ok(Err(computed.cause.expect("table fault")));
        }
        let table_rows = Arc::clone(&computed.rows);
        b.charge(R::ValueCells, 1)?;
        let result_type = get(e, "result_type");
        let is_fixed = text(result_type, "kind") == "fixed";

        let mut matched_rows = 0usize;
        let mut sum = arithmetic::parse("0", b)?;
        if let Some(trace) = self.trace.as_mut() {
            trace.suppress();
        }
        let scan_result = (|| -> Result<Option<usize>> {
            let mut first_fault = None;
            for &row in table_rows.iter() {
                b.step()?;
                #[cfg(test)]
                if let Some(t) = &mut trial {
                    t.rows += 1;
                }
                self.context_push(node, row, b)?;
                env.push(row);
                b.charge(R::ValueCells, 1)?;
                let pred = self.child(e, "predicate", env, anchor, path, b)?;
                match pred {
                    Err(c) => {
                        first_fault.get_or_insert(c);
                    }
                    Ok(v) if self.bool(v) => {
                        matched_rows = matched_rows
                            .checked_add(1)
                            .ok_or_else(|| b.error(R::EvaluationSteps))?;
                        #[cfg(test)]
                        if let Some(t) = &mut trial {
                            t.matches += 1;
                        }
                        if op == "sum_where" {
                            match self.child(e, "value", env, anchor, path, b)? {
                                Err(c) => {
                                    first_fault.get_or_insert(c);
                                }
                                Ok(val_id) => {
                                    let (n, _) = self.numeric_integer(val_id)?;
                                    sum = arithmetic::calculate(&sum, n, false, b)?;
                                    #[cfg(test)]
                                    if let Some(t) = &mut trial {
                                        t.adds += 1;
                                    }
                                }
                            }
                        }
                    }
                    Ok(_) => {}
                }
                env.pop();
                self.context.pop();
            }
            Ok(first_fault)
        })();
        if let Some(trace) = self.trace.as_mut() {
            trace.resume();
        }
        #[cfg(test)]
        if op == "sum_where" && scan_result.is_err() {
            super::tests::metering::record(|m| m.interrupted_sum = Some(matched_rows));
        }
        let first_fault = scan_result?;
        if let Some(c) = first_fault {
            return Ok(Err(c));
        }
        let math_int = if op == "count_where" {
            arithmetic::parse(&matched_rows.to_string(), b)?
        } else {
            sum
        };
        let lower = arithmetic::parse(text(result_type, "lower"), b)?;
        let upper = arithmetic::parse(text(result_type, "upper"), b)?;
        let in_range = arithmetic::compare(&math_int, &lower, b)? != Ordering::Less
            && arithmetic::compare(&math_int, &upper, b)? != Ordering::Greater;
        let val = if is_fixed {
            Val::Fixed(text(result_type, "scale"), math_int)
        } else {
            Val::Int(math_int)
        };
        let val_id = self.push(val, b)?;
        if !in_range {
            let location = self.location(anchor, path, b)?;
            if selected && self.range.is_none() {
                self.range = Some(Range {
                    location,
                    source: RangeSource::Aggregate { matched_rows },
                    value: val_id,
                    ty: result_type,
                });
            }
            return Ok(Err(self.cause(Cause::Range(location), b)?));
        }
        #[cfg(test)]
        if let Some(t) = &mut trial {
            t.success(self, val_id, b);
        }
        #[cfg(test)]
        super::tests::metering::record(|m| {
            m.aggregate(
                op,
                table_rows.len(),
                matched_rows,
                b.usage.value_cells - before,
            )
        });
        Ok(Ok(val_id))
    }

    /// 供 `group` 节点 `row-coverage` 使用：从直接来源投影分组键并按规范序去重。
    pub(super) fn distinct_group_keys(
        &self,
        def: &'a Value,
        source_rows: &[usize],
        b: &mut Budget,
    ) -> Result<Vec<Vec<usize>>> {
        let keys = array(get(def, "keys"));
        let groups = self.partition_groups(source_rows, keys, b)?;
        Ok(groups.into_iter().map(|(k, _)| k).collect())
    }

    /// 独立核对 `group-conservation`（逐组等式优先，再查全局守恒）。
    /// 测试构建中可传入局部构造的 `actual_rows` 核对负例，与完整程序验收分开。
    pub(super) fn group_conservation_check(
        &mut self,
        id: &'a str,
        source_rows: &[usize],
        actual_rows: &[usize],
        b: &mut Budget,
    ) -> Result<(bool, Detail<'a>)> {
        let def = self.node_definition(id);
        let keys = array(get(def, "keys"));
        let aggregates = array(get(def, "aggregates"));
        let out_table = self.table_type(id);
        let out_record = self.records[out_table.record_type.as_str()];
        let groups = self.partition_groups(source_rows, keys, b)?;

        // 先按规范输出键序、再按 aggregates 下标核对每个现有输出组的聚合值。
        let mut sorted_actual = actual_rows.to_vec();
        self.sort_rows(&mut sorted_actual, out_table, b)?;
        for &out_row in &sorted_actual {
            b.step()?;
            let out_key = self.key(out_row, out_table, b)?;
            // 仅在比较都成功且没有相等键时按空组核对。预算耗尽须中止重放。
            let mut matched: &[usize] = &[];
            for (gk, rows) in &groups {
                if self.key_cmp(gk, &out_key, b)? == Ordering::Equal {
                    matched = rows;
                    break;
                }
            }
            for agg in aggregates {
                b.step()?;
                let agg_name = text(agg, "name");
                let out_field = out_record
                    .fields
                    .iter()
                    .find(|f| f.name == agg_name)
                    .expect("P1 group aggregate field");
                let (exp_int, scale) =
                    self.compute_aggregate_math(agg, matched, &out_field.value_type, b)?;
                let act_val_id = self.field(out_row, agg_name);
                let (act_int, _) = self.numeric_integer(act_val_id)?;
                if arithmetic::compare(&exp_int, act_int, b)? != Ordering::Equal {
                    let exp_val = match scale {
                        Some(s) => Val::Fixed(s, exp_int),
                        None => Val::Int(exp_int),
                    };
                    let exp_id = self.push(exp_val, b)?;
                    return Ok((
                        true,
                        Detail::GroupConservation {
                            node: id,
                            ready: true,
                            cause: None,
                            reason: Some("group-aggregate"),
                            key: out_key,
                            aggregate: agg_name,
                            expected: Some(exp_id),
                            actual: Some(act_val_id),
                        },
                    ));
                }
            }
        }

        // 再按 aggregates 下标核对全局守恒（总计数 = |S|，总和 = Σ S[f]）。
        for agg in aggregates {
            b.step()?;
            let agg_name = text(agg, "name");
            let out_field = out_record
                .fields
                .iter()
                .find(|f| f.name == agg_name)
                .expect("P1 group aggregate field");
            let (exp_int, scale) =
                self.compute_aggregate_math(agg, source_rows, &out_field.value_type, b)?;
            let mut act_int = arithmetic::parse("0", b)?;
            for &out_row in &sorted_actual {
                b.step()?;
                let (n, _) = self.numeric_integer(self.field(out_row, agg_name))?;
                act_int = arithmetic::calculate(&act_int, n, false, b)?;
            }
            if arithmetic::compare(&exp_int, &act_int, b)? != Ordering::Equal {
                let (exp_val, act_val) = match scale {
                    Some(s) => (Val::Fixed(s, exp_int), Val::Fixed(s, act_int)),
                    None => (Val::Int(exp_int), Val::Int(act_int)),
                };
                let exp_id = self.push(exp_val, b)?;
                let act_id = self.push(act_val, b)?;
                return Ok((
                    true,
                    Detail::GroupConservation {
                        node: id,
                        ready: true,
                        cause: None,
                        reason: Some("global-aggregate"),
                        key: Vec::new(),
                        aggregate: agg_name,
                        expected: Some(exp_id),
                        actual: Some(act_id),
                    },
                ));
            }
        }

        Ok((
            false,
            Detail::GroupConservation {
                node: id,
                ready: true,
                cause: None,
                reason: None,
                key: Vec::new(),
                aggregate: "",
                expected: None,
                actual: None,
            },
        ))
    }
}

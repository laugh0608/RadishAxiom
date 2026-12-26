//! 输出单键查找命中后的直接比较。只从本次求值取值，规范位置随诊断一起比较。
use super::*;

fn direct_difference(eq: &Value) -> bool {
    let (l, r) = (get(eq, "left"), get(eq, "right"));
    (bound_field(l, "0").is_some() && difference_fields(r).is_some())
        || (bound_field(r, "0").is_some() && difference_fields(l).is_some())
}

impl Engine<'_> {
    pub(super) fn diagnose_output_lookup(
        &self,
        table: &Value,
        body: &Value,
        row: usize,
        event: Event<'_>,
        obligation: &str,
        b: &mut Budget,
    ) -> Result<RowDiagnosis> {
        let Some((output, group_field)) = row_lookup(body, "output") else {
            return Ok(RowDiagnosis::Unavailable);
        };
        if !self.public_fields(b)? {
            return Ok(RowDiagnosis::Unavailable);
        }
        let input = text(table, "name");
        let input_node = self.interfaces[&("input", input)];
        let output_node = self.interfaces[&("output", output)];
        let [key_field] = self.table_type(input_node).primary_key.as_slice() else {
            return Ok(RowDiagnosis::Unavailable);
        };
        let [out_pk] = self.table_type(output_node).primary_key.as_slice() else {
            return Ok(RowDiagnosis::Unavailable);
        };
        b.step()?;
        let Val::Text(key) = &self.values[self.field(row, key_field)] else {
            return Ok(RowDiagnosis::Unavailable);
        };
        let Val::Text(group_key) = &self.values[self.field(row, group_field)] else {
            return Ok(RowDiagnosis::Unavailable);
        };

        let some = get(body, "some");
        let (path, conjunct_index, issue) = match event {
            Event::NoneArm(e) if ptr::eq(e, body) && boolean(get(body, "none"), false) => {
                let issue = if group_field == key_field && out_pk == key_field {
                    RowIssue::MissingRow
                } else {
                    RowIssue::MissingGroupRow {
                        group_field: b.copy(group_field)?,
                        group_key: b.text_copy(group_key)?,
                    }
                };
                (["expression", "body", "none", "value"], None, issue)
            }
            Event::Equality(e, left, right) => {
                // 地址只用来识别同次求值的出现位置。重放会重新解析 IR。
                let mut index = None;
                let mut all_differences = false;
                if text(some, "op") == "and" {
                    all_differences = true;
                    for (i, clause) in array(get(some, "values")).iter().enumerate() {
                        b.step()?;
                        if ptr::eq(clause, e) {
                            index = Some(i);
                        }
                        all_differences = all_differences
                            && text(clause, "op") == "eq"
                            && direct_difference(clause);
                    }
                    if index.is_none() {
                        return Ok(RowDiagnosis::Unavailable);
                    }
                } else if !ptr::eq(e, some) {
                    return Ok(RowDiagnosis::Unavailable);
                }
                let issue = if all_differences {
                    // 所有子句都须是同一命中行与外层输入行之间的直接整数减法。
                    let map = self.node_definition(output_node);
                    if group_field != key_field
                        || out_pk != key_field
                        || !boolean(get(body, "none"), false)
                        || text(map, "kind") != "map"
                        || text(map, "source") != input_node
                    {
                        return Ok(RowDiagnosis::Unavailable);
                    }
                    self.mismatch(row, e, left, right, b)?
                } else {
                    self.aggregate_mismatch(e, left, right, group_field, group_key, b)?
                };
                let Some(issue) = issue else {
                    return Ok(RowDiagnosis::Unavailable);
                };
                let kind = if index.is_some() { "and" } else { "eq" };
                (["expression", "body", "some", kind], index, issue)
            }
            _ => return Ok(RowDiagnosis::Unavailable),
        };
        Ok(RowDiagnosis::Explained(Box::new(RowViolation {
            obligation: b.copy(obligation)?,
            contract: b.copy(self.target_anchor)?,
            path,
            conjunct_index,
            input: b.copy(input)?,
            key_field: b.copy(key_field)?,
            key: b.text_copy(key)?,
            output: b.copy(output)?,
            issue,
        })))
    }

    fn aggregate_mismatch(
        &self,
        eq: &Value,
        left: usize,
        right: usize,
        group_field: &str,
        group_key: &str,
        b: &mut Budget,
    ) -> Result<Option<RowIssue>> {
        let (l, r) = (get(eq, "left"), get(eq, "right"));
        let agg_op = |expr: &Value| -> Option<&'static str> {
            match text(expr, "op") {
                "count_where" => Some("count_where"),
                "sum_where" => Some("sum_where"),
                _ => None,
            }
        };
        // 在 match_option.some 内，bound(0) 是查到的输出汇总行。eq 规范顺序不固定。
        let (output_field, aggregate_op, actual_id, expected_id) =
            if let (Some(field), Some(op)) = (bound_field(l, "0"), agg_op(r)) {
                (field, op, left, right)
            } else if let (Some(op), Some(field)) = (agg_op(l), bound_field(r, "0")) {
                (field, op, right, left)
            } else {
                return Ok(None);
            };
        let (Val::Int(actual), Val::Int(expected)) =
            (&self.values[actual_id], &self.values[expected_id])
        else {
            return Ok(None);
        };
        b.charge(
            R::ValueCells,
            actual.as_str().len() + expected.as_str().len(),
        )?;
        Ok(Some(RowIssue::AggregateMismatch {
            group_field: b.copy(group_field)?,
            group_key: b.text_copy(group_key)?,
            output_field: b.copy(output_field)?,
            aggregate_op,
            expected: expected.clone(),
            actual: actual.clone(),
        }))
    }
}

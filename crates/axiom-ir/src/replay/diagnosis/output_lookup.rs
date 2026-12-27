//! 最外层输出查找。只从本次求值取值，规范位置随诊断一起比较。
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
        let Some((output, lookup_field)) = row_lookup(body, "output") else {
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
        let Val::Text(lookup_key) = &self.values[self.field(row, lookup_field)] else {
            return Ok(RowDiagnosis::Unavailable);
        };

        // 节点类型检查已验证 filter 保持表形状、map 直接投影源主键。
        // 还须核对来源端口与两侧键名。按别的字段查找时，行键不能代替查找键。
        let output_def = self.node_definition(output_node);
        let same_key = lookup_field == key_field && out_pk == key_field;
        let direct_filter =
            |node: &Value| text(node, "kind") == "filter" && text(node, "source") == input_node;
        let map_source = (text(output_def, "kind") == "map").then(|| text(output_def, "source"));
        let direct_map = map_source == Some(input_node);
        let filter = map_source.filter(|id| direct_filter(self.node_definition(id)));
        let keyed_map = out_pk == key_field && (direct_map || filter.is_some());
        let by_reference = keyed_map && !same_key;
        let none = get(body, "none");
        let some = get(body, "some");
        let (path, conjunct_index, issue) = match event {
            Event::NoneArm(e) if ptr::eq(e, body) && boolean(none, false) => {
                // 规范 IR 还可直接返回 filter。仅保留其原有的同键缺行解释。
                let required = if by_reference {
                    boolean(some, true) || (text(some, "op") == "eq" && direct_difference(some))
                } else {
                    !boolean(some, false)
                };
                let issue = if required && (keyed_map || (same_key && direct_filter(output_def))) {
                    RowIssue::MissingRow
                } else if text(output_def, "kind") == "group" {
                    RowIssue::MissingGroupRow {
                        group_field: b.copy(lookup_field)?,
                        group_key: b.text_copy(lookup_key)?,
                    }
                } else {
                    return Ok(RowDiagnosis::Unavailable);
                };
                (["expression", "body", "none", "value"], None, issue)
            }
            Event::SomeArm(e)
                if ptr::eq(e, body) && keyed_map && boolean(none, true) && boolean(some, false) =>
            {
                (
                    ["expression", "body", "some", "value"],
                    None,
                    RowIssue::UnexpectedRow,
                )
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
                // 合取逐项检查直接减法。按其他字段查找时还核对实际命中键，
                // 外层行自己可以被筛掉。同键合取仍限直接 map。
                let issue = if all_differences || (index.is_none() && direct_difference(e)) {
                    if !keyed_map
                        || !boolean(none, false)
                        || (all_differences && same_key && !direct_map)
                    {
                        return Ok(RowDiagnosis::Unavailable);
                    }
                    self.mismatch(row, e, left, right, b)?
                } else if by_reference {
                    return Ok(RowDiagnosis::Unavailable);
                } else {
                    self.aggregate_mismatch(e, left, right, lookup_field, lookup_key, b)?
                };
                let Some(issue) = issue else {
                    return Ok(RowDiagnosis::Unavailable);
                };
                let kind = if index.is_some() { "and" } else { "eq" };
                (["expression", "body", "some", kind], index, issue)
            }
            _ => return Ok(RowDiagnosis::Unavailable),
        };
        let reference = if by_reference {
            let Some(reference) = self.output_reference(
                row,
                lookup_field,
                input_node,
                filter,
                issue == RowIssue::MissingRow,
                b,
            )?
            else {
                return Ok(RowDiagnosis::Unavailable);
            };
            Some(reference)
        } else {
            None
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
            reference,
            issue,
        })))
    }

    fn output_reference(
        &self,
        row: usize,
        field: &str,
        input: &str,
        filter: Option<&str>,
        missing: bool,
        b: &mut Budget,
    ) -> Result<Option<OutputReference>> {
        let Some((query, hit)) = self.trace.as_ref().and_then(|t| t.outer_lookup) else {
            return Ok(None);
        };
        // 直接字段求值返回原值索引。核对的是同一次求值，不能拿后一行的请求补位。
        if query != self.field(row, field) || hit.is_none() != missing {
            return Ok(None);
        }
        let Val::Text(value) = &self.values[query] else {
            return Ok(None);
        };
        let pk = &self.table_type(input).primary_key[0];
        let state = if let Some(found) = hit {
            let actual = self.field(found, pk);
            let Val::Text(key) = &self.values[actual] else {
                return Ok(None);
            };
            if self.scalar_cmp(query, actual, b)? != Ordering::Equal {
                return Ok(None);
            }
            ReferenceState::Hit {
                key: b.text_copy(key)?,
            }
        } else {
            // 只有输出缺行才沿保键路径核对该键对应的输入，不能用外层行的选择结果。
            let mut state = ReferenceState::Missing;
            for &candidate in self.computed[input].rows.iter() {
                b.step()?;
                match self.scalar_cmp(self.field(candidate, pk), query, b)? {
                    Ordering::Less => continue,
                    Ordering::Greater => break,
                    Ordering::Equal => {}
                }
                let Some(id) = filter else { return Ok(None) };
                let selected = &self.computed[id];
                if !selected.ok {
                    return Ok(None);
                }
                for &kept in selected.selected.iter() {
                    b.step()?;
                    if kept == candidate {
                        return Ok(None);
                    }
                }
                state = ReferenceState::Filtered { node: b.copy(id)? };
                break;
            }
            state
        };
        Ok(Some(OutputReference {
            field: b.copy(field)?,
            key: b.text_copy(value)?,
            state,
        }))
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

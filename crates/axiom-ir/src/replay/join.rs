use super::{
    Budget, ReplayResource as R, Result, arithmetic, array,
    engine::{Cause, Engine, Table, Val},
    get, text,
};
use crate::json::Value;
use std::{cmp::Ordering, sync::Arc};

impl<'a> Engine<'a> {
    /// 按 ADR 0035 与 P4-B v0.2 规则执行 `lookup_join`：
    /// 1. 双上游先检 `left` 再检 `right`（D3）；
    /// 2. 按左表规范主键序逐行扫描全部活动右行（禁止首命中短路，D1/D2）；
    /// 3. `|Matches(l)| != 1` 记首个 `join-match` 且不求值 `fields`；
    /// 4. `|Matches(l)| == 1` 时以 `[{left}, {right}]` 上下文与 `[right, left]` 栈环境求值 `fields`（D4）。
    pub(super) fn join_node(&mut self, id: &'a str, def: &'a Value, b: &mut Budget) -> Result<()> {
        let left = text(def, "left");
        let right = text(def, "right");
        for source in [left, right] {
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
        }
        let left_rows = Arc::clone(&self.computed[left].rows);
        let right_rows = Arc::clone(&self.computed[right].rows);
        b.charge(R::ValueCells, 2)?;
        let pairs = array(get(def, "pairs"));
        let left_table = self.table_type(left);
        let right_table = self.table_type(right);
        let mut rows = Vec::new();
        let mut fault = None;

        for &left_row in left_rows.iter() {
            let mut matched = Vec::new();
            for &right_row in right_rows.iter() {
                b.step()?;
                let mut ok = true;
                for pair in pairs {
                    let l = self.field(left_row, text(pair, "left"));
                    let r = self.field(right_row, text(pair, "right"));
                    if !self.equal(l, r, b)? {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    b.charge(R::ValueCells, 1)?;
                    matched.push(right_row);
                }
            }
            if matched.len() != 1 {
                if fault.is_none() {
                    let left_key = self.key(left_row, left_table, b)?;
                    b.charge(R::ValueCells, matched.len())?;
                    let mut right_keys = Vec::with_capacity(matched.len());
                    for &right_row in &matched {
                        right_keys.push(self.key(right_row, right_table, b)?);
                    }
                    fault = Some(self.cause(
                        Cause::JoinMatch {
                            node: id,
                            left_key,
                            matches: matched.len(),
                            right_keys,
                        },
                        b,
                    )?);
                }
                continue;
            }
            let right_row = matched[0];
            self.context_push(left, left_row, b)?;
            self.context_push(right, right_row, b)?;
            // `eval` 按栈顶起算 de Bruijn 索引：bound(0) = left_row，bound(1) = right_row。
            let mut env = vec![right_row, left_row];
            b.charge(R::ValueCells, 2)?;
            let mut fields = Vec::new();
            let mut row_fault = None;
            let mut path = vec![b.copy("fields")?];
            for (i, f) in array(get(def, "fields")).iter().enumerate() {
                path.push(b.copy(&i.to_string())?);
                let v = self.child(f, "expression", &mut env, id, &mut path, b)?;
                path.pop();
                b.charge(R::ValueCells, 1)?;
                match v {
                    Ok(v) => fields.push(v),
                    Err(c) => {
                        row_fault.get_or_insert(c);
                    }
                }
            }
            if let Some(c) = row_fault {
                fault.get_or_insert(c);
            } else {
                let ty = self.table_type(id).record_type.as_str();
                let v = self.push(Val::Record(ty, fields), b)?;
                b.charge(R::Rows, 1)?;
                rows.push(v);
            }
            self.context.pop();
            self.context.pop();
        }

        let ready = fault.is_none();
        if !ready {
            rows.clear();
        } else {
            self.sort_rows(&mut rows, self.table_type(id), b)?;
        }
        let capacity = self.table_type(id).capacity.as_str();
        let count = arithmetic::parse(&rows.len().to_string(), b)?;
        let cap_ok =
            arithmetic::compare(&count, &self.table_type(id).capacity, b)? != Ordering::Greater;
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
                selected: left_rows,
                cause,
            },
        );
        Ok(())
    }
}

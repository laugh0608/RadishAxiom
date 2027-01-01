//! 同槽依据只在本次构造中有效。不要把它写回共享的键比较或活动位。
mod admission;

use super::{
    CompactQueryResource, QueryError, Result, SymbolOrigin,
    compact_budget::Meter,
    encode::{Slot, Table},
    layout::{Data, Layouts, Shape},
    smt::{Arena, Node, Op, Sort, Term},
};
use crate::json::Value;
pub(super) use admission::admit;
use admission::same;

struct Origin {
    active: Term,
    key: Term,
    filtered: Option<Term>,
}

pub(super) struct Guard<'a> {
    port: &'a str,
    key: &'a str,
    quantifier: &'a Value,
    sites: [&'a Value; 2],
    origins: Vec<Origin>,
    output_offset: Option<usize>,
    // 构造总按输入槽序进入 forall，随后依次构造 then 和 else（即使分支不可达）。
    row: usize,
    branch: Option<usize>,
}

const MISMATCH: QueryError = QueryError::Internal("same-slot source or binding mismatch");

impl Arena {
    pub(super) fn slot_meter(&mut self) -> Result<&mut Meter> {
        self.compact
            .as_mut()
            .ok_or(QueryError::BudgetProfileMismatch)
    }
}

impl Guard<'_> {
    fn key_offset(&self, table: &Table, layouts: &Layouts, meter: &mut Meter) -> Result<usize> {
        meter.work(3)?;
        let [key] = table.keys.as_ref() else {
            return Err(MISMATCH);
        };
        if !same(meter, key, self.key)? {
            return Err(MISMATCH);
        }
        let Shape::Record(fields) = &layouts.entries[table.layout].shape else {
            return Err(MISMATCH);
        };
        for (field, layout, offset) in fields {
            meter.work(2)?;
            if same(meter, field, key)? {
                meter.work(2)?;
                if matches!(
                    layouts.entries[*layout].shape,
                    Shape::Atom {
                        sort: Sort::Text,
                        ..
                    }
                ) {
                    return Ok(*offset);
                }
                return Err(MISMATCH);
            }
        }
        Err(MISMATCH)
    }

    // 已核准的依赖顺序只有 input、filter、map。按真实平坦布局取键，不能假定它在首列。
    pub(super) fn table(
        &mut self,
        index: usize,
        table: &Table,
        layouts: &Layouts,
        arena: &mut Arena,
    ) -> Result<()> {
        let meter = arena
            .compact
            .as_mut()
            .ok_or(QueryError::BudgetProfileMismatch)?;
        let offset = self.key_offset(table, layouts, meter)?;
        let n = table.slots.len();
        meter.work(4)?;
        if index == 0 {
            meter.cells(n)?;
            self.origins.reserve_exact(n);
            // 当前唯一输入的每槽符号，依次为活动位和全部叶，之前可能还有字面量。
            let width = meter.add(
                layouts.entries[table.layout].len,
                1,
                CompactQueryResource::WorkSteps,
            )?;
            let count = meter.mul(n, width, CompactQueryResource::WorkSteps)?;
            let start = arena.symbols.len().checked_sub(count).ok_or(MISMATCH)?;
            let lane = meter.add(1, offset, CompactQueryResource::WorkSteps)?;
            for (i, (slot, symbols)) in table
                .slots
                .iter()
                .zip(arena.symbols[start..].chunks_exact(width))
                .enumerate()
            {
                // Arena::symbol 按原项序同步追加来源。校验相邻行顺序和行内连续分量，
                // 不能把交换过的两个完整行块与原顺序的来源表配对。
                meter.work(19)?;
                let key = component(&slot.data, offset)?;
                if self
                    .origins
                    .last()
                    .is_some_and(|prev| prev.key >= slot.active)
                    || slot.active.checked_add(lane) != Some(key)
                    || !matches!(arena.nodes.get(slot.active), Some(Node::Symbol(Sort::Bool)))
                    || !matches!(arena.nodes.get(key), Some(Node::Symbol(Sort::Text)))
                {
                    return Err(MISMATCH);
                }
                for (symbol, expected) in [(&symbols[0], None), (&symbols[lane], Some(offset))] {
                    meter.work(5)?;
                    let SymbolOrigin::Input {
                        interface,
                        slot,
                        component,
                    } = symbol.origin()
                    else {
                        return Err(MISMATCH);
                    };
                    if *slot != i || *component != expected || !same(meter, interface, self.port)? {
                        return Err(MISMATCH);
                    }
                }
                self.origins.push(Origin {
                    active: slot.active,
                    key,
                    filtered: None,
                });
            }
            return Ok(());
        }
        if n != self.origins.len() {
            return Err(MISMATCH);
        }
        if index == 2 {
            self.output_offset = Some(offset);
        }
        for (slot, origin) in table.slots.iter().zip(&mut self.origins) {
            meter.work(10)?;
            if component(&slot.data, offset)? != origin.key {
                return Err(MISMATCH);
            }
            match index {
                1 => {
                    let Some(Node::App(Sort::Bool, Op::And, args)) = arena.nodes.get(slot.active)
                    else {
                        return Err(MISMATCH);
                    };
                    if !matches!(args.as_slice(), [active, _] if *active == origin.active) {
                        return Err(MISMATCH);
                    }
                    origin.filtered = Some(slot.active);
                }
                2 if origin.filtered == Some(slot.active) => {}
                _ => return Err(MISMATCH),
            }
        }
        Ok(())
    }

    pub(super) fn enter(
        &mut self,
        expr: &Value,
        index: usize,
        slot: &Slot,
        meter: &mut Meter,
    ) -> Result<()> {
        meter.work(1)?;
        // 同一棵树内按出现位置匹配。其他契约独立量化，不继承这个绑定。
        if std::ptr::eq(expr, self.quantifier) {
            meter.work(5)?;
            if index != self.row
                || self.branch.is_some()
                || self
                    .origins
                    .get(index)
                    .is_none_or(|o| o.active != slot.active)
            {
                return Err(MISMATCH);
            }
            self.branch = Some(0);
        }
        Ok(())
    }

    pub(super) fn probe(
        &mut self,
        expr: &Value,
        depth: usize,
        keys: &[Data],
        slots: usize,
        meter: &mut Meter,
    ) -> Result<Probe> {
        meter.work(12)?;
        let branch = self.branch.ok_or(MISMATCH)?;
        let row = self.row;
        let [key] = keys else { return Err(MISMATCH) };
        let term = component(key, 0)?;
        if !std::ptr::eq(expr, self.sites[branch])
            || depth != 1
            || slots != self.origins.len()
            || self.origins.get(row).is_none_or(|o| o.key != term)
        {
            return Err(MISMATCH);
        }
        meter.cells(1)?;
        let offset = self.output_offset.ok_or(MISMATCH)?;
        if branch == 0 {
            self.branch = Some(1);
        } else {
            self.branch = None;
            self.row = meter.add(row, 1, CompactQueryResource::WorkSteps)?;
        }
        Ok(Probe { row, term, offset })
    }

    pub(super) fn finish(&self, meter: &mut Meter) -> Result<()> {
        meter.work(2)?;
        if self.row != self.origins.len() || self.branch.is_some() {
            return Err(MISMATCH);
        }
        Ok(())
    }
}

pub(super) struct Probe {
    row: usize,
    term: Term,
    offset: usize,
}

impl Probe {
    pub(super) fn local(
        &self,
        output: &Slot,
        index: usize,
        arena: &mut Arena,
        matched: Term,
    ) -> Result<Term> {
        arena.slot_meter()?.work(8)?;
        let same_slot = self.row == index;
        let same_term = self.term == component(&output.data, self.offset)?;
        if same_slot != same_term {
            return Err(MISMATCH);
        }
        Ok(if same_slot {
            matched
        } else {
            arena.boolean(false)
        })
    }
}

fn component(data: &Data, offset: usize) -> Result<Term> {
    let index = data.start.checked_add(offset).ok_or(MISMATCH)?;
    data.lanes.get(index).copied().ok_or(MISMATCH)
}

#[cfg(test)]
mod tests;

//! 只按编译得到的完整表形状解析映射，零行也必须通过全部检查。
use super::{Error, Result, Shape};
use crate::{
    declarations::ValueType,
    integer::Integer,
    replay::{Budget, ReplayResource as R},
};

#[cfg(test)]
mod tests;

/// 接收列的唯一来源。列名均为本次程序声明的名称。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FromField<'a> {
    /// 同名、同型、同标签的原列。
    Same(&'a str),
    /// 显式取上游异名列。每次绑定至多一列，且仅限非键有界整数。
    Rename(&'a str),
    /// 仅为新增的有界整数列提供规范十进制常量。
    Constant(&'a str),
}

/// 每项依次给出接收列名和来源。传入次序不决定取值次序。
pub type Mapping<'a> = &'a [(&'a str, FromField<'a>)];

pub(super) fn check_mapping<'a>(
    from: &Shape<'_>,
    to: &Shape<'_>,
    map: Mapping<'a>,
    b: &mut Budget,
) -> Result<Vec<(&'a str, FromField<'a>)>> {
    if from.table.capacity != to.table.capacity
        || from.table.primary_key != to.table.primary_key
        || map.len() != to.fields.len()
    {
        return Err(Error::Binding);
    }
    let mut copied = 0;
    let mut renamed = false;
    b.charge(R::ValueCells, map.len())?;
    let mut sources = Vec::with_capacity(map.len());
    for field in to.fields {
        b.step()?;
        let name = field.name.as_str();
        b.charge(R::Comparisons, map.len())?;
        let &(dest, src) = map
            .iter()
            .find(|(dest, _)| *dest == name)
            .ok_or(Error::Binding)?;
        b.charge(R::Comparisons, from.fields.len())?;
        let old = from.fields.iter().find(|f| f.name == name);
        match (old, src, &field.value_type) {
            (Some(previous), FromField::Same(key), _) if key == name && previous == field => {
                copied += 1
            }
            (None, FromField::Rename(key), ValueType::Int { .. }) if !renamed => {
                // 每列仍按原次序计步。改名另查来源、接收侧同名列与两侧主键。
                for cost in [
                    from.fields.len(),
                    to.fields.len(),
                    from.table.primary_key.len(),
                    to.table.primary_key.len(),
                ] {
                    b.charge(R::Comparisons, cost)?;
                }
                let previous = from
                    .fields
                    .iter()
                    .find(|f| f.name == key)
                    .ok_or(Error::Binding)?;
                if previous.value_type != field.value_type
                    || previous.label != field.label
                    || to.fields.iter().any(|f| f.name == key)
                    || from.table.primary_key.iter().any(|k| k == key)
                    || to.table.primary_key.contains(&field.name)
                {
                    return Err(Error::Binding);
                }
                renamed = true;
                copied += 1;
            }
            (None, FromField::Constant(n), ValueType::Int { lower, upper }) => {
                b.observe(R::IntegerDigits, n.strip_prefix('-').unwrap_or(n).len())?;
                b.charge(R::DigitWork, n.len())?;
                b.charge(R::ValueCells, n.len())?;
                let i = Integer::parse(n).ok_or(Error::Binding)?;
                if &i < lower || &i > upper {
                    return Err(Error::Binding);
                }
            }
            _ => return Err(Error::Binding),
        }
        sources.push((dest, src));
    }
    // 声明列名唯一，改名列也不可能再按同名取值。完整计数即可排除丢列。
    if copied != from.fields.len() {
        return Err(Error::Binding);
    }
    Ok(sources)
}

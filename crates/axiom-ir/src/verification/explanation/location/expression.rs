//! 遍历 P1 已检查的表达式，展示绑定的定义处。只追踪位置，不实现第二套求值或类型规则。
use super::*;

pub(super) fn write_range(out: &mut Report, ty: &Value) -> fmt::Result {
    write!(out, " [{}..={}]", text(ty, "lower"), text(ty, "upper"))?;
    if text(ty, "kind") == "fixed" {
        write!(out, " scale {}", text(ty, "scale"))?;
    }
    Ok(())
}

pub(super) fn write_expression(
    out: &mut Report,
    path: &str,
    expr: &Value,
    bindings: &mut Vec<String>,
) -> Result<(), ExplanationError> {
    let op = text(expr, "op");
    write!(out, "  {path}  {op}")?;
    let numeric = match op {
        "literal_int" | "literal_fixed" => Some(get(expr, "type")),
        "int_sub" | "int_add" | "fixed_sub" | "fixed_add" | "sum_where" | "count_where" => {
            Some(get(expr, "result_type"))
        }
        _ => None,
    };
    if let Some(ty) = numeric {
        write_range(out, ty)?;
    }
    match op {
        "bound" => {
            let slot = text(expr, "index")
                .parse::<usize>()
                .map_err(|_| ExplanationError::Binding("bound index"))?;
            let origin = bindings
                .iter()
                .rev()
                .nth(slot)
                .ok_or(ExplanationError::Binding("bound origin"))?;
            writeln!(out, " {slot} ← {origin}")?;
        }
        "field" => {
            writeln!(out, " {:?}", text(expr, "field"))?;
            write_expression(
                out,
                &format!("{path}/record"),
                get(expr, "record"),
                bindings,
            )?;
        }
        "literal_bool" => {
            let Value::Bool(value) = get(expr, "value") else {
                return Err(ExplanationError::Binding("boolean literal"));
            };
            writeln!(out, " {value}")?;
        }
        "literal_enum" => writeln!(out, " {:?}", text(expr, "member"))?,
        "literal_int" | "literal_text" => writeln!(out, " {:?}", text(expr, "value"))?,
        "literal_fixed" => writeln!(out, " coefficient {:?}", text(expr, "coefficient"))?,
        "none" => writeln!(out)?,
        "forall_rows" | "exists_rows" | "count_where" | "sum_where" | "lookup" => {
            let table = get(expr, "table");
            writeln!(out, " {} {:?}", text(table, "kind"), text(table, "name"))?;
            if op == "lookup" {
                // 查键时尚未引入命中行。
                for (i, key) in array(get(expr, "keys")).iter().enumerate() {
                    write_expression(out, &format!("{path}/keys/{i}"), key, bindings)?;
                }
            } else {
                bindings.push(format!("{path}/table"));
                let body = if matches!(op, "forall_rows" | "exists_rows") {
                    "body"
                } else {
                    "predicate"
                };
                write_expression(out, &format!("{path}/{body}"), get(expr, body), bindings)?;
                if op == "sum_where" {
                    write_expression(out, &format!("{path}/value"), get(expr, "value"), bindings)?;
                }
                bindings.pop();
            }
        }
        "match_option" => {
            writeln!(out)?;
            for part in ["subject", "none"] {
                write_expression(out, &format!("{path}/{part}"), get(expr, part), bindings)?;
            }
            // 只有 some 能读取 subject 解包后的值。退出时恢复原环境。
            bindings.push(format!("{path}/subject"));
            write_expression(out, &format!("{path}/some"), get(expr, "some"), bindings)?;
            bindings.pop();
        }
        "record" => {
            writeln!(out)?;
            for (i, field) in array(get(expr, "fields")).iter().enumerate() {
                writeln!(out, "  {path}/fields/{i}/name  {:?}", text(field, "name"))?;
                write_expression(
                    out,
                    &format!("{path}/fields/{i}/expression"),
                    get(field, "expression"),
                    bindings,
                )?;
            }
        }
        "and" | "or" | "int_add" | "fixed_add" => {
            writeln!(out)?;
            for (i, value) in array(get(expr, "values")).iter().enumerate() {
                write_expression(out, &format!("{path}/values/{i}"), value, bindings)?;
            }
        }
        _ => {
            let members: &[&str] = match op {
                "if" => &["condition", "then", "else"],
                "eq" | "lt" | "le" | "gt" | "ge" | "int_sub" | "fixed_sub" => &["left", "right"],
                "not" | "some" => &["value"],
                _ => return Err(ExplanationError::Binding("unsupported location operator")),
            };
            writeln!(out)?;
            for part in members {
                write_expression(out, &format!("{path}/{part}"), get(expr, part), bindings)?;
            }
        }
    }
    Ok(())
}

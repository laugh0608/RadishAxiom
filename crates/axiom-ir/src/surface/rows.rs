//! 仓内示例的行输入。表与记录身份只能来自本次翻译得到的规范文档。
use super::{
    Compiled, JSON,
    lower::{object, text},
};
use crate::{
    declarations::{Label, RecordType, ValueType},
    integer::Integer,
    json::{self, JsonErrorKind, Value},
};
use std::collections::BTreeMap;

const TOO_LARGE: &str = "行输入展开后的世界超过 1 MiB";

fn members(value: Value) -> Option<BTreeMap<String, Value>> {
    let Value::Object(items) = value else {
        return None;
    };
    // json::parse 已拒绝解码后的重复键，包括转义后才相同的键。
    Some(items.into_iter().map(|(k, v, _)| (k, v)).collect())
}

fn scalar(ty: &ValueType, value: Value) -> Result<Value, &'static str> {
    let kind = match ty {
        ValueType::Bool if matches!(value, Value::Bool(_)) => "bool",
        ValueType::Bool => return Err("需要 true 或 false"),
        ValueType::Text if matches!(value, Value::String(_)) => "text",
        ValueType::Text => return Err("需要文本字符串"),
        ValueType::Int { .. } if matches!(&value, Value::String(s) if Integer::parse(s).is_some()) => {
            "int"
        }
        ValueType::Int { .. } => return Err("需要规范十进制整数字符串"),
        ValueType::Enum { enum_type } if matches!(value, Value::String(_)) => {
            return Ok(object([
                ("enum_type", text(enum_type)),
                ("kind", text("enum")),
                ("member", value),
            ]));
        }
        ValueType::Enum { .. } => return Err("需要枚举成员名字符串"),
        _ => return Err("行输入仅支持 Text、Bool、Int 与枚举"),
    };
    Ok(object([("kind", text(kind)), ("value", value)]))
}

fn record(id: &str, ty: &RecordType, row: Value) -> Result<Value, String> {
    let mut input = members(row).ok_or("需要字段对象")?;
    let mut fields = Vec::new();
    for field in &ty.fields {
        if field.label != Label::Public {
            return Err("只接受公开字段".into());
        }
        let raw = input
            .remove(&field.name)
            .ok_or_else(|| format!("缺少字段 {}", field.name))?;
        let value =
            scalar(&field.value_type, raw).map_err(|why| format!("字段 {} {why}", field.name))?;
        fields.push(object([("name", text(&field.name)), ("value", value)]));
    }
    if !input.is_empty() {
        return Err("存在未声明的字段".into());
    }
    Ok(object([
        ("fields", Value::Array(fields)),
        ("kind", text("record")),
        ("record_type", text(id)),
    ]))
}

impl Compiled {
    /// 将按输入端口提供的公开合成行转为 P4-B 世界字节。保留原有行序，
    /// 枚举成员、整数范围、键顺序、重复键与容量仍由具体重放检查。
    pub fn input_world(&self, rows: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let parsed = json::parse(rows, JSON).map_err(|error| {
            let why = match error.kind {
                JsonErrorKind::NumberOrNull => "整数请用双引号包裹，不接受 null",
                JsonErrorKind::DuplicateKey => "端口名或字段名重复",
                JsonErrorKind::ResourceLimit(_) => "行输入超出 JSON 预算",
                _ => "请检查 JSON 格式和 UTF-8 编码",
            };
            format!("行输入字节 {} · {why}", error.offset)
        })?;
        let mut supplied = members(parsed).ok_or("行输入需要按输入端口命名的对象")?;
        let graph = self.document().components().analysis().graph();
        let types = graph.types();
        let inputs = graph
            .nodes()
            .iter()
            .filter_map(|node| Some((node.input_port()?, node.table_type())))
            .collect::<BTreeMap<_, _>>();

        let mut world = Vec::new();
        let mut remaining = JSON.max_input_bytes;
        for (port, table_id) in inputs {
            let rows = supplied
                .remove(port)
                .ok_or_else(|| format!("缺少输入端口 {port}"))?;
            let Value::Array(rows) = rows else {
                return Err(format!("端口 {port} 需要行数组").into());
            };
            let table = types
                .table_types()
                .iter()
                .find(|t| t.id() == table_id)
                .ok_or("缺少已核对的表类型")?;
            let record_id = &table.definition().record_type;
            let ty = types
                .record_types()
                .iter()
                .find(|t| t.id() == record_id)
                .ok_or("缺少已核对的行类型")?;
            let mut records = Vec::new();
            for (i, row) in rows.into_iter().enumerate() {
                let r = record(record_id, ty.definition(), row)
                    .map_err(|why| format!("端口 {port} 第 {} 行 · {why}", i + 1))?;
                // 逐行计量，避免为很短的行数组一次性展开全部类型引用。
                let mut size = 0;
                json::emit(&r, &mut |chunk| size += chunk.len());
                remaining = remaining.checked_sub(size).ok_or(TOO_LARGE)?;
                records.push(r);
            }
            world.push(object([
                ("interface", text(port)),
                ("rows", Value::Array(records)),
                ("table_type", text(table_id)),
            ]));
        }
        if !supplied.is_empty() {
            return Err("存在未声明的输入端口".into());
        }
        let mut bytes = Vec::new();
        json::encode(&Value::Array(world), &mut bytes);
        if bytes.len() > JSON.max_input_bytes {
            return Err(TOO_LARGE.into());
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::compile;

    const HELLO: &str = include_str!("../../examples/rax/hello.rax");
    const ORDERS: &str = include_str!("../../examples/rax/orders.rax");
    const DATA: &str = include_str!("../../examples/rax/orders.json");

    #[test]
    fn encoded_rows_match_original_worlds() {
        let hello = compile(HELLO).unwrap();
        assert_eq!(
            hello
                .input_world(include_bytes!("../../examples/rax/hello.json"))
                .unwrap(),
            include_bytes!("../../examples/rax/hello.world.jcs")
        );
        let orders = compile(ORDERS).unwrap();
        assert_eq!(
            orders.input_world(DATA.as_bytes()).unwrap(),
            include_bytes!("../../examples/offline_review/orders.world.jcs")
        );
    }

    #[test]
    fn exact_shape_no_coercion_or_input_echo() {
        let hello = compile(HELLO).unwrap();
        for (raw, expected) in [
            (r#"{}"#, "缺少输入端口 seeds"),
            (r#"{"seeds":[],"extra":[]}"#, "未声明的输入端口"),
            (r#"{"seeds":[],"seeds":[]}"#, "重复"),
            (r#"{"seeds":{}}"#, "行数组"),
            (r#"{"seeds":[{}]}"#, "端口 seeds 第 1 行 · 缺少字段 id"),
            (r#"{"seeds":[{"id":"hidden","x":false}]}"#, "未声明的字段"),
            (r#"{"seeds":[{"id":"hidden","\u0069d":"one"}]}"#, "重复"),
            (
                r#"{"seeds":[{"id":false}]}"#,
                "端口 seeds 第 1 行 · 字段 id 需要文本字符串",
            ),
            (r#"{"seeds":[{"id":null}]}"#, "null"),
        ] {
            let err = hello.input_world(raw.as_bytes()).unwrap_err().to_string();
            assert!(err.contains(expected) && !err.contains("hidden"), "{err}");
        }
        let orders = compile(ORDERS).unwrap();
        for bad in ["10", r#""010""#, r#""+10""#, r#""-0""#, r#""1e1""#] {
            let bad_input = DATA.replacen(r#""10""#, bad, 1);
            assert!(orders.input_world(bad_input.as_bytes()).is_err());
        }
        assert!(
            orders
                .input_world(DATA.replace(r#""settled""#, "true").as_bytes())
                .is_err()
        );
        assert!(scalar(&ValueType::Bool, Value::Bool(false)).is_ok());
        assert!(scalar(&ValueType::Bool, text("false")).is_err());
    }

    #[test]
    fn budget_also_applies_after_expansion() {
        let hello = compile(HELLO).unwrap();
        let rows = |size| format!(r#"{{"seeds":[{{"id":"{}"}}]}}"#, "x".repeat(size));
        let overhead = hello.input_world(rows(0).as_bytes()).unwrap().len();
        let exact = rows(JSON.max_input_bytes - overhead);
        assert_eq!(
            hello.input_world(exact.as_bytes()).unwrap().len(),
            JSON.max_input_bytes
        );
        let raw = rows(JSON.max_input_bytes - overhead + 1);
        assert!(raw.len() < JSON.max_input_bytes);
        assert_eq!(
            hello.input_world(raw.as_bytes()).unwrap_err().to_string(),
            TOO_LARGE
        );
        assert!(
            hello
                .input_world(&vec![b' '; JSON.max_input_bytes + 1])
                .is_err()
        );
    }
}

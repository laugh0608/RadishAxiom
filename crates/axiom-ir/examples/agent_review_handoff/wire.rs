//! 私有帧的长度、两段流预算和同次关联。错误或短写失败后不再尝试发另一帧。
use radishaxiom_digest::{Sha256, digest_hex};
use radishaxiom_ir::query::GeneratorIdentity;
use std::io::{Read, Write};

pub const MAX: usize = 65_536;
pub type Fields<'a> = Vec<(&'a str, String)>;

pub fn digest(raw: &[u8]) -> String {
    format!("sha256:{}", digest_hex(raw))
}

pub fn generator() -> GeneratorIdentity {
    let mut source = b"radishaxiom-agent-review-generator-v0.1\0".to_vec();
    for (name, bytes) in [
        ("binding.rs", include_bytes!("binding.rs").as_slice()),
        ("main.rs", include_bytes!("main.rs").as_slice()),
        ("protocol.rs", include_bytes!("protocol.rs").as_slice()),
        ("wire.rs", include_bytes!("wire.rs").as_slice()),
    ] {
        let path = format!("crates/axiom-ir/examples/agent_review_handoff/{name}");
        for item in [path.as_bytes(), bytes] {
            source.extend_from_slice(&u32::try_from(item.len()).unwrap().to_be_bytes());
            source.extend_from_slice(item);
        }
    }
    GeneratorIdentity::new(&digest(&source)).unwrap()
}

// 仅用于摘要、已核对的协议标识、登记过的列名与规范整数，不接受用户文本。
pub fn quote(value: &str) -> String {
    format!("\"{value}\"")
}

pub fn object(fields: Fields) -> String {
    encode(fields).0
}

fn encode(mut fields: Fields) -> (String, Option<usize>) {
    let mut position = None;
    fields.sort_unstable_by_key(|&(name, _)| name);
    let mut result = String::from("{");
    for (name, value) in fields {
        if result.len() > 1 {
            result.push(',');
        }
        result.push_str(&quote(name));
        result.push(':');
        if name == "rows" {
            position = Some(result.len());
        }
        result.push_str(&value);
    }
    result.push('}');
    (result, position)
}

pub struct Pipe<R, W> {
    reader: R,
    writer: W,
    input_left: usize,
    output_left: usize,
    pub call: String,
    pub context: String,
    pub previous: String,
}

impl<R: Read, W: Write> Pipe<R, W> {
    pub fn new(reader: R, writer: W) -> Self {
        Self {
            reader,
            writer,
            input_left: MAX,
            output_left: MAX,
            call: String::new(),
            context: String::new(),
            previous: "start".into(),
        }
    }

    // 仅在第一次完整发出 Summary 后调用。Bound、Result 或 Error 不另领预算。
    pub fn second_stage(&mut self) {
        self.input_left = MAX;
        self.output_left = MAX;
    }

    pub fn receive(&mut self) -> Option<Vec<u8>> {
        self.input_left = self.input_left.checked_sub(4)?;
        let mut header = [0; 4];
        self.reader.read_exact(&mut header).ok()?;
        let len = u32::from_be_bytes(header) as usize;
        self.input_left = self.input_left.checked_sub(len)?;
        let mut frame = Vec::with_capacity(len + 4);
        frame.extend_from_slice(&header);
        frame.resize(len + 4, 0);
        self.reader.read_exact(&mut frame[4..]).ok()?;
        Some(frame)
    }

    pub fn eof(&mut self) -> bool {
        matches!(self.reader.read(&mut [0u8; 1]), Ok(0))
    }

    pub fn send(&mut self, step: &str, mut fields: Fields, rows: Option<&[u8]>) -> Option<()> {
        fields.extend([
            ("call", quote(&self.call)),
            ("context", quote(&self.context)),
            ("previous", quote(&self.previous)),
            ("step", quote(step)),
            ("version", quote("0.1")),
        ]);
        // 预留行对象位置，原切片只读借用。不把表重新序列化为消息字符串。
        if let Some(rows) = rows {
            fields.push(("rows", String::new()));
            fields.push(("rows_digest", quote(&digest(rows))));
        }
        let (meta, position) = encode(fields);
        let (start, end) = meta.split_at(position.unwrap_or(meta.len()));
        let data = rows.unwrap_or_default();
        let size = start
            .len()
            .checked_add(data.len())?
            .checked_add(end.len())?;
        self.output_left = self.output_left.checked_sub(4)?.checked_sub(size)?;
        let header = (size as u32).to_be_bytes();
        let mut hash = Sha256::new();
        for chunk in [header.as_slice(), start.as_bytes(), data, end.as_bytes()] {
            hash.update(chunk).ok()?;
            self.writer.write_all(chunk).ok()?;
        }
        self.writer.flush().ok()?;
        self.previous = format!(
            "sha256:{}",
            hash.finalize().map(|b| format!("{b:02x}")).concat()
        );
        Some(())
    }
}

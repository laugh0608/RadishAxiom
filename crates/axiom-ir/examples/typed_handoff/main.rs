//! 普通构建的离线验收，只用编译时固定的公开合成材料。未接入应用管道。
#![forbid(unsafe_code)]
mod windows;

use radishaxiom_ir::{
    declarations::{Label, ValueType},
    json::JsonLimits,
    query::GeneratorIdentity,
    replay::{ReplayLimits, ReplayOutcome, ReplayUsage},
    surface::{
        self,
        composition::{Meta, Output, Program, Shape, Target, single},
    },
};
use std::process::ExitCode;

// 与 rax 的具体重放限额相同。W02 还会核对原规范观察的摘要。
const LIMITS: ReplayLimits = ReplayLimits {
    ir_json: JsonLimits {
        max_input_bytes: 1 << 20,
        max_values: 100_000,
        max_nesting: 128,
    },
    world_bytes: 1 << 20,
    world_nodes: 100_000,
    world_depth: 128,
    type_items: 100_000,
    rows: 10_000,
    value_cells: 1_000_000,
    evaluation_steps: 1_000_000,
    comparisons: 1_000_000,
    integer_digits: 1_000,
    digit_work: 10_000_000,
    text_bytes: 4 << 20,
    path_bytes: 4 << 20,
    output_bytes: 2 << 20,
};

fn digest(data: &[u8]) -> String {
    format!("sha256:{}", radishaxiom_digest::digest_hex(data))
}

// 按私有交接 0.1 的相对路径顺序。两个模块之外的合成原件按各自身份单独核对。
fn generator() -> GeneratorIdentity {
    let mut bytes = b"radishaxiom-agent-review-generator-v0.1\0".to_vec();
    for (name, contents) in [
        ("main.rs", include_bytes!("main.rs").as_slice()),
        ("windows.rs", include_bytes!("windows.rs").as_slice()),
    ] {
        let path = format!("crates/axiom-ir/examples/typed_handoff/{name}");
        for part in [path.as_bytes(), contents] {
            bytes.extend_from_slice(&u32::try_from(part.len()).unwrap().to_be_bytes());
            bytes.extend_from_slice(part);
        }
    }
    GeneratorIdentity::new(&digest(&bytes)).unwrap()
}

fn shape(actual: &Shape<'_>, key: &str, fields: &[(&str, Option<&str>)]) {
    assert_eq!(actual.table.primary_key, [key]);
    assert_eq!(actual.table.capacity.as_str(), "100");
    assert_eq!(actual.fields.len(), fields.len());
    for (field, &(name, upper)) in actual.fields.iter().zip(fields) {
        assert_eq!(field.name, name);
        assert_eq!(field.label, Label::Public);
        match (&field.value_type, upper) {
            (ValueType::Text, None) => {}
            (ValueType::Int { lower, upper }, Some(max)) => {
                assert_eq!(lower.as_str(), "0");
                assert_eq!(upper.as_str(), max);
            }
            _ => panic!("声明类型不符"),
        }
    }
}

// 借用结束前只留验收所需的副本。另建预览仅作观察对照，不参与取表或绑定。
struct Record {
    source: String,
    document: String,
    ir: String,
    p2: String,
    world: String,
    target: String,
    observation: Vec<u8>,
    base: ReplayUsage,
    usage: ReplayUsage,
}

impl Record {
    fn read(out: Output<'_>, expected: &[u8], generator: &GeneratorIdentity) -> Self {
        assert_eq!(out.rows, expected);
        assert_eq!(out.observation.outcome(), ReplayOutcome::TargetNotViolated);
        let meta = out.meta;
        assert!(!meta.diagnostic_only);
        assert_eq!(meta.generator.source_digest(), generator.source_digest());
        Self {
            source: meta.source_digest.to_owned(),
            document: meta.document_id.to_owned(),
            ir: digest(meta.ir),
            p2: digest(meta.p2),
            world: digest(meta.world),
            target: meta.target.to_owned(),
            observation: out.observation.canonical_bytes().to_vec(),
            base: out.observation.usage().clone(),
            usage: out.usage.clone(),
        }
    }

    fn audit(
        &self,
        source: &str,
        input: &[u8],
        generator: &GeneratorIdentity,
        title: &str,
    ) -> String {
        let program = surface::compile(source).unwrap();
        let world = program.input_world(input).unwrap();
        assert_eq!(self.source, digest(source.as_bytes()));
        assert_eq!(self.world, digest(&world));
        assert_eq!(self.document, program.document().document_id());
        assert_eq!(self.ir, digest(program.document().canonical_bytes()));
        assert_eq!(self.p2, digest(program.obligations().canonical_bytes()));
        assert_eq!(self.target, program.guarantee().unwrap().id());
        let old = GeneratorIdentity::new(&digest(include_bytes!("../rax/main.rs"))).unwrap();
        let (prior, _) = program.preview(&world, &old, LIMITS).unwrap();
        let (same, _) = program.preview(&world, generator, LIMITS).unwrap();
        let a = prior.observation;
        let b = same.observation;
        assert_eq!(self.observation, b.canonical_bytes());
        assert_eq!(&self.base, b.usage());
        assert_ne!(a.artifact_digest(), b.artifact_digest());
        assert_eq!(a.result_bytes(), b.result_bytes());
        assert_eq!(a.usage(), b.usage());
        println!(
            "{title} · 源码 {} · 文档 {} · IR {} · P2 {} · 保证 {}",
            self.source, self.document, self.ir, self.p2, self.target
        );
        println!(
            "世界 {} · 原预览 {} · 同身份预览与本次交接 {}",
            self.world,
            a.artifact_digest(),
            b.artifact_digest()
        );
        println!("规范 {:?}\n含交接 {:?}", self.base, self.usage);
        a.artifact_digest().to_owned()
    }
}

fn usage(generator: &GeneratorIdentity) {
    let source = include_str!("../rax/usage.rax");
    let input = include_bytes!("../rax/usage.json");
    let program = Program {
        source,
        input: "usage_events",
        output: "account_usage",
        target: Target::Exact(
            "sha256:ff7a2353f94b01c39126a0816d0619283e809b16dc757e44d3a2f7f09780afb5",
        ),
        limits: LIMITS,
    };
    let expected = concat!(
        r#"{"account_usage":[{"account_id":"A1","event_count":"2","total_units":"10"},"#,
        r#"{"account_id":"A2","event_count":"1","total_units":"3"}]}"#
    );
    let record = single(program, input, generator, |out| {
        let m = &out.meta;
        assert_eq!((m.input, m.output), ("usage_events", "account_usage"));
        shape(
            &m.input_shape,
            "event_id",
            &[
                ("account_id", None),
                ("event_id", None),
                ("units", Some("1000")),
            ],
        );
        shape(
            &m.output_shape,
            "account_id",
            &[
                ("account_id", None),
                ("event_count", Some("100")),
                ("total_units", Some("100000")),
            ],
        );
        assert_eq!(
            m.ir,
            include_bytes!("../../tests/fixtures/v0.2/migrated/ax-b03-correct.jcs")
        );
        assert_eq!(
            m.p2,
            include_bytes!(
                "../../../../contracts/ir-derived-obligations/v0.2/sets/ax-b03-correct.jcs"
            )
        );
        Some(Record::read(out, expected.as_bytes(), generator))
    })
    .unwrap();
    record.audit(source, input, generator, "账户用量");
}

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some() {
        eprintln!("仅限无参数离线验收");
        return ExitCode::from(2);
    }
    let generator = generator();
    println!("本次示例生成器 {}", generator.source_digest());
    windows::run(&generator);
    usage(&generator);
    println!("普通构建交接通过 · 仅核对本次合成输入，未求解");
    ExitCode::SUCCESS
}

//! 仅在隔离目录编译。预期只供否决，传给下游的行由 pair 在内部构造。
#![forbid(unsafe_code)]
mod binding;

use radishaxiom_ir::{
    json::JsonLimits,
    query::GeneratorIdentity,
    replay::{ReplayLimits, ReplayOutcome},
    surface::composition::{FromField, Output, Program, Target, pair},
};
use std::{fs, process::ExitCode};

const SELECT_ID: &str = "sha256:94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c";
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

fn inspect(out: Output<'_>, source: &str, target: &str, expected: &[u8]) -> Option<Vec<u8>> {
    let m = out.meta;
    assert_eq!(m.source_digest, digest(source.as_bytes()));
    assert_eq!(m.target, target);
    assert!(!m.diagnostic_only);
    assert_eq!(out.observation.outcome(), ReplayOutcome::TargetNotViolated);
    println!(
        "{} {} {} {} {} {} {} {}",
        m.output,
        m.source_digest,
        m.document_id,
        digest(m.ir),
        digest(m.p2),
        m.target,
        digest(m.world),
        out.observation.artifact_digest()
    );
    println!("规范 {:?}\n取表 {:?}", out.observation.usage(), out.usage);
    if out.rows != expected {
        eprintln!("{} 与独立核算不符", m.output);
        return None;
    }
    Some(out.rows.to_vec())
}

fn main() -> ExitCode {
    let generator = GeneratorIdentity::new(&digest(
        concat!(
            "review-maintenance\0",
            include_str!("main.rs"),
            "\0",
            include_str!("binding.rs")
        )
        .as_bytes(),
    ))
    .unwrap();
    println!("生成器 {}", generator.source_digest());
    let first = Program {
        source: include_str!("tally.rax"),
        input: "events",
        output: "summary",
        target: Target::Exact(binding::TALLY_ID),
        limits: LIMITS,
    };
    let second = Program {
        source: include_str!("select.rax"),
        input: "summary",
        output: "review",
        target: Target::Exact(SELECT_ID),
        limits: LIMITS,
    };
    let mut summary = None;
    let world = std::cell::OnceCell::new();
    let result = pair(
        first,
        include_bytes!("input.json"),
        &generator,
        |out| {
            summary = Some(inspect(
                out,
                first.source,
                binding::TALLY_ID,
                include_bytes!("summary.json"),
            )?);
            Some((second, binding::FIELDS))
        },
        |delivery| {
            world.set(digest(delivery.meta.world)).unwrap();
            println!("绑定 {:?}\n送入 {:?}", delivery.mapping, delivery.usage);
            let policy = matches!(delivery.mapping, [
                ("bucket", FromField::Same("bucket")),
                ("calls", FromField::Same("calls")),
                ("first", FromField::Constant("1")),
                ("minimum", FromField::Constant("2")),
                ("normal", FromField::Same(name) | FromField::Rename(name)),
            ] if *name == env!("ORDINARY_COLUMN"));
            let rows = delivery.rows == include_bytes!("bound.json");
            println!("实际来源 {policy} · 五列 {rows}");
            policy && rows
        },
        |out| {
            assert_eq!(world.get(), Some(&digest(out.meta.world)));
            inspect(out, second.source, SELECT_ID, include_bytes!("review.json"))
        },
    );
    match result {
        Ok(review) => {
            fs::write("actual-summary.json", summary.unwrap()).unwrap();
            fs::write("actual-review.json", review).unwrap();
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!("{:?} {:?}", failure.step, failure.error);
            ExitCode::FAILURE
        }
    }
}

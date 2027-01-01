//! 一次规划，按步骤向独立脚本传递原件。只使用合成工具身份，不执行工具。
use super::*;
use crate::{offline_review_limits::PLAN, solver::SolverResource, surface};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn frame(batch: &mut Vec<u8>, bytes: &[u8]) {
    writeln!(batch, "{}", bytes.len()).unwrap();
    batch.extend_from_slice(bytes);
}

#[test]
fn independent_select_requests() {
    let program =
        surface::compile(include_str!("../../../examples/rax/review/select.rax")).unwrap();
    let generator = GeneratorIdentity::new(&raw_digest(include_bytes!(
        "../../../examples/offline_review/main.rs"
    )))
    .unwrap();
    let tool = SolverToolIdentity::new(
        "macos-arm64",
        &format!("sha256:{}", "b".repeat(64)),
        &format!("sha256:{}", "c".repeat(64)),
    )
    .unwrap();
    let ir = program.document().canonical_bytes();
    let plan = plan_slot_verification(ir, &generator, &tool, PLAN).unwrap();
    assert_eq!(plan.document().canonical_bytes(), ir);
    assert_eq!(
        plan.obligations().canonical_bytes(),
        program.obligations().canonical_bytes()
    );
    assert_eq!(plan.steps().len(), 16);
    assert_eq!(plan.requests().count(), 11);
    let mut requests = plan.requests();
    let mut batch = Vec::new();
    writeln!(batch, "{}", plan.total_artifact_bytes()).unwrap();
    frame(&mut batch, ir);
    frame(&mut batch, plan.obligations().canonical_bytes());
    for (target, step) in plan.steps() {
        writeln!(batch, "{}", target.id()).unwrap();
        match step {
            VerificationStep::IrStructure => frame(&mut batch, &[]),
            VerificationStep::EmptyEffects(record) => frame(&mut batch, record.canonical_bytes()),
            VerificationStep::FieldOrigin(record) => frame(&mut batch, record.canonical_bytes()),
            VerificationStep::Solve(request) => {
                let r = requests.next().unwrap();
                assert_eq!(r.canonical_bytes(), request.canonical_bytes());
                assert_eq!(r.query().binding().obligation(), target.id());
                assert_eq!(r.stdin_bytes(), r.query().bytes());
                assert_eq!(r.artifact_digest(), raw_digest(r.canonical_bytes()));
                assert_eq!(r.query().artifact_digest(), raw_digest(r.stdin_bytes()));
                for (resource, bytes) in [
                    (SolverResource::StdinBytes, r.stdin_bytes()),
                    (SolverResource::RequestBytes, r.canonical_bytes()),
                    (SolverResource::SymbolBytes, r.symbol_bytes()),
                    (SolverResource::LayoutBytes, r.layout_bytes()),
                ] {
                    assert_eq!(r.usage().get(resource), bytes.len());
                    frame(&mut batch, bytes);
                }
                writeln!(
                    batch,
                    "{} {} {} {} {}",
                    r.usage().get(SolverResource::InputSlots),
                    r.usage().get(SolverResource::LayoutItems),
                    r.usage().get(SolverResource::ValueCells),
                    r.usage().get(SolverResource::TextBytes),
                    r.usage().get(SolverResource::IntegerDigits),
                )
                .unwrap();
            }
        }
    }
    assert!(requests.next().is_none());
    let mut child = Command::new("python3")
        .arg("-B")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/check-select-requests.py"))
        .arg("--verify")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&batch).unwrap();
    let result = child.wait_with_output().unwrap();
    println!("{}", String::from_utf8(result.stdout).unwrap());
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

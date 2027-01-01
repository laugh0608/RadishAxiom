//! 只导出实际 P3 原件和计数。具体解释、目标定位与预期由 Python 独立完成。
use super::*;
use crate::{
    obligations::ObligationSubject,
    offline_review_limits::PLAN,
    query::render_trace::{Report, measure},
    surface,
};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn checker(mode: &str) -> Command {
    let mut command = Command::new("python3");
    command
        .arg("-B")
        .arg(root().join("scripts/check-select-slots.py"))
        .arg(mode);
    command
}

fn export_query(batch: &mut Vec<u8>, name: &str, query: &EncodedQuery, trace: &Report) {
    let b = query.binding();
    assert!(trace.stop.is_none());
    assert_eq!(trace.accepted, query.bytes().len());
    assert_eq!(trace.base, query.usage());
    assert_eq!(Some(trace.rendering), query.compact_usage());
    assert_eq!(trace.symbols, query.symbols().len());
    let sum = |counts: &[usize]| counts.iter().sum::<usize>();
    let binding = obj(vec![
        ("encoding_profile", s(b.encoding_profile())),
        ("artifact_type", s(b.artifact_type())),
        ("query_rules", s(b.query_rules().unwrap())),
        ("dialect", s(b.solver_dialect())),
        ("ir_artifact", s(b.ir_artifact())),
        ("ir_document_digest", s(b.ir_document_digest())),
        ("obligation_set_artifact", s(b.obligation_set_artifact())),
        ("obligation", s(b.obligation())),
        ("semantics_digest", s(b.semantics_digest())),
        ("generator", s(b.generator().source_digest())),
    ]);
    let meta = obj(vec![
        ("binding", binding),
        ("bytes", s(trace.accepted.to_string())),
        ("digest", s(query.artifact_digest())),
        ("definitions", s(sum(&trace.definitions).to_string())),
        ("int_ite", s(trace.integer_payloads.to_string())),
        ("reached", s(sum(&trace.reachable).to_string())),
        ("uses", s(sum(&trace.uses).to_string())),
    ]);
    println!(
        "{name} {} base={:?} construction={:?} normalization={:?} rendering={:?}",
        b.obligation(),
        trace.base,
        trace.construction,
        trace.normalization,
        trace.rendering
    );
    json::encode(&meta, batch);
    batch.push(b'\n');
    batch.extend(symbols(query));
    batch.push(b'\n');
    batch.extend(query.bytes());
}

fn export_case(batch: &mut Vec<u8>, name: &str, source: &str) {
    let program = surface::compile(source).unwrap();
    let doc = program.document();
    let set = program.obligations();
    let limits = PLAN.solver.query.with_compact(PLAN.compact);
    let generator = GeneratorIdentity::new(&raw_digest(include_bytes!(
        "../../../examples/offline_review/main.rs"
    )))
    .unwrap();
    let encode = |profile, id: &str| encode_query(profile, doc, set, id, &generator, limits);
    let profile = QueryProfile::MapFilterV0_6;
    writeln!(batch, "{name}").unwrap();
    for raw in [doc.canonical_bytes(), set.canonical_bytes()] {
        batch.extend(raw);
        batch.push(b'\n');
    }
    if name == "probe_full" {
        // 原容量的非键探测仍须保留全表查找。两槽反例另行编码，不对拒绝重试。
        let id = guarantee(set);
        for selected in [QueryProfile::MapFilterV0_5, profile] {
            assert_eq!(
                encode(selected, id).unwrap_err(),
                QueryError::CompactResourceLimit {
                    resource: CompactQueryResource::NormalizedEdges,
                    stage: QueryStage::Normalization,
                    obligation: id.into(),
                }
            );
        }
        writeln!(batch, "{id}").unwrap();
        return;
    }
    let mut count = 0;
    for target in set.obligations() {
        if matches!(
            target.subject(limits.base.ir_json).unwrap(),
            ObligationSubject::Contract { .. }
        ) && matches!(
            target.kind(),
            ObligationKind::ContractGuarantee | ObligationKind::NumericRange
        ) {
            let id = target.id();
            let (result, trace) = measure(id, || encode(profile, id));
            let query = result.unwrap();
            if name == "probe" {
                let old = encode(QueryProfile::MapFilterV0_5, id).unwrap();
                assert_eq!(query.bytes(), old.bytes());
                assert_eq!(query.symbols(), old.symbols());
                assert_eq!(query.usage(), old.usage());
                assert_ne!(query.binding(), old.binding());
            }
            export_query(batch, name, &query, &trace);
            count += 1;
        }
    }
    assert_eq!(count, 3, "{name}");
}

#[test]
fn independent_select_queries() {
    let cases = checker("--sources").output().unwrap();
    assert!(
        cases.status.success(),
        "{}",
        String::from_utf8_lossy(&cases.stderr)
    );
    let inputs = json::parse(&cases.stdout, PLAN.solver.query.ir_json).unwrap();
    let mut batch = Vec::new();
    for case in array(&inputs) {
        export_case(&mut batch, text(case, "name"), text(case, "source"));
    }
    let mut child = checker("--verify")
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

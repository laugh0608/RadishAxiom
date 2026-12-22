//! 临时测试分别导出单世界保证和逐节点总性。非干扰义务保留在 P2 全集。
use super::*;
use crate::solver::tests::verification::plan_limits;
use std::{fs, path::Path};

#[test]
fn export_b04_guarantees() {
    for_each_case(|dir| {
        let (doc, obligations) = read_case(dir);
        write_query(dir, &doc, &obligations, guarantee(&obligations));
    });
}

#[test]
fn export_b04_totality() {
    for_each_case(export_totalities);
}

fn for_each_case(export: fn(&Path)) {
    for capacity in [2, 3, 100] {
        for variant in [
            "correct",
            "wrong-sensitive-filter",
            "wrong-sensitive-priority",
        ] {
            export(&root().join(format!("sources/{capacity}/{variant}")));
        }
    }
}

fn read_case(dir: &Path) -> (CanonicalDocument, ObligationSet) {
    let ir = fs::read(dir.join("ir.jcs")).unwrap();
    let doc = check_canonical_document(&ir, json_limits()).unwrap();
    let obligations = set(&doc);
    for kind in [
        ObligationKind::ContractGuarantee,
        ObligationKind::Noninterference,
    ] {
        assert_eq!(
            obligations
                .obligations()
                .iter()
                .filter(|ob| ob.kind() == kind)
                .count(),
            1
        );
    }
    (doc, obligations)
}

fn export_totalities(dir: &Path) {
    let (doc, obligations) = read_case(dir);
    let mut count = 0;
    for target in obligations
        .obligations()
        .iter()
        .filter(|ob| ob.kind() == ObligationKind::Totality)
    {
        // 同一候选的两个节点可能有相同正文，只按完整义务 ID 分目录。
        let slot = dir.join(target.id().strip_prefix("sha256:").unwrap());
        fs::create_dir(&slot).unwrap();
        write_query(&slot, &doc, &obligations, target.id());
        count += 1;
    }
    assert!(count > 0);
}

fn write_query(dir: &Path, doc: &CanonicalDocument, obligations: &ObligationSet, id: &str) {
    // 复用 ax_b04_original_capacity_local_dual_preview_and_stdin_size_audit 的构造预算。
    let plan = plan_limits();
    let mut base = plan.solver.query;
    base.max_output_bytes = 32_000_000;
    base.max_smt_nodes = 10_000_000;
    let budgets = base.with_compact(plan.compact);
    let profile = QueryProfile::MapFilterV0_5;
    let query = encode_query(profile, doc, obligations, id, &identity(), budgets).unwrap();
    assert!(query.binding().matches_target(doc, obligations, id));
    for other in obligations.obligations().iter().filter(|ob| ob.id() != id) {
        assert!(!query.binding().matches_target(doc, obligations, other.id()));
    }
    let checked = check_query(
        profile,
        query.bytes(),
        doc,
        obligations,
        id,
        &identity(),
        budgets,
    )
    .unwrap();
    assert_eq!(checked.binding(), query.binding());
    assert_eq!(checked.bytes(), query.bytes());
    assert_eq!(checked.symbols(), query.symbols());
    assert_eq!(checked.usage(), query.usage());
    assert_eq!(checked.compact_usage(), query.compact_usage());

    fs::write(dir.join("p2.jcs"), obligations.canonical_bytes()).unwrap();
    fs::write(dir.join("symbols.json"), symbols(&query)).unwrap();
    fs::write(dir.join("query.smt2"), query.bytes()).unwrap();
    let b = query.usage();
    let c = query.compact_usage().unwrap();
    let counters = [
        b.input_slots,
        b.value_cells,
        b.expression_instances,
        b.slot_comparisons,
        b.smt_nodes,
        b.output_bytes,
        c.normalized_nodes,
        c.normalized_edges,
        c.scratch_cells,
        c.work_steps,
        c.temporary_bytes,
        c.integer_digits,
        c.dag_depth,
    ]
    .map(|n| n.to_string())
    .join("\t");
    let binding = format!(
        "{id}\t{}\t{}\t{counters}\n",
        obligations.artifact_digest(),
        query.artifact_digest(),
    );
    fs::write(dir.join("binding.tsv"), binding).unwrap();
}

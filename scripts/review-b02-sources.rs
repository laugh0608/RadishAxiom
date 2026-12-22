//! 临时副本的单项目标导出。沿用 query::tests 的规范读取、P2、测试身份和符号格式。
use super::*;
use std::fs;

#[test]
fn export_b02_guarantees() {
    export_b02(ObligationKind::ContractGuarantee);
}

#[test]
fn export_b02_totality() {
    export_b02(ObligationKind::Totality);
}

fn export_b02(kind: ObligationKind) {
    // 与 ax_b02_original_capacity_size_audit 的显式构造预算相同。
    let mut base = limits();
    base.max_value_cells = 50_000_000;
    base.max_slot_comparisons = 10_000_000;
    base.max_smt_nodes = 50_000_000;
    base.max_output_bytes = 64_000_000;
    let budgets = base.with_compact(CompactQueryLimits {
        max_normalized_nodes: 20_000_000,
        max_normalized_edges: 40_000_000,
        max_scratch_cells: 200_000_000,
        max_work_steps: 500_000_000,
        max_temporary_bytes: 500_000_000,
        max_integer_digits: 1000,
        max_dag_depth: 100_000,
    });
    let profile = QueryProfile::MapFilterJoinV0_1;
    for capacity in [2, 3, 100] {
        for variant in ["correct", "wrong-constant-tier", "wrong-region-join"] {
            let dir = root().join(format!("sources/{capacity}/{variant}"));
            let ir = fs::read(dir.join("ir.jcs")).unwrap();
            let doc = check_canonical_document(&ir, json_limits()).unwrap();
            let obligations = set(&doc);
            let mut targets = obligations
                .obligations()
                .iter()
                .filter(|o| o.kind() == kind);
            let id = targets.next().unwrap().id();
            assert!(targets.next().is_none());
            let query =
                encode_query(profile, &doc, &obligations, id, &identity(), budgets).unwrap();
            assert!(query.binding().matches_target(&doc, &obligations, id));
            let checked = check_query(
                profile,
                query.bytes(),
                &doc,
                &obligations,
                id,
                &identity(),
                budgets,
            )
            .unwrap();
            assert_eq!(checked.bytes(), query.bytes());
            assert_eq!(checked.symbols(), query.symbols());
            assert_eq!(checked.usage(), query.usage());
            assert_eq!(checked.compact_usage(), query.compact_usage());
            fs::write(dir.join("p2.jcs"), obligations.canonical_bytes()).unwrap();
            fs::write(dir.join("symbols.json"), symbols(&query)).unwrap();
            fs::write(dir.join("query.smt2"), query.bytes()).unwrap();
            let b = query.usage();
            let c = query.compact_usage().unwrap();
            let data = format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                id,
                obligations.artifact_digest(),
                query.artifact_digest(),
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
            );
            fs::write(dir.join("binding.tsv"), data).unwrap();
        }
    }
}

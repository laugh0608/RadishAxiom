// 只编入临时副本的 query::tests::join，复用原测试预算和符号导出。
use super::*;
use crate::{
    contracts::ContractError,
    document::DocumentError,
    nodes::{NodeError, NodeErrorKind},
};
use std::fs;

fn check_limits(
    query: &EncodedQuery,
    id: &str,
    encode: impl Fn(QueryBudgets) -> Result<EncodedQuery>,
) {
    let u = query.usage();
    let c = query.compact_usage().unwrap();
    let base = QueryLimits {
        ir_json: json_limits(),
        max_input_slots: u.input_slots,
        max_value_cells: u.value_cells,
        max_expression_instances: u.expression_instances,
        max_slot_comparisons: u.slot_comparisons,
        max_smt_nodes: u.smt_nodes,
        max_output_bytes: u.output_bytes,
    };
    let compact = CompactQueryLimits {
        max_normalized_nodes: c.normalized_nodes,
        max_normalized_edges: c.normalized_edges,
        max_scratch_cells: c.scratch_cells,
        max_work_steps: c.work_steps,
        max_temporary_bytes: c.temporary_bytes,
        max_integer_digits: c.integer_digits,
        max_dag_depth: c.dag_depth,
    };
    let exact = encode(base.with_compact(compact)).unwrap();
    assert_eq!(exact.bytes(), query.bytes());
    assert_eq!(exact.usage(), u);
    assert_eq!(exact.compact_usage(), Some(c));

    for r in [
        QueryResource::InputSlots,
        QueryResource::ValueCells,
        QueryResource::ExpressionInstances,
        QueryResource::SlotComparisons,
        QueryResource::SmtNodes,
        QueryResource::OutputBytes,
    ] {
        let mut less = base;
        let field = match r {
            QueryResource::InputSlots => &mut less.max_input_slots,
            QueryResource::ValueCells => &mut less.max_value_cells,
            QueryResource::ExpressionInstances => &mut less.max_expression_instances,
            QueryResource::SlotComparisons => &mut less.max_slot_comparisons,
            QueryResource::SmtNodes => &mut less.max_smt_nodes,
            QueryResource::OutputBytes => &mut less.max_output_bytes,
        };
        *field = field.checked_sub(1).unwrap();
        let stage = if r == QueryResource::OutputBytes {
            QueryStage::Rendering
        } else {
            QueryStage::Construction
        };
        assert_eq!(
            encode(less.with_compact(compact)).err(),
            Some(QueryError::ResourceLimitAtStage {
                resource: r,
                stage,
                obligation: id.to_owned(),
            })
        );
    }
    for r in [
        CompactQueryResource::NormalizedNodes,
        CompactQueryResource::NormalizedEdges,
        CompactQueryResource::ScratchCells,
        CompactQueryResource::WorkSteps,
        CompactQueryResource::TemporaryBytes,
        CompactQueryResource::IntegerDigits,
        CompactQueryResource::DagDepth,
    ] {
        let mut less = compact;
        let field = match r {
            CompactQueryResource::NormalizedNodes => &mut less.max_normalized_nodes,
            CompactQueryResource::NormalizedEdges => &mut less.max_normalized_edges,
            CompactQueryResource::ScratchCells => &mut less.max_scratch_cells,
            CompactQueryResource::WorkSteps => &mut less.max_work_steps,
            CompactQueryResource::TemporaryBytes => &mut less.max_temporary_bytes,
            CompactQueryResource::IntegerDigits => &mut less.max_integer_digits,
            CompactQueryResource::DagDepth => &mut less.max_dag_depth,
        };
        *field = field.checked_sub(1).unwrap();
        let error = encode(base.with_compact(less)).err();
        assert!(
            matches!(&error, Some(QueryError::CompactResourceLimit {resource, obligation, ..})
            if *resource == r && obligation == id),
            "{r:?}: {error:?}"
        );
    }
}

fn check_scan() {
    for feature in ["exists_rows", "count_where", "sum_where", "huge-input"] {
        let path = format!("contracts/map-filter-query-v0.2/resource-inputs/{feature}.jcs");
        let document =
            check_canonical_document(&fs::read(root().join(path)).unwrap(), json_limits()).unwrap();
        let obligations = set(&document);
        let target = obligations
            .obligations()
            .iter()
            .find(|ob| ob.kind() == ObligationKind::KeyCardinality)
            .unwrap()
            .id();
        let error = encode_query(
            PROFILE,
            &document,
            &obligations,
            target,
            &identity(),
            budgets(),
        )
        .err();
        if feature == "huge-input" {
            assert_eq!(
                error,
                Some(QueryError::ResourceLimitAtStage {
                    stage: QueryStage::Construction,
                    resource: QueryResource::InputSlots,
                    obligation: target.to_owned()
                })
            );
        } else {
            assert!(
                matches!(&error, Some(QueryError::UnsupportedFeature {feature: found, ..}) if found == feature),
                "{feature}: {error:?}"
            );
        }
    }
}

#[test]
fn export_join_boundaries() {
    check_scan();
    let dir = root().join("boundary");
    for capacity in [2, 4] {
        let bytes = fs::read(dir.join(format!("reject-{capacity}.jcs"))).unwrap();
        let ir = json::parse(&bytes, json_limits()).unwrap();
        let index = array(get(&ir, "nodes"))
            .iter()
            .position(|node| text(get(node, "definition"), "kind") == "lookup_join")
            .unwrap();
        assert_eq!(
            check_canonical_document(&bytes, json_limits()).err(),
            Some(DocumentError::Ir(ContractError::Node(
                NodeError::Structure {
                    kind: NodeErrorKind::CapacityMismatch,
                    path: format!("/nodes/{index}/definition/table_type"),
                }
            )))
        );
    }

    let bytes = fs::read(dir.join("valid.jcs")).unwrap();
    let document = check_canonical_document(&bytes, json_limits()).unwrap();
    let obligations = set(&document);
    let mut count = 0;
    for target in obligations.obligations().iter().filter(|ob| {
        matches!(
            ob.kind(),
            ObligationKind::NumericRange
                | ObligationKind::Totality
                | ObligationKind::KeyCardinality
                | ObligationKind::RowCoverage
                | ObligationKind::ContractGuarantee
        )
    }) {
        let id = target.id();
        let query =
            encode_query(PROFILE, &document, &obligations, id, &identity(), budgets()).unwrap();
        check_limits(&query, id, |b| {
            encode_query(PROFILE, &document, &obligations, id, &identity(), b)
        });
        let checked = check_query(
            PROFILE,
            query.bytes(),
            &document,
            &obligations,
            id,
            &identity(),
            budgets(),
        )
        .unwrap();
        assert_eq!(query.artifact_digest(), checked.artifact_digest());
        let stem = id.strip_prefix("sha256:").unwrap();
        fs::write(dir.join(format!("{stem}.smt2")), query.bytes()).unwrap();
        fs::write(dir.join(format!("{stem}.json")), symbols(&query)).unwrap();
        count += 1;
    }
    assert_eq!(count, 7);
}

//! 原容量、原预算。两个等长请求分别在整份计划首错的前后。
use super::{
    pipeline::{review_generator, review_tool},
    *,
};
use crate::{
    offline_review_limits::PLAN,
    query::{QueryError, QueryProfile, QueryResource, QueryStage, encode_query, render_trace::*},
    solver::{SolverError, SolverProfile, SolverRequestInput, plan_solver_request},
    verification::{PlanError, plan_compact_verification},
};

pub(super) const REVISIT: &str =
    "sha256:9e2547c0e102be72822fba60deaf6a537cacd73c6cf34833b8ae83cdc6007e89";
pub(super) const PROTECTED: &str =
    "sha256:8f2c5514a4b2dc272dbd03166c0355370e830e6b94a4711c765e2207195f9319";

// 来源列依次为输入键、命中、载荷、其他、跨类共享。每份查询都有两处查找，
// 每处 100 个探测行 × 100 个槽位 × 3 列。规范化后只剩一套载荷选择。
pub(super) fn check_partition(r: &Report, guarantee: bool) {
    let payload = Source::Payload as usize;
    assert_eq!(r.raw[payload], 2 * 100 * 100 * 3);
    assert_eq!(r.normalized[payload], 100 * 100 * 3);
    assert_eq!((r.preamble, r.symbols, r.declarations), (43, 601, 15_226));
    if guarantee {
        assert_eq!(r.reachable, [19_800, 10_000, 20_000, 5_313, 5_052]);
        assert_eq!(r.integer_payloads, 2 * 100 * 100);
        assert_eq!(r.payload_conditions, [0, 19_800, 0, 0, 200]);
        assert_eq!(r.uses, [19_800, 30_000, 20_000, 49_712, 25_450]);
        assert_eq!(r.definitions, [0, 9_571, 2_376, 603, 100]);
        assert_eq!(r.wrappers, [0, 269_641, 64_628, 16_181, 2_700]);
        assert_eq!(r.expressions, [0, 163_086, 340_588, 51_284, 125_151]);
        assert_eq!((r.definition_bytes, r.tail), (1_033_259, 0));
        // 缓冲的前缀不是已交付的制品。下一条定义通过了表达式预检，但放不下整行。
        assert_eq!(r.base.output_bytes, 0);
        assert_eq!(r.accepted, 1_048_528);
        assert_eq!(
            r.stop,
            Some(Stop::Output {
                block: Block::Definition {
                    node: 69_436,
                    source: Source::Payload,
                    number: 12_650,
                    expression: 132,
                },
                length: 160,
            })
        );
        assert_eq!(PLAN.solver.query.max_output_bytes - r.accepted, 48);
    } else {
        assert_eq!(r.reachable, [19_800, 10_000, 0, 4_609, 5_050]);
        assert_eq!(r.uses, [19_800, 10_000, 0, 28_307, 25_050]);
        assert_eq!(r.definitions, [0, 100, 0, 319, 100]);
        assert_eq!(r.wrappers, [0, 2_700, 0, 8_489, 2_700]);
        assert_eq!(r.expressions, [163_350, 119_700, 0, 50_583, 194_550]);
        assert_eq!((r.definition_bytes, r.tail), (542_052, 42));
        assert_eq!(r.accepted, 557_363);
        assert_eq!(r.stop, None);
    }
}

#[test]
fn select_rendering() {
    let p = compile(SELECT).unwrap();
    let doc = p.document();
    let p2 = p.obligations();
    assert_eq!(
        doc.document_id(),
        "sha256:eadbfb14073b796cd9ee1a88fb1c33a423e94551c81215278aa8cd07ccc6f72e"
    );
    assert_eq!(
        p2.artifact_digest(),
        "sha256:0f98913f7e547dcb80fcbe1af55518091e8507ccc37dddd799f8b2f5bb1281bd"
    );
    assert_eq!(p2.obligations().len(), 16);
    let g = review_generator();
    let tool = review_tool();
    let profile = QueryProfile::MapFilterV0_5;
    let limits = PLAN.solver.query.with_compact(PLAN.compact);
    assert_eq!(
        (limits.base.max_input_slots, limits.base.max_output_bytes),
        (100, 1 << 20)
    );
    let encode = |id: &str| encode_query(profile, doc, p2, id, &g, limits);
    let failure = QueryError::ResourceLimitAtStage {
        resource: QueryResource::OutputBytes,
        obligation: SELECT_ID.into(),
        stage: QueryStage::Rendering,
    };

    for (id, location) in [
        (PROTECTED, (25, 46)),
        (SELECT_ID, (19, 5)),
        (REVISIT, (24, 34)),
    ] {
        let target = p2.obligations().iter().find(|o| o.id() == id).unwrap();
        let loc = p.locate(SELECT, doc.document_id(), id).unwrap();
        assert_eq!((loc.line, loc.column), location);
        let plain = encode(id);
        let (traced, report) = measure(id, || encode(id));
        println!("{location:?} {id} {report:?}");
        // 比较完整 EncodedQuery，含原字节、绑定、全部符号来源和两套资源用量。
        assert!(traced == plain, "启用计量改变了 {id} 的编码或错误");
        check_partition(&report, id == SELECT_ID);
        if id == SELECT_ID {
            assert_eq!(target.kind(), ObligationKind::ContractGuarantee);
            assert_eq!(traced.unwrap_err(), failure);
            let plan = || plan_compact_verification(doc.canonical_bytes(), &g, &tool, PLAN);
            let (result, repeated) = measure(id, plan);
            assert_eq!(
                result.err().unwrap(),
                PlanError::Query {
                    obligation: id.into(),
                    source: failure.clone(),
                }
            );
            assert_eq!(repeated, report);
            continue;
        }

        assert_eq!(target.kind(), ObligationKind::NumericRange);
        let query = traced.unwrap();
        let request = |target| {
            plan_solver_request(
                SolverProfile::Cvc5Query0_3ModelV0_1,
                SolverRequestInput {
                    document: doc,
                    obligations: p2,
                    obligation_id: target,
                    query_profile: profile,
                    query: &query,
                    generator: &g,
                    tool: &tool,
                },
                PLAN.solver.with_compact(PLAN.compact),
            )
        };
        let before = request(id).unwrap();
        let (after, rebuilt) = measure(id, || request(id).unwrap());
        assert_eq!(rebuilt, report);
        assert_eq!(report.base, query.usage());
        assert_eq!(Some(report.rendering), query.compact_usage());
        assert_eq!(query.bytes().len(), report.accepted);
        assert!(query.bytes() == after.stdin_bytes());
        assert_eq!(before.canonical_bytes(), after.canonical_bytes());
        assert_eq!(before.artifact_digest(), after.artifact_digest());
        let (digest, other) = if id == REVISIT {
            (pipeline::REVISIT_REQUEST, PROTECTED)
        } else {
            (pipeline::PROTECTED_REQUEST, REVISIT)
        };
        assert_eq!(after.artifact_digest(), digest);
        assert!(matches!(
            request(other),
            Err(SolverError::Query(QueryError::NonCanonicalQuery { .. }))
        ));
        println!("query={} request={digest}", query.artifact_digest());
    }
}

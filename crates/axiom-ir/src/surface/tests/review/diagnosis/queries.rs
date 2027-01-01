//! P3 与 P4-A 的逐项目标和整份计划分开核对。
use super::*;
use crate::{
    offline_review_limits::PLAN,
    query::{
        EncodedQuery, QueryError, QueryProfile, QueryResource, QueryStage, encode_query,
        render_trace::{self, Block, Stop},
    },
    solver::{
        SolverError, SolverProfile, SolverRequestInput, check_solver_request, plan_solver_request,
    },
    verification::{PlanError, plan_compact_verification},
};
use pipeline::{review_generator, review_tool};
use rendering::{PROTECTED, REVISIT};

const PROFILE: QueryProfile = QueryProfile::MapFilterV0_5;

fn encode(p: &Compiled, g: &GeneratorIdentity, id: &str) -> Result<EncodedQuery, QueryError> {
    encode_query(
        PROFILE,
        p.document(),
        p.obligations(),
        id,
        g,
        PLAN.solver.query.with_compact(PLAN.compact),
    )
}

// 回归时若编码意外成功，避免把整份正文带进失败报告。
fn refusal(result: Result<EncodedQuery, QueryError>) -> QueryError {
    match result {
        Err(error) => error,
        Ok(_) => panic!("预期 P3 拒绝，实际生成了查询"),
    }
}

#[test]
fn select_rendering_and_equal_length_requests() {
    let case = Case::new("select.rax", SELECT, SELECT_ID);
    let doc = case.program.document();
    let set = case.program.obligations();
    let g = review_generator();
    let tool = review_tool();
    let budget = PLAN.solver.with_compact(PLAN.compact);
    let limit = PLAN.solver.query.max_output_bytes;
    println!(
        "P3 v0.5 · offline_review 生成器={} 输出上限={limit} 字节",
        g.source_digest()
    );
    case.site(SELECT_ID, (19, 5), "forall g in summary {");
    let (result, trace) = render_trace::measure(SELECT_ID, || encode(&case.program, &g, SELECT_ID));
    let error = refusal(result);
    assert_eq!(
        error,
        QueryError::ResourceLimitAtStage {
            resource: QueryResource::OutputBytes,
            stage: QueryStage::Rendering,
            obligation: SELECT_ID.into(),
        }
    );
    rendering::check_partition(&trace, true);
    let Some(Stop::Output {
        block: Block::Definition { number, .. },
        length,
    }) = trace.stop
    else {
        panic!("未复现整条定义的累计输出拒绝");
    };
    println!("逐项预期渲染超限，实际 {error:?}");
    println!(
        "  已接受 {}，余 {}，拒绝 d{number} 整块 {length} 字节。查 compact_render::output，无完整查询、请求或失败行。",
        trace.accepted,
        limit - trace.accepted
    );

    let plan = plan_compact_verification(doc.canonical_bytes(), &g, &tool, PLAN);
    assert_eq!(
        plan.err(),
        Some(PlanError::Query {
            obligation: SELECT_ID.into(),
            source: error
        })
    );
    println!("整份计划在同一保证停止，没有返回计划。以下请求由逐项探查取得，均未发送。");

    let profile = SolverProfile::Cvc5Query0_3ModelV0_1;
    let controls = [
        (
            PROTECTED,
            (25, 46),
            "g.calls - g.normal",
            pipeline::PROTECTED_REQUEST,
        ),
        (
            REVISIT,
            (24, 34),
            "g.normal - g.first",
            pipeline::REVISIT_REQUEST,
        ),
    ];
    let position = |id: &str| set.obligations().iter().position(|o| o.id() == id).unwrap();
    assert!(position(PROTECTED) < position(SELECT_ID) && position(SELECT_ID) < position(REVISIT));
    let [a, b] = controls.map(|(id, pos, expression, digest)| {
        case.site(id, pos, expression);
        let query = encode(&case.program, &g, id).unwrap();
        let request = plan_solver_request(
            profile,
            SolverRequestInput {
                document: doc,
                obligations: set,
                obligation_id: id,
                query_profile: PROFILE,
                query: &query,
                generator: &g,
                tool: &tool,
            },
            budget,
        )
        .unwrap();
        assert_eq!(request.artifact_digest(), digest);
        assert_eq!(request.stdin_bytes().len(), 557_363);
        let order = if position(id) < position(SELECT_ID) {
            "首错前"
        } else {
            "首错后"
        };
        println!(
            "  按 P2 顺序在计划{order} · P4-A 请求={} stdin={} 字节",
            request.artifact_digest(),
            request.stdin_bytes().len()
        );
        request
    });
    assert!(a.stdin_bytes() != b.stdin_bytes());
    assert_eq!(a.canonical_bytes().len(), 3_177);
    assert_eq!(a.canonical_bytes().len(), b.canonical_bytes().len());
    for (id, matched, swapped) in [(PROTECTED, &a, &b), (REVISIT, &b, &a)] {
        let check = |request| {
            check_solver_request(
                request,
                profile,
                SolverRequestInput {
                    document: doc,
                    obligations: set,
                    obligation_id: id,
                    query_profile: PROFILE,
                    query: matched.query(),
                    generator: &g,
                    tool: &tool,
                },
                budget,
            )
        };
        check(matched.canonical_bytes()).unwrap();
        assert!(matches!(
            check(swapped.canonical_bytes()),
            Err(SolverError::NonCanonical {
                artifact: "request",
                ..
            })
        ));
    }
    println!(
        "两个请求各 {} 字节，原配重建成功，双向交换均拒绝。应核对目标与请求原件。",
        a.canonical_bytes().len()
    );
}

#[test]
fn tally_group_and_first_target() {
    const FIRST_RANGE: &str =
        "sha256:1b569ad3a05ff3bb28eb7d330e89d508126625a9478b6152053e3467a556832b";
    const GROUP: &str = "sha256:c4a3959e4243de862b65710ed655c040f58e3a990bde51c748610dcbadc7ff5e";
    let case = Case::new("tally.rax", TALLY, TALLY_ID);
    let doc = case.program.document();
    let g = review_generator();
    println!(
        "P3 v0.5 · offline_review 生成器={}，预期分组不支持。",
        g.source_digest()
    );
    let reject = |id: &str| refusal(encode(&case.program, &g, id));

    case.site(TALLY_ID, (16, 5), "forall e in events {");
    let error = reject(TALLY_ID);
    let QueryError::UnsupportedFeature { anchor, feature } = &error else {
        panic!("保证试编未返回特性拒绝");
    };
    assert_eq!(feature, "group");
    println!("逐项保证实际 {error:?}。沿节点 ID 回查分组键。");
    assert_eq!(
        case.site(GROUP, (27, 29), "bucket"),
        ObligationSubject::Node {
            id: anchor.clone(),
            path: vec![]
        }
    );
    let kind = reject(GROUP);
    assert_eq!(
        kind,
        QueryError::UnsupportedKind(ObligationKind::GroupConservation)
    );
    println!("单独试编该节点的守恒目标返回 {kind:?}，此错误自身未提供节点锚。");

    let plan = plan_compact_verification(doc.canonical_bytes(), &g, &review_tool(), PLAN);
    let Some(PlanError::Query { obligation, source }) = plan.err() else {
        panic!("整份计划未在 P3 停止");
    };
    assert_eq!(obligation, FIRST_RANGE);
    assert_eq!(source, error);
    assert_eq!(reject(&obligation), source);
    println!("整份计划首错为下列范围目标，逐项复跑得到相同的 group 节点锚。");
    case.site(
        &obligation,
        (20, 28),
        "events.count_where(t => t.bucket == e.bucket)",
    );
    println!(
        "查 P3 对整份 IR 的支持范围。未报告资源耗尽，没有请求或失败行，后续目标未在整份计划中执行。"
    );
}

//! 仅复核已有 P3 / P4-A 的边界。输入和进程观察均为本仓合成材料。
use radishaxiom_ir::{
    document::check_canonical_document,
    json::JsonLimits,
    obligations::{ObligationKind, ObligationLimits, ObligationProfile, generate_obligations},
    query::{
        CompactQueryLimits, GeneratorIdentity, QueryError, QueryLimits, QueryProfile, check_query,
        encode_query,
    },
    solver::{
        OuterTermination, ProcessExit, SolverError, SolverLimits, SolverProfile, SolverRequest,
        SolverRequestInput, SolverResponseInput, SolverStatus, SolverToolIdentity,
        decode_model_world, parse_solver_response, plan_solver_request,
    },
};

fn main() {
    let ir_json = JsonLimits {
        max_input_bytes: 100_000,
        max_values: 100_000,
        max_nesting: 128,
    };
    let doc = check_canonical_document(
        include_bytes!("../contracts/map-filter-query-v0.1/inputs/identity.jcs"),
        ir_json,
    )
    .unwrap();
    let set = generate_obligations(
        &doc,
        ObligationProfile::VerificationV0_2,
        ObligationLimits {
            ir_json,
            max_obligations: 100,
            max_definition_bytes: 100_000,
            max_path_bytes: 100_000,
            max_output_bytes: 100_000,
        },
    )
    .unwrap();
    let id = set
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::ContractGuarantee)
        .unwrap()
        .id();
    let generator = GeneratorIdentity::new(&format!("sha256:{}", "a".repeat(64))).unwrap();
    let tool = SolverToolIdentity::new(
        "macos-arm64",
        &format!("sha256:{}", "b".repeat(64)),
        &format!("sha256:{}", "c".repeat(64)),
    )
    .unwrap();
    let query = QueryLimits {
        ir_json,
        max_input_slots: 100,
        max_value_cells: 100_000,
        max_expression_instances: 100_000,
        max_slot_comparisons: 100_000,
        max_smt_nodes: 100_000,
        max_output_bytes: 100_000,
    };
    let compact = CompactQueryLimits {
        max_normalized_nodes: 100_000,
        max_normalized_edges: 100_000,
        max_scratch_cells: 100_000,
        max_work_steps: 100_000,
        max_temporary_bytes: 100_000,
        max_integer_digits: 100,
        max_dag_depth: 1000,
    };
    let limits = SolverLimits {
        query,
        request_bytes: 100_000,
        response_bytes: 10_000,
        symbol_bytes: 100_000,
        layout_bytes: 100_000,
        tokens: 10_000,
        token_bytes: 100_000,
        syntax_nodes: 100_000,
        syntax_depth: 128,
        integer_digits: 100,
        definitions: 100,
        alias_edges: 100,
        layout_items: 1000,
        input_slots: 100,
        value_cells: 100_000,
        decode_steps: 100_000,
        text_bytes: 100_000,
        world_bytes: 100_000,
        candidate_bytes: 100_000,
    };
    let profile = QueryProfile::MapFilterV0_5;
    let build =
        |p| encode_query(p, &doc, &set, id, &generator, query.with_compact(compact)).unwrap();
    let q = build(profile);
    let join = build(QueryProfile::MapFilterJoinV0_1);
    let plan = |p, input, solver| {
        plan_solver_request(
            solver,
            SolverRequestInput {
                document: &doc,
                obligations: &set,
                obligation_id: id,
                query_profile: p,
                query: input,
                generator: &generator,
                tool: &tool,
            },
            limits.with_compact(compact),
        )
    };
    for solver in [
        SolverProfile::Cvc5Query0_2ModelV0_1,
        SolverProfile::Cvc5Query0_3ModelV0_1,
    ] {
        assert_eq!(
            plan(QueryProfile::MapFilterJoinV0_1, &join, solver).err(),
            Some(SolverError::ProfileMismatch)
        );
    }
    let req = plan(profile, &q, SolverProfile::Cvc5Query0_3ModelV0_1).unwrap();
    let stdin = std::str::from_utf8(req.stdin_bytes()).unwrap();
    let before = stdin.find("(check-sat)").unwrap();
    let mut changed = stdin.to_owned();
    changed.insert_str(before, "(declare-fun idx (Int) Int)\n");
    assert_eq!(
        check_query(
            profile,
            changed.as_bytes(),
            &doc,
            &set,
            id,
            &generator,
            query.with_compact(compact)
        )
        .err(),
        Some(QueryError::NonCanonicalQuery { offset: before + 1 })
    );
    println!(
        "request={} join-bytes={} query-mismatch={}",
        req.artifact_digest(),
        join.bytes().len(),
        before + 1
    );
    probe_model(&req);
}

fn observe<'a>(req: &'a SolverRequest, text: &'a str) -> SolverResponseInput<'a> {
    SolverResponseInput {
        request_digest: req.artifact_digest(),
        stdout: text.as_bytes(),
        stderr: b"",
        stdout_complete: true,
        stderr_complete: true,
        exit: ProcessExit::Exited(0),
        outer_termination: OuterTermination::None,
    }
}

fn probe_model(req: &SolverRequest) {
    // identity.jcs 容量 2。手工列出全部 25 项，不从受测 parser 生成期望。
    let mut body = String::new();
    for i in 0..25 {
        let value = match i {
            0 | 1 | 6 | 8 | 10 | 12 | 16 | 17 | 19 | 24 => "Bool false",
            3 | 5 | 21 => "Text @Text_0",
            _ => "Int 0",
        };
        body.push_str(&format!("(define-fun s{i:02} () {value})\n"));
    }
    let frame = format!("sat\n(\n{body})\n");
    let parse = |s: &str| parse_solver_response(req, observe(req, s));
    let decoded = parse(&frame).unwrap();
    let world = decode_model_world(req, decoded.sat_model().unwrap()).unwrap();
    assert_eq!(world.world_bytes(), br#"[{"interface":"in","rows":[],"table_type":"sha256:fa71200ba59c03b802b69f10e12de41295f14606c9413c7c96020bd8fae86f0f"}]"#);
    assert_eq!(world.text_class_bytes(), b"[]");
    println!("complete sat: free=25 bytes={} empty rows", frame.len());
    for (status, reported, extra, marker, reason) in [
        (
            "sat",
            SolverStatus::Sat,
            "idx ((k Int)) Int 0",
            "idx",
            "unknown-definition",
        ),
        (
            "sat",
            SolverStatus::Sat,
            "d0 ((k Int)) Bool true",
            "(k Int)",
            "unexpected-token",
        ),
        (
            "sat",
            SolverStatus::Sat,
            "d0 () Bool (ite true true false)",
            "(ite",
            "unknown-or-wrong-sort-value",
        ),
        (
            "unknown",
            SolverStatus::Unknown,
            "idx ((k Int)) Int 0",
            "idx",
            "unknown-definition",
        ),
    ] {
        let stdout = format!("{status}\n(\n(define-fun {extra})\n{body})\n");
        let offset = stdout.find(marker).unwrap();
        assert_eq!(
            parse(&stdout).err(),
            Some(SolverError::Protocol {
                offset,
                reason,
                reported_status: Some(reported),
            })
        );
        println!("{status} {extra}: {reason} at {offset}");
    }
    // s06 活动、s01=false 时 s02 是 None 的内叶。缺任何一项都不能补值。
    let active = frame.replace("s06 () Bool false", "s06 () Bool true");
    let row = decode_model_world(req, parse(&active).unwrap().sat_model().unwrap()).unwrap();
    assert!(
        std::str::from_utf8(row.world_bytes())
            .unwrap()
            .contains(r#""name":"option","value":{"kind":"none"}"#)
    );
    for (base, missing) in [
        (&frame, "s02"),
        (&frame, "s05"),
        (&frame, "s06"),
        (&active, "s02"),
    ] {
        let stdout = base
            .split_inclusive('\n')
            .filter(|l| !l.contains(missing))
            .collect::<String>();
        assert_eq!(
            parse(&stdout).err(),
            Some(SolverError::Model {
                offset: stdout.len(),
                reason: "missing-free-symbol",
                reported_status: SolverStatus::Sat,
                symbol: missing.to_string(),
            })
        );
    }
    assert!(parse("unknown\n()\n").unwrap().sat_model().is_none());
    let mut truncated = observe(req, &frame);
    truncated.stdout_complete = false;
    assert!(matches!(
        parse_solver_response(req, truncated),
        Err(SolverError::Transport(_))
    ));
    let mut rebound = observe(req, &frame);
    rebound.request_digest = req.query().artifact_digest();
    assert_eq!(
        parse_solver_response(req, rebound).err(),
        Some(SolverError::BindingMismatch)
    );
    println!("missing-free-symbol x4; unknown has no SatModel; truncated and rebound rejected");
}

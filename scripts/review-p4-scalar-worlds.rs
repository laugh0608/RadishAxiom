//! 离线审阅。仅通过 axiom-ir 公开入口导出旧查询，并在请求可用时核对合成标量帧。
use radishaxiom_ir::{
    document::check_canonical_document,
    json::JsonLimits,
    obligations::{ObligationLimits, ObligationProfile, generate_obligations},
    query::{
        CompactQueryLimits, GeneratorIdentity, QueryLimits, QueryProfile, SymbolOrigin,
        encode_query,
    },
    solver::{
        ModelWorldCandidate, OuterTermination, ProcessExit, SolverError, SolverLimits,
        SolverProfile, SolverRequest, SolverRequestInput, SolverResource, SolverResponseInput,
        SolverStage, SolverToolIdentity, decode_model_world, parse_solver_response,
        plan_solver_request,
    },
};
use std::{fmt::Write, fs, path::Path};

fn limits() -> (SolverLimits, CompactQueryLimits) {
    let query = QueryLimits {
        ir_json: JsonLimits {
            max_input_bytes: 16_000_000,
            max_values: 2_000_000,
            max_nesting: 128,
        },
        max_input_slots: 10_000,
        max_value_cells: 50_000_000,
        max_expression_instances: 1_000_000,
        max_slot_comparisons: 10_000_000,
        max_smt_nodes: 50_000_000,
        max_output_bytes: 64_000_000,
    };
    let compact = CompactQueryLimits {
        max_normalized_nodes: 20_000_000,
        max_normalized_edges: 40_000_000,
        max_scratch_cells: 200_000_000,
        max_work_steps: 500_000_000,
        max_temporary_bytes: 500_000_000,
        max_integer_digits: 1000,
        max_dag_depth: 100_000,
    };
    let solver = SolverLimits {
        query,
        request_bytes: 100_000,
        response_bytes: 10_000,
        symbol_bytes: 2_000_000,
        layout_bytes: 2_000_000,
        tokens: 1_000_000,
        token_bytes: 4_194_304,
        syntax_nodes: 2_000_000,
        syntax_depth: 128,
        integer_digits: 1000,
        definitions: 100_000,
        alias_edges: 100_000,
        layout_items: 1_000_000,
        input_slots: 10_000,
        value_cells: 10_000_000,
        decode_steps: 1_000_000,
        text_bytes: 2_000_000,
        world_bytes: 4_000_000,
        candidate_bytes: 5_000_000,
    };
    (solver, compact)
}

fn read_model(req: &SolverRequest, path: &Path) -> Result<ModelWorldCandidate, SolverError> {
    let stdout = fs::read(path).unwrap();
    let obs = parse_solver_response(
        req,
        SolverResponseInput {
            request_digest: req.artifact_digest(),
            stdout: &stdout,
            stderr: b"",
            stdout_complete: true,
            stderr_complete: true,
            exit: ProcessExit::Exited(0),
            outer_termination: OuterTermination::None,
        },
    )?;
    decode_model_world(req, obs.sat_model().unwrap())
}

fn verify(req: &SolverRequest, dir: &Path) {
    let mut digests = std::collections::BTreeSet::new();
    for name in ["sparse", "reverse", "renamed", "empty", "changed"] {
        let model = read_model(req, &dir.join(format!("{name}.stdout"))).unwrap();
        let prefix = match name {
            "empty" => "empty-",
            "changed" => "changed-",
            _ => "",
        };
        assert_eq!(
            model.world_bytes(),
            fs::read(dir.join(format!("{prefix}world.json"))).unwrap()
        );
        assert_eq!(
            model.text_class_bytes(),
            fs::read(dir.join(format!("{prefix}text-classes.json"))).unwrap()
        );
        assert!(digests.insert(model.artifact_digest().to_owned()));
    }
    let mut failures = 0;
    for line in fs::read_to_string(dir.join("negative.tsv"))
        .unwrap()
        .lines()
    {
        let (name, expected) = line.split_once('\t').unwrap();
        let err = read_model(req, &dir.join(format!("{name}.stdout")))
            .err()
            .unwrap();
        let reason = match err {
            SolverError::Protocol { reason, .. }
            | SolverError::Model { reason, .. }
            | SolverError::InvalidInput { reason, .. } => reason,
            SolverError::LiteralClassConflict => "literal-conflict",
            other => panic!("{other:?}"),
        };
        assert_eq!(reason, expected, "{name}");
        failures += 1;
    }
    assert!(failures >= 8);
}

fn main() {
    let mode = std::env::args().nth(1).unwrap();
    assert!(matches!(mode.as_str(), "export" | "verify"));
    let (limits, compact) = limits();
    let generator = GeneratorIdentity::new(&format!("sha256:{}", "a".repeat(64))).unwrap();
    let tool = SolverToolIdentity::new(
        "macos-arm64",
        &format!("sha256:{}", "b".repeat(64)),
        &format!("sha256:{}", "c".repeat(64)),
    )
    .unwrap();
    let mut counts = [0usize; 3];
    for line in fs::read_to_string("docs/records/2026-12-21-p3-capacity.tsv")
        .unwrap()
        .lines()
        .skip(1)
    {
        let fields: Vec<_> = line.split('\t').collect();
        let (name, id) = (fields[0], fields[2]);
        let join = name.starts_with("ax-b02-");
        let profile = if join {
            QueryProfile::MapFilterJoinV0_1
        } else {
            QueryProfile::MapFilterV0_5
        };
        let dir = Path::new("probe").join(name);
        let slot = dir.join(id.strip_prefix("sha256:").unwrap());
        let size = fields[4].parse::<usize>().unwrap();
        if mode == "verify" && (join || size > 1_048_576) {
            continue;
        }
        let doc =
            check_canonical_document(&fs::read(dir.join("ir.jcs")).unwrap(), limits.query.ir_json)
                .unwrap();
        let set = generate_obligations(
            &doc,
            ObligationProfile::VerificationV0_2,
            ObligationLimits {
                ir_json: limits.query.ir_json,
                max_obligations: 100_000,
                max_definition_bytes: 16_000_000,
                max_path_bytes: 8_000_000,
                max_output_bytes: 24_000_000,
            },
        )
        .unwrap();
        let query = encode_query(
            profile,
            &doc,
            &set,
            id,
            &generator,
            limits.query.with_compact(compact),
        )
        .unwrap();
        assert_eq!(query.artifact_digest(), fields[3]);
        assert_eq!(query.bytes().len(), size);
        assert_eq!(query.symbols().len(), fields[7].parse::<usize>().unwrap());
        if mode == "export" {
            fs::create_dir(&slot).unwrap();
            fs::write(slot.join("query.smt2"), query.bytes()).unwrap();
            let mut origins = String::new();
            for s in query.symbols() {
                write!(origins, "{}\t{}\t", s.name(), s.sort()).unwrap();
                match s.origin() {
                    SymbolOrigin::TextLiteral(v) => {
                        assert!(!v.contains(['\t', '\r', '\n']));
                        writeln!(origins, "text-literal\t{v}").unwrap();
                    }
                    SymbolOrigin::Input {
                        interface,
                        slot,
                        component,
                    } => {
                        let leaf = component.map_or("active".to_owned(), |c| c.to_string());
                        writeln!(origins, "input\t{interface}\t{slot}\t{leaf}").unwrap();
                    }
                }
            }
            fs::write(slot.join("origins.tsv"), origins).unwrap();
            if !join && size <= 1_048_576 {
                continue;
            }
        }
        let planned = plan_solver_request(
            SolverProfile::Cvc5Query0_3ModelV0_1,
            SolverRequestInput {
                document: &doc,
                obligations: &set,
                obligation_id: id,
                query_profile: profile,
                query: &query,
                generator: &generator,
                tool: &tool,
            },
            limits.with_compact(compact),
        );
        if join {
            assert_eq!(planned.err(), Some(SolverError::ProfileMismatch));
            counts[0] += 1;
        } else if size > 1_048_576 {
            assert_eq!(
                planned.err(),
                Some(SolverError::ResourceLimit {
                    stage: SolverStage::Request,
                    resource: SolverResource::StdinBytes,
                })
            );
            counts[1] += 1;
        } else {
            let req = planned.unwrap();
            assert_eq!(
                req.stdin_bytes(),
                fs::read(slot.join("query.smt2")).unwrap()
            );
            fs::write(slot.join("symbols.jcs"), req.symbol_bytes()).unwrap();
            fs::write(slot.join("layout.jcs"), req.layout_bytes()).unwrap();
            verify(&req, &dir);
            counts[2] += 1;
        }
    }
    assert_eq!(
        counts,
        if mode == "export" {
            [12, 3, 0]
        } else {
            [0, 0, 12]
        }
    );
}

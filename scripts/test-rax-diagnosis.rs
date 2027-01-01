// 仅在临时副本编入 surface::tests::review。按实测输出，预期和评分留在出题侧。
use super::*;
use crate::{
    obligations::ObligationSubject,
    offline_review_limits::PLAN,
    query::{QueryProfile, encode_query, render_trace},
    replay::{RowDiagnosis, tests::metering},
    solver::{SolverProfile, SolverRequestInput, check_solver_request, plan_solver_request},
    verification::plan_compact_verification,
};
use std::{fs::File, io::Read};

fn read(name: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    File::open(name)
        .unwrap()
        .take(65_537)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= 65_536);
    bytes
}

fn program(file: &str) -> (String, Compiled) {
    let source = String::from_utf8(read(file)).unwrap();
    let p = compile(&source).unwrap();
    println!(
        "{file} source={} IR={} P2={}",
        p.source_digest(),
        p.document().document_id(),
        p.obligations().artifact_digest()
    );
    (source, p)
}

fn world(p: &Compiled, file: &str) -> Vec<u8> {
    let input = read(file);
    let world = p.input_world(&input).unwrap();
    println!(
        "{file} input={} world={}",
        raw_digest(&input),
        raw_digest(&world)
    );
    world
}

fn site(p: &Compiled, src: &str, t: &Obligation) {
    let pos = p.locate(src, p.document().document_id(), t.id()).unwrap();
    println!(
        "{} {} {}:{} {}",
        t.kind().as_str(),
        t.id(),
        pos.line,
        pos.column,
        src[pos.bytes].lines().next().unwrap()
    );
}

fn queries(file: &str, trace: bool) {
    let (src, p) = program(file);
    let doc = p.document();
    let set = p.obligations();
    let g = pipeline::review_generator();
    let tool = pipeline::review_tool();
    let profile = QueryProfile::MapFilterV0_5;
    let solver = SolverProfile::Cvc5Query0_3ModelV0_1;
    let budget = PLAN.solver.with_compact(PLAN.compact);
    println!(
        "{} generator={} max_output_bytes={}",
        profile.as_str(),
        g.source_digest(),
        PLAN.solver.query.max_output_bytes
    );
    let plan = plan_compact_verification(doc.canonical_bytes(), &g, &tool, PLAN);
    println!("plan error={:?}", plan.err());
    let mut requests = Vec::new();
    for t in set.obligations() {
        use ObligationKind::*;
        let subject = t.subject(JSON).unwrap();
        if !matches!(t.kind(), ContractGuarantee | GroupConservation)
            && !(t.kind() == NumericRange && matches!(subject, ObligationSubject::Contract { .. }))
        {
            continue;
        }
        let id = t.id();
        site(&p, &src, t);
        println!("  subject={subject:?}");
        let encode = || {
            encode_query(
                profile,
                doc,
                set,
                id,
                &g,
                PLAN.solver.query.with_compact(PLAN.compact),
            )
        };
        let query = if trace {
            let (result, r) = render_trace::measure(id, encode);
            println!("  accepted={} stop={:?}", r.accepted, r.stop);
            result
        } else {
            encode()
        };
        match query {
            Err(e) => println!("  P3 error={e:?}"),
            Ok(q) => {
                let input = SolverRequestInput {
                    document: doc,
                    obligations: set,
                    obligation_id: id,
                    query_profile: profile,
                    query: &q,
                    generator: &g,
                    tool: &tool,
                };
                let r = plan_solver_request(solver, input, budget).unwrap();
                println!(
                    "  P4-A query={} stdin={} request={} bytes={}",
                    q.artifact_digest(),
                    r.stdin_bytes().len(),
                    r.artifact_digest(),
                    r.canonical_bytes().len()
                );
                requests.push((id, r));
            }
        }
    }
    for (id, r) in &requests {
        for (_, candidate) in &requests {
            let input = SolverRequestInput {
                document: doc,
                obligations: set,
                obligation_id: id,
                query_profile: profile,
                query: r.query(),
                generator: &g,
                tool: &tool,
            };
            let check = check_solver_request(candidate.canonical_bytes(), solver, input, budget);
            println!(
                "check target={id} request={} error={:?}",
                candidate.artifact_digest(),
                check.err()
            );
        }
    }
}

pub(crate) fn run() {
    let g = generator();
    println!(
        "01 · P4-B generator={} value_cells={}",
        g.source_digest(),
        LIMITS.value_cells
    );
    for file in ["p.rax", "q.rax", "r.rax"] {
        let (src, p) = program(file);
        site(&p, &src, p.guarantee().unwrap());
        for data in ["a.json", "b.json"] {
            let (trial, _) = p.preview(&world(&p, data), &g, LIMITS).unwrap();
            let obs = &trial.observation;
            let detail = match trial.diagnosis {
                RowDiagnosis::NotApplicable => "NotApplicable",
                RowDiagnosis::Unavailable => "Unavailable",
                RowDiagnosis::Explained(_) => "Explained",
            };
            println!(
                "  {:?} reason={:?} detail={detail} observation={} cells={}",
                obs.outcome(),
                trial.reason,
                obs.artifact_digest(),
                obs.usage().value_cells
            );
        }
    }
    println!("\n02");
    queries("t.rax", false);
    println!("\n03");
    queries("p.rax", true);
    println!(
        "\n04 · P4-B generator={} value_cells={}",
        g.source_digest(),
        LIMITS.value_cells
    );
    let (src, p) = program("t.rax");
    let t = p.guarantee().unwrap();
    site(&p, &src, t);
    for data in ["w.json", "x.json", "y.json", "z.json"] {
        let world = world(&p, data);
        let request = Request {
            program: &p,
            source: &src,
            target: t.id(),
            world: &world,
            generator: &g,
            port: "summary",
            limits: LIMITS,
        };
        let (result, m) = metering::measure(|| request.run());
        println!(
            "  target_end={:?} denied={:?} sum_calls={} interrupted_sum={:?}",
            m.target, m.denied, m.sum.calls, m.interrupted_sum
        );
        match result {
            Ok(table) => println!(
                "  {:?} observation={} delivery_cells={}",
                table.observation().outcome(),
                table.observation().artifact_digest(),
                table.usage().value_cells
            ),
            Err(e) => println!("  error={e:?}"),
        }
    }
}

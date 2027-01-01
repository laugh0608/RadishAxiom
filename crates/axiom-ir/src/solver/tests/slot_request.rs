//! 只验请求及其来源。使用合成工具身份，不调用 solver。
use super::*;
use crate::{
    json::{self, Value},
    obligations::raw_digest,
    offline_review_limits::PLAN,
    query::{CompactQueryResource, QueryStage, SymbolOrigin},
};
use SolverResource as R;

const SLOT: SlotSolverProfile = SlotSolverProfile::Cvc5Query0_4ModelV0_1;
const QUERY: QueryProfile = QueryProfile::MapFilterV0_6;
const SOLVER_ID: &str = "axiom-p4-cvc5-1.3.4-query0.4-model-v0.1";

fn budgets() -> SolverBudgets {
    PLAN.solver.with_compact(PLAN.compact)
}
fn parse(bytes: &[u8]) -> Value {
    json::parse(bytes, PLAN.solver.query.ir_json).unwrap()
}
fn field<'a>(v: &'a Value, name: &str) -> &'a Value {
    let Value::Object(m) = v else {
        panic!("expected object")
    };
    &m.iter().find(|(k, _, _)| k == name).unwrap().1
}
fn keys(v: &Value) -> Vec<&str> {
    let Value::Object(m) = v else {
        panic!("expected object")
    };
    m.iter().map(|(k, _, _)| k.as_str()).collect()
}
fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    let Value::String(s) = field(v, key) else {
        panic!("expected string")
    };
    s
}
fn array<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    let Value::Array(a) = field(v, key) else {
        panic!("expected array")
    };
    a
}
fn first_difference(a: &[u8], b: &[u8]) -> SolverError {
    SolverError::NonCanonical {
        artifact: "request",
        offset: a
            .iter()
            .zip(b)
            .position(|(x, y)| x != y)
            .expect("must differ"),
    }
}
fn exhausted(resource: R) -> SolverError {
    SolverError::ResourceLimit {
        stage: SolverStage::Request,
        resource,
    }
}

pub(super) struct Case {
    doc: CanonicalDocument,
    set: ObligationSet,
    query: EncodedQuery,
    tool: SolverToolIdentity,
}
impl Case {
    pub(super) fn new(name: &str) -> Self {
        let path = format!("contracts/map-filter-query/v0.1/inputs/{name}.jcs");
        let (doc, set, old) = setup(&path, PLAN.solver);
        let query = encode_query(
            QUERY,
            &doc,
            &set,
            old.binding().obligation(),
            &generator(),
            budgets().query(),
        )
        .unwrap();
        Self {
            doc,
            set,
            query,
            tool: tool(),
        }
    }
    fn input(&self) -> SolverRequestInput<'_> {
        SolverRequestInput {
            document: &self.doc,
            obligations: &self.set,
            obligation_id: self.query.binding().obligation(),
            query_profile: QUERY,
            query: &self.query,
            generator: self.query.binding().generator(),
            tool: &self.tool,
        }
    }
    pub(super) fn plan(&self, limits: SolverBudgets) -> Result<SlotSolverRequest> {
        plan_slot_solver_request(SLOT, self.input(), limits)
    }
}

#[test]
fn profiles_and_identical_stdin_do_not_authorize_cross_version_requests() {
    assert_eq!(SlotSolverProfile::from_id(SOLVER_ID).unwrap(), SLOT);
    assert_eq!(SLOT.as_str(), SOLVER_ID);
    assert_eq!(
        SolverProfile::from_id(SOLVER_ID),
        Err(SolverError::UnsupportedProfile)
    );
    for id in [
        PROFILE,
        COMPACT_PROFILE,
        "axiom-p4-cvc5-1.3.4-query0.4-model-v0.2",
        "",
    ] {
        assert_eq!(
            SlotSolverProfile::from_id(id),
            Err(SolverError::UnsupportedProfile)
        );
    }
    let case = Case::new("identity");
    let req = case.plan(budgets()).unwrap();
    for profile in [
        QueryProfile::MapFilterV0_1,
        QueryProfile::MapFilterV0_2,
        QueryProfile::MapFilterV0_3,
        QueryProfile::MapFilterV0_4,
        QueryProfile::MapFilterV0_5,
        QueryProfile::MapFilterJoinV0_1,
    ] {
        let (solver, limits) = if profile.is_compact() {
            (SolverProfile::Cvc5Query0_3ModelV0_1, budgets())
        } else {
            (SolverProfile::Cvc5Query0_2ModelV0_1, PLAN.solver.into())
        };
        let old = encode_query(
            profile,
            &case.doc,
            &case.set,
            case.input().obligation_id,
            &generator(),
            limits.query(),
        )
        .unwrap();
        let input = |query, query_profile| SolverRequestInput {
            query,
            query_profile,
            ..case.input()
        };
        for rejected in [
            input(&old, profile),
            input(&old, QUERY),
            input(&case.query, profile),
        ] {
            assert_eq!(
                plan_slot_solver_request(SLOT, rejected, budgets()).err(),
                Some(SolverError::ProfileMismatch)
            );
        }
        for label in [profile, QUERY] {
            assert_eq!(
                plan_solver_request(solver, input(&case.query, label), limits).err(),
                Some(SolverError::ProfileMismatch)
            );
        }
        let planned = plan_solver_request(solver, input(&old, profile), limits);
        if profile == QueryProfile::MapFilterJoinV0_1 {
            assert_eq!(planned.err(), Some(SolverError::ProfileMismatch));
            continue;
        }
        let prior = planned.unwrap();
        if profile == QueryProfile::MapFilterV0_5 {
            assert_eq!(req.stdin_bytes(), prior.stdin_bytes());
            assert_eq!(req.symbol_bytes(), prior.symbol_bytes());
            assert_eq!(req.layout_bytes(), prior.layout_bytes());
        }
        let first = first_difference(req.canonical_bytes(), prior.canonical_bytes());
        assert_eq!(
            check_slot_solver_request(prior.canonical_bytes(), SLOT, case.input(), budgets()).err(),
            Some(first.clone())
        );
        assert_eq!(
            check_solver_request(req.canonical_bytes(), solver, input(&old, profile), limits).err(),
            Some(first)
        );
    }
}

#[test]
fn strict_request_rebuild_binds_rules_identity_and_each_artifact() {
    let case = Case::new("int-add");
    let req = case.plan(budgets()).unwrap();
    let bytes = req.canonical_bytes();
    let check = |raw: &[u8]| check_slot_solver_request(raw, SLOT, case.input(), budgets());
    let rebuilt = check(bytes).unwrap();
    assert_eq!(rebuilt.canonical_bytes(), bytes);
    assert_eq!(rebuilt.usage(), req.usage());
    assert_eq!(rebuilt.artifact_digest(), raw_digest(bytes));
    assert_eq!(rebuilt.profile(), SLOT);
    assert_eq!(rebuilt.query(), &case.query);
    assert_eq!(rebuilt.tool(), &case.tool);
    assert_eq!(rebuilt.argument_tokens(), ARGUMENT_TOKENS);
    assert_eq!(rebuilt.process_limits(), PROCESS_LIMITS);
    let v = parse(bytes);
    assert_eq!(
        keys(&v),
        [
            "adapter",
            "binding",
            "format",
            "layout",
            "limits",
            "profile",
            "protocol_rules",
            "query",
            "symbols",
            "tool",
            "version"
        ]
    );
    assert_eq!(text(&v, "format"), "axiom-p4-solver-request");
    assert_eq!(text(&v, "version"), "0.3");
    assert_eq!(text(&v, "profile"), SOLVER_ID);
    assert_eq!(
        text(&v, "protocol_rules"),
        "sha256:a18295d3e2b09dd3e65ab3ae64170fcca1dd1ad8bb9644643f349a4d2050dad8"
    );
    assert_eq!(
        text(&v, "protocol_rules"),
        raw_digest(include_bytes!(
            "../../../../../docs/query/p4-request-response-model-v0.3.md"
        ))
    );
    assert_eq!(text(&v, "symbols"), raw_digest(req.symbol_bytes()));
    assert_eq!(text(&v, "layout"), raw_digest(req.layout_bytes()));
    let q = field(&v, "query");
    assert_eq!(
        keys(q),
        [
            "artifact_type",
            "byte_length",
            "dialect",
            "encoding_profile",
            "query_rules",
            "raw_digest"
        ]
    );
    assert_eq!(
        text(q, "query_rules"),
        raw_digest(include_bytes!(
            "../../../../../docs/query/map-filter-query-v0.6.md"
        ))
    );
    assert_eq!(text(q, "encoding_profile"), QUERY.as_str());
    assert_eq!(text(q, "artifact_type"), "axiom-smtlib2-qf-uflia-query0.4");
    assert_eq!(text(q, "dialect"), "SMT-LIB-2.6/QF_UFLIA");
    assert_eq!(text(q, "raw_digest"), raw_digest(req.stdin_bytes()));
    assert_eq!(text(q, "byte_length"), req.stdin_bytes().len().to_string());
    let b = field(&v, "binding");
    assert_eq!(
        text(b, "ir_artifact"),
        raw_digest(case.doc.canonical_bytes())
    );
    assert_eq!(text(b, "ir_document_digest"), case.doc.document_id());
    assert_eq!(
        text(b, "obligation_set_artifact"),
        raw_digest(case.set.canonical_bytes())
    );
    assert_eq!(text(b, "obligation"), case.input().obligation_id);
    assert_eq!(text(b, "generator_source"), generator().source_digest());
    assert_eq!(
        text(b, "semantics_digest"),
        format!("sha256:{}", case.doc.version().semantics_sha256())
    );
    let limits = field(&v, "limits");
    assert_eq!(
        keys(field(field(limits, "component"), "query")),
        ["base", "compact"]
    );
    assert_eq!(
        text(field(limits, "process_outer"), "stdin_bytes"),
        "1048576"
    );
    // 保持合法 JSON 和摘要语法，每次只改一个标量。
    let original = std::str::from_utf8(bytes).unwrap();
    for key in [
        "protocol_rules",
        "query_rules",
        "obligation",
        "generator_source",
        "semantics_digest",
        "payload_digest",
        "acceptance_record_digest",
        "ir_artifact",
        "ir_document_digest",
        "obligation_set_artifact",
        "symbols",
        "layout",
        "raw_digest",
        "base_execution_profile_digest",
    ] {
        let marker = format!("\"{key}\":\"sha256:");
        let offset = original.find(&marker).unwrap() + marker.len();
        let mut changed = bytes.to_vec();
        changed[offset] = if bytes[offset] == b'0' { b'1' } else { b'0' };
        assert_eq!(
            check(&changed).err(),
            Some(SolverError::NonCanonical {
                artifact: "request",
                offset
            }),
            "{key}"
        );
    }
    for (from, to) in [
        (SOLVER_ID, COMPACT_PROFILE),
        (QUERY.as_str(), QueryProfile::MapFilterV0_5.as_str()),
        (
            text(q, "artifact_type"),
            crate::query::QUERY_COMPACT_ARTIFACT,
        ),
        ("\"version\":\"0.3\"", "\"version\":\"0.2\""),
        ("planned-not-calibrated", "calibrated"),
    ] {
        let changed = original.replacen(from, to, 1);
        assert_eq!(
            check(changed.as_bytes()).err(),
            Some(first_difference(bytes, changed.as_bytes()))
        );
    }
}

#[test]
fn a_foreign_obligation_set_and_changed_source_bytes_are_not_accepted() {
    let case = Case::new("identity");
    let other = Case::new("int-add");
    let mixed = SolverRequestInput {
        obligations: &other.set,
        ..case.input()
    };
    assert_eq!(
        plan_slot_solver_request(SLOT, mixed, budgets()).err(),
        Some(SolverError::Query(QueryError::BindingMismatch))
    );
    // 保留同一份请求、同一查询摘要和同长 JSON，只改来源或容量。
    let req = case.plan(budgets()).unwrap();
    let symbols = req.symbol_bytes();
    let layout = req.layout_bytes();
    for (artifact, bytes, marker) in [
        ("symbols", symbols, r#""slot":""#),
        ("layout", layout, r#""capacity":""#),
    ] {
        let mut changed = bytes.to_vec();
        let i = std::str::from_utf8(bytes).unwrap().find(marker).unwrap() + marker.len();
        changed[i] = if bytes[i] == b'1' { b'2' } else { b'1' };
        let result = match artifact {
            "symbols" => req.check_symbols_and_layout(&changed, layout),
            _ => req.check_symbols_and_layout(symbols, &changed),
        };
        assert_eq!(
            result,
            Err(SolverError::NonCanonical {
                artifact,
                offset: i
            })
        );
    }
}

#[test]
fn legal_rebinding_changes_request_and_stale_generator_fails_before_layout() {
    let case = Case::new("identity");
    let original = case.plan(budgets()).unwrap();
    let bytes = original.canonical_bytes();
    let changed_tool = SolverToolIdentity::new(
        "linux-arm64",
        case.tool.payload_digest(),
        case.tool.acceptance_record_digest(),
    )
    .unwrap();
    let other = GeneratorIdentity::new(&raw_digest(b"other generator")).unwrap();
    let query = encode_query(
        QUERY,
        &case.doc,
        &case.set,
        case.input().obligation_id,
        &other,
        budgets().query(),
    )
    .unwrap();
    let mut tight = budgets();
    tight.base.layout_items = 0;
    assert_eq!(
        plan_slot_solver_request(
            SLOT,
            SolverRequestInput {
                generator: &other,
                ..case.input()
            },
            tight
        )
        .err(),
        Some(SolverError::BindingMismatch)
    );
    let mut base = budgets();
    base.base.query.max_input_slots -= 1;
    let mut compact = budgets();
    compact.compact.as_mut().unwrap().max_work_steps -= 1;
    let mut component = budgets();
    component.base.tokens -= 1;
    for (query, tool, limits) in [
        (&query, &case.tool, budgets()),
        (&case.query, &changed_tool, budgets()),
        (&case.query, &case.tool, base),
        (&case.query, &case.tool, compact),
        (&case.query, &case.tool, component),
    ] {
        let input = || SolverRequestInput {
            query,
            tool,
            generator: query.binding().generator(),
            ..case.input()
        };
        let changed = plan_slot_solver_request(SLOT, input(), limits).unwrap();
        assert_ne!(changed.artifact_digest(), original.artifact_digest());
        assert_eq!(changed.stdin_bytes(), original.stdin_bytes());
        assert_eq!(
            check_slot_solver_request(bytes, SLOT, input(), limits).err(),
            Some(first_difference(bytes, changed.canonical_bytes()))
        );
    }
}

fn limit(limits: &mut SolverLimits, r: R) -> &mut usize {
    match r {
        R::LayoutItems => &mut limits.layout_items,
        R::InputSlots => &mut limits.input_slots,
        R::ValueCells => &mut limits.value_cells,
        R::IntegerDigits => &mut limits.integer_digits,
        R::LayoutBytes => &mut limits.layout_bytes,
        R::SymbolBytes => &mut limits.symbol_bytes,
        R::RequestBytes => &mut limits.request_bytes,
        _ => unreachable!(),
    }
}

#[test]
fn request_and_rebuilt_query_budgets_are_inclusive_and_report_the_first_failure() {
    let case = Case::new("identity");
    let req = case.plan(budgets()).unwrap();
    let mut exact = budgets();
    assert_eq!(req.usage().get(R::StdinBytes), req.stdin_bytes().len());
    assert_eq!(req.usage().get(R::LayoutBytes), req.layout_bytes().len());
    assert_eq!(req.usage().get(R::SymbolBytes), req.symbol_bytes().len());
    assert_eq!(
        req.usage().get(R::RequestBytes),
        req.canonical_bytes().len()
    );
    let resources = [
        R::LayoutItems,
        R::InputSlots,
        R::ValueCells,
        R::IntegerDigits,
        R::LayoutBytes,
        R::SymbolBytes,
    ];
    for r in resources {
        *limit(&mut exact.base, r) = req.usage().get(r);
    }
    exact.base.query.max_output_bytes = req.stdin_bytes().len();
    exact.compact.as_mut().unwrap().max_work_steps = case.query.compact_usage().unwrap().work_steps;
    // 请求正文含自身上限的十进制位数。以真实正文长度收敛，再逐项降额。
    for _ in 0..3 {
        exact.base.request_bytes = case.plan(exact).unwrap().canonical_bytes().len();
    }
    let rebuilt = case.plan(exact).unwrap();
    let bytes = rebuilt.canonical_bytes();
    assert_eq!(bytes.len(), exact.base.request_bytes);
    let checked = check_slot_solver_request(bytes, SLOT, case.input(), exact).unwrap();
    assert_eq!(checked.usage(), rebuilt.usage());
    assert_eq!(checked.query(), &case.query);
    for r in resources.into_iter().chain([R::RequestBytes]) {
        let used = rebuilt.usage().get(r);
        assert!(used > 0);
        for n in [used - 1, 0] {
            let mut tighter = exact;
            *limit(&mut tighter.base, r) = n;
            assert_eq!(case.plan(tighter).err(), Some(exhausted(r)), "{n}");
        }
    }
    let mut bad = exact;
    bad.base.request_bytes -= 1;
    let wrong = || SolverRequestInput {
        query_profile: QueryProfile::MapFilterV0_5,
        ..case.input()
    };
    assert_eq!(
        check_slot_solver_request(bytes, SLOT, wrong(), bad).err(),
        Some(exhausted(R::RequestBytes))
    );
    assert_eq!(
        plan_slot_solver_request(SLOT, wrong(), bad).err(),
        Some(SolverError::ProfileMismatch)
    );
    bad.base.layout_items = 0;
    bad.compact.as_mut().unwrap().max_work_steps -= 1;
    let obligation = case.input().obligation_id;
    assert_eq!(
        case.plan(bad).err(),
        Some(SolverError::Query(QueryError::CompactResourceLimit {
            resource: CompactQueryResource::WorkSteps,
            stage: QueryStage::Rendering,
            obligation: obligation.into(),
        }))
    );
    bad.compact = None;
    assert_eq!(
        case.plan(bad).err(),
        Some(SolverError::Query(QueryError::BudgetProfileMismatch))
    );
    bad.base.query.max_output_bytes -= 1;
    assert_eq!(
        case.plan(bad).err(),
        Some(SolverError::Query(QueryError::ResourceLimitAtStage {
            resource: crate::query::QueryResource::OutputBytes,
            stage: QueryStage::Rendering,
            obligation: obligation.into(),
        }))
    );
}

#[test]
fn oversized_stdin_is_refused_after_pairing_and_before_strict_rebuild() {
    let mut meter = Budget::new(PLAN.solver, SolverStage::Request);
    meter.charge(R::StdinBytes, 1_048_576).unwrap();
    assert_eq!(
        meter.charge(R::StdinBytes, 1).unwrap_err(),
        exhausted(R::StdinBytes)
    );
    // 隔离负例。只用测试用 P3 大预算一次性构造原容量非键查找，不改 PLAN。
    let source = include_str!("../../../examples/rax/review/select.rax")
        .replace(
            "calls: public Count",
            "probe: public Text, calls: public Count",
        )
        .replace("lookup(g.bucket)", "lookup(g.probe)");
    let p = crate::surface::compile(&source).unwrap();
    let (d, s) = (p.document(), p.obligations());
    let id = s
        .obligations()
        .iter()
        .find(|o| o.kind() == ObligationKind::ContractGuarantee)
        .unwrap()
        .id();
    let g = generator();
    let t = tool();
    let query = encode_query(
        QUERY,
        d,
        s,
        id,
        &g,
        limits().query.with_compact(compact::compact_limits()),
    )
    .unwrap();
    assert!(query.bytes().len() > 1_048_576);
    let input = |query_profile| SolverRequestInput {
        document: d,
        obligations: s,
        obligation_id: id,
        query_profile,
        query: &query,
        generator: &g,
        tool: &t,
    };
    assert_eq!(
        plan_slot_solver_request(SLOT, input(QueryProfile::MapFilterV0_5), budgets()).err(),
        Some(SolverError::ProfileMismatch)
    );
    assert_eq!(
        plan_slot_solver_request(SLOT, input(QUERY), budgets()).err(),
        Some(exhausted(R::StdinBytes))
    );
}

#[test]
fn option_tags_and_none_payloads_survive_even_with_no_active_slots() {
    for (name, capacity) in [("identity", 2), ("zero-capacity", 0)] {
        let case = Case::new(name);
        let req = case.plan(budgets()).unwrap();
        let layout = parse(req.layout_bytes());
        let symbols = parse(req.symbol_bytes());
        assert_eq!(text(&layout, "format"), "axiom-p4-input-layout");
        assert_eq!(text(&symbols, "format"), "axiom-p4-query-symbols");
        for item in [&layout, &symbols] {
            assert_eq!(text(item, "version"), "0.1");
            assert_eq!(text(item, "query_raw_digest"), case.query.artifact_digest());
        }
        let [input] = array(&layout, "inputs") else {
            panic!("one interface")
        };
        assert_eq!(text(input, "interface"), "in");
        assert_eq!(text(input, "capacity"), capacity.to_string());
        let components = array(input, "components");
        assert_eq!(components.len(), 11);
        for (index, path, role, sort) in [
            (5, "nested.optional", "option-tag", "Bool"),
            (6, "nested.optional", "value", "Bool"),
            (7, "option", "option-tag", "Bool"),
            (8, "option", "value", "Int"),
        ] {
            let c = &components[index];
            assert_eq!(text(c, "index"), index.to_string());
            assert_eq!(text(c, "role"), role);
            assert_eq!(text(c, "sort"), sort);
            let labels = array(c, "path")
                .iter()
                .map(|v| {
                    let Value::String(s) = v else {
                        panic!("field name")
                    };
                    s.as_str()
                })
                .collect::<Vec<_>>();
            assert_eq!(labels.join("."), path);
        }
        let free = array(&symbols, "symbols");
        assert_eq!(free.len(), case.query.symbols().len());
        let mut seen = std::collections::BTreeSet::new();
        for sym in case.query.symbols() {
            let SymbolOrigin::Input {
                interface,
                slot,
                component,
            } = sym.origin()
            else {
                continue;
            };
            let entry = free.iter().find(|s| text(s, "name") == sym.name()).unwrap();
            let origin = field(entry, "origin");
            assert_eq!(text(origin, "kind"), "input");
            assert_eq!(text(origin, "interface"), "in");
            assert_eq!(interface.as_ref(), "in");
            assert!(*slot < capacity && seen.insert((*slot, *component)));
            assert_eq!(text(origin, "slot"), slot.to_string());
            assert_eq!(
                text(origin, "component"),
                component.map_or("active".to_owned(), |n| n.to_string())
            );
            let sort = component.map_or("Bool", |i| text(&components[i], "sort"));
            assert_eq!(sym.sort(), sort);
            assert_eq!(text(entry, "sort"), sort);
        }
        assert_eq!(seen.len(), capacity * 12);
    }
}

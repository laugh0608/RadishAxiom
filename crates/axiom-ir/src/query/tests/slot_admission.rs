//! 准入负例先构建有效 P1 和完整 P2。无效树、内部错误另测。
use super::*;
use crate::{
    normalization::content_id,
    offline_review_limits::PLAN,
    query::{compact_budget::Meter, planning::Plan, same_slot::admit},
    replay::tests::{array_mut, encoded, member_mut as field},
    surface,
    version::{ContentKind, IrVersion},
};

const PROFILE: QueryProfile = QueryProfile::MapFilterV0_6;

fn small() -> String {
    include_str!("../../../examples/rax/review/select.rax").replace("capacity(100)", "capacity(3)")
}

fn verify(d: &CanonicalDocument, eligible: bool) {
    let obligations = set(d);
    let root = json::parse(d.canonical_bytes(), json_limits()).unwrap();
    let mut count = 0;
    for target in obligations.obligations() {
        if !matches!(
            target.kind(),
            ObligationKind::NumericRange | ObligationKind::ContractGuarantee
        ) {
            continue;
        }
        let definition = json::parse(target.canonical_definition(), json_limits()).unwrap();
        let subject = get(&definition, "subject");
        let id = target.id();
        let mut budget = Budget {
            limits: PLAN.solver.query,
            usage: QueryUsage::default(),
            obligation: id.into(),
        };
        let plan = Plan::new(d, &root, PROFILE, &mut budget).unwrap();
        let mut meter = Meter::new(PLAN.compact, id.into());
        meter.stage = QueryStage::Construction;
        let chosen = admit(&root, &plan, target.kind(), subject, &mut meter)
            .unwrap()
            .is_some();
        let contract = target.kind() == ObligationKind::ContractGuarantee
            || text(subject, "kind") == "contract-path";
        assert_eq!(chosen, contract && eligible);
        count += usize::from(contract);
        // 用准入本身的最后一步截断，匹配与不匹配均不能在超限时继续。
        let mut short = Meter::new(PLAN.compact, id.into());
        short.stage = QueryStage::Construction;
        short.limits.max_work_steps = meter.usage.work_steps - 1;
        assert_eq!(
            admit(&root, &plan, target.kind(), subject, &mut short).err(),
            Some(short.error(CompactQueryResource::WorkSteps))
        );
        let encode = |profile| {
            encode_query(
                profile,
                d,
                &obligations,
                id,
                &identity(),
                PLAN.solver.query.with_compact(PLAN.compact),
            )
            .unwrap()
        };
        let q = encode(PROFILE);
        let old = encode(QueryProfile::MapFilterV0_5);
        assert_eq!(q.bytes() != old.bytes(), chosen);
        assert!(q.symbols() == old.symbols());
        assert_eq!(q.usage().slot_comparisons, old.usage().slot_comparisons);
        if !chosen {
            assert!(
                q.compact_usage().unwrap().work_steps > old.compact_usage().unwrap().work_steps
            );
        }
    }
    assert_eq!(count, 3);
}

#[test]
fn structural_choice_uses_actual_key_offset_and_both_arms() {
    let source = small();
    // 键在两种布局里都移到最后一列。保留原谓词和两项算式。
    let renamed = source
        .replace("bucket", "zone")
        .replace("summary", "log")
        .replace("review", "result");
    verify(surface::compile(&renamed).unwrap().document(), true);
    for other in [
        source
            .replace("Review key(bucket)", "Review key(code)")
            .replace("bucket: public Text, revisit", "code: public Text, revisit")
            .replace("g.bucket,", "code: g.bucket,"),
        source.replace("none => false", "none => true"),
        source.replace(
            "review.must_miss(g.bucket)",
            "match review.lookup(g.bucket) { none => true, some(r) => true }",
        ),
        source.replace(
            "g.normal - g.first\n                    and",
            "r.revisit - g.first\n                    and",
        ),
        source.replace("bucket: public Text", "bucket: public Count"),
        source
            .replace(
                "calls: public Count",
                "probe: public Text, calls: public Count",
            )
            .replace("must_miss(g.bucket)", "must_miss(g.probe)"),
    ] {
        verify(surface::compile(&other).unwrap().document(), false);
    }
    let changed = source
        .replace(
            "calls: public Count",
            "probe: public Text, calls: public Count",
        )
        .replace("g.bucket,", "bucket: g.probe,");
    assert!(surface::compile(&changed).is_err());
}

// 这几例超出 .rax 子集。重算受影响的内容身份，再经 P1 规范化和严格读取。
fn fixture(source: &str) -> Value {
    json::parse(
        surface::compile(source)
            .unwrap()
            .document()
            .canonical_bytes(),
        json_limits(),
    )
    .unwrap()
}

fn rebind(entry: &mut Value, kind: ContentKind) -> String {
    let id = content_id(
        &IrVersion::V0_2.domain(kind),
        &encoded(get(entry, "definition")),
    );
    *field(entry, "id") = s(&id);
    id
}

fn contract<'a>(ir: &'a mut Value, role: &str) -> &'a mut Value {
    let c = array_mut(field(ir, "contracts"))
        .iter_mut()
        .find(|c| text(get(c, "definition"), "role") == role)
        .unwrap();
    field(field(c, "definition"), "expression")
}

fn node<'a>(ir: &'a mut Value, kind: &str) -> &'a mut Value {
    array_mut(field(ir, "nodes"))
        .iter_mut()
        .find(|n| text(get(n, "definition"), "kind") == kind)
        .unwrap()
}

fn revised(ir: &mut Value) -> Vec<u8> {
    for c in array_mut(field(ir, "contracts")) {
        rebind(c, ContentKind::Contract);
    }
    encoded(ir)
}

fn regular(mut ir: Value) {
    let d = normalize_document(&revised(&mut ir), json_limits()).unwrap();
    let d = check_canonical_document(d.canonical_bytes(), json_limits()).unwrap();
    verify(&d, false);
}

#[test]
fn valid_ir_nested_binders_distinct_origins_and_additional_sites() {
    let mut nested = fixture(&small());
    let guarantee = contract(&mut nested, "guarantee");
    let outer = json::parse(&encoded(guarantee), json_limits()).unwrap();
    *field(guarantee, "body") = outer;
    // 内层量化查外层输入，层号可解析，但同层准入不成立。
    let yes = field(field(field(guarantee, "body"), "body"), "then");
    let key = &mut array_mut(field(field(yes, "subject"), "keys"))[0];
    *field(field(key, "record"), "index") = s("1");
    regular(nested);

    let mut second = fixture(&small());
    let mut input = json::parse(&encoded(node(&mut second, "input")), json_limits()).unwrap();
    *field(field(&mut input, "definition"), "port") = s("other");
    rebind(&mut input, ContentKind::Node);
    array_mut(field(&mut second, "nodes")).push(input);
    *field(field(contract(&mut second, "guarantee"), "table"), "name") = s("other");
    regular(second);

    for role in ["assume", "guarantee"] {
        let mut extra = fixture(&small());
        let no = field(field(contract(&mut extra, "guarantee"), "body"), "else");
        let mut lookup = json::parse(&encoded(no), json_limits()).unwrap();
        let table = field(field(&mut lookup, "subject"), "table");
        *field(table, "kind") = s("input");
        *field(table, "name") = s("summary");
        let target = field(contract(&mut extra, role), "body");
        let target = if role == "assume" {
            target
        } else {
            field(target, "condition")
        };
        *target = lookup;
        regular(extra);
    }
}

#[test]
fn valid_ir_composite_key_and_reduced_capacity_do_not_qualify() {
    let with_tag = small()
        .replace(
            "bucket: public Text,",
            "bucket: public Text, tag: public Text,",
        )
        .replace("g.bucket,", "g.bucket, g.tag,");
    for composite in [false, true] {
        let mut ir = fixture(&with_tag);
        let mut types = std::collections::BTreeMap::new();
        let input_type = text(get(node(&mut ir, "input"), "definition"), "table_type").to_owned();
        let tables = array_mut(field(&mut ir, "table_types"));
        for t in tables.iter_mut() {
            let old = text(t, "id").to_owned();
            if composite {
                array_mut(field(field(t, "definition"), "primary_key")).push(s("tag"));
            }
            types.insert(old, rebind(t, ContentKind::TableType));
        }
        if !composite {
            // 只有 filter 允许降低容量，map 要求与它的来源相等。
            let src = tables.iter().find(|t| text(t, "id") == input_type).unwrap();
            let mut wider = json::parse(&encoded(src), json_limits()).unwrap();
            *field(field(&mut wider, "definition"), "capacity") = s("4");
            let id = rebind(&mut wider, ContentKind::TableType);
            tables.push(wider);
            types.insert(id.clone(), id.clone());
            *field(field(node(&mut ir, "input"), "definition"), "table_type") = s(id);
        }
        let mut last = None;
        for kind in ["input", "filter", "map"] {
            let n = node(&mut ir, kind);
            let def = field(n, "definition");
            *field(def, "table_type") = s(&types[text(def, "table_type")]);
            if let Some(id) = last {
                *field(def, "source") = s(id);
            }
            last = Some(rebind(n, ContentKind::Node));
        }
        *field(&mut array_mut(field(&mut ir, "outputs"))[0], "node") = s(last.unwrap());
        if composite {
            let body = field(contract(&mut ir, "guarantee"), "body");
            for arm in ["then", "else"] {
                let keys = array_mut(field(field(field(body, arm), "subject"), "keys"));
                let mut tag = json::parse(&encoded(&keys[0]), json_limits()).unwrap();
                *field(&mut tag, "field") = s("tag");
                keys.push(tag);
            }
        }
        regular(ir);
    }
}

#[test]
fn invalid_lookup_binding_interface_type_or_arity_fails_before_admission() {
    for change in ["index", "port", "type", "arity"] {
        let mut ir = fixture(&small());
        let lookup = field(
            field(field(contract(&mut ir, "guarantee"), "body"), "then"),
            "subject",
        );
        let keys = array_mut(field(lookup, "keys"));
        match change {
            "index" => *field(field(&mut keys[0], "record"), "index") = s("1"),
            "port" => *field(field(lookup, "table"), "name") = s("missing"),
            "type" => *field(&mut keys[0], "field") = s("normal"),
            "arity" => keys.clear(),
            _ => unreachable!(),
        }
        assert!(normalize_document(&revised(&mut ir), json_limits()).is_err());
    }
}

#[test]
fn a_supported_target_cannot_hide_unsupported_nodes_or_an_unselected_contract() {
    let mut ir = fixture(&small());
    *field(contract(&mut ir, "assume"), "op") = s("exists_rows");
    let quantified = normalize_document(&revised(&mut ir), json_limits()).unwrap();
    let join = check_canonical_document(
        include_bytes!("../../../tests/fixtures/v0.2/migrated/ax-b02-correct.jcs"),
        json_limits(),
    )
    .unwrap();
    for (d, op) in [(quantified, "exists_rows"), (join, "lookup_join")] {
        let p2 = set(&d);
        let mut zero = PLAN.compact;
        zero.max_work_steps = 0;
        assert!(matches!(
            encode_query(PROFILE, &d, &p2, guarantee(&p2), &identity(), PLAN.solver.query.with_compact(zero)),
            Err(QueryError::UnsupportedFeature {feature,..}) if feature == op
        ));
    }
}

#[test]
fn synthetic_subject_changes_are_never_treated_as_either_guarded_subtraction() {
    let source = surface::compile(&small()).unwrap();
    let d = source.document();
    let root = json::parse(d.canonical_bytes(), json_limits()).unwrap();
    let mut budget = Budget {
        limits: PLAN.solver.query,
        usage: QueryUsage::default(),
        obligation: String::new(),
    };
    let plan = Plan::new(d, &root, PROFILE, &mut budget).unwrap();
    let mut meter = Meter::new(PLAN.compact, String::new());
    meter.stage = QueryStage::Construction;
    let mut seen = 0;
    for t in source
        .obligations()
        .obligations()
        .iter()
        .filter(|t| t.kind() == ObligationKind::NumericRange)
    {
        let mut def = json::parse(t.canonical_definition(), json_limits()).unwrap();
        let subject = field(&mut def, "subject");
        if text(subject, "kind") != "contract-path" {
            continue;
        }
        seen += 1;
        let accepts =
            |sub: &Value, m: &mut Meter| admit(&root, &plan, t.kind(), sub, m).unwrap().is_some();
        assert!(accepts(subject, &mut meter));
        let len = array(get(subject, "path")).len();
        for i in 0..len {
            let step = &mut array_mut(field(subject, "path"))[i];
            let original = std::mem::replace(step, s("other"));
            assert!(!accepts(subject, &mut meter));
            array_mut(field(subject, "path"))[i] = original;
        }
        *field(subject, "id") = s("different");
        assert!(!accepts(subject, &mut meter));
    }
    assert_eq!(seen, 2);
}

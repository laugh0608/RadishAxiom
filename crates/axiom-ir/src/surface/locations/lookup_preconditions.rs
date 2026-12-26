//! 手算订单引用的客户及首个拒绝原因。主键、查询值、等式两侧都取自同一行。
use super::PreconditionDiagnostic::{Direct, Mismatch, Missing, Unexpected};
use crate::{
    replay::{
        DiagnosedReplay, ReductionLimits, ReplayError, ReplayInput, ReplayOutcome,
        ReplayProfile::MapFilterJoinV0_2 as PROFILE,
        ReplayResource, ReplayStage, ReplayWorldInput, RowDiagnosis, diagnose_target,
        reduce_witness, replay_target,
        tests::{generator, limits},
    },
    surface::{Compiled, compile},
};

const BASE: &str = include_str!("../../../examples/rax/tiers.rax");
const CALL: &str = "customers.lookup(o.customer_id)";
const FK: &str = "match customers.lookup(o.customer_id) { none => false, some(c) => true }";
const REGION: &str = "c.region == o.region";
const TIER: &str = "c.tier == CustomerTier.gold";
const FLIP: &str = "CustomerTier.gold == c.tier";
const FIND: &str = "customers.must_find(o.customer_id)";
const MISS: &str = "customers.must_miss(o.customer_id)";
const ABSENCE: &str = "match customers.lookup(o.customer_id) { none => true, some(c) => false }";
const ROWS: &[u8] = include_bytes!("../../../examples/rax/tiers.json");

fn source(some: &str) -> String {
    BASE.replacen(FK, &FK.replace("=> true", &format!("=> {some}")), 1)
}

fn rejected(p: &Compiled, rows: &[u8]) -> DiagnosedReplay {
    let w = p.input_world(rows).unwrap();
    let (r, out) = p.preview(&w, &generator(), limits()).unwrap();
    assert_eq!(r.observation.outcome(), ReplayOutcome::PreRejected);
    assert_eq!(r.reason, Some("false"));
    assert!(out.is_empty() && r.join_matches.is_none() && r.excluded_by_filter.is_none());
    assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
    r
}

type Customer = Option<(&'static str, &'static str)>;
type Order = (&'static str, &'static str);

fn rows(customers: [Customer; 2], orders: &[Order]) -> String {
    let customers = customers
        .iter()
        .enumerate()
        .filter_map(|(i, customer)| {
            customer.map(|(region, tier)| {
                format!(
                    r#"{{"customer_id":"C{}","region":"{region}","tier":"{tier}"}}"#,
                    i + 1
                )
            })
        })
        .collect::<Vec<_>>()
        .join(",");
    let orders = orders
        .iter()
        .enumerate()
        .map(|(i, (id, region))| {
            format!(
                r#"{{"customer_id":"{id}","order_id":"O{}","region":"{region}"}}"#,
                i + 1
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(r#"{{"customers":[{customers}],"orders":[{orders}]}}"#)
}

#[test]
fn first_rejected_order_binds_the_lookup_and_first_canonical_equality() {
    let src = source(&format!("{REGION} and {TIER}"));
    let p = compile(&src).unwrap();
    let g = generator();
    let states = [
        None,
        Some(("north", "gold")),
        Some(("north", "silver")),
        Some(("south", "gold")),
        Some(("south", "silver")),
    ];
    let choices = ["C1", "C2", "X"].map(|id| [(id, "north"), (id, "south")]);
    let mut inputs = vec![vec![]];
    for &a in choices.as_flattened() {
        inputs.push(vec![a]);
        for &b in choices.as_flattened() {
            inputs.push(vec![a, b]);
        }
    }
    let (mut admitted, mut missing, mut mismatch) = (0, 0, 0);
    for a in states {
        for b in states {
            for orders in &inputs {
                let data = rows([a, b], orders);
                let w = p.input_world(data.as_bytes()).unwrap();
                let (r, out) = p.preview(&w, &g, limits()).unwrap();
                let plain = replay_target(
                    PROFILE,
                    ReplayInput {
                        document: p.document(),
                        obligations: p.obligations(),
                        obligation_id: p.guarantee().unwrap().id(),
                        world: ReplayWorldInput::Provided(&w),
                        generator: &g,
                    },
                    limits(),
                )
                .unwrap();
                assert_eq!(r.observation.canonical_bytes(), plain.canonical_bytes());
                // 规范顺序中等级在地区之前。两条都失败时不能报告最后一次比较。
                let expected = orders.iter().enumerate().find_map(|(i, &(id, region))| {
                    let hit = match id {
                        "C1" => a,
                        "C2" => b,
                        "X" => None,
                        _ => unreachable!(),
                    };
                    let reason = match hit {
                        None => None,
                        Some((_, "silver")) => Some((TIER, "silver".into(), "gold".into())),
                        Some((r, _)) if r != region => {
                            Some((REGION, format!("{r:?}"), format!("{region:?}")))
                        }
                        _ => return None,
                    };
                    Some((format!("\"O{}\"", i + 1), format!("{id:?}"), reason))
                });
                let detail = p.precondition_diagnostic(&src, &r).unwrap();
                let Some((order, id, why)) = expected else {
                    assert_eq!(plain.outcome(), ReplayOutcome::TargetNotViolated);
                    assert!(detail.is_none());
                    admitted += 1;
                    continue;
                };
                assert_eq!(plain.outcome(), ReplayOutcome::PreRejected);
                assert!(
                    out.is_empty() && r.join_matches.is_none() && r.excluded_by_filter.is_none()
                );
                assert_eq!(r.diagnosis, RowDiagnosis::NotApplicable);
                let (site, key, query) = match detail.unwrap() {
                    Missing { lookup, key, query } => {
                        assert!(
                            why.is_none() && p.precondition_failure(&src, &r).unwrap().is_none()
                        );
                        missing += 1;
                        (lookup, key, query)
                    }
                    Mismatch {
                        lookup,
                        query,
                        failure,
                    } => {
                        let (expr, left, right) = why.unwrap();
                        assert_eq!(&src[failure.condition.bytes], expr);
                        assert_eq!(failure.left, left);
                        assert_eq!(failure.right, right);
                        mismatch += 1;
                        (lookup, failure.key, query)
                    }
                    Direct(_) => panic!("查找被当作直接比较"),
                    Unexpected { .. } => panic!("要求命中被当作要求缺席"),
                };
                assert_eq!(key, order);
                assert_eq!(query, id);
                assert_eq!(site.bytes.start, src.find(CALL).unwrap());
                assert_eq!(&src[site.bytes], CALL);
            }
        }
    }
    assert_eq!((admitted, missing, mismatch), (73, 538, 464));
}

#[test]
fn duplicate_origins_propagate_only_to_their_descendants() {
    let repeated = source(&format!("{TIER} and {FLIP}"));
    let single = source(TIER);
    let outer = BASE.replace(
        FK,
        &format!(
            "{} and {}",
            FK.replace("=> true", &format!("=> {TIER}")),
            FK.replace("some(c) => true", "some(z) => CustomerTier.gold == z.tier")
        ),
    );
    let canonical = compile(&single).unwrap();
    let missing = rows([None, None], &[("C1", "north")]);
    for (src, outer_repeated) in [(&repeated, false), (&outer, true)] {
        let p = compile(src).unwrap();
        assert_eq!(
            canonical.document().canonical_bytes(),
            p.document().canonical_bytes()
        );
        assert_eq!(
            canonical.obligations().canonical_bytes(),
            p.obligations().canonical_bytes()
        );
        let hit = rejected(&p, ROWS);
        assert!(
            hit.precondition.is_none() && p.precondition_diagnostic(src, &hit).unwrap().is_none()
        );
        assert_eq!(hit.usage, *hit.observation.usage());
        let absent = rejected(&p, missing.as_bytes());
        let (contract, _) = canonical.locations.traced_assumption.as_ref().unwrap();
        let paths = &p.locations.anchors[contract];
        for name in [
            "expression/body",
            "expression/body/subject",
            "expression/body/none",
        ] {
            assert_eq!(paths[name].unique, !outer_repeated);
        }
        for name in [
            "expression/body/some",
            "expression/body/some/left",
            "expression/body/some/right",
        ] {
            assert!(!paths[name].unique);
        }
        if outer_repeated {
            assert!(absent.precondition.is_none());
            assert_eq!(absent.usage, *absent.observation.usage());
        } else {
            assert!(matches!(
                p.precondition_diagnostic(src, &absent).unwrap(),
                Some(Missing { .. })
            ));
        }
    }
}

fn lookup_cases(absent: &[u8]) -> [(String, &[u8]); 6] {
    let find = BASE.replace(FK, &format!("{FIND}.tier == CustomerTier.gold"));
    [
        (source(TIER), ROWS),
        (source(TIER), absent),
        (find.clone(), ROWS),
        (find, absent),
        (BASE.replace(FK, MISS), ROWS),
        (BASE.replace(FK, ABSENCE), ROWS),
    ]
}

#[test]
fn sensitive_declarations_hide_all_lookup_outcomes() {
    use crate::{
        obligations::{ObligationProfile, generate_obligations},
        replay::tests::with_sensitive_declaration,
    };
    let missing = rows([None, None], &[("C1", "north")]);
    for (src, data) in lookup_cases(missing.as_bytes()) {
        let mut p = compile(&src).unwrap();
        let known = rejected(&p, data);
        assert!(known.precondition.is_some());
        // 表面语法只产生公开声明。测试加入一项敏感声明，前提契约仍相同。
        p.document = with_sensitive_declaration(p.document());
        p.obligations = generate_obligations(
            p.document(),
            ObligationProfile::VerificationV0_2,
            crate::verification::tests::limits().obligations,
        )
        .unwrap();
        let hidden = rejected(&p, data);
        assert_eq!(
            known.observation.result_bytes(),
            hidden.observation.result_bytes()
        );
        assert!(hidden.precondition.is_none());
        assert!(p.precondition_diagnostic(&src, &hidden).unwrap().is_none());
        assert_eq!(
            hidden.usage.output_bytes,
            hidden.observation.usage().output_bytes
        );
    }
}

#[test]
fn shorthand_and_match_bind_the_whole_call_and_only_real_equalities() {
    use super::LookupForm::{Explicit, MustFind, MustMiss};

    // 第二行的查找才拒绝输入。第三行也会拒绝，不能替换首次现场。
    let customers = [Some(("north", "gold")), Some(("north", "silver"))];
    let hit = rows(
        customers,
        &[("C1", "north"), ("C2", "north"), ("X", "south")],
    );
    let absent = rows(
        customers,
        &[("C1", "north"), ("X", "south"), ("C2", "north")],
    );
    let forbidden = rows(
        customers,
        &[("X", "north"), ("C2", "north"), ("C1", "south")],
    );
    for (short, long, form) in [
        (
            format!("{FIND}.tier == CustomerTier.gold"),
            FK.replace("=> true", &format!("=> {FLIP}")),
            MustFind,
        ),
        (MISS.into(), ABSENCE.into(), MustMiss),
    ] {
        let plain = BASE.replace(FK, &long);
        let explicit = compile(&plain).unwrap();
        for (condition, spelling, kind) in [
            (
                short.as_str(),
                if form == MustFind { FIND } else { MISS },
                form,
            ),
            (long.as_str(), CALL, Explicit),
        ] {
            let call = spelling
                .replacen('.', " // 假右括号 )\n            .", 1)
                .replace("o.customer_id", "(o.customer_id) // ) ==\n            ");
            let predicate = condition.replace(spelling, &call);
            let src = BASE.replace(FK, &predicate);
            let p = compile(&src).unwrap();
            assert_eq!(
                p.document().canonical_bytes(),
                explicit.document().canonical_bytes()
            );
            assert_eq!(
                p.obligations().canonical_bytes(),
                explicit.obligations().canonical_bytes()
            );
            let (contract, _) = p.locations.traced_assumption.as_ref().unwrap();
            let subject = &p.locations.anchors[contract]["expression/body/subject"];
            assert_eq!(subject.lookup, Some(kind));
            assert_eq!(&src[subject.span.clone()], call);
            let data = if form == MustFind {
                &absent
            } else {
                &forbidden
            };
            let r = rejected(&p, data.as_bytes());
            assert!(p.precondition_failure(&src, &r).unwrap().is_none());
            assert!(explicit.precondition_diagnostic(&plain, &r).is_err());
            let site = match p.precondition_diagnostic(&src, &r).unwrap().unwrap() {
                Missing { lookup, key, query } if form == MustFind => {
                    assert_eq!((key, query), (r#""O2""#, r#""X""#));
                    lookup
                }
                Unexpected { lookup, key, query } if form == MustMiss => {
                    assert_eq!((key, query), (r#""O2""#, r#""C2""#));
                    lookup
                }
                other => panic!("错误的查找分支 {other:?}"),
            };
            assert_eq!(&src[site.bytes], call);
            if form == MustFind {
                let r = rejected(&p, hit.as_bytes());
                let Some(Mismatch {
                    lookup,
                    query,
                    failure,
                }) = p.precondition_diagnostic(&src, &r).unwrap()
                else {
                    panic!("应报告命中后条件失败");
                };
                assert_eq!(&src[lookup.bytes], call);
                assert_eq!((failure.key, query), (r#""O2""#, r#""C2""#));
                let (expr, left, right) = if kind == Explicit {
                    (FLIP, "gold", "silver")
                } else {
                    (predicate.as_str(), "silver", "gold")
                };
                assert_eq!(&src[failure.condition.bytes], expr);
                assert_eq!((failure.left, failure.right), (left, right));
            }
        }
    }
}

#[test]
fn lookup_location_values_and_observation_are_bound_to_the_same_preview() {
    let call = "customers // 键与括号间保留源码\n            .lookup( (o.customer_id) )";
    let s = source(FLIP).replacen(CALL, call, 1);
    let p = compile(&s).unwrap();
    let mut r = rejected(&p, ROWS);
    let Some(Mismatch {
        lookup,
        query,
        failure,
    }) = p.precondition_diagnostic(&s, &r).unwrap()
    else {
        panic!("expected hit");
    };
    assert_eq!(&s[lookup.bytes], call);
    assert_eq!(&s[failure.condition.bytes], FLIP);
    assert_eq!(
        (failure.key, query, failure.left, failure.right),
        (r#""O2""#, r#""C2""#, "gold", "silver")
    );
    let other_src = source(TIER);
    let q = compile(&other_src).unwrap();
    assert_eq!(
        p.document().canonical_bytes(),
        q.document().canonical_bytes()
    );
    assert!(p.precondition_diagnostic(&other_src, &r).is_err());
    assert!(q.precondition_diagnostic(&other_src, &r).is_err());
    let other = rejected(&p, rows([None, None], &[("C1", "north")]).as_bytes());
    assert_eq!(
        r.observation.result_bytes(),
        other.observation.result_bytes()
    );
    r.observation = other.observation;
    assert!(p.precondition_diagnostic(&s, &r).is_err());
}

#[test]
fn lookup_preview_uses_only_remaining_budget_and_never_reduces_a_rejection() {
    let g = generator();
    let absent = rows([None, None], &[("X", "north")]);
    for (src, data) in lookup_cases(absent.as_bytes()) {
        let p = compile(&src).unwrap();
        let w = p.input_world(data).unwrap();
        let input = ReplayInput {
            document: p.document(),
            obligations: p.obligations(),
            obligation_id: p.guarantee().unwrap().id(),
            world: ReplayWorldInput::Provided(&w),
            generator: &g,
        };
        let baseline = diagnose_target(PROFILE, input, limits()).unwrap();
        assert!(baseline.precondition.is_none());
        let (r, _) = p.preview(&w, &g, limits()).unwrap();
        assert_eq!(
            r.observation.canonical_bytes(),
            baseline.observation.canonical_bytes()
        );
        let extra = match p.precondition_diagnostic(&src, &r).unwrap().unwrap() {
            Missing { key, query, .. } | Unexpected { key, query, .. } => key.len() + query.len(),
            Mismatch { query, failure, .. } => {
                query.len() + failure.key.len() + failure.left.len() + failure.right.len()
            }
            Direct(_) => unreachable!(),
        };
        assert_eq!(r.usage.output_bytes, baseline.usage.output_bytes + extra);
        let mut exact = limits();
        // 规范观察本身包含预算十进制数，按其实际长度收敛。
        for _ in 0..5 {
            exact.output_bytes = replay_target(PROFILE, input, exact)
                .unwrap()
                .usage()
                .output_bytes
                + extra;
        }
        assert_eq!(
            p.preview(&w, &g, exact).unwrap().0.usage.output_bytes,
            exact.output_bytes
        );
        exact.output_bytes -= 1;
        assert!(matches!(
            p.preview(&w, &g, exact),
            Err(ReplayError::ResourceLimit {
                stage: ReplayStage::Diagnosis,
                resource: ReplayResource::OutputBytes
            })
        ));
        let reduced = reduce_witness(
            PROFILE,
            input,
            ReductionLimits {
                replay: limits(),
                max_attempts: 0,
                max_candidate_bytes: 0,
            },
        )
        .unwrap();
        assert_eq!(
            reduced.original.observation.canonical_bytes(),
            r.observation.canonical_bytes()
        );
        assert!(reduced.reduced.is_none() && reduced.original.precondition.is_none());
        assert_eq!((reduced.attempts, reduced.candidate_bytes), (0, 0));
    }
}

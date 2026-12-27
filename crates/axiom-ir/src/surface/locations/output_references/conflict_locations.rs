//! 固定两份公开班次保证。只从原输入重算要求，从编译材料找位置。
//! 执行首错只在 cases 中用作对照，缺行时也不构造 RowViolation。
mod cases;

use super::*;
use crate::{
    obligations::{ObligationSubject, raw_digest},
    replay::{ReplayError, ReplayOutcome},
    surface::{
        JSON,
        ast::{LookupForm, Op},
        locations::Location,
    },
};

const REPAIR: &str = include_str!("../../../../tests/fixtures/trips/repair.rax");

#[derive(Clone, Copy)]
struct Trip {
    id: char,
    service: char,
    depart: u8,
    gap: u8,
    lead: u8,
    buffer: u8,
}

fn input(p: &Compiled, rows: &[Trip]) -> Vec<u8> {
    let rows: Vec<_> = rows.iter().map(|Trip { id, service, depart, gap, lead, buffer }| {
        format!(
            r#"{{"id":"{id}","service":"{service}","depart":"{depart}","gap":"{gap}","lead":"{lead}","buffer":"{buffer}"}}"#
        )
    }).collect();
    p.input_world(format!(r#"{{"trips":[{}]}}"#, rows.join(",")).as_bytes())
        .unwrap()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Demand {
    row: char,
    clause: usize,
    service: char,
    field: &'static str,
    operands: [(&'static str, u8); 2],
    required: u8,
}

// 只在固定 IR 与完整 P2、输入和前提通过后调用。依次枚举后来源及所有前来源。
fn first(rows: &[Trip], shared: bool) -> Option<[Demand; 2]> {
    let mut earlier = Vec::<Demand>::new();
    for t in rows {
        for (clause, offset) in [("gap", t.gap), ("lead", t.lead)].into_iter().enumerate() {
            let b = Demand {
                row: t.id,
                clause,
                service: t.service,
                field: if shared || clause == 0 {
                    "gate"
                } else {
                    "warn"
                },
                operands: [("depart", t.depart), offset],
                required: t.depart - offset.1,
            };
            for &a in &earlier {
                if a.service == b.service && a.field == b.field && a.required != b.required {
                    return Some([a, b]);
                }
            }
            earlier.push(b);
        }
    }
    None
}

#[derive(Clone)]
struct Selection {
    source: String,
    world: Vec<u8>,
    observation: String,
    pair: [Demand; 2],
}

#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    Binding,
    Ineligible(ReplayOutcome),
    NoConflict,
    Replay(ReplayError),
}

// 相同子句可共用整段位置。每一侧的 required 只对应减法，绝不填充输出的实测值。
#[derive(Debug)]
struct Site {
    lookup: Location,
    equality: Location,
    difference: Location,
    field: Location,
    difference_first: bool,
}

#[derive(Debug)]
struct LocatedDemand {
    demand: Demand,
    site: Option<Site>,
}

fn site(p: &Compiled, source: &str, contract: &str, clause: usize) -> Option<Site> {
    let paths = p.locations.anchors.get(contract)?;
    let unique = |name: &str| paths.get(name).filter(|o| o.unique);
    unique("expression/body")?;
    unique("expression/body/some")?;
    let call = unique("expression/body/subject")?;
    let path = format!("expression/body/some/values/{clause}");
    let eq = unique(&path)?;
    // 两份规范 IR 的字段都排在 left。原文顺序另由区间判定。
    let field = unique(&format!("{path}/left"))?;
    let sub = unique(&format!("{path}/right"))?;
    if call.lookup != Some(LookupForm::Explicit)
        || !matches!(eq.operator, Some(Op::Eq))
        || !matches!(sub.operator, Some(Op::Sub))
        || field.operator.is_some()
    {
        return None;
    }
    let difference_first = if sub.span.end <= field.span.start {
        true
    } else if field.span.end <= sub.span.start {
        false
    } else {
        return None;
    };
    Some(Site {
        lookup: Location::at(source, &call.span),
        equality: Location::at(source, &eq.span),
        difference: Location::at(source, &sub.span),
        field: Location::at(source, &field.span),
        difference_first,
    })
}

fn locate(
    p: &Compiled,
    source: &str,
    rows: &[Trip],
    selected: &Selection,
) -> Result<[LocatedDemand; 2], Refusal> {
    if !p.same_source(source) || p.source_digest() != selected.source {
        return Err(Refusal::Binding);
    }
    // 和 test-reference-requirements.py 使用相同的原件范围，不接受其他公式或标签。
    let shared = match (
        raw_digest(p.document().canonical_bytes()).as_str(),
        p.obligations().artifact_digest(),
    ) {
        (
            "sha256:711790c59cf240e1789b889ff37f35bc210cbabb5e0ea4db1f3b4c2483247d34",
            "sha256:6566e36d829a3ee61390b6cd24b44a3797db34de3c56cf71b72512254ba916aa",
        ) => false,
        (
            "sha256:00f9c0feef826fa49a2ae429cbe7c96124a1e745c4cfe831b95f9f8a63a7a5a4",
            "sha256:8efa4694e976a84a8f61710e605da16839f3d8c8e06c340a68135e15f4d0df73",
        ) => true,
        _ => return Err(Refusal::Binding),
    };
    let goal = p.guarantee().map_err(Refusal::Replay)?;
    let ObligationSubject::Contract { id, path } = goal.subject(JSON).unwrap() else {
        return Err(Refusal::Binding);
    };
    let original = input(p, rows);
    if !path.is_empty() || selected.world != original {
        return Err(Refusal::Binding);
    }
    // 缺行时也要独立重放并核对原观察（含目标、生成器、原输入），不借用首错的预览绑定。
    let observation = replay_target(PROFILE, request(p, &original, &generator()), limits())
        .map_err(Refusal::Replay)?;
    if selected.observation != observation.artifact_digest() {
        return Err(Refusal::Binding);
    }
    if observation.outcome() != ReplayOutcome::TargetViolated {
        return Err(Refusal::Ineligible(observation.outcome()));
    }
    let pair = first(rows, shared).ok_or(Refusal::NoConflict)?;
    if pair != selected.pair {
        return Err(Refusal::Binding);
    }
    Ok(pair.map(|demand| LocatedDemand {
        demand,
        site: site(p, source, &id, demand.clause),
    }))
}

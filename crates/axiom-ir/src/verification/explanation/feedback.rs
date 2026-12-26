//! 只读试验。逐件重建选中的 P4-B 观察，再从同一组事实生成两种读法。
mod cases;
mod trial;
use super::*;
use crate::{
    obligations::raw_digest,
    replay::{
        ReplayInput, ReplayOutcome, ReplayProfile, ReplayWorldInput, check_target_replay,
        replay_target,
        tests::{generator, limits},
    },
    surface::{Compiled, compile},
};
use ExplanationError::Binding;
use ObligationKind::{
    ContractGuarantee, GroupConservation, KeyCardinality, NumericRange, RowCoverage,
};
use ReplayOutcome::{InputRejected, PreRejected, TargetNotViolated, TargetViolated};

type Checked<T> = Result<T, ExplanationError>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Site {
    anchor: String,
    path: Vec<String>,
    node: String,
    key: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Finding {
    Input {
        reason: String,
        interface: String,
        rows: Vec<usize>,
        path: Vec<String>,
    },
    Pre(String),
    GuaranteeFalse,
    FormulaFault,
    ProgramRange {
        site: Site,
        range_target: Option<String>,
    },
    JoinFault {
        node: String,
        left: String,
        matches: usize,
        right: Vec<String>,
    },
    Overflow {
        site: Site,
        operands: [String; 2],
        mathematical: String,
        bounds: [String; 2],
    },
    Instances(usize),
    NotReady(String),
    Ready,
    GuaranteeHeld,
}

#[derive(Debug)]
struct Fact {
    target: String,
    kind: ObligationKind,
    line: usize,
    column: usize,
    related: Option<(&'static str, usize, usize)>,
    observation: String,
    outcome: ReplayOutcome,
    finding: Finding,
}

fn key(value: &Value) -> Checked<String> {
    match array(value) {
        [k] if text(k, "kind") == "text" => Ok(text(k, "value").into()),
        _ => Err(Binding("expected single Text key")),
    }
}

fn site(detail: &Value) -> Checked<Site> {
    let loc = get(detail, "location");
    let [frame] = array(get(loc, "context")) else {
        return Err(Binding("expected single row"));
    };
    Ok(Site {
        anchor: text(loc, "anchor").into(),
        path: array(get(loc, "path"))
            .iter()
            .map(|v| string(v).into())
            .collect(),
        node: text(frame, "node").into(),
        key: key(get(frame, "key"))?,
    })
}

fn overflow(witness: &Value) -> Checked<Finding> {
    // 聚合见证只有 matched_rows，不能按二元运算解释。
    let Value::Object(fields) = witness else {
        return Err(Binding("range witness"));
    };
    let operands = fields
        .iter()
        .find(|(k, _, _)| k == "operands")
        .ok_or(Binding("not binary"))?;
    let [a, b] = array(&operands.1) else {
        return Err(Binding("arity"));
    };
    let ty = get(witness, "result_type");
    let value = get(witness, "mathematical_value");
    if [a, b, ty, value].iter().any(|v| text(v, "kind") != "int") {
        return Err(Binding("expected integers"));
    }
    Ok(Finding::Overflow {
        site: site(witness)?,
        operands: [a, b].map(|v| text(v, "value").into()),
        mathematical: text(value, "value").into(),
        bounds: ["lower", "upper"].map(|k| text(ty, k).into()),
    })
}

fn guarantee(witness: &Value) -> Checked<Finding> {
    let cause = get(witness, "cause");
    match text(witness, "reason") {
        "false" => Ok(Finding::GuaranteeFalse),
        "formula-fault" => Ok(Finding::FormulaFault),
        "program-fault" => match text(cause, "kind") {
            "range" => Ok(Finding::ProgramRange {
                site: site(cause)?,
                range_target: None,
            }),
            "join-match" => {
                let right = array(get(cause, "right_keys"))
                    .iter()
                    .map(key)
                    .collect::<Checked<Vec<_>>>()?;
                let matches = text(cause, "matches")
                    .parse()
                    .map_err(|_| Binding("matches"))?;
                if matches == 1 || matches != right.len() {
                    return Err(Binding("join witness"));
                }
                Ok(Finding::JoinFault {
                    node: text(cause, "node").into(),
                    left: key(get(cause, "left_key"))?,
                    matches,
                    right,
                })
            }
            _ => Err(Binding("unsupported program fault")),
        },
        _ => Err(Binding("unsupported guarantee")),
    }
}

fn read(
    input: ReplayInput<'_>,
    profile: ReplayProfile,
    bytes: &[u8],
) -> Checked<(ReplayOutcome, String, Finding)> {
    if !public_fields(input.document) {
        return Err(Binding("non-public declaration"));
    }
    // 只对重建结果读必填字段。调用方给的字节从不直接解码。
    let checked = check_target_replay(bytes, profile, input, limits()).map_err(|source| {
        ExplanationError::Replay {
            obligation: input.obligation_id.into(),
            source,
        }
    })?;
    let result =
        json::parse(checked.result_bytes(), limits().ir_json).map_err(ExplanationError::Json)?;
    let finding = match checked.outcome() {
        InputRejected => Finding::Input {
            reason: text(&result, "reason").into(),
            interface: text(&result, "interface").into(),
            rows: array(get(&result, "rows"))
                .iter()
                .map(|v| string(v).parse().map_err(|_| Binding("row index")))
                .collect::<Checked<_>>()?,
            path: array(get(&result, "path"))
                .iter()
                .map(|v| string(v).into())
                .collect(),
        },
        PreRejected => Finding::Pre(text(&result, "reason").into()),
        TargetViolated => {
            let w = get(&result, "witness");
            match text(w, "kind") {
                "numeric-range" => overflow(w)?,
                "contract-guarantee" => guarantee(w)?,
                _ => return Err(Binding("unsupported violation")),
            }
        }
        TargetNotViolated => {
            let o = get(&result, "observation");
            match text(o, "kind") {
                "contract-guarantee" => Finding::GuaranteeHeld,
                "numeric-range" => Finding::Instances(
                    text(o, "instances")
                        .parse()
                        .map_err(|_| Binding("instances"))?,
                ),
                "row-coverage" | "key-cardinality" | "group-conservation" => {
                    match get(o, "ready") {
                        Value::Bool(false) => {
                            Finding::NotReady(text(get(o, "cause"), "kind").into())
                        }
                        Value::Bool(true) => Finding::Ready,
                        _ => return Err(Binding("ready")),
                    }
                }
                _ => return Err(Binding("unsupported observation")),
            }
        }
    };
    Ok((checked.outcome(), checked.artifact_digest().into(), finding))
}

struct Run<'a> {
    source: &'a str,
    compiled: Compiled,
    world: Vec<u8>,
    profile: ReplayProfile,
    generator: GeneratorIdentity,
}

impl<'a> Run<'a> {
    fn new(source: &'a str, rows: &str, profile: ReplayProfile) -> Self {
        let compiled = compile(source).unwrap();
        let world = compiled.input_world(rows.as_bytes()).unwrap();
        Self {
            source,
            compiled,
            world,
            profile,
            generator: generator(),
        }
    }

    fn input<'b>(&'b self, id: &'b str) -> ReplayInput<'b> {
        ReplayInput {
            document: self.compiled.document(),
            obligations: self.compiled.obligations(),
            obligation_id: id,
            generator: &self.generator,
            world: ReplayWorldInput::Provided(&self.world),
        }
    }

    fn collect(&self, kinds: &[ObligationKind]) -> Vec<(String, Vec<u8>)> {
        self.compiled
            .obligations()
            .obligations()
            .iter()
            .filter(|o| kinds.contains(&o.kind()))
            .map(|o| {
                let obs = replay_target(self.profile, self.input(o.id()), limits()).unwrap();
                (o.id().into(), obs.canonical_bytes().to_vec())
            })
            .collect()
    }

    fn write_scope(&self, out: &mut Report) -> fmt::Result {
        writeln!(
            out,
            "仅本次输入与所列目标，位置指向目标声明或表达式。未求解。"
        )?;
        writeln!(
            out,
            "InputRejected 与 PreRejected 都止于目标检查前。TargetNotViolated 仍须查看关系是否就绪、运算是否有实例。"
        )?;
        writeln!(
            out,
            "源码 {}，IR {}，P2 {}，重放 {}，输入 {}，生成器声明 {}",
            self.compiled.source_digest(),
            self.compiled.document().document_id(),
            self.compiled.obligations().artifact_digest(),
            self.profile.as_str(),
            raw_digest(&self.world),
            self.generator.source_digest()
        )
    }

    fn review(&self, selected: &[(String, Vec<u8>)], limit: usize) -> Checked<(Vec<Fact>, String)> {
        let mut facts = Vec::new();
        let doc = self.compiled.document();
        let set = self.compiled.obligations();
        let mut seen = std::collections::BTreeSet::new();
        if selected.is_empty() {
            return Err(Binding("empty selection"));
        }
        for (id, bytes) in selected {
            if !seen.insert(id) {
                return Err(Binding("duplicate target"));
            }
            let loc = self
                .compiled
                .locate(self.source, doc.document_id(), id)
                .map_err(Binding)?;
            let target = set
                .obligations()
                .iter()
                .find(|o| o.id() == id)
                .ok_or(Binding("target"))?;
            let (outcome, observation, finding) = read(self.input(id), self.profile, bytes)?;
            // 表面原型至多有一个连接和一份前提。保留目标自身位置。
            let related = match finding {
                Finding::JoinFault { .. } => {
                    Some(("连接条件", self.compiled.join_condition(self.source)))
                }
                Finding::Pre(_) => Some(("前提", self.compiled.precondition_location(self.source))),
                _ => None,
            }
            .map(|(label, loc)| loc.map(|p| (label, p.line, p.column)))
            .transpose()
            .map_err(Binding)?;
            facts.push(Fact {
                related,
                target: id.clone(),
                kind: target.kind(),
                line: loc.line,
                column: loc.column,
                observation,
                outcome,
                finding,
            });
        }
        link(&mut facts)?;
        let mut out = Report {
            body: String::new(),
            limit,
        };
        self.write_scope(&mut out)?;
        for f in &facts {
            write_fact(&mut out, f)?;
        }
        Ok((facts, out.body))
    }
}

fn link(facts: &mut [Fact]) -> Checked<()> {
    // 只在本次已重建的集合内，按完整位置关联。未选择范围目标时保留缺口。
    let mut ranges = std::collections::BTreeMap::new();
    for f in facts.iter() {
        if let Finding::Overflow { site, .. } = &f.finding
            && ranges.insert(site.clone(), f.target.clone()).is_some()
        {
            return Err(Binding("ambiguous range"));
        }
    }
    for f in facts {
        if let Finding::ProgramRange { site, range_target } = &mut f.finding {
            *range_target = ranges.get(site).cloned();
        }
    }
    Ok(())
}

fn write_fact(out: &mut Report, f: &Fact) -> fmt::Result {
    use Finding::*;
    writeln!(
        out,
        "{} {}:{} · {:?} · 目标 {} · 观察 {}",
        f.kind.as_str(),
        f.line,
        f.column,
        f.outcome,
        f.target,
        f.observation
    )?;
    if let Some((label, line, column)) = f.related {
        writeln!(out, "相关{label} {line}:{column}。")?;
    }
    match &f.finding {
        Input {
            reason,
            interface,
            rows,
            path,
        } => writeln!(
            out,
            "输入拒绝（{reason}），未检查目标。端口 {interface:?}，行下标（从 0 起）{rows:?}，字段路径 {path:?}。"
        ),
        Pre(r) => writeln!(out, "前提拒绝，{}，未检查目标。", describe_reason(r)),
        GuaranteeFalse => writeln!(out, "保证求值成功，结果为假。"),
        FormulaFault => writeln!(out, "保证公式求值失败。"),
        GuaranteeHeld => writeln!(out, "本次未违反保证。"),
        ProgramRange { site, range_target } => writeln!(
            out,
            "程序求值失败，行键 {:?} 数值越界。对应范围目标 {}。",
            site.key,
            range_target.as_deref().unwrap_or("未取得同位置见证")
        ),
        JoinFault {
            node,
            left,
            matches,
            right,
        } => writeln!(
            out,
            "程序求值失败，连接节点 {node} 要求唯一匹配。首个失败左键 {left:?} 匹配 {matches} 行，右键 {right:?}。"
        ),
        Overflow {
            site,
            operands: [a, b],
            mathematical,
            bounds: [lo, hi],
        } => writeln!(
            out,
            "来源节点 {}，行键 {:?}，操作数（观察顺序）{} 和 {}，数学值 {} 超出闭区间 [{}, {}]，未生成该值。",
            site.node, site.key, a, b, mathematical, lo, hi
        ),
        Instances(0) => writeln!(out, "零实例，本次没有检查到该运算。"),
        Instances(n) => writeln!(out, "已检查 {n} 个实例，本次未违反范围。"),
        NotReady(cause) => writeln!(out, "关系检查未就绪（{cause}），本次不适用。"),
        Ready if f.kind == GroupConservation => {
            writeln!(out, "相对直接来源，组内与全局守恒均已检查，本次未违反。")
        }
        Ready => writeln!(out, "关系检查已就绪，本次未违反。"),
    }
}

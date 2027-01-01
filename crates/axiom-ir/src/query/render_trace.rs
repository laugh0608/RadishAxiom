//! 库测试在一个线程内圈定一次目标渲染。只保留计数和拒绝位置，不保留正文。
use super::{
    CompactQueryUsage, QueryUsage,
    smt::{Arena, Node, Op, Sort},
};
use std::cell::RefCell;

// 两类构造映到同一规范项时不强行选一个来源，包含化简到旧项的情况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    InputKey,
    Hit,
    Payload,
    Other,
    Shared,
}
use Source::*;

type Parts = [usize; 5];
fn sum(parts: &Parts) -> usize {
    parts
        .iter()
        .copied()
        .try_fold(0usize, usize::checked_add)
        .unwrap()
}
fn add(to: &mut Parts, from: &Parts) {
    for (a, b) in to.iter_mut().zip(from) {
        *a = a.checked_add(*b).unwrap();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    Preamble,
    Declaration,
    Definition {
        node: usize,
        source: Source,
        number: usize,
        expression: usize,
    },
    Tail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    Expression { node: usize, length: usize },
    Output { block: Block, length: usize },
    Overflow { block: Block, length: usize },
    Charge,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Report {
    pub base: QueryUsage,
    // 各阶段结束时的累计快照。失败时最后一份只到拒绝检查。
    pub construction: CompactQueryUsage,
    pub normalization: CompactQueryUsage,
    pub rendering: CompactQueryUsage,
    pub raw: Parts,
    pub normalized: Parts,
    pub reachable: Parts,
    pub uses: Parts,
    pub integer_payloads: usize,
    pub payload_conditions: Parts,
    pub inlined: Parts,
    pub definitions: Parts,
    pub preamble: usize,
    pub declarations: usize,
    pub symbols: usize,
    pub definition_bytes: usize,
    pub tail: usize,
    pub wrappers: Parts,
    pub expressions: Parts,
    pub framing: usize,
    pub accepted: usize,
    pub stop: Option<Stop>,
}

#[derive(Default)]
pub(super) struct Trace {
    report: Report,
    raw: Vec<Source>,
    sources: Vec<Source>,
    inline: Vec<Parts>,
    root: usize,
    definition: Option<(usize, Parts)>,
    pending: Option<(Block, usize)>,
    complete: bool,
}

thread_local! {
    static ACTIVE: RefCell<Option<(String, Trace)>> = const { RefCell::new(None) };
}

pub(super) fn record(arena: &Arena, update: impl FnOnce(&mut Trace)) {
    ACTIVE.with_borrow_mut(|slot| {
        if let Some((id, trace)) = slot
            && *id == arena.budget.obligation
        {
            update(trace);
        }
    });
}

// 直接编码和请求内重建分别测。整份计划只选首个失败目标，它没有第二次重建。
pub(crate) fn measure<T>(id: &str, run: impl FnOnce() -> T) -> (T, Report) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            ACTIVE.take();
        }
    }
    ACTIVE.with_borrow_mut(|slot| {
        assert!(slot.is_none());
        *slot = Some((id.into(), Trace::default()));
    });
    let _reset = Reset;
    let result = run();
    let (_, t) = ACTIVE.take().unwrap();
    let r = t.report;
    assert!(!t.sources.is_empty());
    assert_eq!(t.complete, r.stop.is_none());
    assert_eq!(
        r.preamble + r.declarations + r.definition_bytes + r.tail,
        r.accepted
    );
    assert_eq!(
        r.framing + sum(&r.wrappers) + sum(&r.expressions),
        r.accepted
    );
    (result, r)
}

impl Trace {
    fn gap(&mut self, start: usize, end: usize) {
        // 限本次 PLAN 的上界，未开启测量时不分配。按新建区间计，不重标返回的旧项。
        assert!(self.raw.len() <= start && start <= end && end <= 1_000_000);
        self.raw.resize(start, Other);
    }
    pub(super) fn input_keys(&mut self, start: usize, end: usize) {
        self.gap(start, end);
        self.raw.resize(end, InputKey);
    }
    pub(super) fn lookup(&mut self, start: usize, nodes: &[Node]) {
        // 键求值与默认值已构造完毕。循环中只有逐列选载荷使用 ite。
        self.gap(start, nodes.len());
        self.raw
            .extend(nodes[start..].iter().map(|node| match node {
                Node::App(_, Op::Ite, _) => Payload,
                _ => Hit,
            }));
    }
    pub(super) fn constructed(&mut self, arena: &Arena, usage: CompactQueryUsage) {
        assert!(self.sources.is_empty(), "同一目标重复进入计数");
        self.gap(arena.nodes.len(), arena.nodes.len());
        self.report.construction = usage;
        self.report.base = arena.budget.usage;
    }
    pub(super) fn normalized(&mut self, usage: CompactQueryUsage) {
        self.report.normalization = usage;
    }
    pub(super) fn graph(&mut self, map: &[usize], root: usize, reach: &[bool], uses: &[usize]) {
        assert_eq!(map.len(), self.raw.len());
        assert_eq!(reach.len(), self.report.normalization.normalized_nodes);
        assert!(reach.len() <= 100_000);
        self.root = root;
        let mut owners = vec![None; reach.len()];
        for (&id, &source) in map.iter().zip(&self.raw) {
            self.report.raw[source as usize] += 1;
            let owner = &mut owners[id];
            *owner = Some(match *owner {
                Some(s) if s != source => Shared,
                _ => source,
            });
        }
        for (id, owner) in owners.into_iter().enumerate() {
            let source = owner.expect("缺少原始项");
            self.sources.push(source);
            let i = source as usize;
            self.report.normalized[i] += 1;
            if reach[id] {
                self.report.reachable[i] += 1;
                self.report.uses[i] = self.report.uses[i].checked_add(uses[id]).unwrap();
            }
        }
        self.inline.resize(reach.len(), Parts::default());
    }
    pub(super) fn choice(&mut self, id: usize, sort: Sort, condition: usize) {
        if self.sources[id] == Payload {
            self.report.integer_payloads += usize::from(sort == Sort::Int);
            self.report.payload_conditions[self.sources[condition] as usize] += 1;
        }
    }
    pub(super) fn expression(&mut self, id: usize, args: &[usize], len: usize, inline: bool) {
        // 只传播内联文本。对具名定义和自由项的引用名由调用方承担。
        let mut parts = Parts::default();
        for &arg in args {
            add(&mut parts, &self.inline[arg]);
        }
        let own = len.checked_sub(sum(&parts)).unwrap();
        let i = self.sources[id] as usize;
        parts[i] = parts[i].checked_add(own).unwrap();
        if inline {
            self.inline[id] = parts;
            self.report.inlined[i] += 1;
        } else {
            assert!(self.definition.replace((id, parts)).is_none());
        }
    }
    pub(super) fn expression_limit(
        &mut self,
        node: usize,
        length: usize,
        usage: CompactQueryUsage,
    ) {
        self.report.rendering = usage;
        self.report.stop = Some(Stop::Expression { node, length });
    }

    // 进入检查前捕获操作数，只有确实通过 output 的块才并入两本账。
    pub(super) fn attempt(&mut self, before: usize, value: &str, usage: CompactQueryUsage) {
        let block = if value.starts_with("(set-logic ") {
            Block::Preamble
        } else if value.starts_with("(declare-const ") {
            Block::Declaration
        } else if let Some(line) = value.strip_prefix("(define-fun d") {
            let (node, parts) = self.definition.unwrap();
            let (index, body) = line.split_once(" () ").unwrap();
            let number = index.parse().unwrap();
            assert_eq!(number, sum(&self.report.definitions));
            let (_, text) = body.split_once(' ').unwrap();
            let expression = text.strip_suffix(")\n").unwrap().len();
            assert_eq!(expression, sum(&parts));
            Block::Definition {
                node,
                source: self.sources[node],
                number,
                expression,
            }
        } else {
            assert!(value.starts_with("(assert ") && value.ends_with("(check-sat)\n"));
            Block::Tail
        };
        let r = &mut self.report;
        assert_eq!(r.accepted, before);
        let length = value.len();
        r.rendering = usage;
        if before.checked_add(length).is_none() {
            r.stop = Some(Stop::Overflow { block, length });
        } else {
            assert!(self.pending.replace((block, length)).is_none());
        }
    }
    pub(super) fn output_limit(&mut self, total: usize) {
        let (block, length) = self.pending.take().unwrap();
        assert_eq!(self.report.accepted.checked_add(length), Some(total));
        self.report.stop = Some(Stop::Output { block, length });
    }
    pub(super) fn accept(&mut self, total: usize) {
        let r = &mut self.report;
        let (block, length) = self.pending.take().unwrap();
        assert_eq!(r.accepted.checked_add(length), Some(total));
        assert!(total <= 1 << 20);
        r.accepted = total;
        match block {
            Block::Preamble => {
                r.preamble = length;
                r.framing += length;
            }
            Block::Declaration => {
                r.symbols += 1;
                r.declarations += length;
                r.framing += length;
            }
            Block::Definition { source, .. } => {
                let (_, parts) = self.definition.take().unwrap();
                r.definitions[source as usize] += 1;
                r.definition_bytes += length;
                r.wrappers[source as usize] += length.checked_sub(sum(&parts)).unwrap();
                add(&mut r.expressions, &parts);
            }
            Block::Tail => {
                let parts = &self.inline[self.root];
                r.tail = length;
                r.framing += length.checked_sub(sum(parts)).unwrap();
                add(&mut r.expressions, parts);
            }
        }
    }
    pub(super) fn charging(&mut self, total: usize, usage: CompactQueryUsage) {
        assert_eq!(self.report.accepted, total);
        self.report.rendering = usage;
        self.report.stop = Some(Stop::Charge);
    }
    pub(super) fn charged(&mut self, base: QueryUsage) {
        assert_eq!(self.report.stop.take(), Some(Stop::Charge));
        assert_eq!(self.report.accepted, base.output_bytes);
        self.report.base = base;
    }
    pub(super) fn complete(&mut self, usage: CompactQueryUsage) {
        self.report.rendering = usage;
        self.complete = true;
    }
}

fn small_graph(limit: usize, named: bool) -> (super::Result<Vec<u8>>, Report) {
    use super::{Budget, SymbolOrigin, compact};
    use crate::offline_review_limits::PLAN;
    let id = "sha256:hand-example";
    // 此处仅给手算小图设置临界值，应用的 PLAN 不变。
    measure(id, || {
        let mut arena = Arena::new(Budget {
            limits: super::QueryLimits {
                max_output_bytes: limit,
                ..PLAN.solver.query
            },
            usage: QueryUsage::default(),
            obligation: id.into(),
        })
        .unwrap();
        arena.enable_compact(PLAN.compact).unwrap();
        let x = arena
            .symbol(
                Sort::Bool,
                SymbolOrigin::Input {
                    interface: "x".into(),
                    slot: 0,
                    component: None,
                },
            )
            .unwrap();
        let a = arena.not(x).unwrap();
        record(&arena, |t| t.input_keys(a, a + 1));
        let second = if named { arena.not(x).unwrap() } else { a };
        let b = arena.ite(a, second, x).unwrap();
        let c = arena.ite(b, b, x).unwrap();
        // 用合成来源标签检查相同 not 归并后只记入 Shared。
        record(&arena, |t| t.lookup(a + 1, &arena.nodes));
        let root = if named {
            let d = arena.ite(b, x, b).unwrap();
            arena.and(&[c, d]).unwrap()
        } else {
            arena.not(c).unwrap()
        };
        compact::render(arena, root, PLAN.compact).map(|v| v.0)
    })
}

#[test]
fn repeated_inline_and_two_output_checks() {
    use super::{QueryError, QueryResource};

    // a 的直接引用数是 2，实际写 4 次。长度依次 8、26、62、68，另有 43 + 24 + 22。
    let (success, report) = small_graph(157, false);
    let expected = concat!(
        "(set-logic QF_UFLIA)\n(declare-sort Text 0)\n(declare-const s0 Bool)\n",
        "(assert (not (ite (ite (not s0) (not s0) s0) (ite (not s0) (not s0) s0) s0)))\n",
        "(check-sat)\n"
    );
    assert_eq!(success.unwrap(), expected.as_bytes());
    assert_eq!(report.accepted, 157);
    assert_eq!(report.uses[InputKey as usize], 2);
    assert_eq!(report.expressions, [32, 0, 30, 6, 0]);
    assert_eq!(
        (report.preamble, report.declarations, report.tail),
        (43, 24, 90)
    );
    for (limit, cause) in [
        (
            67,
            Stop::Expression {
                node: 6,
                length: 68,
            },
        ),
        (
            156,
            Stop::Output {
                block: Block::Tail,
                length: 90,
            },
        ),
    ] {
        let (result, partial) = small_graph(limit, false);
        assert_eq!(
            result.unwrap_err(),
            QueryError::ResourceLimit {
                resource: QueryResource::OutputBytes,
                obligation: "sha256:hand-example".into()
            }
        );
        assert_eq!(partial.stop, Some(cause));
        assert_eq!(partial.accepted, 67);
        assert_eq!(partial.expressions, [0; 5]);
    }
}

#[test]
fn shared_definition_is_charged_only_once_and_only_if_accepted() {
    let (result, report) = small_graph(175, true);
    let expected = concat!(
        "(set-logic QF_UFLIA)\n(declare-sort Text 0)\n(declare-const s0 Bool)\n",
        "(define-fun d0 () Bool (ite (not s0) (not s0) s0))\n",
        "(assert (and (ite d0 d0 s0) (ite d0 s0 d0)))\n(check-sat)\n"
    );
    assert_eq!(result.unwrap(), expected.as_bytes());
    assert_eq!(report.accepted, 175);
    assert_eq!(report.expressions, [0, 0, 24, 21, 16]);
    assert_eq!(report.wrappers, [0, 0, 25, 0, 0]);
    assert_eq!(report.definition_bytes, 51);
    let (error, partial) = small_graph(117, true);
    assert!(error.is_err());
    assert_eq!(partial.accepted, 67);
    assert_eq!(partial.definition_bytes, 0);
    assert_eq!(
        partial.stop,
        Some(Stop::Output {
            block: Block::Definition {
                node: 4,
                source: Payload,
                number: 0,
                expression: 26
            },
            length: 51,
        })
    );
}

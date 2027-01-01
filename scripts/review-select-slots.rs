// 仅编入临时副本的 query::tests。试算只返回渲染结果，不能构成 EncodedQuery。
use super::*;
use crate::{
    offline_review_limits::PLAN,
    query::{
        encode::Encoder,
        layout::Data,
        render_trace::{Report, measure},
    },
    surface,
};
use std::fs;

impl Encoder<'_> {
    // Python 先核对单输入、量化层、键的完整直接投影和输出槽来源。
    // 这里只比较原始自由项身份，绝不比较恰好相同的输入值。
    pub(in crate::query) fn same_slot(&mut self, output: &Data, key: &Data) -> Result<bool> {
        // 研究账本按每对槽两次读取单列、比较索引、选择条件等收八步。
        self.arena.compact.as_mut().unwrap().work(8)?;
        let [a] = self.layouts.slice(output) else {
            panic!("输出键非单列")
        };
        let [b] = self.layouts.slice(key) else {
            panic!("查找键非单列")
        };
        let same = a == b;
        self.pairs += 1;
        self.kept += usize::from(same);
        Ok(same)
    }
}

fn report(name: &str, r: &Report) {
    let sum = |a: &[usize]| a.iter().sum::<usize>();
    let u = r.rendering;
    let defs = sum(&r.definitions);
    let expr = sum(&r.expressions);
    let wrappers = sum(&r.wrappers);
    assert_eq!(r.accepted, r.framing + expr + wrappers);
    assert_eq!((r.preamble, r.declarations, r.symbols), (43, 15_226, 601));
    println!(
        "{name} bytes={} framing={} expressions={expr} wrappers={wrappers} definitions={defs} \
         refs={} ref_bytes={} reached={} uses={} int_ite={} shared={} nodes={} edges={} \
         cells={} work={} temporary={} depth={} digits={} free={}",
        r.accepted,
        r.framing,
        r.refs,
        r.ref_bytes,
        sum(&r.reachable),
        sum(&r.uses),
        r.integer_payloads,
        r.reachable[4],
        u.normalized_nodes,
        u.normalized_edges,
        u.scratch_cells,
        u.work_steps,
        u.temporary_bytes,
        u.dag_depth,
        u.integer_digits,
        r.free_digest,
    );
}

fn run(name: &str, baseline: bool) {
    let dir = root().join("trials").join(name);
    let source = fs::read_to_string(dir.join("select.rax")).unwrap();
    let p = surface::compile(&source).unwrap();
    let doc = p.document();
    let set = p.obligations();
    if !baseline {
        assert!(fs::read(dir.join("eligible.ir")).unwrap() == doc.canonical_bytes());
        assert!(fs::read(dir.join("p2")).unwrap() == set.canonical_bytes());
    }
    let limits = PLAN.solver.query.with_compact(PLAN.compact);
    assert_eq!(
        (limits.base.max_input_slots, limits.base.max_output_bytes),
        (100, 1 << 20)
    );
    let profile = QueryProfile::MapFilterV0_5;
    let generator = GeneratorIdentity::new(&raw_digest(include_bytes!(
        "../../../examples/offline_review/main.rs"
    )))
    .unwrap();
    let ir = json::parse(doc.canonical_bytes(), limits.base.ir_json).unwrap();
    let mut targets = Vec::new();
    for t in set.obligations() {
        let loc = p.locate(&source, doc.document_id(), t.id()).unwrap();
        // 只选本次保证和同契约内两处范围，不按 P2 排序猜测位置。
        let subject = t.subject(limits.base.ir_json).unwrap();
        if let crate::obligations::ObligationSubject::Contract { id, .. } = subject
            && matches!(
                t.kind(),
                ObligationKind::NumericRange | ObligationKind::ContractGuarantee
            )
        {
            targets.push((loc.line, t, id));
        }
    }
    targets.sort_by_key(|x| x.0);
    assert_eq!(
        targets.iter().map(|x| x.0).collect::<Vec<_>>(),
        [19, 24, 25]
    );
    assert!(targets.iter().all(|x| x.2 == targets[0].2));
    if baseline {
        fs::write(dir.join("ir"), doc.canonical_bytes()).unwrap();
        fs::write(dir.join("p2"), set.canonical_bytes()).unwrap();
        fs::write(
            dir.join("ids"),
            targets
                .iter()
                .map(|x| x.1.id())
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap();
        if name != "correct" {
            return;
        }
    }
    for (line, t, _) in targets {
        let id = t.id();
        let definition = json::parse(t.canonical_definition(), limits.base.ir_json).unwrap();
        let (normal, before) = measure(id, || {
            encode_query(profile, doc, set, id, &generator, limits)
        });
        if baseline {
            report(&format!("original/{line}"), &before);
            if line == 19 {
                assert!(matches!(normal, Err(QueryError::ResourceLimitAtStage {
                    resource: QueryResource::OutputBytes, stage: QueryStage::Rendering, obligation
                }) if obligation == id));
                assert_eq!(
                    (before.accepted, before.integer_payloads),
                    (1_048_528, 20_000)
                );
            } else {
                let query = normal.unwrap();
                assert_eq!(query.bytes().len(), 557_363);
                fs::write(dir.join(format!("original-{line}")), query.bytes()).unwrap();
            }
            continue;
        }
        let ((bytes, symbols, usage, compact), after) = measure(id, || {
            let (arena, root) =
                encode::study(profile, doc, &ir, &definition, t.kind(), id, limits).unwrap();
            compact::render(arena, root, PLAN.compact).unwrap()
        });
        assert!(after.stop.is_none());
        assert_eq!(before.free_digest, after.free_digest);
        assert_eq!(after.free_digest, raw_digest(&symbol_list(&symbols)));
        let mut base = usage;
        base.output_bytes = before.base.output_bytes;
        assert_eq!(base, before.base);
        assert_eq!(usage.output_bytes, bytes.len());
        assert_eq!(compact, after.rendering);
        assert_eq!(
            after.construction.work_steps,
            before.construction.work_steps + 8 * 20_000
        );
        assert_eq!(
            after.construction.scratch_cells,
            before.construction.scratch_cells
        );
        assert_eq!(
            after.construction.temporary_bytes,
            before.construction.temporary_bytes
        );
        assert!(bytes.len() <= limits.base.max_output_bytes);
        if line == 19 {
            assert!(after.integer_payloads <= 200);
        } else if name == "correct" {
            assert!(bytes.len() < 557_363);
        }
        match normal {
            Ok(query) => assert!(query.symbols() == symbols),
            Err(QueryError::ResourceLimitAtStage {
                resource: QueryResource::OutputBytes,
                stage: QueryStage::Rendering,
                obligation,
            }) if line == 19 && obligation == id => assert!(before.stop.is_some()),
            Err(error) => panic!("原版对照异常 {name}/{line} {error:?}"),
        }
        report(&format!("{name}/{line}"), &after);
        fs::write(dir.join(format!("study-{line}")), bytes).unwrap();
        let path = dir.join("symbols");
        if line == 19 {
            fs::write(path, symbol_list(&symbols)).unwrap();
        } else {
            assert!(fs::read(path).unwrap() == symbol_list(&symbols));
        }
    }
}

#[test]
fn export_originals() {
    for name in fs::read_to_string(root().join("trials/names"))
        .unwrap()
        .lines()
    {
        run(name, true);
    }
}

#[test]
fn render_candidates() {
    for name in fs::read_to_string(root().join("trials/names"))
        .unwrap()
        .lines()
    {
        run(name, false);
    }
}

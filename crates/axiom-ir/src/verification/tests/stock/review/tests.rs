use super::*;
use crate::{
    json,
    replay::{get, text},
};
use std::collections::BTreeSet;

// 只检查本测试刚刚生成的固定 Markdown 布局。复核外部目录时不解析其链接。
pub(super) fn links(page: &str) -> impl Iterator<Item = &str> {
    page.split("](")
        .skip(1)
        .map(|tail| tail.split_once(')').unwrap().0)
}

#[test]
fn every_link_resolves_to_the_right_input_candidate_and_obligation() {
    check_links(&stock_review());
}

pub(super) fn check_links(review: &Review) {
    let page = |name: &str| std::str::from_utf8(&review.files[name]).unwrap();
    let mut reached = BTreeSet::from([INDEX]);
    let index: Vec<_> = links(page(INDEX)).collect();
    assert_eq!(index.len(), 7);
    assert_eq!(index[6], "change.txt");
    reached.extend(index.iter().copied());
    for (i, (name, source)) in [
        ("input.md", "stock-value-equality"),
        ("mismatch.md", "stock-value-equality"),
        ("fixed.md", "stock-value-fixed"),
    ]
    .into_iter()
    .enumerate()
    {
        let (doc, set, original) = hand(source);
        let world = if i == 0 {
            selected(&original, &[0, 0])
        } else {
            original
        };
        assert_eq!(index[2 * i], name);
        let targets: Vec<_> = links(page(name)).collect();
        reached.extend(targets.iter().copied());
        assert_eq!(targets.len(), 4 + set.obligations().len());
        assert_eq!(targets[0], INDEX);
        for (&link, expected) in
            targets[1..4]
                .iter()
                .zip([doc.canonical_bytes(), set.canonical_bytes(), &world])
        {
            assert_eq!(review.files[link], expected);
        }
        let mut observations = 0;
        for (&link, target) in targets[4..].iter().zip(set.obligations()) {
            let bytes = &review.files[link];
            if target.kind() == ObligationKind::IrStructure {
                assert_eq!(bytes, doc.canonical_bytes());
                continue;
            }
            let record = json::parse(bytes, replay_limits().ir_json).unwrap();
            let binding = get(&record, "binding");
            assert_eq!(text(binding, "obligation"), target.id());
            assert_eq!(text(binding, "ir_artifact"), set.ir_artifact());
            assert_eq!(text(binding, "ir_document_digest"), doc.document_id());
            assert_eq!(
                text(binding, "obligation_set_artifact"),
                set.artifact_digest()
            );
            if target.kind() == ObligationKind::ContractGuarantee {
                assert_eq!(link, index[2 * i + 1]);
            }
            if text(&record, "format") == crate::replay::REPLAY_ARTIFACT {
                check_target_replay(
                    bytes,
                    ReplayProfile::MapFilterV0_1,
                    ReplayInput {
                        document: &doc,
                        obligations: &set,
                        obligation_id: target.id(),
                        generator: &generator(),
                        world: ReplayWorldInput::Provided(&world),
                    },
                    replay_limits(),
                )
                .unwrap();
                observations += 1;
            }
        }
        assert_eq!(observations, 7);
    }
    assert_eq!(reached, review.files.keys().map(String::as_str).collect());
    for (path, bytes) in &review.files {
        if let Some(hex) = path.strip_suffix(".jcs") {
            assert_eq!(raw_digest(bytes), format!("sha256:{hex}"));
        }
    }
}

#[test]
fn observations_from_other_inputs_targets_and_implementations_are_rejected() {
    let (doc, set, world) = hand("stock-value-equality");
    let duplicate = selected(&world, &[0, 0]);
    let other_world = preview("value-equality", &duplicate);
    let other_program = preview("value-fixed", &world);
    let current = preview("value-equality", &world);
    let mut targets = current
        .pending_targets()
        .filter(|(o, _)| o.kind() == ObligationKind::RowCoverage);
    let (coverage, a) = targets.next().unwrap();
    let (_, b) = targets.next().unwrap();
    assert_eq!(
        a.replay.observation.outcome(),
        b.replay.observation.outcome()
    );
    for (id, foreign) in [
        (guarantee(&set), observed(&other_world)),
        (guarantee(&set), observed(&other_program)),
        (coverage.id(), &b.replay),
    ] {
        assert!(matches!(
            check_target_replay(
                foreign.observation.canonical_bytes(),
                ReplayProfile::MapFilterV0_1,
                ReplayInput {
                    document: &doc,
                    obligations: &set,
                    obligation_id: id,
                    generator: &generator(),
                    world: ReplayWorldInput::Provided(&world)
                },
                replay_limits()
            ),
            Err(ReplayError::NonCanonicalObservation { .. })
        ));
    }
}

#[test]
#[should_panic(expected = "nonpublic preview")]
fn nonpublic_material_is_refused_before_collecting_originals() {
    let (_, _, world) = hand("stock-value-sensitive");
    Review::default().case(&preview("value-sensitive", &world), "hidden.md", "hidden");
}

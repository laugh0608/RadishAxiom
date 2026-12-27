//! 正式扫描和附加展示分段计量。保留只看扫描的对照，算法见 replay/conflict/scan.rs。
use super::*;

#[test]
fn only_source_previews_receive_a_report_and_both_stages_use_the_same_pair() {
    use crate::replay::{ReplayInput, ReplayProfile, ReplayWorldInput, diagnose_target};
    let p = compile(REPAIR).unwrap();
    let rows = br#"{"trips":[
        {"id":"A","service":"C","depart":"72","gap":"5","lead":"5","buffer":"1"},
        {"id":"B","service":"C","depart":"70","gap":"3","lead":"5","buffer":"2"}]}"#;
    let world = p.input_world(rows).unwrap();
    let raw = diagnose_target(
        ReplayProfile::MapFilterV0_1,
        ReplayInput {
            document: p.document(),
            obligations: p.obligations(),
            obligation_id: p.guarantee().unwrap().id(),
            generator: &generator(),
            world: ReplayWorldInput::Provided(&world),
        },
        limits(),
    )
    .unwrap();
    assert!(raw.conflict.is_none());
    let (r, scan) = compare(&p, &world, limits(), true);
    let (shown, full) = inspect(&p, &world, limits());
    assert_eq!(
        raw.observation.canonical_bytes(),
        shown.observation.canonical_bytes()
    );
    assert_eq!(r.diagnosis, raw.diagnosis);
    assert_eq!(shown.diagnosis, RowDiagnosis::Unavailable);
    assert_eq!(scan.outcome, full.outcome);
    assert!(matches!(full.outcome, Outcome::Pair(_)));
    assert!(full.total.path_bytes > scan.total.path_bytes);
    assert!(full.total.value_cells > scan.total.value_cells);
    assert!(full.total.evaluation_steps > scan.total.evaluation_steps);
    assert_eq!(full.total.comparisons, scan.total.comparisons);
    assert_eq!(full.total.digit_work, scan.total.digit_work);
    assert_eq!(full.total.text_bytes, scan.total.text_bytes + 4);
    assert_eq!(
        full.total.output_bytes,
        scan.total.output_bytes + full.display.len()
    );
}

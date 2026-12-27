use super::*;
use crate::surface::Compiled;

pub(super) fn world(name: &str) -> Vec<u8> {
    compile(&source("original"))
        .unwrap()
        .input_world(rows(name).as_bytes())
        .unwrap()
}

pub(super) fn preview<'a>(doc: &CanonicalDocument, w: &'a [u8]) -> VerificationPreview<'a> {
    preview_verification(
        doc.canonical_bytes(),
        w,
        &generator(),
        None,
        preview_limits(),
    )
    .unwrap()
}

// 对照组在探针关闭时独立运行一次，不给试验组提供观察或输出。
pub(super) fn trial<'a>(
    left: &VerificationPreview<'_>,
    candidate: &CanonicalDocument,
    w: &'a [u8],
    cap: Caps,
) -> (VerificationPreview<'a>, Review<Report>) {
    let before = EVALUATIONS.get();
    let reference = preview(candidate, w);
    let between = EVALUATIONS.get();
    let (right, result) = probe(
        left,
        candidate.canonical_bytes(),
        w,
        &generator(),
        preview_limits(),
        cap,
    )
    .unwrap();
    let after = EVALUATIONS.get();
    let expected = reference
        .pending_targets()
        .filter(|(_, p)| {
            matches!(
                p.replay.observation.outcome(),
                ReplayOutcome::TargetViolated | ReplayOutcome::TargetNotViolated
            )
        })
        .count();
    assert_eq!(between - before, expected);
    assert_eq!(after - between, expected);
    assert_eq!(
        reference.total_artifact_bytes(),
        right.total_artifact_bytes()
    );
    assert_eq!(reference.to_string(), right.to_string());
    assert_eq!(
        reference.pending_targets().count(),
        right.pending_targets().count()
    );
    for ((a, x), (b, y)) in reference.pending_targets().zip(right.pending_targets()) {
        assert_eq!(a, b);
        let (x, y) = (&x.replay, &y.replay);
        assert_eq!(
            x.observation.canonical_bytes(),
            y.observation.canonical_bytes()
        );
        assert_eq!(x.observation.usage(), y.observation.usage());
        assert_eq!(x.usage, y.usage);
        assert_eq!(x.diagnosis, y.diagnosis);
        assert_eq!(x.reason, y.reason);
        assert_eq!(x.rejected_assumption, y.rejected_assumption);
        assert_eq!(x.excluded_by_filter, y.excluded_by_filter);
    }
    if let Err(stop) = &result
        && left.world_bytes() == w
    {
        comparison::assert_original_only(left, &reference, &right, &result, stop);
    }
    (right, result)
}

pub(super) fn program(name: &str) -> Compiled {
    compile(&source(name)).unwrap()
}

pub(super) fn check(old: &str, new: &str, w: &[u8]) -> Review<Report> {
    let old = compile(old).unwrap();
    let candidate = compile(new).unwrap();
    let left = preview(old.document(), w);
    trial(&left, candidate.document(), w, caps()).1
}

#[test]
fn seven_programs_on_five_worlds_match_the_independent_matrix() {
    let mut counts = [0; 4];
    let mut observations = 0;
    for (name, cells) in trips::MATRIX {
        let original = program(if name == "only-gate" {
            "repair"
        } else {
            "original"
        });
        let candidate = program(name);
        assert_eq!(trips::CASES.len(), cells.split_whitespace().count());
        for (case, cell) in trips::CASES.into_iter().zip(cells.split_whitespace()) {
            let w = world(case);
            let left = preview(original.document(), &w);
            let (right, result) = trial(&left, candidate.document(), &w, caps());
            observations += right.pending_targets().count();
            let (_, p) = binding::targets(&right).next().unwrap();
            let code = match (p.replay.observation.outcome(), p.replay.reason) {
                (ReplayOutcome::TargetNotViolated, None) => "0",
                (ReplayOutcome::TargetViolated, Some("false")) => "1",
                (ReplayOutcome::PreRejected, Some("false")) => "2",
                result => panic!("{result:?}"),
            };
            let rechecked = match result {
                Ok(report) => {
                    let (section, work) = report.section(&left, &right, usize::MAX).unwrap();
                    assert_eq!(work.output_bytes, section.len());
                    match report.single() {
                        Finding::Holds => {
                            counts[0] += 1;
                            "P"
                        }
                        Finding::False(_) => {
                            counts[1] += 1;
                            counts[2] += usize::from(code == "0");
                            "F"
                        }
                        other => panic!("{other:?}"),
                    }
                }
                Err(Stop::CandidateExcluded) => {
                    counts[3] += 1;
                    "-"
                }
                other => panic!("{other:?}"),
            };
            assert_eq!(format!("{code}{rechecked}"), cell, "{name} {case}");
        }
    }
    assert_eq!(counts, [5, 25, 4, 5]);
    assert_eq!(observations, 265);
}

#[test]
fn deleted_equality_still_checks_the_original_warning_on_c() {
    let original = program("misbound");
    let candidate = program("deleted-warn");
    let w = world("ABC");
    let left = preview(original.document(), &w);
    let (right, outcome) = trial(&left, candidate.document(), &w, caps());
    let report = outcome.unwrap();
    assert_eq!(
        binding::targets(&right)
            .next()
            .unwrap()
            .1
            .replay
            .observation
            .outcome(),
        ReplayOutcome::TargetNotViolated
    );
    let Finding::False(RowDiagnosis::Explained(row)) = report.single() else {
        panic!("{report:?}");
    };
    assert_eq!(row.obligation, original.guarantee().unwrap().id());
    assert_ne!(row.obligation, candidate.guarantee().unwrap().id());
    assert_eq!(row.contract, report.entries[0].source.goal.contract);
    assert_eq!(row.key, "C");
    assert_eq!(row.conjunct_index, Some(1));
    assert_eq!(
        row.reference.as_ref().unwrap().state,
        ReferenceState::Hit { key: "C".into() }
    );
    let RowIssue::ValueMismatch {
        field,
        expected,
        actual,
        ..
    } = &row.issue
    else {
        panic!("{row:?}")
    };
    assert_eq!(
        (field.as_str(), expected.as_str(), actual.as_str()),
        ("warn", "78", "82")
    );
    let ab = check(&source("misbound"), &source("deleted-warn"), &world("AB")).unwrap();
    assert_eq!(ab.single(), &Finding::Holds);
}

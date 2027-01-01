use super::{
    FromField::{Constant, Rename, Same},
    *,
};
use crate::{
    declarations::{Field, Label},
    replay::{ReplayError, ReplayStage, tests::limits},
    surface::compile,
};

const TALLY: &str = include_str!("../../../../examples/rax/review/tally.rax");
const SELECT: &str = include_str!("../../../../examples/rax/review/select.rax");
const RENAMED: Mapping<'_> = &[
    ("bucket", Same("bucket")),
    ("calls", Rename("calls_total")),
    ("first", Constant("1")),
    ("minimum", Constant("2")),
    ("normal", Same("normal")),
];

fn budget() -> Budget {
    let mut b = Budget::new(limits());
    b.stage = ReplayStage::Diagnosis;
    b
}

#[test]
fn resolve_in_receiver_order_and_charge_only_explicit_rename_searches() {
    let original = compile(TALLY).unwrap();
    let changed = compile(&TALLY.replace("calls", "calls_total")).unwrap();
    let receiver = compile(SELECT).unwrap();
    let mut inspect = budget();
    let before = Shape::get(&original, false, "summary", &mut inspect).unwrap();
    let after = Shape::get(&changed, false, "summary", &mut inspect).unwrap();
    let to = Shape::get(&receiver, true, "summary", &mut inspect).unwrap();

    let mut same = RENAMED.to_vec();
    same[1].1 = Same("calls");
    let mut old = budget();
    assert_eq!(check_mapping(&before, &to, &same, &mut old).unwrap(), same);
    assert_eq!(old.usage.comparisons, 5 * (5 + 3));
    assert_eq!(old.usage.evaluation_steps, 5);
    assert_eq!(old.usage.value_cells, 5 + 2);
    assert_eq!(
        check_mapping(&after, &to, &same, &mut budget()),
        Err(Error::Binding)
    );

    let mut reversed = RENAMED.to_vec();
    reversed.reverse();
    let mut exact = budget();
    let expected = old.usage.comparisons + 3 + 5 + 1 + 1;
    exact.limits.comparisons = expected;
    assert_eq!(
        check_mapping(&after, &to, &reversed, &mut exact).unwrap(),
        RENAMED
    );
    assert_eq!(exact.usage.comparisons, expected);
    let mut short = budget();
    short.limits.comparisons = expected - 1;
    assert_eq!(
        check_mapping(&after, &to, RENAMED, &mut short),
        Err(Error::Replay(ReplayError::ResourceLimit {
            stage: ReplayStage::Diagnosis,
            resource: R::Comparisons,
        }))
    );
}

#[test]
fn no_shadowing_dropping_or_second_rename_even_without_rows() {
    let changed = compile(&TALLY.replace("calls", "calls_total")).unwrap();
    let twice = compile(
        &TALLY
            .replace("calls", "calls_total")
            .replace("normal", "ordinary_total"),
    )
    .unwrap();
    let receiver = compile(SELECT).unwrap();
    let mut inspect = budget();
    let from = Shape::get(&changed, false, "summary", &mut inspect).unwrap();
    let another = Shape::get(&twice, false, "summary", &mut inspect).unwrap();
    let to = Shape::get(&receiver, true, "summary", &mut inspect).unwrap();

    for (index, wrong) in [
        (0, Rename("bucket")),
        (1, Same("calls_total")),
        (1, Rename("normal")),
        (1, Rename("missing")),
        (1, Constant("0")),
        (4, Rename("calls_total")),
        (4, Constant("1")),
    ] {
        let mut map = RENAMED.to_vec();
        map[index].1 = wrong;
        assert_eq!(
            check_mapping(&from, &to, &map, &mut budget()),
            Err(Error::Binding)
        );
    }
    let mut map = RENAMED.to_vec();
    map[4].1 = Rename("ordinary_total");
    assert_eq!(
        check_mapping(&another, &to, &map, &mut budget()),
        Err(Error::Binding)
    );
    map[4] = map[1];
    assert_eq!(
        check_mapping(&from, &to, &map, &mut budget()),
        Err(Error::Binding)
    );
}

#[test]
fn alias_cannot_change_type_range_label_or_key() {
    let changed = compile(&TALLY.replace("calls", "calls_total")).unwrap();
    let receiver = compile(SELECT).unwrap();
    let mut inspect = budget();
    let from = Shape::get(&changed, false, "summary", &mut inspect).unwrap();
    let to = Shape::get(&receiver, true, "summary", &mut inspect).unwrap();
    let count = |lower, upper| ValueType::Int {
        lower: Integer::parse(lower).unwrap(),
        upper: Integer::parse(upper).unwrap(),
    };
    let change = |columns: &[Field], name: &str, ty: ValueType, label: Label| {
        let mut fields = columns.to_vec();
        let field = fields.iter_mut().find(|f| f.name == name).unwrap();
        field.value_type = ty;
        field.label = label;
        fields
    };
    for (source, dest, label) in [
        (count("0", "100"), count("0", "100"), Label::Sensitive),
        (count("1", "100"), count("0", "100"), Label::Public),
        (count("0", "100"), count("0", "99"), Label::Public),
        (ValueType::Text, count("0", "100"), Label::Public),
        (ValueType::Text, ValueType::Text, Label::Public),
    ] {
        let left = Shape {
            table: from.table,
            fields: &change(from.fields, "calls_total", source, label),
        };
        let right = Shape {
            table: to.table,
            fields: &change(to.fields, "calls", dest, Label::Public),
        };
        assert_eq!(
            check_mapping(&left, &right, RENAMED, &mut budget()),
            Err(Error::Binding)
        );
    }
    let mut left = from.table.clone();
    let mut right = to.table.clone();
    left.primary_key = vec!["calls_total".into()];
    right.primary_key = vec!["calls".into()];
    let a = Shape {
        table: &left,
        fields: from.fields,
    };
    let b = Shape {
        table: &right,
        fields: to.fields,
    };
    assert_eq!(
        check_mapping(&a, &b, RENAMED, &mut budget()),
        Err(Error::Binding)
    );
}

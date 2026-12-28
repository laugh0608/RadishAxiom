//! 身份核对实现见 replay/original_guarantees/binding.rs。这里用两套生成器交叉复核。
use super::{cases::*, *};
pub(super) use crate::replay::original_guarantees::binding::{Binding, goals, targets};

#[test]
fn changing_only_the_generator_preserves_the_goals_but_invalidates_each_observation() {
    let w = world("ABC");
    let doc = isolation::two_guarantees();
    let ir = doc.canonical_bytes();
    let first = generator();
    let second = GeneratorIdentity::new(&raw_digest(b"other entry")).unwrap();
    let preview = |g| preview_verification(ir, &w, g, None, preview_limits()).unwrap();
    let a = preview(&first);
    let b = preview(&second);
    let parser = caps().work.ir_json;
    let old = goals(&a, parser).unwrap();
    let new = goals(&b, parser).unwrap();
    assert_eq!((old.len(), new.len()), (2, 2));
    for (before, after) in old.iter().zip(&new) {
        assert_eq!(before.goal, after.goal);
        assert_eq!(before.ir, after.ir);
        assert_eq!(before.obligations, after.obligations);
        assert_eq!(before.world, after.world);
        assert_ne!(before.generator, after.generator);
        assert_ne!(before.observation, after.observation);
    }
    let (_, result) = probe(&a, ir, &w, &first, preview_limits(), caps()).unwrap();
    let original = result.unwrap();
    original.validate(&a, &a).unwrap();
    for (left, right) in [(&a, &b), (&b, &a), (&b, &b)] {
        assert_eq!(original.validate(left, right), Err(Stop::Binding));
    }
    let (right, refreshed) = probe(&b, ir, &w, &second, preview_limits(), caps()).unwrap();
    refreshed.unwrap().validate(&b, &right).unwrap();
}

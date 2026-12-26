//! 直接手写符号输入。对照手算绑定，独立于编辑样例的生成过程。
use super::super::tests::greet_candidate;
use super::*;

const GREET: &str = r#"{"functions":[
  {"role":"helper","symbol":"greet","params":[{"symbol":"name","type":"Text"}],
   "result":"Text","effects":[],"locals":[{"symbol":"prefix","value":[{"text":"Hello "}]}],
   "return":[{"slot":"prefix"},{"slot":"name"}]},
  {"role":"main","symbol":"main","params":[],"result":"Text","effects":[],"ensures":"Hello World",
   "locals":[{"symbol":"who","value":[{"text":"World"}]}],
   "return":[{"call":"greet","args":[[{"slot":"who"}]]}]}
]}"#;

fn reject(input: &str, expected: &str) {
    let Failure::Static { path, reason } = parse_symbols(input.as_bytes()).unwrap_err() else {
        panic!("应在符号静态检查阶段拒绝")
    };
    assert_eq!(path, expected, "{reason}");
}

#[test]
fn symbolic_and_positional_inputs_share_a_candidate_not_sites() {
    let bytes = GREET.as_bytes();
    let positional = super::tests::GREET.as_bytes();
    assert!(matches!(parse(bytes), Err(Failure::Static { .. })));
    assert!(matches!(
        parse_symbols(positional),
        Err(Failure::Static { .. })
    ));
    let b = parse_symbols(bytes).unwrap();
    let a = parse(positional).unwrap();
    assert_eq!(b.candidate, greet_candidate());
    assert_eq!(b.candidate, a.candidate);
    assert_eq!(
        b.evaluate(bytes),
        Ok(Outcome::Satisfied("Hello World".into()))
    );
    let (view, projected) = b.view(bytes).unwrap();
    assert_eq!(projected.candidate, b.candidate);
    assert_eq!(projected.view(&view).unwrap(), view);
    assert_eq!(b.digest, raw_digest(bytes));
    assert_ne!(a.digest, b.digest);
    assert_eq!(
        b.locate(bytes, a.targets().next().unwrap()),
        Err(Failure::Stale)
    );
    let call = b
        .targets()
        .find(|t| t.site.goal == TextGoal::Call(0))
        .unwrap();
    let site = b.locate(bytes, call).unwrap();
    assert_eq!(site.path, "/functions/1/return/0/call");
    assert_eq!(site.definition.as_deref(), Some("/functions/0"));
}

#[test]
fn distinct_functions_can_reuse_a_symbol_without_sharing_scope() {
    // main 的局部与 greet 的形参同名。两个位置均从各自的 0 开始。
    let renamed = GREET.replace("who", "name");
    let original = parse_symbols(GREET.as_bytes()).unwrap();
    let next = parse_symbols(renamed.as_bytes()).unwrap();
    assert_eq!(next.candidate, greet_candidate());
    assert_ne!(next.digest, original.digest);
    assert_eq!(original.evaluate(renamed.as_bytes()), Err(Failure::Stale));
    assert_eq!(
        next.locate(renamed.as_bytes(), original.targets().last().unwrap()),
        Err(Failure::Stale)
    );
    let diff = Original::Machine(&original, GREET.as_bytes())
        .compare(Original::Machine(&next, renamed.as_bytes()))
        .unwrap();
    assert!(!diff.guarantee_changed && !diff.implementation_changed);
    assert!(diff.old_meets_old && diff.new_meets_old && diff.new_meets_new);
}

#[test]
fn declarations_are_required_unique_and_checked_in_their_own_scope() {
    for (omitted, owner) in [
        (r#""symbol":"greet","#, "/functions/0"),
        (r#""symbol":"name","#, "/functions/0/params/0"),
        (r#""symbol":"prefix","#, "/functions/0/locals/0"),
    ] {
        reject(&GREET.replace(omitted, ""), owner);
    }
    for invalid in [
        "", "0", "a-b", "fn", "Text", "result", "main", "return", "println",
    ] {
        reject(
            &GREET.replace(r#""greet""#, &format!(r#""{invalid}""#)),
            "/functions/0/symbol",
        );
    }
    reject(
        &GREET.replace(r#""symbol":"main""#, r#""symbol":"start""#),
        "/functions/1/symbol",
    );
    let param = r#"{"symbol":"name","type":"Text"}"#;
    reject(
        &GREET.replace(param, &format!("{param},{param}")),
        "/functions/0/params/1/symbol",
    );
    reject(
        &GREET.replace(r#""name""#, r#""greet""#),
        "/functions/0/params/0/symbol",
    );
    // 解码后的 name 与已声明形参相同，main 的局部也不能遮蔽前面的函数。
    reject(
        &GREET.replace("prefix", r"\u006eame"),
        "/functions/0/locals/0/symbol",
    );
    reject(
        &GREET.replace("who", "greet"),
        "/functions/1/locals/0/symbol",
    );
}

#[test]
fn references_never_fall_back_to_ordinals_or_future_declarations() {
    for missing in ["0", "unknown", "main", "who"] {
        reject(
            &GREET.replace(r#""call":"greet""#, &format!(r#""call":"{missing}""#)),
            "/functions/1/return/0/call",
        );
    }
    for missing in ["0", "1", "prefix", "name", "greet"] {
        reject(
            &GREET.replace(r#""slot":"who""#, &format!(r#""slot":"{missing}""#)),
            "/functions/1/return/0/args/0/0/slot",
        );
    }
    let first = r#"{"role":"helper","symbol":"first","params":[],"result":"Text","effects":[],
        "locals":[],"return":[{"call":"greet","args":[[{"text":"x"}]]}]},"#;
    let forward = GREET.replace(r#""functions":["#, &format!(r#""functions":[{first}"#));
    reject(&forward, "/functions/0/return/0/call");
    reject(
        &forward.replace(r#""call":"greet""#, r#""call":"first""#),
        "/functions/0/return/0/call",
    );
    let duplicate = forward
        .replace(
            r#"{"call":"greet","args":[[{"text":"x"}]]}"#,
            r#"{"text":"x"}"#,
        )
        .replace("first", "greet");
    reject(&duplicate, "/functions/1/symbol");

    let early = GREET.replace(
        r#"{"text":"World"}"#,
        r#"{"call":"greet","args":[[{"slot":"who"}]]}"#,
    );
    reject(&early, "/functions/1/locals/0/value/0/args/0/0/slot");
}

#[test]
fn symbol_tables_cannot_expand_the_parameter_budget() {
    let params = (0..16)
        .map(|i| format!(r#"{{"symbol":"p{i}","type":"Text"}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let expanded = GREET.replace(
        r#"{"symbol":"name","type":"Text"}"#,
        &format!(r#"{{"symbol":"name","type":"Text"}},{params}"#),
    );
    reject(&expanded, "/functions/0/params/16");
}

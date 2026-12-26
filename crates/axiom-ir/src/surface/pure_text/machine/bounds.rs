//! 每次只跨过一项上限。机器输入、静态检查、求值和投影各自报告失败。
use super::*;
use crate::json::{JsonErrorKind, ResourceLimit};

const EMPTY: &str = r#"{"text":""}"#;
const SLOT: &str = r#"{"slot":"0"}"#;

fn helper(arity: usize, locals: &str, returned: &str) -> String {
    let params = vec![r#""Text""#; arity].join(",");
    format!(
        r#"{{"role":"helper","params":[{params}],"result":"Text","effects":[],
             "locals":[{locals}],"return":[{returned}]}}"#
    )
}

fn program(mut functions: Vec<String>, locals: &str, returned: &str) -> Vec<u8> {
    functions.push(format!(
        r#"{{"role":"main","params":[],"result":"Text","effects":[],"ensures":"",
             "locals":[{locals}],"return":[{returned}]}}"#
    ));
    format!(r#"{{"functions":[{}]}}"#, functions.join(",")).into_bytes()
}

fn locals(n: usize) -> String {
    vec![format!("[{EMPTY}]"); n].join(",")
}

fn call(index: usize) -> String {
    format!(r#"{{"call":"{index}","args":[]}}"#)
}

fn wrapped(term: &str, count: usize) -> String {
    (0..count).fold(term.to_owned(), |inner, _| {
        format!(r#"{{"call":"0","args":[[{inner}]]}}"#)
    })
}

fn json_limit(input: &[u8], limit: ResourceLimit, offset: usize) {
    let Failure::Json(err) = parse(input).unwrap_err() else {
        panic!("应在读取 JSON 时停止");
    };
    assert_eq!(err.kind, JsonErrorKind::ResourceLimit(limit));
    assert_eq!(err.offset, offset);
}

#[test]
fn json_limits_stop_before_static_checks() {
    let mut bytes = program(vec![], "", EMPTY);
    bytes.resize(65_536, b' ');
    parse(&bytes).unwrap();
    bytes.push(b' ');
    json_limit(&bytes, ResourceLimit::InputBytes, 65_536);

    // 根对象、成员名、外层数组共 3 个值。空数组占一个值，不能用作函数。
    let values = |n| format!(r#"{{"functions":[{}]}}"#, vec!["[]"; n].join(","));
    let exact = values(16_384 - 3);
    assert!(matches!(
        parse(exact.as_bytes()),
        Err(Failure::Static { .. })
    ));
    let over = values(16_385 - 3);
    json_limit(
        over.as_bytes(),
        ResourceLimit::Values,
        over.rfind('[').unwrap(),
    );

    // 深度只计容器。两组恰限输入均可读完 JSON，随后由结构检查拒绝。
    let depth = |n| format!("{}{}", "[".repeat(n), "]".repeat(n));
    assert!(matches!(
        parse(depth(128).as_bytes()),
        Err(Failure::Static { .. })
    ));
    json_limit(depth(129).as_bytes(), ResourceLimit::Nesting, 128);
}

#[test]
fn static_limits_apply_to_unused_definitions_and_nested_arguments() {
    let functions = |n: usize| program(vec![helper(0, "", EMPTY); n - 1], "", EMPTY);
    let params = |n| program(vec![helper(n, "", EMPTY)], "", EMPTY);
    let bindings = |n| program(vec![], &locals(n), EMPTY);
    let nesting = |n: usize| program(vec![helper(1, "", SLOT)], "", &wrapped(EMPTY, n - 1));
    // 最里层的字面量占一个表达式层级。
    for (limit, over, expected) in [
        (functions(32), functions(33), "包括 main 最多 32 个函数"),
        (params(16), params(17), "每个辅助函数最多 16 个参数"),
        (bindings(64), bindings(65), "每个函数最多 64 个局部变量"),
        (nesting(20), nesting(21), "文本表达式嵌套超过 20 层"),
    ] {
        let entry = parse(&limit).unwrap();
        assert_eq!(
            entry.evaluate(&limit),
            Ok(Outcome::Satisfied(String::new()))
        );
        entry.view(&limit).unwrap();
        let Failure::Static { reason, .. } = parse(&over).unwrap_err() else {
            panic!("应在静态检查时停止");
        };
        assert_eq!(reason, expected);
    }
}

fn eval_limit(exact: &[u8], over: &[u8], reason: &'static str) {
    assert_eq!(
        parse(exact).unwrap().evaluate(exact),
        Ok(Outcome::Satisfied(String::new()))
    );
    let failed = parse(over).unwrap();
    assert_eq!(failed.evaluate(over).err(), Some(Failure::Eval(reason)));
}

#[test]
fn unused_locals_count_toward_expression_and_cumulative_bytes() {
    let first = format!(r#"[{{"text":"{}"}}]"#, "x".repeat(32_768));
    let doubled =
        |suffix: &str| program(vec![], &format!("{first},[{SLOT},{SLOT}{suffix}]"), EMPTY);
    let extra = r#",{"text":"x"}"#;
    eval_limit(&doubled(""), &doubled(extra), "纯文本表达式结果超过 64 KiB");

    // 一次初始化和 31 次完整复制恰好用完 1 MiB，再追加一个字节。
    let copies = format!("{first}{}", format!(",[{SLOT}]").repeat(31));
    let cumulative = |suffix: &str| program(vec![], &copies, &format!("{EMPTY}{suffix}"));
    eval_limit(&cumulative(""), &cumulative(extra), "累计文本超过 1 MiB");
}

#[test]
fn empty_calls_consume_steps_and_dynamic_depth() {
    let steps = |n| {
        // 第 0 个函数花 2 步。此后每层花 2 × (上一层 + 1) 步。
        let mut functions = vec![helper(0, "", &format!("{EMPTY},{EMPTY}"))];
        for i in 0..14 {
            functions.push(helper(0, "", &[call(i), call(i)].join(",")));
        }
        // 第 14 个函数花 65,534 步，入口调用再花 1 步。
        program(
            functions,
            "",
            &format!("{}{}", call(14), format!(",{EMPTY}").repeat(n)),
        )
    };
    eval_limit(&steps(1), &steps(2), "纯文本求值步数超限");

    let depth = |n| {
        let mut functions = vec![helper(1, "", SLOT), helper(0, "", EMPTY)];
        for i in 1..=3 {
            functions.push(helper(0, "", &wrapped(&call(i), 15)));
        }
        // 入口及三段合法嵌套加末端调用，共 1 + 3 × 16 + n + 1 层。
        program(functions, "", &wrapped(&call(4), n))
    };
    eval_limit(&depth(14), &depth(15), "表达式求值深度超过 64 层");
}

fn project(input: &[u8]) -> Result<String, Failure> {
    let machine = parse(input).unwrap();
    assert_eq!(
        machine.evaluate(input),
        Ok(Outcome::Satisfied(String::new()))
    );
    machine.view(input).map(|(source, _)| source)
}

#[test]
fn projection_counts_escaped_bytes_separately_from_input_bytes() {
    let build = |width: usize| {
        // 投影将双向控制符转成六个 ASCII 字节。
        let value = "\u{202e}".repeat(width / 6) + &"x".repeat(width % 6);
        program(vec![], &format!(r#"[{{"text":"{value}"}}]"#), EMPTY)
    };
    let remaining = 65_536 - project(&build(0)).unwrap().len();
    assert_eq!(project(&build(remaining)).unwrap().len(), 65_536);
    assert_eq!(
        project(&build(remaining + 1)),
        Err(Failure::Projection(ProjectionError::Bytes))
    );
}

fn token_limit(extra: bool) -> Vec<u8> {
    // 每函数 13 个标记，保证 4 个，每条局部 4 个。32 × 13 + 4 + 1943 × 4 = 8192。
    let mut functions = vec![helper(0, &locals(64), EMPTY); 30];
    if extra {
        // 少一条局部、多一个形参、多一个拼接项，合计 -4 + 3 + 2 = 1。
        functions.push(helper(1, "", EMPTY));
        program(functions, &locals(22), &format!("{EMPTY},{EMPTY}"))
    } else {
        functions.push(helper(0, "", EMPTY));
        program(functions, &locals(23), EMPTY)
    }
}

#[test]
fn projection_must_also_fit_the_source_token_budget() {
    project(&token_limit(false)).unwrap();
    assert_eq!(
        project(&token_limit(true)),
        Err(Failure::Projection(ProjectionError::Reparse(
            "源码超过 8192 个标记"
        )))
    );
}

// 直接询问原读取器所需的最小预算，避免再实现一套键、容器和标量计数。
fn minimum(mut high: usize, fits: impl Fn(usize) -> bool) -> usize {
    assert!(fits(high));
    let mut low = 0;
    while low < high {
        let middle = low + (high - low) / 2;
        if fits(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

#[test]
fn measure_private_encoding_and_projection() {
    use crate::json;
    let cases = [
        ("empty", program(vec![], "", EMPTY)),
        ("greet", super::tests::GREET.as_bytes().to_vec()),
        ("params16", program(vec![helper(16, "", SLOT)], "", EMPTY)),
        ("locals64", program(vec![], &locals(64), EMPTY)),
        (
            "depth20",
            program(vec![helper(1, "", SLOT)], "", &wrapped(EMPTY, 19)),
        ),
        (
            "functions32",
            program(vec![helper(0, "", EMPTY); 31], "", EMPTY),
        ),
        ("tokens8192", token_limit(false)),
    ];
    for (name, input) in cases {
        let machine = parse(&input).unwrap();
        let expected = if name == "greet" { "Hello World" } else { "" };
        assert_eq!(
            machine.evaluate(&input),
            Ok(Outcome::Satisfied(expected.into()))
        );
        let (view, _) = machine.view(&input).unwrap();
        let values = minimum(LIMITS.max_values, |max_values| {
            json::parse(
                &input,
                JsonLimits {
                    max_values,
                    ..LIMITS
                },
            )
            .is_ok()
        });
        let depth = minimum(LIMITS.max_nesting, |max_nesting| {
            json::parse(
                &input,
                JsonLimits {
                    max_nesting,
                    ..LIMITS
                },
            )
            .is_ok()
        });
        println!(
            "{name} input={} values={values} depth={depth} view={}",
            input.len(),
            view.len()
        );
    }
}

//! 受控编辑实验。完整原件从任务构造，判断依据由 cases 单独手写。
use super::super::{Term, TextOutcome};
use super::*;
use crate::surface::{Diagnostic, Entry, compile_entry};

mod cases;
mod inputs;

use cases::{
    ADA, EDITS, EQUAL,
    Form::{self, *},
    Group, WORLD,
};
use inputs::{Layout, Route, USES};

const ROUTES: [Route; 3] = [Route::A, Route::B, Route::Rax];

enum Read {
    Json(Machine),
    Source(TextEntry),
}

#[derive(Debug, PartialEq, Eq)]
struct Rejected {
    site: String,
    reason: &'static str,
}

fn read(route: Route, raw: &str) -> Result<Read, Rejected> {
    let result = match route {
        Route::A => parse(raw.as_bytes()),
        Route::B => parse_symbols(raw.as_bytes()),
        Route::Rax => {
            return match compile_entry(raw) {
                Ok(Entry::Text(program)) => Ok(Read::Source(program)),
                Ok(_) => panic!("纯函数不应进入表路径"),
                Err(err) => {
                    let diagnostic = err.downcast_ref::<Diagnostic>().unwrap();
                    Err(Rejected {
                        site: raw[diagnostic.bytes.clone()].into(),
                        reason: diagnostic.message,
                    })
                }
            };
        }
    };
    match result {
        Ok(program) => Ok(Read::Json(program)),
        Err(Failure::Static { path, reason }) => Err(Rejected { site: path, reason }),
        Err(other) => panic!("实验原件不得出现其他失败 {other:?}"),
    }
}

impl Read {
    fn original<'a>(&'a self, raw: &'a str) -> Original<'a> {
        match self {
            Self::Json(m) => Original::Machine(m, raw.as_bytes()),
            Self::Source(s) => Original::Source(s, raw),
        }
    }

    // 两个调用分别核对原件上的使用位置和定义，不能用投影的行号替代。
    fn check_sites(&self, raw: &str, form: Form, expected: &Candidate) {
        let main = expected.functions.len() - 1;
        let [
            Term::Call {
                function: outer,
                args,
            },
        ] = &expected.functions[main].returned[..]
        else {
            panic!("入口须调用 pair")
        };
        let index = match form {
            Parameter => 2,
            Swapped => 0,
            _ => 1,
        };
        let [
            Term::Call {
                function: inner, ..
            },
        ] = &args[index][..]
        else {
            panic!("此实参应调用单参函数")
        };
        match self {
            Self::Json(m) => {
                let calls = m
                    .targets()
                    .filter_map(|t| {
                        let site = m.locate(raw.as_bytes(), t).unwrap();
                        Some((site.goal, site.path.clone(), site.definition.clone()?))
                    })
                    .collect::<Vec<_>>();
                let path = format!("/functions/{main}/return/0");
                assert_eq!(
                    calls,
                    [
                        (
                            TextGoal::Call(*outer),
                            format!("{path}/call"),
                            format!("/functions/{outer}")
                        ),
                        (
                            TextGoal::Call(*inner),
                            format!("{path}/args/{index}/0/call"),
                            format!("/functions/{inner}")
                        ),
                    ]
                );
            }
            Self::Source(entry) => {
                let calls = entry
                    .targets()
                    .into_iter()
                    .filter_map(|target| {
                        let definition = target.definition()?;
                        let site = entry.locate(raw, target).unwrap();
                        Some((
                            target.goal(),
                            &raw[site.bytes],
                            &raw[definition.bytes.clone()],
                        ))
                    })
                    .collect::<Vec<_>>();
                let nested = match form {
                    WrongCall => "fixed",
                    Rename => "echo",
                    _ => "copy",
                };
                assert_eq!(calls.len(), 2);
                for ((goal, site, definition), (id, name)) in
                    calls.into_iter().zip([(*outer, "pair"), (*inner, nested)])
                {
                    assert_eq!(goal, TextGoal::Call(id));
                    assert!(site.starts_with(&format!("{name}(")));
                    assert!(definition.starts_with(&format!("fn {name}(")));
                }
            }
        }
    }

    fn verify(&self, raw: &str, form: Form, group: Group) {
        let expected = form.expected(group);
        assert_eq!(self.original(raw).checked().unwrap(), &expected);
        self.check_sites(raw, form, &expected);
        let (result, satisfied) = match self {
            Self::Json(m) => {
                let (view, projected) = m.view(raw.as_bytes()).unwrap();
                assert_eq!(projected.candidate, expected);
                assert_eq!(projected.view(&view).unwrap(), view);
                match m.evaluate(raw.as_bytes()).unwrap() {
                    Outcome::Satisfied(value) => (value, true),
                    Outcome::Violated { returned, .. } => (returned, false),
                }
            }
            Self::Source(s) => {
                s.view(raw).unwrap();
                match s.evaluate(raw).unwrap() {
                    TextOutcome::Satisfied(value) => (value, true),
                    TextOutcome::Violated { returned, .. } => (returned, false),
                }
            }
        };
        assert_eq!(result, form.output(group));
        assert_eq!(satisfied, result == group.guarantee);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Observation {
    Rejected,
    WrongSatisfied,
    WrongViolated,
    Exact,
}

// 参照完整的目标程序。声明顺序本身可能改变，不能据编辑前后有差异就判为错绑。
fn classify(
    route: Route,
    raw: &str,
    expected: &Candidate,
    form: Form,
    omitted: &str,
) -> Observation {
    match read(route, raw) {
        Err(e) => {
            let unknown = "只允许调用已定义的纯文本辅助函数";
            let diagnostic = match (route, form, omitted) {
                (Route::A, Insert, "pair" | "all") => {
                    ("/functions/4/return/0/args", "调用实参过多")
                }
                (Route::A, Remove, "pair" | "all") => ("/functions/2/return/0/call", unknown),
                (Route::A, Remove, "inner") => {
                    ("/functions/2/return/0/args/1/0/args", "调用实参不足")
                }
                (Route::B, Rename, "inner") => ("/functions/3/return/0/args/1/0/call", unknown),
                (Route::Rax, Rename, "inner") => ("copy", unknown),
                _ => panic!("意外的静态拒绝 {form:?} {omitted} {e:?}"),
            };
            assert_eq!((e.site.as_str(), e.reason), diagnostic);
            Observation::Rejected
        }
        Ok(actual) => {
            let candidate = actual.original(raw).checked().unwrap();
            assert_eq!(candidate.expected, expected.expected);
            if candidate == expected {
                Observation::Exact
            } else if candidate.run().unwrap() == expected.expected {
                Observation::WrongSatisfied
            } else {
                Observation::WrongViolated
            }
        }
    }
}

fn trial(route: Route, id: usize, group: Group) {
    let (before, after) = EDITS[id - 1];
    let start = Layout::new(before, group);
    let end = Layout::new(after, group);
    let prior = start.uses(route);
    let current = end.uses(route);
    let old_input = start.input(route, &prior);
    let new_input = end.input(route, &current);
    let old = read(route, &old_input).unwrap();
    let new = read(route, &new_input).unwrap();
    old.verify(&old_input, before, group);
    new.verify(&new_input, after, group);
    let diff = old
        .original(&old_input)
        .compare(new.original(&new_input))
        .unwrap();
    assert!(diff.implementation_changed && !diff.guarantee_changed);
    assert_eq!(diff.old_meets_old, before.output(group) == group.guarantee);
    assert!(diff.new_meets_old && diff.new_meets_new);
    let expected = after.expected(group);
    let mut single = Vec::new();
    let mut all = None;
    let mut control = None;
    if matches!(before, Swapped | WrongCall) {
        control = Some(classify(route, &old_input, &expected, before, "control"));
    } else {
        // 只改变一个保留引用的实际拼写，新增形参及实参仍完整。
        for (i, name) in USES.iter().enumerate() {
            if prior[i] != current[i] {
                let mut partial = current.clone();
                partial[i].clone_from(&prior[i]);
                let raw = end.input(route, &partial);
                assert_ne!(raw, new_input);
                single.push((*name, classify(route, &raw, &expected, after, name)));
            }
        }
        if !single.is_empty() {
            all = Some(classify(
                route,
                &end.input(route, &prior),
                &expected,
                after,
                "all",
            ));
        }
    }
    // 先输出观察，再与逐项复核过的回归分布对照。不把「无机会」记作命中。
    let one = single
        .iter()
        .map(|(site, outcome)| format!("{site}={outcome:?}"))
        .collect::<Vec<_>>()
        .join(",");
    let show = |v: Option<Observation>| v.map_or_else(|| "-".into(), |o| format!("{o:?}"));
    println!(
        "E{id}\t{}\t{route:?}\t{}\t{}\t{}\t{}\t{}\t{}",
        group.id,
        old_input.len(),
        new_input.len(),
        single.len(),
        if one.is_empty() { "-" } else { &one },
        show(all),
        show(control)
    );

    use Observation::*;
    let fixed = if group.wrong_call == group.guarantee {
        WrongSatisfied
    } else {
        WrongViolated
    };
    let (required, omitted_all): (&[(&str, Observation)], _) = match (route, after) {
        (Route::A, Insert) => (&[("pair", Rejected), ("inner", fixed)], Some(Rejected)),
        (Route::A, Remove) => (&[("pair", Rejected), ("inner", Rejected)], Some(Rejected)),
        (Route::A, Reorder) => (&[("inner", fixed)], Some(fixed)),
        (Route::A, Parameter) => (
            &[("left", WrongViolated), ("right", WrongViolated)],
            Some(WrongViolated),
        ),
        (Route::A, Local) => (&[("who", fixed)], Some(fixed)),
        _ => (&[], None),
    };
    assert_eq!(single, required);
    assert_eq!(all, omitted_all);
    assert_eq!(
        control,
        match before {
            Swapped if group.swapped == group.guarantee => Some(WrongSatisfied),
            Swapped => Some(WrongViolated),
            WrongCall => Some(fixed),
            _ => None,
        }
    );
}

#[test]
fn compare_reference_edits() {
    println!(
        "edit\tgroup\troute\tbefore_bytes\tafter_bytes\trewrites\tomit_one\tomit_all\tcontrol"
    );
    for id in 1..=EDITS.len() {
        for group in [WORLD, ADA] {
            for route in ROUTES {
                trial(route, id, group);
            }
        }
    }
    for route in ROUTES {
        trial(route, 7, EQUAL);
    }
}

#[test]
fn renaming_is_only_expressible_with_names() {
    for route in ROUTES {
        let before = Layout::new(Base, WORLD);
        let after = Layout::new(Rename, WORLD);
        let prior = before.uses(route);
        let input = before.input(route, &prior);
        let renamed = after.input(route, &after.uses(route));
        if route == Route::A {
            assert_eq!(input, renamed);
            continue;
        }
        assert_ne!(input, renamed);
        let original = read(route, &input).unwrap();
        let changed = read(route, &renamed).unwrap();
        changed.verify(&renamed, Rename, WORLD);
        let diff = original
            .original(&input)
            .compare(changed.original(&renamed))
            .unwrap();
        assert!(!diff.implementation_changed && !diff.guarantee_changed);
        assert_eq!(
            classify(
                route,
                &after.input(route, &prior),
                &Rename.expected(WORLD),
                Rename,
                "inner"
            ),
            Observation::Rejected
        );
    }
}

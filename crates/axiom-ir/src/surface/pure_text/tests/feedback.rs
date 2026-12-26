//! 测试内的直接实参对照。原件各自定位，不从源码行、投影文本或求值结果猜测绑定。
use super::*;
use std::collections::BTreeMap;

mod cases;

type Result<T> = std::result::Result<T, &'static str>;

// 一个函数中每个局部只声明一次，且只有一个返回。None 表示返回表达式。
type Anchor<'a> = (&'a str, Option<&'a str>);

struct Call<'a> {
    site: &'a Location,
    definition: &'a Location,
    scope: &'a Names,
    arity: usize,
    callee: &'a str,
    params: &'a [String],
    args: &'a [Expression],
}

impl Call<'_> {
    fn aligned(&self, other: &Self) -> bool {
        // 同一锚点下，调用方的位置布局和被调方的签名均须一致。
        self.scope.slots == other.scope.slots
            && self.arity == other.arity
            && self.callee == other.callee
            && self.params == other.params
    }

    fn origin(&self, term: &Term) -> Result<String> {
        match term {
            Term::Literal(_) => Ok("字面量".into()),
            Term::Slot(i) => {
                let name = self.scope.slots.get(*i).ok_or("缺少实参绑定")?;
                let role = if *i < self.arity { "形参" } else { "局部" };
                Ok(format!("{role} {name}"))
            }
            Term::Call { .. } => Err("嵌套实参不能按直接读取显示"),
        }
    }
}

#[derive(Default)]
struct Calls<'a> {
    direct: BTreeMap<Anchor<'a>, Call<'a>>,
    unpaired: Vec<&'a Location>,
}

fn collect(entry: &TextEntry) -> Result<Calls<'_>> {
    let mut out = Calls::default();
    // 位置按原件起点排序。先用每个 let / return 的范围分组，同一表达式内
    // 有多处调用时保留各处位置，不按出现顺序将新旧调用配对。
    let mut bodies = entry.sites.iter().filter(|(goal, _)| {
        matches!(
            goal,
            TextGoal::Binding | TextGoal::UniqueReturn | TextGoal::HelperReturn
        )
    });
    let mut sites = entry
        .targets()
        .into_iter()
        .filter(|t| matches!(t.goal(), TextGoal::Call(_)))
        .peekable();
    for (i, f) in entry.candidate.functions.iter().enumerate() {
        let scope = &entry.names[i];
        let expressions = f.locals.iter().chain([&f.returned]);
        for (index, expr) in expressions.enumerate() {
            let (goal, body) = bodies.next().ok_or("缺少表达式位置")?;
            let binding = scope.slots.get(f.arity + index).map(String::as_str);
            if binding.is_some() != (*goal == TextGoal::Binding) {
                return Err("表达式与局部位置不一致");
            }
            let mut group = Vec::new();
            while let Some(site) = sites.next_if(|t| t.location.bytes.start < body.bytes.end) {
                let range = &site.location.bytes;
                if range.start < body.bytes.start || range.end > body.bytes.end {
                    return Err("调用超出所属表达式");
                }
                group.push(site);
            }
            let ([Term::Call { function, args }], [site]) = (expr.as_slice(), group.as_slice())
            else {
                out.unpaired.extend(group.iter().map(|s| s.location));
                continue;
            };
            if site.goal != TextGoal::Call(*function) {
                return Err("调用与目标位置不一致");
            }
            if !args
                .iter()
                .all(|arg| matches!(arg.as_slice(), [Term::Slot(_) | Term::Literal(_)]))
            {
                out.unpaired.push(site.location);
                continue;
            }
            let target = &entry.names[*function];
            let call = Call {
                site: site.location,
                definition: site.definition.ok_or("调用缺少定义位置")?,
                scope,
                arity: f.arity,
                callee: &target.name,
                params: &target.slots[..entry.candidate.functions[*function].arity],
                args,
            };
            if out
                .direct
                .insert((scope.name.as_str(), binding), call)
                .is_some()
            {
                return Err("调用锚点重复");
            }
        }
    }
    if sites.next().is_some() || bodies.next().is_some() {
        return Err("存在无归属的位置");
    }
    Ok(out)
}

fn position(loc: &Location) -> String {
    format!("{}:{}", loc.line, loc.column)
}

fn append(report: &mut String, line: String) -> Result<()> {
    if report.len() + line.len() + 1 > SOURCE_LIMIT {
        return Err("实参对照超过 64 KiB");
    }
    report.push_str(&line);
    report.push('\n');
    Ok(())
}

pub(super) fn report(
    old: &TextEntry,
    before: &str,
    new: &TextEntry,
    after: &str,
) -> Result<String> {
    old.check_source(before)?;
    new.check_source(after)?;
    let mut left = collect(old)?;
    let mut right = collect(new)?;
    let mut out = format!(
        "原源码 {}\n新源码 {}\n仅列直接实参有变化的调用及无法对应的位置，不追踪局部初值或判定修复。\n",
        old.source_digest(),
        new.source_digest()
    );
    for (key, a) in left.direct {
        let Some(b) = right.direct.remove(&key) else {
            left.unpaired.push(a.site);
            continue;
        };
        if !a.aligned(&b) {
            left.unpaired.push(a.site);
            right.unpaired.push(b.site);
            continue;
        }
        if a.args == b.args {
            continue;
        }
        append(
            &mut out,
            format!(
                "{} → {} → {}  调用 {} → {}  定义 {} → {}",
                key.0,
                key.1.unwrap_or("return"),
                a.callee,
                position(a.site),
                position(b.site),
                position(a.definition),
                position(b.definition)
            ),
        )?;
        for (i, param) in a.params.iter().enumerate() {
            let x = &a.args[i][0];
            let y = &b.args[i][0];
            let change = if x == y { "未变" } else { "变化" };
            append(
                &mut out,
                format!(
                    "  #{} {param}  {} → {}（{change}）",
                    i + 1,
                    a.origin(x)?,
                    b.origin(y)?
                ),
            )?;
        }
    }
    right.unpaired.extend(right.direct.values().map(|c| c.site));
    for (side, mut sites) in [("原", left.unpaired), ("新", right.unpaired)] {
        sites.sort_by_key(|l| l.bytes.start);
        for loc in sites {
            append(&mut out, format!("无法对应  {side}调用 {}", position(loc)))?;
        }
    }
    Ok(out)
}

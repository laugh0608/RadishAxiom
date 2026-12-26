//! 只接受原型定义的算子组合。let 引入的来源名由后续名字检查核对。
use super::*;

impl Parser<'_> {
    pub(super) fn body(&mut self) -> Parsed<Body> {
        let mut filter = None;
        let mut prepare = None;
        if self.eat("let") {
            let name = self.name()?;
            self.expect("=", "let 绑定缺少等号")?;
            let source = self.source()?;
            if self.eat("filter") {
                self.expect("(", "filter 后需要左括号")?;
                let row = self.name()?;
                self.expect("=>", "筛选行名后需要 =>")?;
                let predicate = self.expr(1, DEPTH)?.0;
                self.expect(")", "筛选条件后需要右括号")?;
                filter = Some(Filter {
                    name,
                    source,
                    row,
                    predicate,
                });
            } else {
                self.expect("map", "let 仅支持 filter 或 map")?;
                prepare = Some((name, self.map(source)?));
            }
        }
        self.expect("return", "需要 return 和结果表表达式")?;
        let source = self.source()?;
        match self.peek().raw {
            "map" if prepare.is_none() => {
                self.eat("map");
                Ok(Body::Map {
                    filter,
                    map: self.map(source)?,
                })
            }
            "group" if filter.is_none() => {
                self.eat("group");
                Ok(Body::Group {
                    prepare,
                    group: self.group(source)?,
                })
            }
            "lookup_join" if filter.is_none() && prepare.is_none() => {
                self.eat("lookup_join");
                Ok(Body::Join(self.join(source)?))
            }
            _ if filter.is_some() => Err(self.peek().error("filter 后需要返回 map 结果")),
            _ if prepare.is_some() => Err(self.peek().error("let 绑定 map 后需要返回 group 结果")),
            _ => Err(self.peek().error("返回值仅支持 map、lookup_join 或 group")),
        }
    }

    fn source(&mut self) -> Parsed<Name> {
        let source = self.name()?;
        self.expect(".", "来源表名后需要点号")?;
        Ok(source)
    }

    fn projection(&mut self, rows: &[&Name]) -> Parsed<Fields> {
        self.list(|p| {
            let name = p.name()?;
            if p.eat(".") {
                if !rows.iter().any(|row| row.text == name.text) {
                    return Err(Error {
                        span: name.span,
                        message: "同名投影须直接使用当前行变量",
                    });
                }
                let field = p.name()?;
                if !matches!(p.peek().raw, "," | "}") {
                    return Err(p
                        .peek()
                        .error("同名投影只接受直接字段，计算或改名须写出目标字段"));
                }
                let span = name.span.start..field.span.end;
                return Ok((
                    field.clone(),
                    Expr {
                        span,
                        kind: Kind::Member(name, field),
                    },
                ));
            }
            p.expect(":", "输出字段名后需要冒号")?;
            Ok((name, p.expr(1, DEPTH)?.0))
        })
    }

    fn map(&mut self, source: Name) -> Parsed<Map> {
        self.expect("(", "map 后需要左括号")?;
        let row = self.name()?;
        self.expect("=>", "映射行名后需要 =>")?;
        let fields = self.projection(&[&row])?;
        self.expect(")", "map 需要右括号")?;
        Ok(Map {
            source,
            row,
            fields,
        })
    }

    fn pair(&mut self) -> Parsed<(Name, Name)> {
        self.expect("(", "连接行名需要左括号")?;
        let left = self.name()?;
        self.expect(",", "左右行名之间需要逗号")?;
        let right = self.name()?;
        self.expect(")", "连接需要一对行名和右括号")?;
        self.expect("=>", "连接行名后需要 =>")?;
        Ok((left, right))
    }

    fn join(&mut self, source: Name) -> Parsed<Join> {
        self.expect("(", "lookup_join 后需要左括号")?;
        let right = self.name()?;
        self.expect(",", "右表名后需要逗号")?;
        let condition_rows = self.pair()?;
        let condition = self.expr(1, DEPTH)?.0;
        self.expect(",", "连接条件后需要逗号和投影")?;
        let projection_rows = self.pair()?;
        let fields = self.projection(&[&projection_rows.0, &projection_rows.1])?;
        self.expect(")", "lookup_join 缺少右括号")?;
        Ok(Join {
            source,
            right,
            condition_rows,
            condition,
            projection_rows,
            fields,
        })
    }

    fn group(&mut self, source: Name) -> Parsed<Group> {
        self.expect("(", "group 后需要左括号")?;
        self.expect("by", "group 需要 by 指定分组键")?;
        self.expect(":", "by 后需要冒号")?;
        let key = self.name()?;
        self.expect(",", "单个分组键后需要逗号")?;
        self.expect("aggregates", "group 需要 aggregates 指定聚合字段")?;
        self.expect(":", "aggregates 后需要冒号")?;
        let aggregates = self.list(|p| {
            let name = p.name()?;
            p.expect(":", "聚合字段名后需要冒号")?;
            let start = p.peek().start;
            let sum_field = if p.eat("count") {
                p.expect("(", "count 后需要左括号")?;
                p.expect(")", "count() 不接受参数")?;
                None
            } else {
                p.expect("sum", "聚合仅支持 count() 或 sum(字段)")?;
                p.expect("(", "sum 后需要左括号")?;
                let field = p.name()?;
                p.expect(")", "sum 仅支持一个字段，末尾需要右括号")?;
                Some(field)
            };
            Ok(Aggregate {
                name,
                span: start..p.end,
                sum_field,
            })
        })?;
        self.expect(")", "group 缺少右括号")?;
        Ok(Group {
            source,
            key,
            aggregates,
        })
    }
}

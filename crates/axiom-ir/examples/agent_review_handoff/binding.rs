//! 应用登记与实际编译身份。只有本次编译匹配所有形状和重放约束才可能生成绑定。
use super::wire::{Fields, digest, object, quote};
use radishaxiom_ir::{
    declarations::{Label, ValueType},
    json::JsonLimits,
    replay::{ReplayLimits, ReplayOutcome, ReplayProfile, ReplayUsage},
    surface::composition::{FailureTrace, FromField, Mapping, Meta, Program, Shape, Target},
};

pub const LIMITS: ReplayLimits = ReplayLimits {
    ir_json: JsonLimits {
        max_input_bytes: 1 << 20,
        max_values: 100_000,
        max_nesting: 128,
    },
    world_bytes: 1 << 20,
    world_nodes: 100_000,
    world_depth: 128,
    type_items: 100_000,
    rows: 10_000,
    value_cells: 1_000_000,
    evaluation_steps: 1_000_000,
    comparisons: 1_000_000,
    integer_digits: 1_000,
    digit_work: 10_000_000,
    text_bytes: 4 << 20,
    path_bytes: 4 << 20,
    output_bytes: 2 << 20,
};

macro_rules! quantities {
    ($value:expr; $($key:ident),*) => {
        vec![$((stringify!($key), quote(&$value.$key.to_string()))),*]
    };
}
macro_rules! counters {
    ($value:expr) => {
        quantities!($value; world_bytes, world_nodes, world_depth, type_items, rows, value_cells,
            evaluation_steps, comparisons, integer_digits, digit_work, text_bytes, path_bytes, output_bytes)
    };
}

pub fn limits(id: ReplayLimits) -> String {
    let mut fields = counters!(id);
    let ir = quantities!(id.ir_json; max_input_bytes, max_values, max_nesting);
    fields.push(("ir_json", object(ir)));
    digest(object(fields).as_bytes())
}

pub fn usage(values: &ReplayUsage) -> String {
    object(counters!(values))
}

pub fn record(
    outcome: ReplayOutcome,
    observation: &str,
    base: &ReplayUsage,
    total: &ReplayUsage,
) -> String {
    let name = match outcome {
        ReplayOutcome::TargetNotViolated => "TargetNotViolated",
        ReplayOutcome::TargetViolated => "TargetViolated",
        ReplayOutcome::InputRejected => "InputRejected",
        ReplayOutcome::PreRejected => "PreRejected",
    };
    object(vec![
        ("observation", quote(observation)),
        ("outcome", quote(name)),
        ("usage", usage(base)),
        ("total", usage(total)),
    ])
}

// 按接收方的声明顺序。发往 Python 的映射从实际解析结果构造。
pub const POLICY: Mapping<'_> = &[
    ("bucket", FromField::Same("bucket")),
    ("calls", FromField::Same("calls")),
    ("first", FromField::Constant("1")),
    ("minimum", FromField::Constant("2")),
    ("normal", FromField::Same("normal")),
];

pub fn mapping(actual: Mapping<'_>) -> Option<String> {
    if actual != POLICY {
        return None;
    }
    let mut fields = vec![];
    for &(field, from) in actual {
        let pair = match from {
            FromField::Same(key) => ("same", quote(key)),
            FromField::Constant(value) => ("constant", quote(value)),
            FromField::Rename(_) => return None,
        };
        fields.push((field, object(vec![pair])));
    }
    Some(object(fields))
}

#[derive(Clone, Copy)]
struct Port {
    name: &'static str,
    key: &'static str,
    // Text 无上界参数。整数下界均为 0，参数给出上界。
    fields: &'static [(&'static str, Option<&'static str>)],
}

impl Port {
    fn accepts(self, shape: Shape<'_>) -> bool {
        shape.table.capacity.as_str() == "100"
            && shape.table.primary_key == [self.key]
            && shape.fields.len() == self.fields.len()
            && shape
                .fields
                .iter()
                .zip(self.fields)
                .all(|(field, &(name, bound))| {
                    field.name == name
                        && field.label == Label::Public
                        && match (&field.value_type, bound) {
                            (ValueType::Text, None) => true,
                            (ValueType::Int { lower, upper }, Some(max)) => {
                                lower.as_str() == "0" && upper.as_str() == max
                            }
                            _ => false,
                        }
                })
    }

    fn live(name: &str, shape: Shape<'_>) -> Option<String> {
        let mut columns = vec![];
        for field in shape.fields {
            let value = match &field.value_type {
                ValueType::Text => "Text".into(),
                ValueType::Int { lower, upper } => {
                    format!("Int<{}..={}>", lower.as_str(), upper.as_str())
                }
                _ => return None,
            };
            columns.push((field.name.as_str(), quote(&value)));
        }
        Some(object(vec![
            ("port", quote(name)),
            ("key", quote(shape.table.primary_key.first()?)),
            ("capacity", quote(shape.table.capacity.as_str())),
            ("fields", object(columns)),
        ]))
    }

    // 失败时编译实例已销毁。只有逐项匹配以上约束的请求才会得到 FailureTrace。
    fn checked_shape(self) -> String {
        let columns = self
            .fields
            .iter()
            .map(|&(name, bound)| {
                let value = match bound {
                    Some(max) => format!("Int<0..={max}>"),
                    None => "Text".into(),
                };
                (name, quote(&value))
            })
            .collect();
        object(vec![
            ("port", quote(self.name)),
            ("key", quote(self.key)),
            ("capacity", quote("100")),
            ("fields", object(columns)),
        ])
    }
}

#[derive(Clone, Copy)]
pub struct Stage {
    pub name: &'static str,
    input: Port,
    output: Port,
    source: &'static str,
    ir: &'static str,
    p2: &'static str,
    target: &'static str,
    profile: ReplayProfile,
}

pub const TALLY: Stage = Stage {
    name: "tally",
    input: Port {
        name: "events",
        key: "eid",
        fields: &[("bucket", None), ("eid", None), ("ordinary", Some("1"))],
    },
    output: Port {
        name: "summary",
        key: "bucket",
        fields: &[
            ("bucket", None),
            ("calls", Some("100")),
            ("normal", Some("100")),
        ],
    },
    source: "sha256:d7d4c8d1dad13e0ae4bc10be65c5c8103797edad0a612e3d237285b7382093bd",
    ir: "sha256:f965468c818500b43c0ded973997aebfa41fc0e8bd5faf03c6f8cebbb85df176",
    p2: "sha256:35f55a70f315a36dea20d9dd0a3b4e0acee4d2969fa058515e9bcac1e294063f",
    target: "sha256:ae38adc2c2c9c73535f6f75e970bdd6dfcfbd3313d2ebbaf65cb71df083d7283",
    profile: ReplayProfile::MapFilterJoinGroupV0_3,
};
pub const SELECT: Stage = Stage {
    name: "select",
    input: Port {
        name: "summary",
        key: "bucket",
        fields: &[
            ("bucket", None),
            ("calls", Some("100")),
            ("first", Some("100")),
            ("minimum", Some("100")),
            ("normal", Some("100")),
        ],
    },
    output: Port {
        name: "review",
        key: "bucket",
        fields: &[
            ("bucket", None),
            ("protected_count", Some("100")),
            ("revisit", Some("100")),
        ],
    },
    source: "sha256:6b86662e975c1e2c652cc6744944e3a77f0d63fb237313a52ac5eac6c40b95bc",
    ir: "sha256:2c064b8498e330ddacef84cd57c79c594b19318e89d409a9f0acea5415342bfe",
    p2: "sha256:0f98913f7e547dcb80fcbe1af55518091e8507ccc37dddd799f8b2f5bb1281bd",
    target: "sha256:94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c",
    profile: ReplayProfile::MapFilterV0_1,
};

pub fn purpose(diagnostic: bool) -> &'static str {
    if diagnostic { "diagnose" } else { "deliver" }
}

impl Stage {
    fn accepts(self, input: Shape<'_>, output: Shape<'_>) -> bool {
        self.input.accepts(input) && self.output.accepts(output)
    }

    pub fn program(self, source: &str) -> Program<'_> {
        Program {
            source,
            input: self.input.name,
            output: self.output.name,
            limits: LIMITS,
            target: Target::Registered {
                source: self.source,
                ir: self.ir,
                p2: self.p2,
                guarantee: self.target,
                profile: self.profile,
                accepts: if self.name == "tally" {
                    |i, o| TALLY.accepts(i, o)
                } else {
                    |i, o| SELECT.accepts(i, o)
                },
            },
        }
    }

    fn binding(
        self,
        actual: Fields<'_>,
        rows_digest: &str,
        generator: &str,
        budget: ReplayLimits,
        world: &str,
        diagnostic: bool,
    ) -> Fields<'static> {
        vec![
            ("stage", quote(self.name)),
            ("actual", object(actual)),
            ("approved", quote(self.target)),
            ("rows_digest", quote(rows_digest)),
            ("limits", quote(&limits(budget))),
            ("generator", quote(generator)),
            ("world", quote(world)),
            ("purpose", quote(purpose(diagnostic))),
        ]
    }

    pub fn live(self, meta: Meta<'_>, rows_digest: &str) -> Option<String> {
        if (meta.input, meta.output) != (self.input.name, self.output.name)
            || !self.accepts(meta.input_shape, meta.output_shape)
        {
            return None;
        }
        let actual = vec![
            ("source", quote(meta.source_digest)),
            ("document", quote(meta.document_id)),
            ("ir", quote(&digest(meta.ir))),
            ("p2", quote(&digest(meta.p2))),
            ("target", quote(meta.target)),
            ("profile", quote(meta.profile.as_str())),
        ];
        let mut fields = self.binding(
            actual,
            rows_digest,
            meta.generator.source_digest(),
            meta.limits,
            &digest(meta.world),
            meta.diagnostic_only,
        );
        fields.push(("input", Port::live(meta.input, meta.input_shape)?));
        fields.push(("output", Port::live(meta.output, meta.output_shape)?));
        Some(object(fields))
    }

    pub fn failed(self, trace: &FailureTrace, rows_digest: &str) -> String {
        let actual = vec![
            ("source", quote(&trace.source)),
            ("document", quote(&trace.document)),
            ("ir", quote(&trace.ir)),
            ("p2", quote(&trace.p2)),
            ("target", quote(&trace.target)),
            ("profile", quote(trace.profile.as_str())),
        ];
        let mut fields = self.binding(
            actual,
            rows_digest,
            &trace.generator,
            LIMITS,
            &trace.world,
            trace.diagnostic_only,
        );
        fields.push(("input", self.input.checked_shape()));
        fields.push(("output", self.output.checked_shape()));
        object(fields)
    }
}

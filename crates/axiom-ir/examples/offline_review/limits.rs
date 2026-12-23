//! 本机示例的显式预算。与生产求解器的输入和执行限制无关。
use radishaxiom_ir::{
    effects::EffectLimits,
    json::JsonLimits,
    obligations::ObligationLimits,
    origins::OriginLimits,
    replay::{ReductionLimits, ReplayLimits},
    verification::PreviewLimits,
};

pub const FILE: usize = 1 << 20;
pub const REPORT: usize = 1 << 20;
pub const JSON: JsonLimits = JsonLimits {
    max_input_bytes: FILE,
    max_values: 100_000,
    max_nesting: 128,
};
pub const P2: ObligationLimits = ObligationLimits {
    ir_json: JSON,
    max_obligations: 256,
    max_definition_bytes: FILE,
    max_path_bytes: FILE,
    max_output_bytes: 2 * FILE,
};
pub const PREVIEW: PreviewLimits = PreviewLimits {
    obligations: P2,
    effects: EffectLimits {
        ir_json: JSON,
        max_steps: 200_000,
        max_premise_edges: 500_000,
        max_path_bytes: FILE,
        max_output_bytes: 2 * FILE,
    },
    origins: OriginLimits {
        ir_json: JSON,
        max_steps: 200_000,
        max_premise_edges: 500_000,
        max_descriptors: 100_000,
        max_path_bytes: FILE,
        max_output_bytes: 2 * FILE,
    },
    replay: ReplayLimits {
        ir_json: JSON,
        world_bytes: FILE,
        world_nodes: 100_000,
        world_depth: 128,
        type_items: 100_000,
        rows: 10_000,
        value_cells: 1_000_000,
        evaluation_steps: 1_000_000,
        comparisons: 1_000_000,
        integer_digits: 1_000,
        digit_work: 10_000_000,
        text_bytes: 4 * FILE,
        path_bytes: 4 * FILE,
        output_bytes: 2 * FILE,
    },
    max_total_artifact_bytes: 16 * FILE,
};

// 单目标直接重放。所有删行轮次共用尝试次数和候选字节上限。
pub const REDUCTION: ReductionLimits = ReductionLimits {
    replay: PREVIEW.replay,
    max_attempts: 128,
    max_candidate_bytes: 8 * FILE,
};

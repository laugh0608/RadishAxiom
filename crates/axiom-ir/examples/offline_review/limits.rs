//! 本机示例的显式预算。与生产求解器的输入和执行限制无关。
use radishaxiom_ir::{
    effects::EffectLimits,
    json::JsonLimits,
    obligations::ObligationLimits,
    origins::OriginLimits,
    query::{CompactQueryLimits, QueryLimits},
    replay::{ReductionLimits, ReplayLimits},
    solver::{PROCESS_LIMITS, SolverLimits},
    verification::{
        OfflineBatchLimits, OfflineBatchSummaryLimits, PreviewLimits, VerificationLimits,
    },
};

pub const FILE: usize = 1 << 20;
pub const REPORT: usize = 1 << 20;
// 两份 IR 与 P2、同一输入、两侧所有保证观察的合计字节。
pub const ORIGINAL_MATERIAL: usize = 1 << 20;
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

// 只用于原容量订单。计划按候选计费，预览借用请求，清单和汇总分别限长。
pub const PLAN: VerificationLimits = VerificationLimits {
    obligations: P2,
    effects: PREVIEW.effects,
    origins: PREVIEW.origins,
    max_total_artifact_bytes: 16 * FILE,
    solver: SolverLimits {
        query: QueryLimits {
            ir_json: JSON,
            max_input_slots: 100,
            max_value_cells: 100_000,
            max_expression_instances: 10_000,
            max_slot_comparisons: 50_000,
            max_smt_nodes: 1_000_000,
            max_output_bytes: PROCESS_LIMITS.stdin_bytes,
        },
        request_bytes: 100_000,
        response_bytes: PROCESS_LIMITS.stdout_bytes,
        symbol_bytes: 2 * FILE,
        layout_bytes: 2 * FILE,
        tokens: 1_000_000,
        token_bytes: 4 * FILE,
        syntax_nodes: 2_000_000,
        syntax_depth: 128,
        integer_digits: 1_000,
        definitions: 100_000,
        alias_edges: 100_000,
        layout_items: 1_000_000,
        input_slots: 100,
        value_cells: 1_000_000,
        decode_steps: 1_000_000,
        text_bytes: 2 * FILE,
        world_bytes: FILE,
        candidate_bytes: 2 * FILE,
    },
    compact: CompactQueryLimits {
        max_normalized_nodes: 100_000,
        max_normalized_edges: 250_000,
        max_scratch_cells: 5_000_000,
        max_work_steps: 40_000_000,
        max_temporary_bytes: 4 * FILE,
        max_integer_digits: 1_000,
        max_dag_depth: 128,
    },
};

pub const BATCH: OfflineBatchSummaryLimits = OfflineBatchSummaryLimits {
    max_candidates: 3,
    candidate: OfflineBatchLimits {
        max_entries: P2.max_obligations,
        max_output_bytes: FILE,
    },
    max_output_bytes: FILE,
};

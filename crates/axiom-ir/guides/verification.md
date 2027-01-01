---
maintenance: living
---

# P4 请求、验证计划与具体重放

[组件导航](../README.md) · [当前状态](../../../docs/status/current.md)

[P3 编码](obligations-and-queries.md)与 P4-A 请求分别核对 profile。[ADR 0027](../../../docs/adr/0027-compact-query-and-p4-binding.md) 配对 map / filter v0.5 与 P4-A v0.2。P3 的 `lookup_join` 查询不进入现有 P4-A。[ADR 0026](../../../docs/adr/0026-p4-concrete-target-replay.md) 的 P4-B 还可从直接输入重放，支持范围按各重放版本分别读取。下列命令在仓库根目录运行，本组件不启动真实 solver。

## P4-A 请求与模型解码

[ADR 0025](../../../docs/adr/0025-p4-request-response-model-decoding.md)接受的 `solver` 模块提供 `plan_solver_request`、`parse_solver_response`、`decode_model_world`，以及请求 / 候选的严格重建比较入口。它从真实 IR / P2 / query 重建完整绑定与类型布局，以显式预算解析固定模型子集，再物化全部活动输入接口的世界候选；不启动 solver、不认证 stdout 来源、不重放 WF / Pre / 目标或产生 Evidence 状态。

[P4-A v0.2](../../../docs/query/p4-request-response-model-v0.2.md)新增 `Cvc5Query0_3ModelV0_1`，只接受 v0.5 / query0.3；原 `Cvc5Query0_2ModelV0_1` 只接受旧四版。请求新版本绑定 query 规则与显式 compact 预算，混配拒绝；模型文法、世界候选格式、十二项参数及进程限值保持。新内部 adapter 为 `planned-not-calibrated`，旧 query 字节和 registry 保留。unknown 附带模型仍不能成为 SatModel；模型缺项、冲突、别名环、未知语法、活动范围 / Enum / 键错误与资源不足均拒绝。Text 只保持本域精确相等语义，None / inactive 载荷不外部化。类型 DAG、深字段路径、物化值与编码工作栈均显式有界；候选可能包含超过 IR 文档 JSON 深度的记录嵌套，严格候选复核通过重建字节，不将现有文档 parser 当作通用 world parser。

[P4-A v0.3](../../../docs/query/p4-request-response-model-v0.3.md) 只接受 `MapFilterV0_6` / query0.4。使用 `SlotSolverProfile::Cvc5Query0_4ModelV0_1`、`plan_slot_solver_request` 和 `check_slot_solver_request`。输入沿用 `SolverRequestInput`，预算需显式包含紧凑限制。检查外来正文先核请求字节上限。规划按配对、stdin、严格重建、绑定、布局、符号和请求的顺序检查。返回的 `SlotSolverRequest` 不能交给旧解析、解码或重放入口。见[原件与错配测试](../src/solver/tests/slot_request.rs)。

[合成材料与独立有限核对](../../../contracts/solver-model/v0.1/README.md)区分手算值、协议解析、世界候选和真实反例。AX-B01 原容量旧四版查询仍受既有 1 MiB stdin 上限拒绝，新 v0.5 请求已通过字节门槛，不缩小容量或增限。运行 `cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir solver --lib --locked --offline` 可复核本组件；合成模型已接续下文 P4-B，真实执行与完整 Evidence 仍待验收。

[只读尺寸诊断](../examples/inspect_ax_b01_queries.rs)实际生成 AX-B01 三候选 / 四 profile 的 72 份原查询，输出尺寸、DAG 可达项与相同项共享的字节估算；它不输出改写 SMT，不规划请求或运行工具。运行 / 复现与结果见[尺寸审阅](../../../docs/query/ax-b01-query-size-review.md)。P4-B 的已接受范围见[规则](../../../docs/query/p4-concrete-target-replay-v0.1.md)。

对于 B02 / B04，[原容量标量核对](../../../docs/records/2026-12-21-p4-scalar-worlds.md)可复验 27 份 P3 查询和 12 个可规划请求。运行 `python3 -B scripts/review-p4-uf-pairing.py --check` 可另验[候选文法](../../../docs/query/uf-pairing-review.md#grammar)。[B02](../../../docs/records/2026-12-21-b02-index.md#复跑) 和 [B04](../../../docs/records/2026-12-21-b04-index.md#复跑) 另有完整查询试验，导出的 `stdin.smt2` 和 `trial.json` 只用于复核编码和绑定。它们没有 P4-A 请求身份，不能进入离线批次或作为 P4-B 模型来源。若以后引入带参函数，需先审查[重放来源](../../../docs/query/uf-pairing-review.md#handoff)，不能仅凭候选重建成功就交给现有 `ReplayWorldInput::ModelCandidate`。

## 本地验证计划

[`verification::plan_compact_verification`](../src/verification.rs) 固定采用 v0.5 / 请求 0.2，接收规范 IR 原字节、生成器与求解器身份声明和显式 `VerificationLimits`。P1 严格读取，P2 从 IR v0.2 生成完整义务集。旧 IR 须先显式迁移。计划按 P2 的 ID 顺序返回只读的 `(Obligation, VerificationStep)`，不接收目标清单。

- `IrStructure` 使用计划中的严格规范文档。空效果和每个输出字段的来源分别保留 P3-E / F 推导原件。
- 其余目标交给 query v0.5 编码，P4-A v0.2 逐项重建绑定并生成请求。`requests()` 只枚举这些待求解请求。`check_requests` 按同一顺序核对整批请求正文的数量和规范字节，拒绝遗漏、重复、错序和身份错配。
- 查询单独传输时，用 `check_request_artifacts` 核对整批 `RequestArtifacts`。除请求正文外，每项还要匹配义务 ID 和 stdin 原字节。数量不符时报告预期和实际数量，单项错配时报告从零开始的请求序号和预期义务 ID。仅有结构义务时，空批次合法且没有可选的求解目标。
- 各组件预算照常生效。`max_total_artifact_bytes` 另计规范 IR、P2 全集、推导、请求正文、查询、符号与布局的累计字节，查询兼作 stdin 只计一次。该值不计临时分配或进程内存。超限、不支持或绑定错误都会中止整批，保留原因和适用的目标 ID。

[同槽计划](../../../docs/records/language-engineering/phase-three-03-slot-plan.md)另用 `verification::plan_slot_verification`，输入参数与原计划相同。一份计划的所有动态目标固定使用 v0.6 / 请求 0.3，包括仍作全表查找的目标。结构推导与整份累计计费沿用原计划。`SlotVerificationPlan::check_request_artifacts` 需要按顺序交接 `SlotRequestArtifacts`。每件包含 `request: RequestArtifacts`、`symbol_bytes` 和 `layout_bytes`。先核份数与所有请求正文，再逐项核目标和 stdin，最后逐项核符号与布局。单件请求可用于[合成重放](#slot-replay)。整份计划不能传给带计划预览、批次或执行宿主。运行 `python3 -B scripts/check-select-requests.py` 可复算全部 11 份请求。

[AX-B01 三候选测试](../src/solver/tests/compact.rs)从各自 IR 准备计划后才对照[冻结测量](../../../docs/query/compact-query-production-validation/ax-measurements.tsv)。每份计划的四项结构材料和九份请求来自实际义务集。测试使用合成身份，另有[整批拒绝用例](../src/solver/tests/verification.rs)及[手算输入重放](../src/solver/tests/compact_replay.rs)。[诊断宿主](../../../docs/query/solver-execution-implementation-plan.md#验证计划与单目标启动声明)核完全部请求后，只为指定目标重建一份离线启动声明。该路径不认证工具来源、不执行求解器、不产生 Evidence 五态、不开放 P6。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --release --locked --offline -- \
  solver::tests::verification compact_ax_b01_original_capacity_all_supported_targets_fit_stdin \
  m1_prepares_exact_source_migration_and_nine_backend_requests \
  compact_candidates_preserve_full_capacity_pre_and_wrong_replay_distinctions
```

### 离线批次交接

从文件操作见[订单批次指南](offline-review.md#batch)。[仓内示例](../examples/offline_review/batch.rs)只接受 AX-B01 三份原候选，按每份 IR 独立规划，给同一候选的预览附上该计划。`--check` 复核外来的清单和汇总。请求与查询由本机重新生成，若要核对外部请求和查询原件，使用下文的 `check_offline_batch_handoff`。

单候选调用 [`verification::build_offline_batch`](../src/verification.rs)，从同一候选的 `VerificationPlan` 和 [`VerificationPreview`](order-diagnosis.md#ax-b01-本地验证预览) 生成规范离线清单。实现位于私有模块 [`verification::batch::build_offline_batch`](../src/verification/batch.rs)。`check_offline_batch` 从相同输入逐字节重建并拒绝清单变异。

- `build_offline_batch_summary` 按候选输入顺序生成 `axiom-offline-verification-batch-summary` v0.1，记录各清单摘要、结构材料数、待求解请求数、四类本机重放观察计数（`input-rejected` / `pre-rejected` / `target-not-violated` / `target-violated`）及缺失后端结果计数。
- `check_offline_batch_summary` 逐字节复核汇总。`check_offline_batch_handoff` 核对整批请求与查询原件、单候选清单和汇总绑定。核对拒绝空批、重复 `(ir_artifact, world_artifact)`、重排、缺漏、超限与任意字节变异。
- [诊断宿主](../../solver-diagnostic-host/src/bootstrap_start.rs)可通过 `StartupDeclarationPlan::from_offline_batch` 在规划单目标启动声明前同步核对单候选离线清单。所有清单和汇总均将 `backend_result` 固定为 `missing`，不产生后端结果、Evidence 状态或执行许可。

[批次回归](../src/verification/tests/batch.rs)中，只有 AX-B01 三候选的 map / filter 计划可生成完整清单与汇总，共 27 项待求解请求。AX-B02–B04 在 `plan_compact_verification` 阶段因连接、分组或双世界目标被拒绝，不生成占位请求或结果。详见[交接记录](../../../docs/records/2026-12-20-offline-verification-batch.md#后续)。下文的 P4-B 直接重放可单独使用。

## P4-B 具体目标重放

`replay::replay_target` 接受已核验的 IR v0.2、完整 P2、目标 ID、声明的源码摘要、显式预算及直接 world / 绑定模型候选，返回四种内部观察之一：输入拒绝、Pre 拒绝、当前世界目标违反、当前世界未违反。`check_target_replay` 从同一输入重建规范字节；预算、格式、来源或功能拒绝没有部分成功制品。

实现复用 P1 的类型 / 图及规范表达式、P2 不可变义务对象、现有 `Integer` 比较与 JCS 字符串编码；只有模型来源路径调用 P4-A 候选重建。数学十进制加减、实际值、故障链与目标判定由 replay 模块承担，不调用 query 编码器、SMT 解释器或模型派生输出。world、值、故障链与观察编码采用平坦存储和显式工作栈；表达式递归受 P1 原 JSON 深度约束。容量按数学整数比较，不据声明容量预分配行。

总定义性记录目标自身及依赖失败；键 / 基数与覆盖使用局部 Ready 和容量前完整行；范围观察保存真实 Reach、操作数与数学结果；guarantee 区分程序故障、公式故障和 false。全部 assume 成立前不产生目标违反，其他 guarantee 的失败不会污染所选目标。

运行 `cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir replay --lib --locked --offline` 可重跑合成与本机验收。测试用既有 Python 具体解释器及新增动态位置观察独立核对完整有限见证；局部重复键 / 覆盖注入明确不是完整合法程序反例。费用由生产预算精确边界回归核对，独立 Python 只核对费用上限与输入绑定，不重建 Rust 分配费用。v0.1 详见[验收记录](../../../docs/records/2026-10-13-p4b-validation.md)。

<a id="slot-replay"></a>

### 同槽查询的离线合成重放

按 [ADR 0039](../../../docs/adr/0039-same-slot-lookup.md)显式选用 `SlotSolverRequest`，从已核对的计划中取同一目标的请求。新旧类型不能互转。下列操作在内存中完成，不执行工具。

1. 调用 `solver::parse_slot_solver_response`，传入请求与 `SolverResponseInput`。核对外来观察时用 `check_slot_solver_response` 交回原始流、完整性与终止信息。请求摘要绑定本次声明，纯解析不能认证裸 stdout 的执行来源。
2. 仅 `SlotSolverResponse::sat_model()` 返回 `Some` 时，才可用该请求调用 `decode_slot_model_world`。用 `check_slot_model_world` 重建候选字节。解析和解码沿用请求绑定的组件预算。解码不检验断言是否为真。
3. 构造 `replay::SlotReplayInput`，传入规范 IR、完整 P2、目标 ID、重放生成器。`world` 取 `SlotModelInput`，独立提供预期的查询生成器、请求、模型和候选。调用 `replay_slot_target(input, limits)`，核对观察用 `check_slot_target_replay(bytes, input, limits)`。固定按 map/filter v0.1 重放，先核对绑定并重新解码，再用重放预算检查世界、前提与目标。
4. 单独供给规范世界仍走 `replay_target` 的 `Provided`。同一输入与目标可以有相同的 `result_bytes()`，来源和完整观察分别核对。合成响应不进入预览、批次、诊断宿主或 Evidence。

运行 `python3 -B scripts/check-select-replay.py` 复验[八版合成对照](../../../docs/records/language-engineering/phase-three-04-slot-replay.md#cases)。[互换测试](../src/solver/tests/slot_binding.rs)另核等长目标、换生成器及与旧配对共享查询正文的情况。

### 单世界连接与分组

#### AX-B02 连接

显式 `ReplayProfile::MapFilterJoinV0_2`（`axiom-p4-map-filter-join-replay-v0.2`）按 [ADR 0035](../../../docs/adr/0035-p4-lookup-join-concrete-replay.md) 与 [P4-B v0.2](../../../docs/query/p4-concrete-target-replay-v0.2.md) 扩展 `lookup_join` 节点，输出 `version: "0.2"` 的观察并新增闭合 `join-match` 原因（零匹配或多匹配均进入 `Ready = false`，不构造占位 `O*`），双上游失败固定先 `left` 后 `right`，`fields` 上下文记录 `[{left}, {right}]`。既有 `MapFilterV0_1` 字节、规则摘要及对 `lookup_join` 的拒绝保持不变；`group` 与聚合继续拒绝。

本机逐行诊断另扩展识别嵌套 `match_option(lookup(...))` 保证（定位 `LookupEnumMismatch`、`MissingReferenceRow` 与 `MissingRow`，保持规范观察字节与用量不变，敏感字段声明下返回 `Unavailable`），`reduce_witness` 在 `MapFilterJoinV0_2` 上可将 `wrong-constant-tier` 基础 4 行输入经两轮缩减至 2 行（`C1` + `O1`），同时确认 `wrong-unique-match` 3 行均必要。

运行 `cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib replay::tests::join --locked --offline` 可复跑上述 8 项回归，详见[v0.2 验收记录](../../../docs/records/2026-12-20-p4b-lookup-join-validation.md)。

#### AX-B03 分组

显式 `ReplayProfile::MapFilterJoinGroupV0_3`（`axiom-p4-map-filter-join-group-replay-v0.3`）按 [ADR 0036](../../../docs/adr/0036-p4-group-concrete-replay.md) 与 [P4-B v0.3](../../../docs/query/p4-concrete-target-replay-v0.3.md) 扩展 `group` 节点、`group-conservation` 义务及 `count_where` / `sum_where` 聚合表达式，输出 `version: "0.3"` 的观察。聚合位置 `numeric-range` 见证使用 `matched_rows` 而不填伪 `operands`；`group` 的 `row-coverage` 先对期望分组键去重再双向核对；`group-conservation` 先按组再按全局独立复算守恒；`sum_where` 仅在 `predicate == true` 时求值 `value`。

本机逐行诊断另扩展识别分组汇总查找保证（`RowIssue::MissingGroupRow` 与 `RowIssue::AggregateMismatch`，保持规范观察字节与用量不变，含敏感声明时返回 `Unavailable`），`reduce_witness` 可将 `wrong-single-group` 3 行基础输入缩减至 1 行（`E1`），并将 `wrong-unit-sum` 3 行裁剪无关账户 `A2` 至同组 2 行（`E1` + `E2`）。既有 v0.1 / v0.2 冻结边界及 v0.3 对 `exists_rows`、`noninterference` 的拒绝均保持不变。

运行 `cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib replay::tests::group --locked --offline` 可复跑上述 7 项回归，详见[v0.3 验收记录](../../../docs/records/2026-12-20-p4b-group-validation.md)。

### 双世界非干扰与预览

从文件验证一对输入见[工单双世界操作](offline-review.md#pair)。[指定目标说明](../src/verification/explanation/pair.rs)先重放所选非干扰义务，合格输入另用整份预览共用的左右重放路径分列单世界目标。下文的整份预览还会推导结构材料，并处理完整 P2 中的所有非干扰义务。

独立双世界入口 `replay::replay_noninterference` 与 `replay::check_noninterference_replay`（`NoninterferenceReplayProfile::PairV0_1`，`axiom-p4-noninterference-replay-v0.1`）按 [ADR 0037](../../../docs/adr/0037-p4-noninterference-concrete-replay.md) 与 [P4-B 双世界 `noninterference` v0.1](../../../docs/query/p4-noninterference-replay-v0.1.md) 消费一对规范输入世界，导出 `format: "axiom-p4-noninterference-replay-observation"`（`version: "0.1"`）。按固定次序核验整图支持集（复用 v0.3 节点/表达式集合，继续拒绝 `exists_rows`）、双侧 `WF`（带 `side`）、双侧 `Pre`（带 `side`）与公开等价 `I1 ~=public I2`（不满足时返回独立 `pair-not-public-equivalent`），再对两侧 DAG 求值并比较终止对称性（`termination-mismatch`；双侧均故障返回 `target-not-violated` + `program_ok: false`）、输出行存在性（`row-presence-mismatch`）与全字段值（`field-value-mismatch`）；敏感输入位置仅记录 `{interface, key, path}`，输出敏感字段或含敏感子字段的 `Option<Record>` 固定 `values_redacted: true` 绝不回显原文。

配套 `replay::reduce_noninterference_witness` 按接口序与规范主键序同步试删左右行对，仅在严格保持同一 `result_bytes()` 时保留删除（AX-B04 两类泄漏从 2 行输入对缩减至 1 行 `T1`，非违例 0 尝试，不声称最小性且绝不回显敏感原文）。单世界 v0.1 / v0.2 / v0.3 冻结字节与拒绝 `noninterference` 保持不变。

运行 `cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib replay::tests::noninterference --locked --offline` 可复跑 8 项回归（35 组独立 Python 交叉验收向量、脱敏、隔离、篡改、八项差一预算与双世界反例缩减），详见[双世界 `noninterference` 验收记录](../../../docs/records/2026-12-20-p4b-noninterference-validation.md)。

配套 [`verification::preview_dual_world_verification`](../src/verification/dual_world.rs) 按 P2 全集顺序统一承接结构推导、左右单世界重放（可选叠加 `query v0.5` / P4-A v0.2 请求）与双世界 `noninterference` 重放；不改动既有 `plan_compact_verification` / `preview_verification` / `build_offline_batch` 的失败关闭边界。

实测 AX-B04 原容量（`capacity = 100`）15 项单世界动态义务中 12 项（`totality` / `key-cardinality` / `row-coverage`）位于 1 MiB 内，3 项 `contract-guarantee`（~1.42 MiB）触发 1 MiB `StdinBytes` 失败关闭，详见[AX-B04 预览与尺寸审计](../../../docs/records/2026-12-20-ax-b04-dual-world-preview-and-query-size.md)及[尺寸勘误](../../../docs/records/2026-12-21-query-validation-errata.md#capacity)。

双世界预览的 `tool: Some(tool)` 只给单世界目标附加请求。`noninterference` 仍缺双世界 P3 查询和实际后端结果，详见[双世界预览回归](../src/verification/tests/dual_world.rs)。

这些观察只针对给定输入，不填 Evidence 五态，不认证 solver 来源，也不构成普遍证明。[合成首题](../../../docs/records/2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)已有独立复核记录。真实执行、完整实际 Evidence 和相应实际摘要的独立复核仍待验收。旧四版 AX-B01 stdin 尺寸拒绝保持不变，新 v0.5 请求的字节门槛由[验证计划](#本地验证计划)另行核对。真实求解资源仍待校准。

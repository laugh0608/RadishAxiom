---
maintenance: living
---

# P2 义务、P3 查询与结构推导

[组件导航](../README.md) · [当前状态](../../../docs/status/current.md)

从[规范 IR](ir-inputs.md#文档身份与严格读取)生成完整 P2 集合，再按目标选择 [map / filter 查询](#p3-a--b--c--dmap--filter-查询)、[lookup_join 查询](#p3-的-lookup_join-查询)、[空效果](#空效果结构推导)或[字段来源](#p3-f字段来源与保守标签内部组件)。查询编码和结构推导均不产生 Evidence 五态。

## P2：IR 派生义务

决策依据见 [ADR 0018](../../../docs/adr/0018-ir-derived-obligation-profile.md)。实现入口见 [obligations](../src/obligations.rs)。

[正式规则](../../../docs/evidence/ir-derived-obligations-v0.2.md)固定 `keyed-finite-table-verification` / `0.2`、`scope: ir-derived` 和整份 IR 文档绑定。内部入口：

- `obligations::generate_obligations(&CanonicalDocument, ObligationProfile::VerificationV0_2, ObligationLimits)` 只接受 P1 已核验的 IR v0.2，不隐式迁移 v0.1。生成十类全部适用位置、definition、域分离 ID、按 ID 排序的规范集合及 raw artifact digest。
- `obligations::check_obligation_set(bytes, &CanonicalDocument, profile, limits, candidate_limits)` 从 IR 重建全集，检查闭合 header、条目成员、ID、唯一性、顺序、完整性与原始规范字节。返回同一种只读集合，不修复输入。它属于生产组件内部核对，不是独立 Evidence checker。
- `ObligationSet` / `Obligation` 的字段私有，只读访问规范字节、定义、ID、kind、绑定与固定 scope / profile；没有 execution、trust、result、conclusion、receipt 或 target gate。

生成器一次性有界解析文档的规范字节，沿规范 definition 构造 path；不使用原输入数组位置。六种算术 / 表聚合表达式覆盖 node、assume、guarantee 和 record.fields。每个 group 单独保留 coverage、conservation 和各聚合字段的 numeric-range；空聚合也有 conservation。每个命名输出按顶层字段生成来源义务，不按共享节点去重或拆成复合叶字段。常量分支、零容量、Pre 为 false、标签 public 与 wrong 候选都不会省略结构位置或产生结果。

`ObligationLimits` 显式限制规范 IR 的 JSON、义务数量、累计 definition 字节、累计 path JSON 数组字节和完整输出字节；strict 候选另有 `JsonLimits`。编码的计数 / 输出使用同一路径及现有 JCS 字符串编码，先核对累计长度再分配 definition，最终集合预分配前核对总量。加法溢出视为资源错误。图 / 类型不递归展开，表达式遍历受 128 层 JSON 上限约束；路径暂存借用规范树，整数索引仅生成有界机器十进制文本。多份树、定义及集合同时占用内存，这不是 OS 硬配额。

`GenerationError` 分开报告 UnsupportedIrVersion、JSON 错误、带义务生成序号的 ResourceLimit、DuplicateDefinition 与内部不变量错误；不会返回部分集合。`SetError` 保留生成 / JSON 原因，并定位 header、条目、身份、顺序、遗漏 / 多余或首个非规范字节差异。generation 序号是内部生成顺序，不是最终按 ID 排序的集合位置；这些均不是公共 pipeline status。

[独立材料](../../../contracts/ir-derived-obligations/v0.2/README.md)有 26 份 IR、482 项定义及完整集合 / 摘要、29 份导出负例。12 项 Rust 回归实际消费材料，另覆盖表示变换、Pre / Unicode 身份、group 分离、同源输出、累计预算的精确边界与差一拒绝、严格 JSON、5,000 层图和 257 字段 × 16 输出。Python 独立期望不调用生产 P2；旧 pipeline 的拒绝另由旧验证入口重跑。有限 group 区分例只说明目标的区别，不是真实求解或反例重放。

本机组件只核对义务集合。完整 P2 生产阶段还涉及实际 trust / benchmark checks。完整查询范围、实际 Evidence v0.2、迁移演练、独立 Go Checker 对实际结果的复核和跨平台验收分别跟踪。旧 Evidence 结果不能随新 ID 沿用。[合成材料读回](receipts-and-evidence.md#evidence-v02-候选读回)另有独立入口。

## P3-A / B / C / D：map / filter 查询

本节只讨论 map / filter v0.1–v0.6。P3-B 的节点总性、P3-C 的键与容量、P3-D 的双向行覆盖分别见 [ADR 0020](../../../docs/adr/0020-map-filter-node-totality.md)、[ADR 0021](../../../docs/adr/0021-map-filter-key-cardinality.md) 与 [ADR 0022](../../../docs/adr/0022-map-filter-row-coverage.md)。紧凑表示见 [ADR 0027](../../../docs/adr/0027-compact-query-and-p4-binding.md)。

[ADR 0019](../../../docs/adr/0019-map-filter-query-encoding.md) / [正式规则](../../../docs/query/map-filter-query-v0.1.md)接受 IR v0.2、完整只读 P2 集合及一个目标 ID 的内部 `query::encode_query`。当前调用显式提供 `QueryProfile`、文档、完整集合、目标 ID、生成器身份和资源预算；`check_query` 同样显式选择 profile。这六个版本对整份图只接受 `input`、`filter`、`map` 节点。公式支持核心表达式、`forall_rows` 与 `lookup`。v0.1 只编码 numeric-range / contract-guarantee；[ADR 0020 / v0.2](../../../docs/query/map-filter-query-v0.2.md)增加 totality；[ADR 0021 / v0.3](../../../docs/query/map-filter-query-v0.3.md)增加 key-cardinality；[ADR 0022 / v0.4](../../../docs/query/map-filter-query-v0.4.md)增加 row-coverage。这组 profile 显式拒绝其余义务、join / group / 聚合与双世界目标，不删除 P2 位置或返回 Evidence unknown。

数值与 ok 分开传播；算术范围目标保留可达溢出，契约保证要求实际程序及公式成功。输入容量完整展开，filter 不截断来源槽位；Bool / MathInt / Fixed 系数 / Enum / Text / Option / Record 使用类型化 SMT DAG 和平坦复合值。节点 / 类型引用迭代处理，未活动载荷和 None 内值受守卫，Text 不归一化。

产物 `EncodedQuery` 只读保留 SMT 字节、raw 摘要、IR / 集合 / 目标 / 语义 / profile / 方言 / 显式生成器摘要绑定、符号映射和六类累计用量。`query::check_query` 从相同输入重建并严格比较，不修复差异。六类预算及 JSON 预算必须显式给出；每项上限包含等号，超限不返回部分查询。生成器摘要是调用方来源声明，不能由 crate 版本或本函数替代工具验收。

[独立材料](../../../contracts/map-filter-query/v0.1/README.md)覆盖 40 个文档、全部 26 个支持 op、68 条实际查询 / 2,394 个赋值，使用独立 Python 具体 IR 与 SMT 文本解释路径比对；另有手算字节、语义篡改、绑定 / 确定性、六种预算精确边界、嵌套展开拒绝及 5,000 层类型 / 图回归。既有 482 项 P2 清单在测试预算下生成 115 条查询，另 1 项静态候选因容量超限拒绝，其余保持明确未支持 / check。

P3-B 的节点目标为 `WF ∧ Pre ∧ ¬OK(target)`，包含来源、活动表达式与容量故障；无关节点、下游及 guarantee 自身故障不归入目标。[v0.2 独立材料](../../../contracts/map-filter-query/v0.2/README.md)包含 50 个文档、143 个查询目标 / 5,185 个赋值和 8 类语义变异。v0.1 保持原支持 / 拒绝，原 68 查询在两个 profile 对照改动前字节摘要；新旧 profile 的原目标 SMT 相同、绑定不同。

P3-C 使用 `WF ∧ Pre ∧ Ready ∧ (¬Unique ∨ ¬Capacity)`，Ready 包含来源及活动局部表达式成功、排除自身容量。只对目标增加完整继承槽位的全键比较，提前累计 N(N−1)/2 × K 比较预算；旧三类字节、符号和用量保持。合法 map / filter 不能从 WF 输入制造重复键，合成 O* 的唯一键谓词注入与完整程序有限比较分别验收，见 [v0.3 材料](../../../contracts/map-filter-query/v0.3/README.md)。

P3-D 使用 `WF ∧ Pre ∧ Ready ∧ ¬Coverage`，对所选直接来源与实际容量前候选作双向恰好一次全键匹配，允许重命名、键序变化与输出行换序。只为目标预收 Ns × No × K 比较成本，流式累计两方向计数；原四类查询字节、符号和预算保持。测试额外导出已有 term 引用核对选择、期望键与完整活动输出；该诊断不进入生产 API 或制品。局部关系 / 守卫变异与完整程序有限观察分别报告，见 [v0.4 材料](../../../contracts/map-filter-query/v0.4/README.md)。

[ADR 0027 / v0.5](../../../docs/query/map-filter-query-v0.5.md)保持 v0.4 的五类支持集合，以有类型恒等化简、共享、保序短名称和有界代入生成 query0.3，并绑定查询规则摘要。v0.5 的 `QueryBudgets` 必须显式提供七项 `CompactQueryLimits`；旧 profile 携带 compact 预算或 v0.5 缺失该预算均拒绝。原六项账本保留，其中输出字节按新表示实际计入；新增 compact 开销另计，失败不自动切换表示。旧四版的字节与预算行为不变。

[生产验收](../../../docs/records/2026-10-17-compact-query-production-validation.md)实际核对 27 条 AX-B01 原容量查询为 265,107–962,850 字节，均保留 100 槽位与 501 个自由符号；最大值距 1 MiB 上限有 85,726 字节余量。790 条 corpus 记录按原查询绑定进行 12,553 次有限比较，另有 324 次原容量观察。有限检查不证明完整域等价，也不说明任意输入或真实 solver 资源可行。

[ADR 0039](../../../docs/adr/0039-same-slot-lookup.md) 的 [v0.6](../../../docs/query/map-filter-query-v0.6.md) 由 `QueryProfile::MapFilterV0_6` 显式选择。仍须提供基础限额和七项紧凑限额。只在单输入经筛选和直接保键映射、保证中两处查找均取同层主键、目标为该保证或指定减法范围时局部排除异槽命中。合法但不适用时走全表构造，始终绑定 query0.4 和新版规则摘要。只与 [P4-A 0.3 独立请求入口](verification.md#本地验证计划)配对，合成模型走[独立重放入口](verification.md#slot-replay)。见[原容量验收与独立复跑](../../../docs/records/language-engineering/phase-three-02-same-slot.md#run)。

AX-B04 的 [15 个单世界 v0.5 目标](../../../docs/records/2026-12-21-p3-capacity.tsv)中，三个保证的完整查询超过 1 MiB。[隔离索引试验](../../../docs/records/2026-12-21-b04-index.md)保留原活动输入，分别核对错误筛选和优先级改写。[四个节点总性目标](../../../docs/records/2026-12-22-b04-totality.md)另验筛选故障传播。筛选和下游映射即使原正文相同，也须分别核对目标绑定。这些试验未改变 crate 的查询规则或 P4-A 请求资格，双世界非干扰仍是另一项义务。

## P3 的 lookup_join 查询

[ADR 0038](../../../docs/adr/0038-p3-lookup-join-query-encoding.md) 与[冻结规则](../../../docs/query/map-filter-join-query-v0.1.md)定义单独的 `QueryProfile::MapFilterJoinV0_1`。它在 v0.5 五类目标上增加 `lookup_join` 节点，保留 `CompactQueryLimits`，继续拒绝 `group`、`exists_rows`、聚合和双世界目标。[隔离测试](../src/query/tests/join.rs)覆盖 v0.1–v0.5 拒绝 join 以及 P4-A 对新 profile 返回 `ProfileMismatch`。

- **J5 按域核对。** [原预选 161 次](../../../docs/records/2026-12-21-query-validation-errata.md#join)和[容量 2 规范化世界](../../../docs/records/2026-12-21-p3-join-cap2.md)分开保留。[容量 2 六组 30 目标](../../../docs/records/2026-12-21-p3-join-assignments.md)及[B02 容量 3 的 12 目标](../../../docs/records/2026-12-21-p3-join-cap3.md)在各自的二值符号域逐赋值一致。三行合法满表和[下游容量故障](../../../docs/records/2026-12-21-p3-join-boundaries.md)另按定向样例核对。见[分组结果与复跑入口](../../../docs/query/verification-coverage.md#j5)。
- **查询仅到 P3。** AX-B02 三候选的 [12 份原容量查询](../../../docs/records/2026-12-21-query-validation-errata.md#capacity)均超过 1 MiB。[索引设计](../../../docs/query/high-capacity-index-review.md)的[三份保证](../../../docs/records/2026-12-21-b02-index.md)、[三份总性](../../../docs/records/2026-12-22-b02-totality.md)、[三份键与容量](../../../docs/records/2026-12-22-b02-cardinality.md)和[三份双向行覆盖查询](../../../docs/records/2026-12-22-b02-coverage.md)只在隔离脚本中生成，没有扩展 crate 支持范围。现有 [P4-A](../../../docs/query/high-capacity-model-review.md)仍拒绝此 profile 和带参函数模型。[本地验证计划](verification.md#本地验证计划)保持原支持范围。P4-B 可通过单独的重放 profile [直接重放 join](verification.md#单世界连接与分组)。

`query` 模块只负责编码，模型解码与具体重放见 [P4 组件](verification.md)。本 crate 不提供真实 solver 执行入口，编码不产生 Evidence 或执行许可。完整 P3 / P4 / P7 / P9 与公共集成仍待验收。

## 空效果结构推导

P3-E 的决策见 [ADR 0023](../../../docs/adr/0023-core-empty-effect-derivation.md)，实现见 [effects](../src/effects.rs)。

`effects::derive_empty_effects(profile, document, obligations, obligation_id, generator, limits)` 对唯一 `EffectProfile::CoreV0_1` 生成 `EffectDerivation`；`check_empty_effects` 在相同输入下重建并逐字节核对外来记录。输入复用不可变 P1 / P2 与现有 `query::GeneratorIdentity` 摘要值，不复用 `EncodedQuery` 或运行 solver。仅支持原 effect-empty 目标，旧 IR 先显式迁移。

[正式规则](../../../docs/query/core-empty-effects-v0.1.md)逐构造记录规范路径与前提，覆盖全部 P1 v0.2 节点和表达式，包括 join / group / 契约量化。输出为独立版本化的 `axiom-core-effect-derivation` / `0.1`，绑定完整 IR / P2 / 目标 / 语义 / 规则 / 生成器。Steps、PremiseEdges、PathBytes、OutputBytes 与 IR JSON 预算显式提供；不展开容量或输入世界。

只读记录提供 `canonical_bytes()`、`artifact_digest()` 与 `usage()`。完整 P1 类型与身份正确性是明确输入前提；独立 Python 重建 88 份完整记录、46 个规则 ID，并与生产路径分别拒绝 28 类记录篡改和七类合成效果坏树，见[材料](../../../contracts/core-empty-effects/v0.1/README.md)。没有五态或公共 kernel support，不能从纯性推断业务正确、总性、非干扰或外围进程无副作用。

## P3-F：字段来源与保守标签内部组件

P3-F 的决策见 [ADR 0024](../../../docs/adr/0024-core-field-origin-derivation.md)，实现见 [origins](../src/origins.rs)。

`origins::derive_field_origin` / `check_field_origin` 以显式 `OriginProfile::CoreFieldOriginV0_1`、不可变完整 P1 / P2、原 field-origin 目标、GeneratorIdentity 和 OriginLimits 重建版本化记录。只读 `OriginDerivation` 暴露规范字节、raw 摘要和五项累计用量，不返回五态或证明许可。

[正式规则](../../../docs/query/core-field-origin-v0.1.md)区分 value、selection、evaluation、declaration 前提；来源、声明 / 推导 / 传播标签和复合类型摘要可重建，保留目标值 / 行控制 / 求值上下文三根的闭包。全部五种节点和逐行表达式支持，复合字段不增加叶义务；Steps、PremiseEdges、Descriptors、PathBytes、OutputBytes 与 IR JSON 均有显式预算。图与类型共享，不展开表容量或所有来源路径。

[独立材料](../../../contracts/core-field-origin/v0.1/README.md)包含 130 份 IR、758 个目标记录、46 个规则、42 个手算区分例与 43 类篡改。82 份记录包含静态缺口；记录核对通过不等于标签规则满足，无缺口也不等于非干扰证明。P1 完整类型 / 身份仍是前提，P1 标签比较只作兼容性回归；独立期望直接从 IR / P2 重建。旧 IR / P2 / query / effect / Evidence 保持，P4 与公共 support 另行审阅。

# P4-B `group`、`group-conservation` 与聚合表达式重放窄切片审阅

日期：2026-12-20。状态：**已审阅采纳（G1–G5 已按 [ADR 0036](../adr/0036-p4-group-concrete-replay.md) 接受，正式规则冻结于 [P4-B v0.3](p4-concrete-target-replay-v0.3.md)）**。

用途：为推进四题语义闭环中 AX-B03（`group` 节点、`group-conservation` 义务及 `count_where` / `sum_where` 聚合表达式）的具体输入重放，明确拟议显式新 profile（v0.3）的语义边界、五项待决设计判断（G1–G5）、预算模型、独立手算区分矩阵与兼容性约束，供项目所有者审阅决策。

目标读者：项目所有者、P4-B 重放实现者、独立验收作者。

明确不包含：

- 不修改已接受的 [P4-B v0.1](p4-concrete-target-replay-v0.1.md)（[ADR 0026](../adr/0026-p4-concrete-target-replay.md)）或 [P4-B v0.2](p4-concrete-target-replay-v0.2.md)（[ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md)）及其冻结 `rule_digest`；
- 不定义 `group` / `count_where` / `sum_where` 的 P3 SMT 查询编码（P3 查询与 `verification::batch` 扩展另行审阅）；
- 不包含 `noninterference` 双世界重放（AX-B04 另行审阅）；
- 不改变 AX-B01 顺位、G0 暂停、C3 阻断、P6 关闭、Evidence 五态或正式 Agent 实验预注册；
- 本草案本身不授予代码实现、新公共格式发布或外部工具执行授权。

## 1. 背景与既有基线

核对仓库现行实现后，AX-B03 的已有组件基线如下：

| 阶段 / 组件 | 对 `group` 与聚合表达式的现状 | 依据 |
| --- | --- | --- |
| P1（规范化与类型分析） | 已支持 `group` 节点（`keys`、`aggregates`）、`count_where`、`sum_where` 及绑定环境移位 | [IR v0.2](../ir/axiom-ir-v0.2.md#group) · [`nodes.rs`](../../crates/axiom-ir/src/nodes.rs) · [`expressions.rs`](../../crates/axiom-ir/src/expressions.rs) |
| P2（IR 派生义务 v0.2） | 已生成 AX-B03 三候选完整义务（14 / 17 / 17 项），含 `group-conservation` 与 4 处 `numeric-range`，并由四题义务族回归锁住 | [P2 v0.2](../evidence/ir-derived-obligations-v0.2.md#group-覆盖守恒与归因区分) · [义务测试](../../crates/axiom-ir/tests/obligations.rs) |
| P3-E / P3-F（结构推导） | 已支持 `group`、`count_where`、`sum_where` 的 `effect-empty` 与 `field-origin` 推导 | [`effects/rules.rs`](../../crates/axiom-ir/src/effects/rules.rs) · [`origins/nodes.rs`](../../crates/axiom-ir/src/origins/nodes.rs) |
| P4-B v0.1 / v0.2（具体目标重放） | 显式拒绝 `group`、`count_where`、`sum_where`（`UnsupportedFeature`）与 `group-conservation`（`UnsupportedKind`） | [P4-B v0.1](p4-concrete-target-replay-v0.1.md) · [P4-B v0.2](p4-concrete-target-replay-v0.2.md) |
| P3 查询与 `verification::batch` | 仅支持 `map` / `filter`，继续拒绝 AX-B03 候选 | [离线批次记录](../records/2026-12-20-offline-verification-batch.md) |

AX-B03 三份已迁移 IR v0.2 原件（[`ax-b03-correct.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b03-correct.jcs)、[`ax-b03-wrong-single-group.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b03-wrong-single-group.jcs)、[`ax-b03-wrong-unit-sum.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b03-wrong-unit-sum.jcs)）共享输入 `usage_events`（主键 `event_id`，字段 `account_id`、`units: Int[0,1000]`）、输出 `account_usage`（主键 `account_id`，字段 `event_count: Int[0,100]`、`total_units: Int[0,100000]`）和同一条 `guarantee`（`sha256:a32cb2ae...`，遍历 `usage_events` 按 `account_id` 查输出组，并用 `count_where` / `sum_where` 分别核对 `event_count` 与 `total_units`）。两份错误候选在 `group` 之前插入上游 `map` 改写 `account_id = "ALL"` 或 `units = 1`。

三候选动态义务分布（除去 5 项已具备实现的结构义务 `ir-structure`、`effect-empty` 与 3 个 `field-origin`）：

| 候选 | 动态义务总数 | 业务保证 | 保证内 `count_where` / `sum_where` 范围 | `group` `count` / `sum` 范围 | `group` `row-coverage` / `group-conservation` | 上游 `map` 三项（总性/基数/覆盖） |
| --- | ---: | --- | --- | --- | --- | --- |
| `ax-b03-correct` | 9 | `ff7a2353` | `1843b340` / `f3fa67fc` | `5d3edd0e` / `3a5cf79d` | `6c331b23` / `42b663a0` | 无 |
| `ax-b03-wrong-single-group` | 12 | `0def59e4` | `0bb841b7` / `5c816716` | `295c073e` / `ddce9c6a` | `eac61213` / `fddc387a` | 3 项 |
| `ax-b03-wrong-unit-sum` | 12 | `68eaf44c` | `21b2384f` / `adc2c14c` | `33e2ff19` / `d7ed61b4` | `63817ef5` / `db6c286b` | 3 项 |

## 2. 拟议显式 Profile 与兼容边界

1. **严格冻结 v0.1 与 v0.2**：`axiom-p4-map-filter-replay-v0.1` 与 `axiom-p4-map-filter-join-replay-v0.2` 的规范字节、`rule_digest`、目标支持集合与对 `group` / `count_where` / `sum_where` 的拒绝保持不变。
2. **新增显式 Profile**：拟议新增 `axiom-p4-map-filter-join-group-replay-v0.3`（导出 `version: "0.3"` 观察并绑定对应 `p4-concrete-target-replay-v0.3.md` 的 `rule_digest`，须经专门 ADR 批准后再实现）。
3. **支持集合增量**：
   - 节点集合：`input`、`filter`、`map`、`lookup_join`、`group`。
   - 表达式集合：在 v0.2 基础上增加 `count_where` 与 `sum_where`（`exists_rows` 见 G4）。
   - 目标集合：在 v0.2 五类目标基础上增加 `group-conservation`（共六类 `prove` 目标）。
   - `noninterference` 契约仍保留身份，不当作单世界 Pre 或 guarantee，且不为其产出结论。
4. **来源与管线隔离**：在 P3 `group` 查询编码尚未独立接受前，含 `group` / `count_where` / `sum_where` 的 IR 仅通过 `provided-world` 有限输入重放；`verification::batch`、`plan_compact_verification` 与 `solver-diagnostic-host` 不为 AX-B03 构造占位请求或清单。

## 3. 核心语义与五项待决设计边界（G1–G5）

### G1：聚合类 `numeric-range` 见证形状（非二元运算位置）

在 v0.1 / v0.2 中，`numeric-range` 仅覆盖二元算术（`int_add`、`int_sub`、`fixed_add`、`fixed_sub`），见证闭合为 `{kind, location, operands: [a, b], mathematical_value, result_type}`。但 `group.aggregates[i]`、`count_where` 和 `sum_where` 是对 `N` 条匹配行的聚合，不存在两个二元操作数。

| 维度 | 方案 A（推荐）：聚合见证使用 `matched_rows`，不填伪 `operands` | 方案 B：统一保留 `operands: []` 空数组 |
| --- | --- | --- |
| 语义清晰度 | 二元算术保持 `operands: [a, b]`；聚合越界闭合为 `{kind:"numeric-range", location, matched_rows, mathematical_value, result_type}`（`matched_rows` 为规范十进制字符串），直观说明参与计数的分组/匹配行数 | 空数组 `operands: []` 缺乏参与聚合的行数信息，且与二元运算字段名语义冲突 |
| 与既有原则一致性 | 遵守 [P4-B v0.1](p4-concrete-target-replay-v0.1.md#内部观察身份与诊断)“不填伪 operands”原则 | 为对齐旧键名引入无意义的空字段 |

同时固定两类聚合位置的动态 `location.context`：

- `group` 节点 `["aggregates", i]`：压入 `[{node: group_id, key: group_key}]`（精确定位越界的组键 `k`）；
- `count_where` / `sum_where` 表达式本身越界：使用其调用点已有的外层 `context`；其内部 `predicate` 或 `value` 求值故障时，将扫描表当前行 `{node: scanned_table_id, key: row_key}` 压入 `context`。

### G2：`group` 节点求值、`row-coverage` 键去重与 `group-conservation` 目标形状

依据[首域语义 v0.2](../semantics/keyed-finite-table-semantics-v0.2.md#按键分组与聚合)与 [P2 v0.2](../evidence/ir-derived-obligations-v0.2.md#group-覆盖守恒与归因区分)：

1. **`group(source, keys, aggregates, table_type)` 求值**：
   - 上游 `!source.ok` 时直接记录 `Cause::Dependency { node, source, cause }` 并设 `ready = false, ok = false`。
   - 令 `S = source.rows`。空 `S` 产生空 `O* = []`（绝不为不存在的组造零值行）。
   - 按 `keys` 投影将 `S` 划分为有序分区 `M(k) = { s ∈ S | k(s) == k }`（按输出主键规范序排列，`keys` 由 P1 保证非空、非可选、标量、`public`）。
   - 按规范组键序遍历每个实际组 `k`：严格求值全部 `aggregates[0..m]`（不因首个聚合越界跳过同组其他兄弟聚合），`count` 求数学计数 `|M(k)|`，`sum(f)` 用有界十进制加法求 `M(k)` 上 `s[f]` 的精确数学和（`Int` 或同 `scale` `Fixed`），对照输出记录字段声明范围；任一聚合越界记录对应 `numeric-range` 实例/首见证和节点首个 `Cause::Range(location)`。
   - 节点 `ready = true` 当且仅当 `source.ok` 且所有组的全部聚合无越界；随后检查 `|O*| <= declared_capacity`（超限时 `Cause::Capacity`）。
2. **`row-coverage` 在 `group` 上的双向比较**：
   - 与 `map` / `filter` / `lookup_join` 一对一不同，多个源行可归属同一组键 `k`。
   - 按 [P2 v0.2](../evidence/ir-derived-obligations-v0.2.md#group-覆盖守恒与归因区分)，`group` 的期望输出键集合是去重后的规范组键序列 `Distinct({ k(s) | s ∈ S })`；将其与 `O*` 输出键核对双向恰好一次匹配（既拒绝漏掉非空组，也拒绝多出空组或重复组键）。
3. **新增 `group-conservation` 目标观察与见证形状**：
   - `ready == false` 时返回 `target-not-violated`，`observation` 闭合为 `{kind:"group-conservation", node, ready:false, cause}`（与 `key-cardinality` / `row-coverage` 保持一致）。
   - `ready == true` 时直接从直接来源 `S` 独立复算：
     - **逐组检查**（按规范组键序、再按 `aggregates` 下标）：核对每组 `count == |M(k)|`、`sum(f) == Σ_{s ∈ M(k)} s[f]`；首个不符返回 `target-violated`，见证闭合为 `{kind:"group-conservation", node, reason:"group-aggregate", key, aggregate, expected, actual}`；
     - **全局检查**（按 `aggregates` 下标）：核对 `Σ count == |S|`、`Σ sum(f) == Σ_{s ∈ S} s[f]`；首个不符返回 `target-violated`，见证闭合为 `{kind:"group-conservation", node, reason:"global-aggregate", aggregate, expected, actual}`；
     - 均成立时（含 `aggregates` 为空的空合取情形）返回 `target-not-violated`，`observation` 闭合为 `{kind:"group-conservation", node, ready:true, per_group:true, global:true}`。
   - 对合法 P1 `group` 程序（含上游 `map` 改写账户或用量的 `wrong-single-group` / `wrong-unit-sum`），分组对其直接来源 `S` 忠实守恒，业务错误由 `contract-guarantee` 区分；与 v0.1 相同，[P2 v0.2 表格](../evidence/ir-derived-obligations-v0.2.md#group-覆盖守恒与归因区分)中的 5 组局部守恒/覆盖区分负例（漏零用量组、错组和、总和相同但逐组错、空表）通过仅测试可见的局部注入关系核对。

### G3：`count_where` 与 `sum_where` 的求值与条件可达性

- 引用表 `T` 若 `!T.ok`，直接返回 `Err(T.cause)`（与 `forall_rows` / `lookup` 一致）。
- 按 `T` 规范主键序严格扫描全部活动行 `u ∈ T`（不因某行故障跳过后续行），每行压入 `context: {node: T, key: key(u)}` 与环境 `bound(0) = u`（原有绑定顺移 +1，匹配 AX-B03 中 `[u, g, e]` 的 `0 / 1 / 2`）。
- **条件可达性（推荐规则）**：对 `sum_where`，仅当 `predicate(u)` 求值成功且为 `true` 时才求值 `value(u)`（与 `if` 分支可达性一致，避免未选中行上的守卫算术制造伪故障）；若任一行的 `predicate` 或被选中行的 `value` 发生故障，整个 `count_where` / `sum_where` 传播首个根因故障且**不**额外制造自身聚合范围违例。
- 仅当全部扫描无故障时，统计 1 次 `numeric-range` 到达实例（空匹配集得 `0` 或带 `result_type.scale` 的 `0`）并核对 `result_type` `[lower, upper]`。

### G4：`exists_rows` 保持拒绝

AX-B01 至 AX-B04 均不使用 `exists_rows`，且现有 v0.1 回归包含 `unsupported-dead-branch` 对 `exists_rows` 的拒绝验证。**推荐在 v0.3 继续拒绝 `exists_rows`（`UnsupportedFeature`）**，保持最小窄切片边界，待有具体任务需要时再单列扩展。

### G5：预算收费与本机行诊断隔离

1. **有界预算**：沿用现有 `ReplayLimits` 全部成员，不新增未受控结构：
   - 分组键比较与排序扣 `comparisons`、`evaluation_steps`、`text_bytes`、`digit_work`；
   - 数学计数/累加逐次扣 `digit_work` 并观测 `integer_digits`；
   - `count_where` / `sum_where` 每次扫描行先扣 `evaluation_steps`，构造分组记录扣 `rows` / `value_cells`；
   - 预算耗尽返回 `ReplayError::ResourceLimit`，绝不返回部分观察或降级为 `target-not-violated`。
2. **本机行诊断隔离**：AX-B03 保证中 `and(eq(g.event_count, count_where), eq(g.total_units, sum_where))` 的逐行可读诊断若后续扩展，仍留在 `DiagnosedReplay` / `RowDiagnosis` 层，绝不改变规范 `TargetReplayObservation` 字节。

## 4. AX-B03 独立手算区分矩阵与验收集合

以下五组输入用于 AX-B03 三候选的独立手算验收（基于 [AX-B03 公开夹具](../../benchmarks/keyed-finite-table-v0.1/ax-b03/fixtures/base.input.json) 与[四题对照稿](../research/surface-syntax-examples.md#usage-bindings)，不改动冻结基准文件）：

| 输入场景 | `ax-b03-correct` | `ax-b03-wrong-single-group` | `ax-b03-wrong-unit-sum` | 检验目的 |
| --- | --- | --- | --- | --- |
| 1. `base`（`A1`: `E1=4, E2=6`; `A2`: `E3=3`） | 9 项动态目标均 `target-not-violated`（`A1(2,10), A2(1,3)`） | `group` 的覆盖/守恒及上游 `map` 目标均 `target-not-violated`；**仅 `contract-guarantee` 违例**（`reason:"false"`，`E1` 按 `A1` 查输出 `ALL(3,13)` 缺失） | `group` 的覆盖/守恒及上游 `map` 目标均 `target-not-violated`；**仅 `contract-guarantee` 违例**（`reason:"false"`，`A1` 输出 `total_units=2 != 10`） | 区分直接来源守恒与原输入业务保证，验证不沿用旧 v0.1 指定标签 |
| 2. `unit-one-only`（仅 `A1`: `E1=1, E2=1`） | 9 项均 `target-not-violated` | `contract-guarantee` 违例（`A1` 缺失，输出只有 `ALL`） | **全部 12 项动态目标均 `target-not-violated`**（原 `units` 恰为 1） | 验证有限输入 `target-not-violated` 不能外推普遍正确 |
| 3. `zero-unit-event`（仅 `A1`: `E1=0`） | 9 项均 `target-not-violated`（产出 `A1(1,0)`） | `contract-guarantee` 违例（`A1` 缺失） | `contract-guarantee` 违例（输出 `total_units=1 != 0`） | 核对零用量单事件仍产生分组且计数 1、总和 0 |
| 4. `boundary`（空 `usage_events`） | 9 项均 `target-not-violated`（空输出） | 12 项均 `target-not-violated`（空输出） | 12 项均 `target-not-violated`（空输出） | 验证空输入不造零值组 |
| 5. `invalid`（重复主键 `EX`） | 全部 `input-rejected`（`duplicate-key`） | 全部 `input-rejected`（`duplicate-key`） | 全部 `input-rejected`（`duplicate-key`） | 验证输入主键冲突在分组前拒绝 |

除 AX-B03 外，后续实现还须配合独立 Python 解释器覆盖合成边界：

- **聚合 `numeric-range` 越界**：`group.aggregates` 中 `count` / `sum(Int)` / `sum(Fixed)` 越界（检验 G1 `matched_rows` 与 `context: [{group, key}]`，以及同组兄弟聚合严格可达性）、`count_where` / `sum_where` 在 `guarantee` 中越界、`sum_where` 未选中行含故障算术不触发故障（检验 G3 条件可达性）、空 `aggregates` 列表（`group-conservation` 空合取成立）。
- **复合分组键与容量超限**：双列分组键（如 `(Text, Enum)`）、`group` 输出容量小于实际组数（`totality` 与 `key-cardinality` 报 `capacity`，`row-coverage` 与 `group-conservation` 仍 `ready: true` 成立）、上游 `filter`/`map` 故障传播 `dependency`。
- **局部关系注入负例**：测试构建内直接核对 [P2 v0.2](../evidence/ir-derived-obligations-v0.2.md#group-覆盖守恒与归因区分) 的 5 组 `row-coverage` / `group-conservation` 区分例（漏零用量组、错组和、全局和相同但逐组错、全局和错、空表）。
- **版本与预算隔离**：验证 v0.1 / v0.2 继续拒绝全部 `group` / `count_where` / `sum_where` IR，v0.3 继续拒绝 `exists_rows`（G4），跨 profile 严格重建拒绝，以及 `comparisons`、`digit_work`、`evaluation_steps`、`value_cells`、`rows`、`path_bytes`、`output_bytes` 精确差一预算边界。

## 5. 停止线与后续进入条件

1. 本审阅草案须经项目所有者确认 G1–G5，再立项 `ADR 0036` 冻结 `docs/query/p4-concrete-target-replay-v0.3.md`，随后进入 `radishaxiom-ir` 实现与独立 Python 解释器交叉验收。
2. 完成 P4-B v0.3 本机验收后，仍只产生有限输入重放观察，不自动开放 P3 `group` 查询编码、`verification::batch` 占位清单或 `noninterference` 双世界重放；G0 / C3 / P6 停止线与实验预注册保持不变。

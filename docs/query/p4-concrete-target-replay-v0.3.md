# P4-B 具体输入与精确目标重放 v0.3

日期：2026-12-20。状态：Accepted，依据 [ADR 0036](../adr/0036-p4-group-concrete-replay.md)，在保持 [v0.1](p4-concrete-target-replay-v0.1.md) 与 [v0.2](p4-concrete-target-replay-v0.2.md) 冻结原样不变的前提下，以显式新 profile 扩展 `group` 节点、`group-conservation` 义务及 `count_where` / `sum_where` 聚合表达式的具体输入重放。

用途：供 `radishaxiom-ir` 内部 v0.3 重放器与独立有限 Python 解释器共同遵守，并由 `rule_digest` 绑定其原始 UTF-8 字节。本文不定义 P3 `group` 查询编码、真实 solver 执行、完整 Evidence、独立 Go checker、产品运行时、`exists_rows` 或 `noninterference` 双世界重放。

## 规范来源与支持集合

输入与绑定规则沿用 [v0.1](p4-concrete-target-replay-v0.1.md#规范来源与支持集合) 与 [v0.2](p4-concrete-target-replay-v0.2.md#规范来源与支持集合)。

显式 profile 为 `axiom-p4-map-filter-join-group-replay-v0.3`。制品 `format` 仍为 `axiom-p4-target-replay-observation`，`version` 为 `0.3`，`rule_digest` 绑定本文原始 UTF-8 字节。既有 `v0.1` 与 `v0.2` 及其 `version`、规则摘要和拒绝边界保持不变。

支持集合在 v0.2 基础上精确增加：

- 节点集合：`input`、`filter`、`map`、`lookup_join`、`group`。
- 表达式集合：v0.2 全部表达式外新增 `count_where` 与 `sum_where`；`exists_rows` 继续拒绝并返回 `UnsupportedFeature`。
- 目标集合：prove expectation 的 `numeric-range`、`totality`、`key-cardinality`、`row-coverage`、`group-conservation`、`contract-guarantee`（共六类）。

整图支持扫描仍在输入与目标求值前执行。`noninterference` 契约保留身份，不当作单世界 Pre 或 guarantee；请求 `noninterference` 目标仍返回 `UnsupportedKind`。在 P3 `group` 查询编码尚未独立接受前，含 `group` / `count_where` / `sum_where` 的 IR 仅通过 `provided-world` 重放。

## `group` 节点求值规则

依据[首域语义 v0.2](../semantics/keyed-finite-table-semantics-v0.2.md#按键分组与聚合)与 [IR v0.2](../ir/axiom-ir-v0.2.md#group)，对拓扑序中遇到的每个 `group(source, keys, aggregates, table_type)` 节点执行以下步骤：

1. **上游依赖检查**：若 `!source.ok`，记 `ready = false, ok = false`，`cause = dependency(node, source, source.cause)`，不执行分组。
2. **有序分区**：令 `S = source.rows`。按 `keys` 声明顺序（与输出主键顺序一致）为每个源行 `s ∈ S` 投影分组键 `k(s)`，按输出表主键规范序将 `S` 分区为有序组列表 `[(k_0, M(k_0)), ..., (k_{m-1}, M(k_{m-1}))]`（每组 `|M(k)| >= 1`）。空 `S` 产生空分区与空 `O* = []`，不为不存在的组构造零值行。
3. **逐组严格聚合**：按规范组键序遍历每个组 `(k, M(k))`：
   - 将动态上下文压入 `[{node: group_id, key: k}]`；
   - 按 `aggregates` 数组下标 `i = 0..aggregates.len()` 严格求值每一项（不因首个聚合越界跳过同组兄弟聚合）：
     - `count`：数学计数 `|M(k)|`，结果类型从输出表对应字段读取（`Int[lower, upper]`）；
     - `sum(field)`：以有界十进制加法对 `M(k)` 中全部 `s[field]` 求精确数学和（`Int` 或同 `scale` `Fixed`），结果类型从输出表对应字段读取；
     - 若所选目标为 `numeric-range` 且 `(anchor == group_id, path == ["aggregates", i])`，统计 1 次到达实例；
     - 若数学值不在输出字段声明 `[lower, upper]` 内，记录首个聚合 `numeric-range` 见证（`matched_rows = |M(k)|`，`location.context = [{node: group_id, key: k}]`），并在节点尚未记录首个故障时记录 `Cause::Range(location)`；
   - 弹出动态上下文；
   - 若本组所有聚合均无越界，构造输出记录（字段按输出记录定义排序，填入分组键与聚合值）并追加到 `O*`。
4. **就绪与容量检查**：
   - `ready = true` 当且仅当 `source.ok` 且所有组的全部聚合无越界；
   - 若 `!ready`，清空 `O*` 且 `ok = false`；
   - 若 `ready`，`O*` 按输出主键规范排序并检查 `|O*| <= declared_capacity`；超限时记 `Cause::Capacity` 且 `ok = false`，否则 `ok = true`；
   - 节点的 `selected` 固定为 `S = source.rows`。

## `count_where` 与 `sum_where` 表达式求值规则

1. 查找所引用的输入或输出表 `T = interfaces[(table.kind, table.name)]`。若 `!T.ok`，返回 `Err(T.cause)`。
2. 按 `T.rows` 规范主键序严格扫描全部活动行 `u ∈ T.rows`（不因某行故障跳过后续行）：
   - 压入动态上下文 `{node: T, key: key(u)}` 与绑定环境 `bound(0) = u`（原有绑定索引顺移 +1）；
   - 在路径 `(*path, "predicate")` 求值 `predicate`：
     - 若故障，记录首个子故障；
     - 若为 `true`：匹配行数 `matched_rows += 1`；对 `sum_where`，在路径 `(*path, "value")` 求值 `value`（若故障记录首个子故障，否则以有界十进制加法累加到数学和）；
     - 若为 `false`：对 `sum_where` **不求值** `value`（条件可达性）；
   - 弹出上下文与绑定环境。
3. 若扫描中出现任何 `predicate` 或被选中行的 `value` 故障，直接返回首个子故障，且**不**在当前聚合表达式位置制造 `numeric-range` 违例（若所选目标恰好为该聚合位置，到达实例仍按进入该表达式计数，但不生成违例见证）。
4. 若全部扫描无故障：
   - `count_where` 的数学值为 `matched_rows`；`sum_where` 在空匹配集上数学值为 `0`（`Fixed` 保留 `result_type.scale`）；
   - 核对数学值是否落入 `result_type` 的 `[lower, upper]`：落入则返回该值；越界时记录聚合 `numeric-range` 见证（`location` 使用进入该表达式时的外层上下文，`matched_rows` 为匹配行数）并返回 `Cause::Range(location)`。

## 目标归因与闭合形状变化

v0.3 保留 v0.2 全部四类 `cause`（`range`、`capacity`、`dependency`、`join-match`），并精确定义以下三项观察/见证规则：

1. **聚合类 `numeric-range` 见证**：
   - 二元算术（`int_add`、`int_sub`、`fixed_add`、`fixed_sub`）维持 `{kind:"numeric-range", location, operands, mathematical_value, result_type}`；
   - 聚合位置（`group.aggregates[i]`、`count_where`、`sum_where`）不填伪 `operands`，闭合为：
     ```json
     {
       "kind": "numeric-range",
       "location": { "...": "..." },
       "matched_rows": "3",
       "mathematical_value": { "...": "..." },
       "result_type": { "...": "..." }
     }
     ```
2. **`row-coverage` 在 `group` 节点上**：
   - `ready == false` 时与 v0.1/v0.2 相同返回 `{kind:"row-coverage", node, ready:false, cause}`；
   - `ready == true` 时先从 `selected = source.rows` 投影 `keys` 并去重为规范有序期望键序列 `Distinct({k(s) | s ∈ S})`，再与 `O*` 输出键核对双向恰好一次匹配（与 `map` / `filter` / `lookup_join` 共用同一 `forward` / `backward` 见证格式）。
3. **新增 `group-conservation` 目标**：
   - 仅 `group` 节点产生此义务。`ready == false` 时返回 `target-not-violated`，`observation` 闭合为 `{kind:"group-conservation", node, ready:false, cause}`；
   - `ready == true` 时从直接来源 `S` 独立计算每组期望值与全局期望值：
     - 先按规范组键序、再按 `aggregates` 下标核对 `O*` 中每组每个聚合字段是否等于期望值；首个不符返回 `target-violated`，见证闭合为：
       `{kind:"group-conservation", node, reason:"group-aggregate", key, aggregate, expected, actual}`；
     - 再按 `aggregates` 下标核对全局总和（`Σ count == |S|`、`Σ sum(f) == Σ_{s ∈ S} s[f]`）；首个不符返回 `target-violated`，见证闭合为：
       `{kind:"group-conservation", node, reason:"global-aggregate", aggregate, expected, actual}`；
     - 全部成立（含 `aggregates` 为空的空合取）时返回 `target-not-violated`，`observation` 闭合为：
       `{kind:"group-conservation", node, ready:true, per_group:true, global:true}`。
   - `expected` 与 `actual` 使用原 `int` / `fixed` tagged 值（不截断数学总和）。

## 预算、诊断隔离与验收要求

1. **预算**：复用现有 `ReplayLimits` 全部成员。分组键比较、排序去重与 `count_where`/`sum_where` 扫描先扣 `evaluation_steps`、`comparisons`、`text_bytes`；数学计数与累加先扣 `digit_work` 并观测 `integer_digits`；输出行与上下文先扣 `rows`、`value_cells`、`path_bytes`；两遍编码前扣 `output_bytes`。任何预算耗尽返回 `ReplayError::ResourceLimit`，绝不产生部分观察或降级为 `target-not-violated`。
2. **诊断隔离**：任何后续面向 AX-B03 的本机逐行诊断扩展均留在 `DiagnosedReplay` 层，不修改 `TargetReplayObservation` 规范字节。
3. **独立验收**：独立 Python 解释器直接解释原 IR 实现上述 `group`、`group-conservation`、`count_where`、`sum_where` 规则，并与 Rust v0.3 逐字节核对 AX-B03 五组区分输入 × 三候选、聚合 `numeric-range` 越界、`sum_where` 条件可达性、空 `aggregates`、复合分组键与容量超限、局部 5 组覆盖/守恒注入负例、v0.1/v0.2 拒绝 `group` 与 v0.3 拒绝 `exists_rows`，以及差一预算边界。

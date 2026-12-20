# ADR 0036：P4 具体输入与精确目标重放扩展 `group` 与聚合表达式（v0.3）

日期：2026-12-20。状态：Accepted，项目所有者于 2026-12-20 确认[审阅草案](../query/p4-group-replay-review.md)中的 G1–G5 并批准进入受控实现。

## 背景

[ADR 0026](0026-p4-concrete-target-replay.md) 的 P4-B v0.1 与 [ADR 0035](0035-p4-lookup-join-concrete-replay.md) 的 P4-B v0.2 已分别覆盖 `map` / `filter` 与 `lookup_join`。P1、P2、P3-E 与 P3-F 均已支持 `group` 节点、`group-conservation` 义务与 `count_where` / `sum_where` 聚合表达式，AX-B03 三候选仅剩动态重放能力待闭合。

由于 `group` 引入了新的义务目标类别 `group-conservation`、非二元聚合位置的 `numeric-range` 见证，以及 `group` 上去重后的 `row-coverage` 规则，必须通过新的显式 profile 演进，保持 v0.1 与 v0.2 冻结字节与拒绝行为不变。

## 决定

1. **保留 v0.1 / v0.2 冻结边界**：`axiom-p4-map-filter-replay-v0.1` 与 `axiom-p4-map-filter-join-replay-v0.2` 及其规则字节、`rule_digest` 和对 `group` / `count_where` / `sum_where` / `group-conservation` 的拒绝保持不变。
2. **新增显式 v0.3 重放 Profile**：新增 `ReplayProfile::MapFilterJoinGroupV0_3`（字符串身份 `axiom-p4-map-filter-join-group-replay-v0.3`），导出 `version: "0.3"` 的 `axiom-p4-target-replay-observation`，并绑定[规则 v0.3](../query/p4-concrete-target-replay-v0.3.md) 的原始 UTF-8 `rule_digest`。支持节点为 `input`、`filter`、`map`、`lookup_join`、`group`，支持表达式新增 `count_where`、`sum_where`，支持目标新增 `group-conservation`。
3. **G1（聚合类 `numeric-range` 见证采用 `matched_rows`）**：二元算术维持 `{kind:"numeric-range", location, operands, mathematical_value, result_type}`；`group.aggregates[i]`、`count_where` 与 `sum_where` 越界不填伪 `operands`，闭合为 `{kind:"numeric-range", location, matched_rows, mathematical_value, result_type}`。`group.aggregates[i]` 的动态 `location.context` 压入 `[{node: group_id, key: group_key}]`。
4. **G2（`group` 求值、去重 `row-coverage` 与 `group-conservation` 形状）**：
   - 空直接来源 `S` 产生空 `O*`，不制造零值组；按规范组键序严格求值全部 `aggregates`（不短路同组兄弟聚合），使用有界十进制加法计算精确数学和。
   - `row-coverage` 在 `group` 上先对 `{k(s) | s ∈ S}` 去重再与 `O*` 做双向恰好一次比对。
   - `group-conservation` 在 `ready == false` 时返回 `target-not-violated`（`{kind:"group-conservation", node, ready:false, cause}`）；`ready == true` 时先按 `(规范组键, aggregate 下标)` 查逐组等式（`reason:"group-aggregate"`），再查全局守恒（`reason:"global-aggregate"`）；空 `aggregates` 视为空合取成立（`{kind:"group-conservation", node, ready:true, per_group:true, global:true}`）。
5. **G3（`count_where` / `sum_where` 条件可达性）**：按扫描表规范主键序严格扫描全部活动行；对 `sum_where`，仅在 `predicate(u) == true` 时求值 `value(u)`；内部故障传播首个根因且不额外制造父聚合范围违例；全部无故障时统计 1 次 `numeric-range` 实例并核对 `result_type`。
6. **G4（`exists_rows` 继续拒绝）**：v0.3 继续对 `exists_rows` 返回 `UnsupportedFeature`，保持窄切片边界与既有负例回归。
7. **G5（预算与诊断隔离）**：复用既有 `ReplayLimits` 成员，先收费后执行；后续 AX-B03 本机行诊断仅扩展 `DiagnosedReplay` 层，不修改规范观察字节。

精确规则、求值、见证、预算与验收要求见 [P4-B 具体输入与精确目标重放 v0.3](../query/p4-concrete-target-replay-v0.3.md)。

## 影响与接受范围

新增内部重放 profile 与独立验收材料；不修改语义快照、IR v0.2、P2 v0.2、P3 查询 v0.1–v0.5、P4-A、P4-B v0.1 / v0.2、`verification::batch`、Evidence、registry 或冻结基准夹具。不新增外部依赖。

接受本决定只授权 P4-B v0.3 的内部 Rust 实现、独立 Python 解释器扩展和本机合成验收。它不授权 P3 `group` SMT 查询编码、`verification::batch` 对 AX-B03 开放占位清单、`noninterference` 双世界重放、真实 solver 执行、Evidence v0.2 变更、独立 Go checker 改动、远程写入或正式 Agent 实验。

## 验收与停止线

必须展示 AX-B03 三候选在五组区分输入（`base`、`unit-one-only`、`zero-unit-event`、`boundary`、`invalid`）上的逐目标观察与独立 Python 解释器逐字节一致，覆盖聚合 `numeric-range` 越界、`sum_where` 条件可达性、空 `aggregates`、复合分组键与容量超限、局部 5 组 `row-coverage` / `group-conservation` 注入负例、v0.1 / v0.2 拒绝 `group` 与 v0.3 拒绝 `exists_rows`，以及差一预算边界。当前世界未违反不等于普遍证明。

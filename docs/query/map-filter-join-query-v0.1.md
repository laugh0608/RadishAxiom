# map / filter / lookup_join query v0.1：确定性紧凑表示

日期：2026-12-20。状态：Accepted，依据 [ADR 0038](../adr/0038-p3-lookup-join-query-encoding.md)，在保持 [v0.1](map-filter-query-v0.1.md)–[v0.5](map-filter-query-v0.5.md) 冻结原样不变的前提下，以显式新 profile 扩展 `lookup_join` 节点的 `QF_UFLIA` 紧凑查询编码。

用途：供 `radishaxiom-ir` 内部 P3 编码器与独立有限语义验收共同遵守，并由 `query_rules` 绑定本文原始 UTF-8 字节的 raw SHA-256。本文不包含 `group`、`exists_rows`、`count_where`、`sum_where`、`noninterference`、P4-A 新 profile、真实 solver 执行、Evidence 或独立 checker 支持。

## 身份与支持集合

profile 为 `axiom-p3-map-filter-join-query-v0.1`（`QueryProfile::MapFilterJoinV0_1`），artifact 沿用 `axiom-smtlib2-qf-uflia-query0.3`，方言为 `SMT-LIB-2.6/QF_UFLIA`。绑定字段沿用 [v0.5](map-filter-query-v0.5.md#身份与支持集合)，其中 `query_rules` 值为本文完整 UTF-8 字节的 raw SHA-256。

支持集合在 [v0.5](map-filter-query-v0.5.md#身份与支持集合) 基础上精确扩展：

- 节点集合：`input`、`filter`、`map`、`lookup_join`。
- 表达式集合：沿用 v0.5 全部表达式；继续拒绝 `exists_rows`、`count_where`、`sum_where`（`UnsupportedFeature`）。
- 目标集合：`prove` 期望的五类单世界动态义务：`numeric-range`、`totality`、`key-cardinality`、`row-coverage`、`contract-guarantee`；继续拒绝 `group-conservation`、`noninterference`（`UnsupportedKind`）及非 `prove` 义务（`NotProve`）。
- 预算要求：与 v0.5 相同，调用方必须显式提供 `CompactQueryLimits`（缺省返回 `BudgetProfileMismatch`），资源超限返回带 `QueryStage` 的 `ResourceLimitAtStage` / `CompactResourceLimit`。

整图支持扫描在表规划与符号分配前执行；绝不跳过未选中节点或契约中的未支持构造。既有 `v0.1`–`v0.5` 继续对 `lookup_join` 返回 `UnsupportedFeature`。

## `lookup_join` 规划预检与 `QF_UFLIA` 编码规则

依据[首域语义 v0.2](../semantics/keyed-finite-table-semantics-v0.2.md#左查找连接)与 [ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md)，对拓扑序中遇到的 `lookup_join(left: L, right: R, pairs: P, fields: F, table_type: T)`：

### 1. 分配前规划预检（`Plan::new`）

1. 输出槽位数 `extent(O) = extent(L) = N_L`，记 `N_R = extent(R)`。
2. 在分配任何 SMT 项前，按 `N_L × N_R × |P|`（带 `checked_mul` 防溢出）向 `SlotComparisons` 预收右表匹配比较费用。
3. 为 `fields` 中每个字段表达式按 `multiplicity = N_L` 递归预收 `ExpressionInstances`（与 `map` 相同）。

### 2. 原 DAG 构造顺序

1. 令 `L = tables[left]`、`R = tables[right]`、`layout = layouts.records[T.record_type]`、`both_ok = and(L.ok, R.ok)`。
2. 预先计算右表确定性默认载荷 `default_R = layouts.default_value(R.layout, literals[""])`。
3. 预收输出槽位与可选覆盖槽位 `ValueCells`。若所选目标为本节点的 `row-coverage`，记 `selected[i] = L.slots[i].active`。
4. 按左槽索引 `i = 0..N_L` 依次构造：
   - 令 `cnt_i = 0`，`matched_row_i = default_R`；
   - 按右槽索引 `j = 0..N_R` 依次计算：
     - 对 `pairs` 中每项 `(lf, rf)` 依次调用 `layouts.equal(L[i].lf, R[j].rf)`；
     - `m_{i,j} = and([R[j].active, eq_0, ..., eq_{|P|-1}])`；
     - `cnt_i = cnt_i + ite(m_{i,j}, 1, 0)`；
     - `matched_row_i = layouts.ite(m_{i,j}, R[j].data, matched_row_i)`；
   - 唯一匹配判定 `exact_one_i = (cnt_i = 1)`；
   - 匹配合法条件 `match_ok_i = implies(L[i].active, exact_one_i)`，压入 `success`；
   - 字段求值可达条件 `field_reach_i = and([both_ok, L[i].active, exact_one_i])`；
   - 在绑定环境 `bound(0) = L[i].data`、`bound(1) = matched_row_i` 下，按 `fields` 数组下标 `k = 0..|F|` 依次以路径 `["fields", k, "expression"]` 与可达条件 `field_reach_i` 求值每个字段表达式 `val_{i,k}`：
     - 将 `implies(and([L[i].active, exact_one_i]), val_{i,k}.ok)` 压入 `success`；
     - 按输出字段顺序拼接 `val_{i,k}.data` 构造输出记录 `O[i].data`，令 `O[i].active = L[i].active`。
5. 容量与局部就绪：
   - `Ready = and([both_ok, ...success])`（不含本节点自身容量检查，与 v0.3 / v0.4 一致）；
   - `count = Σ_i ite(O[i].active, 1, 0)`，`within_cap = (count <= T.capacity)`；
   - `O.ok = and([Ready, within_cap])`。
6. 五类目标归因：
   - `numeric-range`：节点 `fields` 内的算术越界由 `field_reach_i` 守卫；左槽未活动、任一上游故障或 `join-match`（零匹配/多匹配）时绝不触发该行的范围违例；
   - `totality`：`not(O.ok)`；
   - `key-cardinality`：`and([Ready, or([not(output_unique(O)), not(within_cap)])])`；
   - `row-coverage`：复用既有 `coverage::key_fields`（提取 `bound(0).<left_key>`）与 `coverage::relation(L.slots, selected, O.slots, keys)`，目标为 `and([Ready, not(relation)])`；
   - `contract-guarantee`：沿用 `not(and([ProgramOK, FormulaHolds]))`。

## 紧凑规范化、符号编号、内联与预算

原 DAG 构造完成后，规范化重写规则、根可达遍历、自由符号按旧名 ASCII 升序重编号为 `s000..`、保留定义 `d0..`、固定有界代入参数与全部 `QueryLimits` / `CompactQueryLimits` 收费规则完全沿用 [v0.5](map-filter-query-v0.5.md#原-dag-与规范化顺序) 至 [生产预算与实际用量](map-filter-query-v0.5.md#生产预算与实际用量)。

P3 输出字节受调用方显式 `max_output_bytes` 约束；本规则不放宽 P4 的 1 MiB `StdinBytes` 硬限，不自动改变 `SolverProfile`、`plan_compact_verification` 或 `build_offline_batch`。

## 严格检查与独立验收

`check_query` 从同一 `(document, obligations, obligation_id, generator, budgets)` 重建并逐字节比对；任何单字节篡改返回 `NonCanonicalQuery { offset }`。

独立 Python 验收须直接解释原 IR `lookup_join` 语义并在独立 SMT-LIB2 小域求值器上穷举核对 `sat / unsat` 判定，覆盖 AX-B02 三候选缩容版（12 份查询）、零/多匹配与 D2 可达性、双上游故障、多键 `pairs`、`Option<Scalar>` 连接键、版本隔离、精确差一预算以及 AX-B02 原容量（`capacity = 100`）真实字节尺寸实测。有限小域交叉核对不构成普遍等价性证书或 Evidence 状态。

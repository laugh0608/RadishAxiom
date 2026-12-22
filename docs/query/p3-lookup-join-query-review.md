# P3 `lookup_join` SMT 查询编码窄切片审阅

日期：2026-12-20。状态：**已审阅采纳（J1–J5 已按 [ADR 0038](../adr/0038-p3-lookup-join-query-encoding.md) 接受，正式规则冻结于 [`map-filter-join-query-v0.1.md`](map-filter-join-query-v0.1.md)）**。

用途：为推进四题验证管线的 P3 查询编码扩展（首批覆盖 AX-B02 客户等级连接及一般 `lookup_join` 程序），在保持 [v0.1](map-filter-query-v0.1.md)–[v0.5](map-filter-query-v0.5.md) 冻结原样不变的前提下，明确新显式 profile 的 `QF_UFLIA` 唯一匹配编码、可达性与故障传播、预算预检与 AX-B02 原容量尺寸风险、P4-A 隔离边界及独立 Python 有限语义验收矩阵（J1–J5），供项目所有者审阅决策。

目标读者：项目所有者、P3 查询编码实现者、独立验收作者。

明确不包含：

- 不修改已接受的 [query v0.1](map-filter-query-v0.1.md)–[v0.5](map-filter-query-v0.5.md)（[ADR 0019](../adr/0019-map-filter-query-encoding.md)–[0022](../adr/0022-map-filter-row-coverage.md)、[ADR 0027](../adr/0027-compact-query-and-p4-binding.md)）的规则字节、`query_rules` 摘要、输出字节或对 `lookup_join` 的 `UnsupportedFeature` 拒绝；
- 不包含 `group`、`group-conservation`、`count_where`、`sum_where`、`exists_rows` 或 `noninterference` 双世界 SMT 编码；
- 不放宽 P4 的 1 MiB `StdinBytes` 硬限，不自动改变 `plan_compact_verification` / `build_offline_batch` 的既有失败关闭边界；
- 不改变 G0 暂停、C3 阻断、P6 关闭、Evidence 五态或正式 Agent 实验预注册；
- 本草案本身不授予代码实现、新公共格式发布或真实 solver 执行授权。

## 1. 背景与既有基线

目前 AX-B01 至 AX-B04 四题的全部核心动态义务已完成 P4-B 有限输入重放（含 [ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md) 的 `lookup_join` 重放 v0.2），但 P3 SMT 查询编码仍仅支持 `input` / `filter` / `map`（v0.1–v0.5）。AX-B02（客户等级连接）的现状如下：

| 阶段 / 组件 | 对 AX-B02 / `lookup_join` 的现状 | 依据 |
| --- | --- | --- |
| P1（规范化与类型分析） | 已支持 `lookup_join` 节点（`left`、`right`、`pairs`、`fields`、标量/递归 `Option` 相等与直接左键投影） | [IR v0.2](../ir/axiom-ir-v0.2.md#lookup_join) |
| P2（IR 派生义务 v0.2） | 为 AX-B02 三候选各生成 8 项义务（4 项结构 + 4 项动态：`totality`、`key-cardinality`、`row-coverage`、`contract-guarantee`） | [P2 v0.2](../evidence/ir-derived-obligations-v0.2.md) |
| P3-E / P3-F（结构推导） | 已支持全部 4 项结构义务（`ir-structure`、`effect-empty`、2 项 `field-origin`） | [`origins/nodes.rs`](../../crates/axiom-ir/src/origins/nodes.rs) |
| P4-B v0.2（具体目标重放） | 已完成 `lookup_join`、`join-match`、D2 可达性与 D3 双上游优先级重放及独立 Python 验收 | [ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md) · [验收记录](../records/2026-12-20-p4b-lookup-join-validation.md) |
| P3 查询 v0.1–v0.5 | 整图预检对 `lookup_join` 返回 `QueryError::UnsupportedFeature` | [`query/planning.rs`](../../crates/axiom-ir/src/query/planning.rs) |

AX-B02 三份已迁移 IR v0.2 原件（[`ax-b02-correct.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-correct.jcs)、[`ax-b02-wrong-constant-tier.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-wrong-constant-tier.jcs)、[`ax-b02-wrong-region-join.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-wrong-region-join.jcs)）均声明 `customers`、`orders`、`order_tiers` 容量为 `100`，共享同一外键 `assume`（`sha256:79085e46...`）与同一嵌套查找 `guarantee`（`sha256:9e901693...`），四项动态义务 ID 如下：

| 候选 | `totality` | `key-cardinality` | `row-coverage` | `contract-guarantee` | 预期语义判定（有界小域） |
| --- | --- | --- | --- | --- | --- |
| `ax-b02-correct` | `sha256:5970af13` | `sha256:b0820761` | `sha256:a26aa9f0` | `sha256:ad668830` | 四项均 `unsat`（无反例） |
| `ax-b02-wrong-constant-tier` | `sha256:fa856a22` | `sha256:adf93a95` | `sha256:30c01775` | `sha256:3387a67c` | 前三项 `unsat`，`guarantee` **`sat`**（如 `tier=gold`） |
| `ax-b02-wrong-region-join` | `sha256:c8d2f8f5` | `sha256:cbc60732` | `sha256:80e6e33e` | `sha256:6f8efbda` | `totality` **`sat`**（0/≥2 匹配 `join-match`），`cardinality`/`coverage` `unsat`（`!Ready` 守卫），`guarantee` **`sat`** |

## 2. 五项待决设计边界（J1–J5）

### J1：显式新 Profile 与直接复用 v0.5 紧凑表示

- **方案 A（推荐）**：新增显式 `QueryProfile::MapFilterJoinV0_1`（字符串身份 `axiom-p3-map-filter-join-query-v0.1`），直接建立在 [v0.5](map-filter-query-v0.5.md) 的确定性紧凑规范化、符号编号（`s000..`）、有界内联与 `CompactQueryLimits` 之上，绑定独立规则文档 `docs/query/map-filter-join-query-v0.1.md` 的原始 UTF-8 `query_rules` 摘要；**不**再额外维护一套非紧凑文本旧版。
  - 支持节点：`input`、`filter`、`map`、`lookup_join`；
  - 支持目标：同 v0.5 五类 `prove` 义务（`numeric-range`、`totality`、`key-cardinality`、`row-coverage`、`contract-guarantee`）；
  - 继续拒绝：`group`、`exists_rows`、`count_where`、`sum_where`（`UnsupportedFeature`）与 `group-conservation`、`noninterference`（`UnsupportedKind`）；
  - 既有 v0.1–v0.5 的规则字节、输出字节与对 `lookup_join` 的拒绝零改动。
- **方案 B**：先做非紧凑版再做紧凑版——成倍增加编码/测试维护面，且在 `N_L × N_R` 展开下非紧凑文本几乎不可读也无独立收益。

### J2：`lookup_join` 的 `QF_UFLIA` 精确匹配、唯一性与字段求值编码

依据[首域语义 v0.2](../semantics/keyed-finite-table-semantics-v0.2.md#左查找连接)与 [ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md)，对拓扑序中遇到的 `lookup_join(left: L, right: R, pairs: P, fields: F, table_type: T)`，记左表槽位数 `N_L = extent(L)`、右表槽位数 `N_R = extent(R)`，输出槽位数为 `extent(O) = N_L`（与 P1 要求 `O.capacity == L.capacity` 一致）。

对每个左槽 `i ∈ 0..N_L`：

1. **右槽匹配谓词**：对每个右槽 `j ∈ 0..N_R`，复用 `layouts.equal`（支持标量及递归 `Option<Scalar>`）：
   `m_{i,j} = R[j].active ∧ ∧_{(lf, rf) ∈ P} equal(L[i].lf, R[j].rf)`
2. **唯一匹配判定（`exact_one_i`）与载荷选择**：
   - **方案 A（推荐，线性计数，与 `coverage.rs` 同构）**：构造数学计数 `cnt_i = Σ_{j=0..N_R-1} ite(m_{i,j}, 1, 0)`，令 `exact_one_i = (cnt_i = 1)`；同时按右槽顺序链式选择 `matched_row_i = fold_j ite(m_{i,j}, R[j].data, default_R)`（其中 `default_R` 使用与 `lookup` 相同的确定性默认载荷）。当且仅当 `exact_one_i` 为真时，`matched_row_i` 精确等于唯一匹配的右行载荷。
   - **方案 B**：用二次两两互斥 `∨_j m_{i,j} ∧ ∧_{j<k} ¬(m_{i,j} ∧ m_{i,k})`——会引入 `O(N_L × N_R^2)` 项（`N_L = N_R = 100` 时约 50 万项），远差于方案 A 的 `O(N_L × N_R)`。
3. **可达性、绑定环境与故障传播（严格对齐 ADR 0035 D2 / D3）**：
   - 双上游成功：`both_ok = L.ok ∧ R.ok`；
   - 匹配合法条件：`match_ok_i = L[i].active → exact_one_i`；
   - **字段求值可达条件（关键）**：`field_reach_i = both_ok ∧ L[i].active ∧ exact_one_i`。
     在绑定环境 `env = [matched_row_i, L[i].data]`（按 `expressions.rs` 的 `env[env.len() - 1 - index]` 约定，对应 `bound(0) = L[i]`、`bound(1) = matched_row_i`）下逐项求值 `fields`，并记录 `field_ok_i = (L[i].active ∧ exact_one_i) → ∧_f val_{i,f}.ok`。
     - 这样，当左槽 `i` 零匹配或多匹配（`!exact_one_i`）时，`field_reach_i` 恒假，**绝不在该行制造伪 `numeric-range` 违例**（与 P4-B v0.2 D2 完全等价）；
   - 输出槽位：`O[i].active = L[i].active`，`O[i].data = record(val_{i,f})`；
   - 局部就绪：`Ready = both_ok ∧ (∧_i match_ok_i) ∧ (∧_i field_ok_i)`；
   - 容量检查：`within_cap = (Σ_i ite(O[i].active, 1, 0) <= T.capacity)`；
   - 节点总定义性：`O.ok = Ready ∧ within_cap`。
4. **五类目标在 `lookup_join` 上的归因**：
   - `numeric-range`：由 `field_reach_i` 守卫；
   - `totality`：`¬O.ok` 同时覆盖左/右任一上游故障、任一活动左行零匹配或多匹配、字段算术越界与容量超限；
   - `key-cardinality`：`Ready ∧ (¬output_unique ∨ ¬within_cap)`（`!Ready` 如 `join-match` 时不误报局部键/容量违例）；
   - `row-coverage`：`selected = [L[i].active]`，通过既有 `coverage::key_fields`（已从 `fields` 提取 `bound(0).<left_key>`）复用 `coverage::relation`，目标为 `Ready ∧ ¬relation`；
   - `contract-guarantee`：仍为 `¬(ProgramOK ∧ FormulaHolds)`，`join-match` 导致 `!ProgramOK` 时同样触发违例（如 `ax-b02-wrong-region-join`）。

### J3：预检预算与 AX-B02 原容量（`capacity = 100`）尺寸预期

1. **分配前预检**：在 `Plan::new` 中为 `lookup_join` 显式预收：
   - `extent(node) = extent(left)`；
   - `SlotComparisons` 预收 `N_L × N_R × |pairs|`（带 `checked_mul` 防溢出）；
   - `ExpressionInstances` 为 `fields` 中每个表达式按 `multiplicity = N_L` 预收；
   - `ValueCells` / `SmtNodes` / `CompactQueryLimits` 按既有规则逐项收费，零分配前越界检查不绕过。
2. **AX-B02 原容量（`capacity = 100`）尺寸先验风险**：
   - 根据刚完成的[AX-B04 原容量尺寸审计](../records/2026-12-20-ax-b04-dual-world-preview-and-query-size.md)，单个 `100 × 100` `forall_rows × lookup` 在 `query v0.5` 下已达 `~1.49 MiB`（超出 1 MiB `StdinBytes` 约 `440 KiB`）；而 AX-B02 同时包含 `100 × 100` `lookup_join`、`100 × 100` `assume` 外键 `lookup` 以及双层 `100 × 100` `guarantee` `lookup`。
   - 因此预计 AX-B02 原容量（`100`）的查询字节将超过 1 MiB。遵循 [v0.5](map-filter-query-v0.5.md#生产预算与实际用量) 第 87 行既定边界：**P3 层以调用方显式 `max_output_bytes` 正确生成并如实实测原容量尺寸，同时严禁放宽 P4 的 1 MiB `StdinBytes` 硬限**；后续是否针对高容量 `100 × 100` 另审关系/压缩表示（新 profile）基于实测字节再决定。

### J4：P4-A（`SolverProfile`）与 `verification` 接线范围

- **方案 A（推荐，最窄切片）**：本轮仅交付 P3 层 `QueryProfile::MapFilterJoinV0_1`（`encode_query`、`check_query`、独立 Python 小域穷举语义对照与 AX-B02 原容量尺寸实测）；**暂不**新增 `SolverProfile` 或改动 `plan_compact_verification` / `build_offline_batch`（避免在尚未取得原容量尺寸实测数据前过早冻结 P4-A 新 profile）。
- **方案 B**：同批新增 `SolverProfile` 并接入 `plan_compact_verification`——耦合 P3 与 P4-A 两条契约，且原容量若超 1 MiB 仍会被 `StdinBytes` 拦截，不如分两步稳妥。

### J5：独立 Python 有限语义验收矩阵与冻结边界

实现阶段须在独立 Python 侧（直接解释原 IR `lookup_join` 语义 + 独立 SMT-LIB2 小域求值器，绝不读 Rust 内部编码结果）逐案核对 `sat / unsat` 语义等价：

| 验收组 | 覆盖场景 | 预期核对点 |
| --- | --- | --- |
| 1. AX-B02 三候选缩容版（`capacity = 2..3`） | `correct`、`wrong-constant-tier`、`wrong-region-join` × 4 项动态义务 | 12 份紧凑查询逐案在全小域赋值下与独立 IR 语义完全等价：`correct` 全 `unsat`、`wrong-constant-tier` 仅 `guarantee` `sat`、`wrong-region-join` `totality` & `guarantee` `sat` 且 `cardinality`/`coverage` `unsat` |
| 2. 匹配边界与 D2 可达性 | 无 `assume` 零匹配、非主键右表多匹配、`fields` 中含可能越界的 `int_add` | 零/多匹配触发 `totality` `sat`，且当且仅当唯一匹配成立时 `fields` 的 `numeric-range` 才可触发 `sat`（绝无伪算术反例） |
| 3. 双上游故障与复合键 | 左上游故障、右上游故障、双键 `pairs`、`Option<Scalar>` 连接键、容量超限 | 任一上游故障导致 `totality` `sat` 且不误报 `cardinality`/`coverage`；复合键与 `Option` 相等（含 `None == None`）与 P1 / P4-B 一致 |
| 4. 严格往返、版本隔离与预算 | `check_query` 单字节篡改、v0.1–v0.5 拒绝 `lookup_join`、新 profile 拒绝 `group`/`exists_rows`/`noninterference`、原容量 AX-B02 尺寸实测、`QueryLimits` + `CompactQueryLimits` 精确差一边界 | 冻结旧字节零回归，所有预算精确差一拒绝且不分配超大缓冲 |

## 3. 停止线与后续进入条件

1. 本审阅草案须经项目所有者确认 **J1–J5**，再立项 `ADR 0038` 冻结 `docs/query/map-filter-join-query-v0.1.md`，随后进入 `radishaxiom-ir` P3 实现与独立 Python 有限语义验收。
2. 接受本方案仅覆盖 P3 `lookup_join` 查询编码窄切片与实测审计，不授权修改冻结 v0.1–v0.5、放宽 1 MiB `StdinBytes`、执行真实 solver 或变更 Evidence / 独立 Go checker。

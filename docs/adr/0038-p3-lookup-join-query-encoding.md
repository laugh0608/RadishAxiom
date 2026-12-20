# ADR 0038：P3 `lookup_join` 紧凑 SMT 查询编码（`map-filter-join-query-v0.1`）

日期：2026-12-20。状态：Accepted，项目所有者于 2026-12-20 确认[审阅草案](../query/p3-lookup-join-query-review.md)中的 J1–J5 推荐方案并批准进入受控实现。

## 背景

[ADR 0019](0019-map-filter-query-encoding.md)–[0022](0022-map-filter-row-coverage.md) 与 [ADR 0027](0027-compact-query-and-p4-binding.md) 确立了仅支持 `map` / `filter` 的 P3 查询编码（v0.1–v0.5），[ADR 0035](0035-p4-lookup-join-concrete-replay.md) 已完成 `lookup_join` 的 P4-B v0.2 具体目标重放。为向 AX-B02（客户等级连接）及一般 `lookup_join` 程序推进 P3 SMT 查询编码，同时保持既有 v0.1–v0.5 冻结字节与拒绝行为不变，需要以显式新 profile 演进。

## 决定

1. **严格冻结 v0.1–v0.5**：`axiom-p3-map-filter-query-v0.1` 至 `v0.5` 的规则字节、`query_rules` 摘要、输出字节及对 `lookup_join` 的 `UnsupportedFeature` 拒绝保持不变。
2. **J1（显式新 Profile 直通紧凑表示）**：新增 `QueryProfile::MapFilterJoinV0_1`（字符串身份 `axiom-p3-map-filter-join-query-v0.1`），直接复用 v0.5 的确定性紧凑规范化、符号编号（`s000..`）、有界内联与 `CompactQueryLimits`，制品类型沿用 `axiom-smtlib2-qf-uflia-query0.3`（`SMT-LIB-2.6/QF_UFLIA`），并由 `query_rules` 绑定[规则 v0.1](../query/map-filter-join-query-v0.1.md) 的原始 UTF-8 SHA-256。支持节点为 `input`、`filter`、`map`、`lookup_join`，支持五类单世界动态 `prove` 目标；继续拒绝 `group`、`exists_rows`、`count_where`、`sum_where`（`UnsupportedFeature`）与 `group-conservation`、`noninterference`（`UnsupportedKind`）。不维护单独的非紧凑旧版。
3. **J2（`QF_UFLIA` 线性匹配计数与精确可达性）**：
   - 对 `lookup_join(left: L, right: R, pairs: P, fields: F, table_type: T)`，输出槽位数为 `extent(O) = extent(L) = N_L`。
   - 对每对 `(i, j)`（`i ∈ 0..N_L`, `j ∈ 0..N_R`），复用 `layouts.equal` 计算 `m_{i,j} = R[j].active ∧ ∧_{(lf, rf) ∈ P} equal(L[i].lf, R[j].rf)`；按方案 A 使用线性计数 `cnt_i = Σ_j ite(m_{i,j}, 1, 0)` 与 `exact_one_i = (cnt_i = 1)` 判定唯一匹配，链式 `ite` 选出唯一匹配右行载荷 `matched_row_i`。
   - 双上游就绪 `both_ok = L.ok ∧ R.ok`，匹配检查 `match_ok_i = L[i].active → exact_one_i`；字段求值可达条件固定为 `field_reach_i = both_ok ∧ L[i].active ∧ exact_one_i`（对齐 ADR 0035 D2，零匹配/多匹配行绝不制造伪 `numeric-range` 违例），在绑定环境 `bound(0) = L[i]`、`bound(1) = matched_row_i` 下求值全部 `fields`，`field_ok_i = (L[i].active ∧ exact_one_i) → ∧_f val_{i,f}.ok`。
   - `Ready = both_ok ∧ (∧_i match_ok_i) ∧ (∧_i field_ok_i)`，`O.ok = Ready ∧ within_cap`；`key-cardinality` 与 `row-coverage` 均以 `Ready` 守卫，`totality` 为 `¬O.ok`。
4. **J3（分配前预检与原容量尺寸如实报告）**：`Plan::new` 在分配 SMT 项前为 `lookup_join` 预收 `SlotComparisons`（`N_L × N_R × |pairs|`，`checked_mul`）与 `ExpressionInstances`（`N_L`）。P3 层按调用方显式 `max_output_bytes` 生成并如实实测 AX-B02 原容量（`capacity = 100`）尺寸；严禁放宽 P4 的 1 MiB `StdinBytes` 硬限。
5. **J4（P4-A 与 `verification` 隔离）**：本轮仅交付 P3 `encode_query` / `check_query`、独立 Python 有限语义验收与原容量尺寸实测，暂不新增 `SolverProfile` 或改动 `plan_compact_verification` / `build_offline_batch`。
6. **J5（独立 Python 有限语义验收）**：独立 Python `lookup_join` IR 语义解释器与独立 SMT-LIB2 小域求值器逐案核对 AX-B02 三候选缩容版（12 份查询）、零/多匹配与 D2 可达性、双上游故障、双键 `pairs`、`Option<Scalar>` 连接键、严格往返、版本隔离及 `QueryLimits` + `CompactQueryLimits` 精确差一预算边界。

精确规则见 [`map-filter-join-query-v0.1.md`](../query/map-filter-join-query-v0.1.md)。

## 影响与接受范围

新增内部 P3 查询 profile、冻结规则文档与独立 Python 验收脚本；不修改语义快照、IR v0.2、P2 v0.2、P3 v0.1–v0.5、P4-A、P4-B、Evidence、registry 或冻结基准夹具。不新增外部依赖。

接受本决定只授权 P3 `lookup_join` 查询编码的内部 Rust 实现、独立 Python 有限语义验收和原容量尺寸审计。它不授权放宽 P4 1 MiB `StdinBytes`、P4-A 新 profile 冻结、`group` / `noninterference` 查询编码、真实 solver 执行、Evidence v0.2 变更、独立 Go checker 改动或远程写入。

# P3 `lookup_join` 紧凑 SMT 查询编码本机验收记录

更新日期：2026-12-20

## 范围与依据

依据项目所有者批准的 [ADR 0038](../adr/0038-p3-lookup-join-query-encoding.md) 与冻结规则 [`map-filter-join-query-v0.1.md`](../query/map-filter-join-query-v0.1.md)（原审阅见[窄切片审阅](../query/p3-lookup-join-query-review.md)），交付显式 `QueryProfile::MapFilterJoinV0_1`（`axiom-p3-map-filter-join-query-v0.1`）的 P3 紧凑查询编码实现、独立 Python 有限语义验收及 AX-B02 原容量（`capacity = 100`）尺寸实测。

本切片保持 `v0.1`–`v0.5` 冻结字节、`query_rules` 摘要及对 `lookup_join` 的 `UnsupportedFeature` 拒绝不变，保持 P4-A `SolverProfile`、`plan_compact_verification`、`build_offline_batch` 与 1 MiB `StdinBytes` 硬限不变，继续拒绝 `group` / `exists_rows` / `count_where` / `sum_where` / `group-conservation` / `noninterference`，不调用真实 solver，不产生 Evidence 状态或独立 Go checker 复核。

## 实现摘要

- [`crates/axiom-ir/src/query.rs`](../../crates/axiom-ir/src/query.rs)、[`planning.rs`](../../crates/axiom-ir/src/query/planning.rs) 与 [`encode.rs`](../../crates/axiom-ir/src/query/encode.rs)：
  - **J1**：新增 `QueryProfile::MapFilterJoinV0_1`（`axiom-p3-map-filter-join-query-v0.1`），直接复用 v0.5 的紧凑规范化、符号编号与 `CompactQueryLimits`，绑定冻结规则 `query_rules` SHA-256；
  - **J2**：`Encoder::lookup_join` 对每对 `(i, j)` 用 `layouts.equal` 计算匹配谓词 `m_{i,j}`，以线性计数 `cnt_i = Σ_j ite(m_{i,j}, 1, 0)` 判定 `exact_one_i = (cnt_i = 1)` 并链式选出唯一匹配右行载荷；以 `field_reach_i = L.ok ∧ R.ok ∧ L[i].active ∧ exact_one_i` 守卫字段表达式求值（对齐 ADR 0035 D2），并复用到共享 `finish_table` 闭合 `Ready`、`totality`、`key-cardinality` 与 `row-coverage`；
  - **J3**：`Plan::new` 在分配任何 SMT 项前为 `lookup_join` 预收 `SlotComparisons`（`N_L × N_R × |pairs|`，`checked_mul`）与 `ExpressionInstances`（`N_L`）；
  - **J4**：`SolverProfile::Cvc5Query0_3ModelV0_1` 继续拒绝 `MapFilterJoinV0_1`（`SolverError::ProfileMismatch`）。
- [`scripts/check-p3-join-semantics.py`](../../scripts/check-p3-join-semantics.py) 与 [`crates/axiom-ir/src/query/tests/join.rs`](../../crates/axiom-ir/src/query/tests/join.rs)：
  - 独立 Python `JoinInterpreter` 与 `CompactSmt` 解析并求值 Rust 实际导出的 24 份紧凑 SMT-LIB2 查询（AX-B02 三候选缩容版 `cap = 2` 共 12 份、D2 零/多匹配与算术越界可达性 5 份、双上游 `map` 故障 4 份、复合键 + `Option<Int>` 连接键 3 份），全部有限世界判定与独立 IR 语义 100% 一致；
  - 覆盖 `check_query` 严格往返与单字节篡改拒绝、v0.1–v0.5 隔离拒绝 `lookup_join`、`MapFilterJoinV0_1` 拒绝缺 `CompactQueryLimits` / `group` / `group-conservation` / `noninterference` / `ir-structure`、P4-A 拒绝 `MapFilterJoinV0_1`，以及 6 项 `QueryResource` + 6 项 `CompactQueryResource` 共 12 项精确差一预算边界。

## AX-B02 原容量（`capacity = 100`）查询尺寸实测

在 macOS arm64、固定 Rust `1.97.1-aarch64-apple-darwin` 下实测 AX-B02 三候选 12 份原容量（`capacity = 100`）`MapFilterJoinV0_1` 紧凑查询字节与规范化节点数（不放宽 P4 1 MiB `StdinBytes` 硬限）：

| 候选（`capacity = 100`） | `totality` | `key-cardinality` | `row-coverage` | `contract-guarantee` |
| --- | --- | --- | --- | --- |
| `ax-b02-correct` | `1,218,152` B（1.16 MiB） | `1,410,148` B（1.34 MiB） | `1,685,644` B（1.61 MiB） | `2,261,731` B（2.16 MiB） |
| `ax-b02-wrong-constant-tier` | `1,218,152` B（1.16 MiB） | `1,410,148` B（1.34 MiB） | `1,685,644` B（1.61 MiB） | `2,216,688` B（2.11 MiB） |
| `ax-b02-wrong-region-join` | `1,218,152` B（1.16 MiB） | `1,410,148` B（1.34 MiB） | `1,685,644` B（1.61 MiB） | `2,805,206` B（2.68 MiB） |

所有 12 份原容量查询均超出 1 MiB P4 硬限（`1.16 MiB – 2.68 MiB`），原因是 `100 × 100` 槽位二次匹配与双层嵌套 `lookup` 展开。此实测印证了 J4 暂不仓促冻结 P4-A 新 profile 的判断，也为后续高容量查询压缩/表示方案提供精确基线。

## 验证命令与实测结果

```text
cargo +1.97.1-aarch64-apple-darwin fmt --all --check
cargo +1.97.1-aarch64-apple-darwin clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline query::
cargo +1.97.1-aarch64-apple-darwin test --workspace --doc --locked --offline
./scripts/check-repo.sh --base-ref origin/dev
```

实测结果：

- `fmt --all --check` 与 `clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` 通过（0 警告）；
- `query::` 全部单元回归（含新增 `query::tests::join` 4 项及既有 v0.1–v0.5 冻结回归）通过；
- 文档测试 `3 passed; 0 failed`；
- `./scripts/check-repo.sh --base-ref origin/dev` 通过。

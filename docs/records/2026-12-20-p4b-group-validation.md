# P4-B v0.3 `group` 与聚合表达式重放本机验收记录

更新日期：2026-12-20

## 范围与依据

依据项目所有者批准的 [ADR 0036](../adr/0036-p4-group-concrete-replay.md) 与冻结规则 [P4-B v0.3](../query/p4-concrete-target-replay-v0.3.md)（原审阅见[窄切片审阅](../query/p4-group-replay-review.md)），交付显式 `ReplayProfile::MapFilterJoinGroupV0_3`（`axiom-p4-map-filter-join-group-replay-v0.3`）的内部实现与独立有限验收。

本切片保持 `v0.1` 与 `v0.2` 规则字节、`rule_digest` 及对 `group` / `count_where` / `sum_where` / `group-conservation` 的拒绝原样不变，继续拒绝 `exists_rows` 与 `noninterference`，不开放 P3 `group` 查询编码或 `verification::batch` 占位清单，不产生真实 solver 结果、Evidence 五态或独立 Go checker 复核。

## 实现摘要

- [`crates/axiom-ir/src/replay.rs`](../../crates/axiom-ir/src/replay.rs)：新增 `REPLAY_PROFILE_V0_3`、`RULE_V0_3` 与 `ReplayProfile::MapFilterJoinGroupV0_3`；按 profile 开放 `group` 节点、`count_where` / `sum_where` 表达式与 `group-conservation` 目标，继续在 v0.3 拒绝 `exists_rows`（G4）与 `noninterference`。
- [`crates/axiom-ir/src/replay/group.rs`](../../crates/axiom-ir/src/replay/group.rs)、[`engine.rs`](../../crates/axiom-ir/src/replay/engine.rs)、[`target.rs`](../../crates/axiom-ir/src/replay/target.rs)、[`observe.rs`](../../crates/axiom-ir/src/replay/observe.rs) 与 [`diagnosis.rs`](../../crates/axiom-ir/src/replay/diagnosis.rs)：
  - **G1**：二元算术维持 `operands`，聚合越界（`group.aggregates[i]`、`count_where`、`sum_where`）使用闭合 `matched_rows` 而不填伪 `operands`；`group.aggregates[i]` 上下文压入 `[{node: group_id, key: group_key}]`；
  - **G2**：空输入产生空 `O*`；按规范组键序严格求值全部兄弟聚合，使用有界十进制加法求精确数学和；`row-coverage` 在 `group` 上先对 `{k(s) | s ∈ S}` 去重再双向恰好一次核对；`group-conservation` 先查逐组等式（`reason:"group-aggregate"`）、再查全局守恒（`reason:"global-aggregate"`），`ready: false` 时保留原 `cause`，空 `aggregates` 视为空合取成立；
  - **G3**：`count_where` / `sum_where` 严格扫描全部活动行，`sum_where` 仅在 `predicate == true` 时求值 `value`，子故障直接传播且不额外制造父聚合范围违例。
- [`scripts/p4b_replay_semantics.py`](../../scripts/p4b_replay_semantics.py) 与 [`scripts/generate-p4b-group-vectors.py`](../../scripts/generate-p4b-group-vectors.py)：在独立 Python 解释器中同步实现 `group`、`group-conservation`、`count_where`、`sum_where`，生成 21 组用例（AX-B03 三候选 × `base` / `unit-one-only` / `zero-unit-event` / `boundary` / `invalid` 共 15 案，另加 `group` 兄弟聚合越界（含 `Fixed`）、空 `aggregates`、`sum_where` 条件可达性、`count_where`/`sum_where` 越界、复合 `(Text, Enum)` 分组键与容量超限、上游 `map` 依赖故障共 6 案）。
- [`crates/axiom-ir/src/replay/tests_group.rs`](../../crates/axiom-ir/src/replay/tests_group.rs)：新增 5 项 Rust 回归，逐字节比对 21 组用例全部动态目标的 Rust 输出与独立 Python 期望，核对 `check_target_replay` 严格往返、AX-B03 五组手算预期、G1/G2/G3 边界、局部注入的 5 组 P2 覆盖/守恒区分例、v0.1/v0.2 隔离拒绝、v0.3 拒绝 `exists_rows` 与 `noninterference`，以及 `comparisons`、`digit_work`、`evaluation_steps`、`value_cells`、`rows`、`output_bytes`、`path_bytes` 七项精确差一预算边界。

## 验证命令与实测结果

在 macOS arm64、固定 Rust `1.97.1-aarch64-apple-darwin` 下执行：

```text
cargo +1.97.1-aarch64-apple-darwin fmt --all --check
cargo +1.97.1-aarch64-apple-darwin clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib replay::tests::group --locked --offline
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-aarch64-apple-darwin test --workspace --all-targets --locked --offline
cargo +1.97.1-aarch64-apple-darwin test --workspace --doc --locked --offline
./scripts/check-repo.sh --base-ref origin/dev
```

实测结果：

- `fmt --all --check` 与 `clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` 通过（0 警告）；
- `replay::tests::group` 为 `5 passed; 0 failed`（21 组用例全部与独立 Python 解释器逐字节一致）；
- 全工作区测试（41 个测试目标）为 `731 passed; 0 failed; 2 ignored`（其中 `radishaxiom-ir` 单元测试 `343 passed; 2 ignored`），文档测试 `3 passed; 0 failed`；
- `./scripts/check-repo.sh --base-ref origin/dev` 通过。

## 证据边界与后续

本轮结果属于本机限定验证：仅证明有限输入上 `group`、`group-conservation`、`count_where` 与 `sum_where` 的重放观察、预算与独立 Python 解释器一致。`target-not-violated`（例如 `ax-b03-wrong-unit-sum` 在 `unit-one-only` 上的 12 项观察）不构成普遍证明。

### 补充：AX-B03 本机逐行诊断与反例缩减（2026-12-20）

- [`crates/axiom-ir/src/replay/diagnosis.rs`](../../crates/axiom-ir/src/replay/diagnosis.rs) 与 [`group.rs`](../../crates/axiom-ir/src/replay/group.rs)：在 `count_where` / `sum_where` 扫描期间屏蔽内部谓词对 `RowTrace` 的干扰，新增 `RowIssue::MissingGroupRow` 与 `RowIssue::AggregateMismatch`，保持规范观察字节与用量不变，含敏感字段声明时退回 `RowDiagnosis::Unavailable`。
- [`crates/axiom-ir/src/replay/tests_group.rs`](../../crates/axiom-ir/src/replay/tests_group.rs)：补增 2 项回归（`replay::tests::group` 共 `7 passed; 0 failed`），核对 `wrong-single-group`（3 行缩减至 1 行 `E1`，定位 `MissingGroupRow { account_id = "A1" }`）、`wrong-unit-sum`（3 行裁剪无关账户 `A2` 至同组 2 行 `E1` + `E2`，定位 `AggregateMismatch { total_units (sum_where) expected 10 actual 2 }`）、单行 `zero-unit-event` 不可再删、`correct` 零尝试及敏感声明 `Unavailable`。

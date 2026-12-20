# P4-B v0.2 `lookup_join` 具体目标重放本机验收记录

更新日期：2026-12-20

## 范围与依据

依据项目所有者批准的 [ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md) 与冻结规则 [P4-B v0.2](../query/p4-concrete-target-replay-v0.2.md)（原审阅见[窄切片审阅](../query/p4-lookup-join-replay-review.md)），交付显式 `ReplayProfile::MapFilterJoinV0_2`（`axiom-p4-map-filter-join-replay-v0.2`）的内部实现与独立有限验收。

本切片不修改 `axiom-p4-map-filter-replay-v0.1` 的规则、规范字节、`rule_digest` 或其对 `lookup_join` 的 `UnsupportedFeature` 拒绝，不开放 P3 `lookup_join` 查询编码或 `verification::batch` 占位清单，不产生真实 solver 结果、Evidence 五态或独立 Go checker 复核。

## 实现摘要

- [`crates/axiom-ir/src/replay.rs`](../../crates/axiom-ir/src/replay.rs)：新增 `REPLAY_PROFILE_V0_2`、`RULE_V0_2` 与 `ReplayProfile::MapFilterJoinV0_2`；`scan` 按 profile 精确开放 `lookup_join` 并继续拒绝 `group`、`exists_rows`、`count_where`、`sum_where`；`finish` 按 profile 绑定 `version`（`"0.1"` / `"0.2"`）、`profile` 与 `rule_digest`。
- [`crates/axiom-ir/src/replay/join.rs`](../../crates/axiom-ir/src/replay/join.rs) 与 [`engine.rs`](../../crates/axiom-ir/src/replay/engine.rs)：实现 `lookup_join` 求值与新增 `Cause::JoinMatch`：
  - **D1**：逐左行扫描全部活动右行（禁止首命中短路），`|Matches(l)| != 1` 时记录闭合 `join-match`（含 `node`、`left_key`、`matches`、`right_keys`），置 `ready = false, ok = false`，绝不构造占位 `O*`；
  - **D2**：按左表规范主键序逐行处理，`|Matches(l)| == 1` 的左行严格求值全部 `fields` 并收集可达算术实例，`|Matches(l)| != 1` 的左行不求值 `fields`；
  - **D3**：双上游 `left` 与 `right` 同时失败时固定先报 `left` 再报 `right`；
  - **D4**：`fields` 求值环境固定为 `bound(0) = left_row`、`bound(1) = right_row`，动态 `location.context` 按 `[{left}, {right}]` 压栈；诊断追踪不改变规范观察字节。
- [`crates/axiom-ir/src/replay/observe.rs`](../../crates/axiom-ir/src/replay/observe.rs)：编码 `join-match` 原因并按 profile 绑定顶层元信息。
- [`scripts/p4b_replay_semantics.py`](../../scripts/p4b_replay_semantics.py) 与 [`scripts/generate-p4b-join-vectors.py`](../../scripts/generate-p4b-join-vectors.py)：在独立 Python 解释器中同步实现 `lookup_join` 规则，生成 34 组有限验收用例（AX-B02 三候选 × `base` / `only-o2` / `zero-match` / `wrong-unique-match` / `invalid` / `empty-orders` / `empty-both` 共 21 案，复合/可选 `pairs` 与左键重命名换序 4 案，连接内算术越界与 D2 可达性 3 案，双上游依赖先序 3 案，嵌套查找诊断边界 3 案）。
- [`crates/axiom-ir/src/replay/diagnosis.rs`](../../crates/axiom-ir/src/replay/diagnosis.rs)：在 `DiagnosedReplay` / `RowDiagnosis` 层扩展识别嵌套 `match_option(lookup(ref_input)) -> match_option(lookup(output))` 保证，新增 `RowIssue::LookupEnumMismatch` 与 `RowIssue::MissingReferenceRow`，同时复用 `RowIssue::MissingRow` 与 `RowIssue::UnexpectedRow`。严格遵守 ADR 0035 D4：不修改 `TargetReplayObservation` 规范字节与观察用量，含敏感字段声明时返回 `RowDiagnosis::Unavailable`，诊断阶段超限返回 `ReplayStage::Diagnosis` 资源错误。
- [`crates/axiom-ir/src/replay/tests_join.rs`](../../crates/axiom-ir/src/replay/tests_join.rs)：共 8 项 Rust 回归，除逐字节比对 34 组用例全部动态目标的 Rust 输出与独立 Python 期望、AX-B02 五组手算预期、D2/D3 边界、v0.1/v0.2 隔离拒绝与七项差一预算外，还覆盖 AX-B02 枚举不符诊断（`wrong-constant-tier-base` 与 `wrong-region-join-wrong-unique-match`）、`reduce_witness` 在 `wrong-constant-tier-base` 上的两轮缩减（4 行 → 3 行 → 2 行 `C1` + `O1`，第三轮不可再删）与 `wrong-unique-match` 3 行均必要验证，以及输出缺行、无外键 assume 缺失关联键、敏感字段屏蔽与诊断预算耗尽拒绝。

## 验证命令与实测结果

在 macOS arm64、固定 Rust `1.97.1-aarch64-apple-darwin` 下执行：

```text
cargo +1.97.1-aarch64-apple-darwin fmt --all --check
cargo +1.97.1-aarch64-apple-darwin clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib replay::tests::join --locked --offline
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-aarch64-apple-darwin test --workspace --all-targets --locked --offline
cargo +1.97.1-aarch64-apple-darwin test --workspace --doc --locked --offline
./scripts/check-repo.sh --base-ref origin/dev
```

实测结果：

- `fmt --all --check` 与 `clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` 通过（0 警告）；
- `replay::tests::join` 为 `8 passed; 0 failed`（34 组用例全部与独立 Python 解释器逐字节一致）；
- 全工作区测试（41 个测试目标）为 `726 passed; 0 failed; 2 ignored`（其中 `radishaxiom-ir` 单元测试 `338 passed; 2 ignored`），文档测试 `3 passed; 0 failed`；
- `./scripts/check-repo.sh --base-ref origin/dev` 通过。

## 证据边界与后续

本轮结果属于本机限定验证：仅证明有限输入上 `lookup_join` 节点的重放观察、嵌套查找行诊断、反例缩减、预算与独立 Python 解释器一致。`target-not-violated`（例如 `ax-b02-wrong-constant-tier` 在 `only-o2` 上的 4 项观察）不构成普遍证明；反例缩减只称已缩减见证，不声称数学最小性。后续若扩展 AX-B03（`group` / `group-conservation`）具体目标重放或 P3 `lookup_join` SMT 查询编码，须按各自边界另行审阅与验收。

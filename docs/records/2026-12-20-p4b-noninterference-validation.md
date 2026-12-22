# P4-B 双世界 `noninterference` v0.1 重放本机验收记录

更新日期：2026-12-20

## 范围与依据

依据项目所有者批准的 [ADR 0037](../adr/0037-p4-noninterference-concrete-replay.md) 与冻结规则 [P4-B 双世界 `noninterference` v0.1](../query/p4-noninterference-replay-v0.1.md)（原审阅见[窄切片审阅](../query/p4-noninterference-replay-review.md)），交付独立双世界入口 `replay::replay_noninterference` 与 `replay::check_noninterference_replay`（`NoninterferenceReplayProfile::PairV0_1`、`axiom-p4-noninterference-replay-v0.1`）的内部实现与独立有限验收。

本切片保持单世界 `v0.1`、`v0.2` 与 `v0.3` 规则字节、`rule_digest` 及对 `ObligationKind::Noninterference` 的拒绝原样不变，继续在双世界入口拒绝 `exists_rows`（`UnsupportedFeature`）与非 `noninterference` 义务，不开放 P3 双世界 SMT 查询编码或 `verification::batch` 占位清单，不覆盖时间/内存/宿主日志等侧信道，不产生真实 solver 结果、Evidence 五态或独立 Go checker 复核。

## 实现摘要

- [`crates/axiom-ir/src/replay/noninterference.rs`](../../crates/axiom-ir/src/replay/noninterference.rs) 与 [`crates/axiom-ir/src/replay.rs`](../../crates/axiom-ir/src/replay.rs)：
  - **N1**：导出 `NoninterferenceReplayProfile::PairV0_1`（`axiom-p4-noninterference-replay-v0.1`）、`NoninterferenceReplayInput`、`NoninterferenceReplayObservation`、`NoninterferenceReplayOutcome`、`replay_noninterference` 与 `check_noninterference_replay`；制品 `format: "axiom-p4-noninterference-replay-observation"`（`version: "0.1"`），绑定冻结规则 `rule_digest` 与双世界原始摘要 `left_world_raw_digest` / `right_world_raw_digest`；
  - **N2**：按“整图支持扫描（复用 v0.3 支持集，拒绝 `exists_rows`）→ 双世界解析 → `WF(I1)/WF(I2)`（携带 `side`）→ `Pre(I1)/Pre(I2)`（携带 `side`）→ 公开等价 `I1 ~=public I2`”次序执行；非公开等价（`row-count` / `key-mismatch` / `public-field-mismatch` / `undeclared-input-mismatch`）独立返回 `pair-not-public-equivalent`；通过时仅记录 `changed_sensitive_locations: [{interface, key, path}]`；
  - **N3**：`ProgramOK(I1) != ProgramOK(I2)` 返回 `target-violated`（`termination-mismatch` + 失败侧首个故障原因 `cause`）；双侧均故障返回 `target-not-violated`（`program_ok: false` + `left_cause` + `right_cause`）；双侧均成功按 `contract.outputs` 排序先后核对 `row-presence-mismatch` 与 `field-value-mismatch`；
  - **N4**：受保护输出全字段比较；敏感字段及递归含任意 `sensitive` 子字段的类型（含 `Option<Record>`）在 `field-value-mismatch` 中固定 `values_redacted: true` 且不输出 `left_value` / `right_value`；纯公开标量与纯公开 `Option` 完整输出有类型 `left_value` / `right_value`；
  - **N5**：整次双世界重放共享一份显式 `ReplayLimits`（`world_bytes` 累计左右两侧原始字节），统一扣费并防溢出。
- [`crates/axiom-ir/src/replay/engine.rs`](../../crates/axiom-ir/src/replay/engine.rs) 与 [`observe.rs`](../../crates/axiom-ir/src/replay/observe.rs)：抽离 `check_pre`、`eval_nodes`、`first_program_fault`、跨引擎 `scalar_cmp_across` / `key_cmp_across`、迭代式全类型 `any_value_json` 及共享两遍封装 `finish_envelope`，单世界 v0.1–v0.3 行为与字节零变化。
- [`scripts/p4b_replay_semantics.py`](../../scripts/p4b_replay_semantics.py) 与 [`scripts/generate-p4b-noninterference-vectors.py`](../../scripts/generate-p4b-noninterference-vectors.py)：在独立 Python 解释器中新增 `observe_noninterference`，生成 35 组双世界验收向量：
  - AX-B04 三候选 × 六组输入对（`base-boundary`、`base-note-only`、`public-priority-diff`、`drop-t2`、`invalid-left`、`invalid-right`）共 18 案；
  - AX-B04 补充对照（`key-mismatch`、空表、完全相同世界、右侧多出 `row-presence-mismatch`）共 4 案；
  - 合成边界（`pre-rejected` 左右侧区分、`termination-mismatch` 双向、双侧均故障 `program_ok: false`、`group` 敏感计数泄漏、`lookup_join` 敏感驱动 `join-match` 终止差异、多输入未声明端口拒绝、直接投影敏感字段脱敏、`Option<Record{sensitive}>` 脱敏、嵌套 `Record` 公开/敏感输入、纯公开 `Option<Int>` 差异）共 13 案。
- [`crates/axiom-ir/src/replay/tests_noninterference.rs`](../../crates/axiom-ir/src/replay/tests_noninterference.rs)：新增 6 项 Rust 回归，逐字节比对全部 35 组向量与独立 Python 解释器输出，验证 `check_noninterference_replay` 严格往返、AX-B04 区分矩阵、零敏感原文泄漏、单世界 v0.1–v0.3 继续拒绝 `noninterference`、双世界拒绝 `exists_rows` 与非法目标、左右互换与单字节篡改拒绝，以及 `world_bytes` / `world_nodes` / `rows` / `value_cells` / `evaluation_steps` / `comparisons` / `path_bytes` / `output_bytes` 八项精确差一预算边界。

## 验证命令与实测结果

在 macOS arm64、固定 Rust `1.97.1-aarch64-apple-darwin` 下执行：

```text
cargo +1.97.1-aarch64-apple-darwin fmt --all --check
cargo +1.97.1-aarch64-apple-darwin clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline replay::tests::noninterference
cargo +1.97.1-aarch64-apple-darwin test --workspace --all-targets --locked --offline
cargo +1.97.1-aarch64-apple-darwin test --workspace --doc --locked --offline
./scripts/check-repo.sh --base-ref origin/dev
```

实测结果：

- `fmt --all --check` 与 `clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` 通过（0 警告）；
- `replay::tests::noninterference` 为 `6 passed; 0 failed`（35 组双世界向量全部与独立 Python 解释器逐字节一致）；
- 全工作区测试（41 个测试目标）为 `737 passed; 0 failed; 2 ignored`，文档测试 `3 passed; 0 failed`；
- `./scripts/check-repo.sh --base-ref origin/dev` 通过。

## 证据边界与后续

本轮结果属于本机限定验证：仅证明有限输入对上双世界 `noninterference` 的公开等价核验、五类归因、脱敏规则与共享预算与独立 Python 双世界解释器一致。有限输入对上的 `target-not-violated`（例如 AX-B04 两个错误候选在 `base-note-only` 上均返回 `target-not-violated`）绝不构成普遍非干扰证明。

至此，AX-B01、AX-B02、AX-B03 与 AX-B04 四题的全部核心动态义务均已完成独立 Python 交叉核对的 P4-B 有限输入重放闭环；P3 扩展查询编码、真实 solver 求解（G0 / C3）、完整 Evidence v0.2、独立 Go checker 同摘要复核、P6–P9 与正式 Agent 实验仍按各自既有门禁独立推进。

### 补充：AX-B04 双世界反例行对缩减（2026-12-20）

- [`crates/axiom-ir/src/replay/reduction.rs`](../../crates/axiom-ir/src/replay/reduction.rs) 与 [`replay.rs`](../../crates/axiom-ir/src/replay.rs)：新增 `reduce_noninterference_witness`、`NoninterferenceWitnessReduction` 与 `ReducedNoninterferenceWitness`，按接口序与规范主键序同步试删左右对应行对，仅在严格保持 `TargetViolated` 与完全相同 `result_bytes()`（同违例原因、定位与脱敏形态）时保留删除，不声明最小性，不回显任何敏感原文。
- [`crates/axiom-ir/src/replay/tests_noninterference.rs`](../../crates/axiom-ir/src/replay/tests_noninterference.rs)：补增 2 项回归（`replay::tests::noninterference` 共 `8 passed; 0 failed`），核对 AX-B04 `wrong-sensitive-filter` 与 `wrong-sensitive-priority` 从 2 行输入对同步缩减至 1 行 `T1` 并通过 `check_noninterference_replay`、非违例情形 0 尝试、全行必要情形（`group` 敏感计数与 `lookup_join` 终止泄漏）不漂移，以及 `AttemptLimit` / `CandidateBytesLimit` 预算边界。全工作区 `OPT_LEVEL=1` 复跑（41 个测试目标）为 `741 passed; 0 failed; 2 ignored`，文档测试 `3 passed; 0 failed`。

# AX-B04 双世界本机验证预览与原容量 `query v0.5` 尺寸审计记录

更新日期：2026-12-20

## 范围与边界

针对 AX-B04（三候选：`correct`、`wrong-sensitive-filter`、`wrong-sensitive-priority`，原容量 `capacity = 100`，仅含 `input` / `filter` / `map` 节点及独立 `noninterference` + `contract-guarantee` 契约），在严格保持原有单世界 `plan_compact_verification`、`preview_verification` 与 `build_offline_batch` 失败关闭边界与 1 MiB `StdinBytes` 上限不变的前提下：

1. 在 [`crates/axiom-ir/src/verification/dual_world.rs`](../../crates/axiom-ir/src/verification/dual_world.rs) 新增独立双世界本机预览入口 `preview_dual_world_verification`（导出于 [`verification.rs`](../../crates/axiom-ir/src/verification.rs)），按 P2 义务全集顺序统一承接结构推导（P1 / P3-E / P3-F）、左右单世界 P4-B 重放（可选叠加 `query v0.5` / P4-A v0.2 请求）与 ADR 0037 双世界 `noninterference` 重放，显式标注 `noninterference` 缺少双世界 P3 SMT 编码与实际后端结果，绝不生成占位请求或放宽 `StdinBytes` 门槛。
2. 实测 AX-B04 全部 15 项原容量（`capacity = 100`）单世界动态义务的 `QueryProfile::MapFilterV0_5` 实际字节尺寸与 1 MiB（`1,048,576` B）门槛对照。

## AX-B04 原容量（`capacity = 100`）`query v0.5` 实测尺寸

以下为本机 `1.97.1-aarch64-apple-darwin` 实测的 15 项单世界动态义务原始查询字节数（不修改生产 1 MiB 门槛）：

| 候选 | `totality` | `key-cardinality` | `row-coverage` | `contract-guarantee` | 1 MiB 门槛核对 |
| --- | --- | --- | --- | --- | --- |
| `ax-b04-correct` | `258,664` B | `448,514` B | `724,010` B | **`1,492,145` B** | 3/4 通过，1/4 超限（1.42 MiB） |
| `ax-b04-wrong-sensitive-filter` | `261,018` B / `261,018` B | `485,468` B / `485,448` B | `720,609` B / `718,360` B | **`1,487,377` B** | 6/7 通过，1/7 超限（1.42 MiB） |
| `ax-b04-wrong-sensitive-priority` | `258,710` B | `448,560` B | `724,056` B | **`1,485,408` B** | 3/4 通过，1/4 超限（1.42 MiB） |

关键结论：

- **12 / 15 项**（全部 `totality`、`key-cardinality`、`row-coverage`）在原容量 `capacity = 100` 下均已低于 1 MiB（`258 KiB – 724 KiB`）；
- **3 / 15 项**（三候选各自的 `contract-guarantee`，约 `1.42 MiB`）因 `tickets(100) × export(100)` 的 `forall_rows × lookup` 二次展开（`10,000` 对，为 AX-B01 `50 × 50` 的 4 倍）超出 1 MiB `StdinBytes` 硬限约 `437 – 444 KiB`；
- 当 `preview_dual_world_verification` 传入 `tool: Some(tool)` 且保持现行 1 MiB 硬限时，三候选均在 `contract-guarantee` 处**失败关闭**返回 `SolverError::ResourceLimit { stage: Request, resource: StdinBytes }`，绝不静默增限；传入 `tool: None` 时三候选全部 10 / 13 / 10 项义务均在原容量下完成本机双世界预览；
- 在满足 1 MiB 门槛的 `map` + `noninterference` 程序（如 `pair-nested-sensitive-holds`）上，`tool: Some(tool)` 端到端产出 3 份单世界 `query v0.5` / P4-A v0.2 请求并保留 1 项双世界重放；在含 `group` 的程序上 `tool: None`（配合 `MapFilterJoinGroupV0_3`）成功，`tool: Some(tool)` 失败关闭。

## 验证命令与实测结果

在 macOS arm64、固定 Rust `1.97.1-aarch64-apple-darwin` 下执行：

```text
cargo +1.97.1-aarch64-apple-darwin fmt --all --check
cargo +1.97.1-aarch64-apple-darwin clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- verification::tests::dual_world solver::tests::verification
cargo +1.97.1-aarch64-apple-darwin test --workspace --doc --locked --offline
./scripts/check-repo.sh --base-ref origin/dev
```

实测结果：

- `fmt --all --check` 与 `clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` 通过（0 警告）；
- `verification::tests::dual_world`（4 项）与 `solver::tests::verification`（全部原失败关闭回归）均通过；
- 文档测试 `3 passed; 0 failed`；
- `./scripts/check-repo.sh --base-ref origin/dev` 通过。

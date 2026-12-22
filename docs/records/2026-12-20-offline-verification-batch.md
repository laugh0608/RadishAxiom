# 离线验证批次清单记录

更新日期：2026-12-20

## 目标

把已绑定的验证计划和本机具体重放预览组合成一份可逐字节复核的单候选离线清单。清单用于 P1–P4-B 的材料交接，不承担 solver 执行、Evidence 结论或独立证明职责。

## 实现

新增 [`verification::batch`](../../crates/axiom-ir/src/verification/batch.rs)，提供以下入口

- `build_offline_batch` 从同一 `VerificationPlan` 和 `VerificationPreview` 生成 canonical manifest
- `check_offline_batch` 从相同输入重建 manifest 并拒绝任何字节差异
- `OfflineBatchLimits` 显式限制义务条目数量和清单输出字节

manifest 绑定 IR 文档、P2 义务集合、生成器摘要、query / solver profile、world 摘要、每项义务定义、结构材料、请求、query 和本机重放观察。每项 `backend_result` 固定为 `missing`，避免把直接重放观察冒充实际后端结果。

## 支持范围

本轮只对当前 P3 / P4-A 支持集合内的 AX-B01 三候选生成完整清单。AX-B02 至 AX-B04 的 join、group 和双世界目标仍由既有规则拒绝，本轮没有为它们创建占位请求或伪造重放材料。四题的 P1 / P2 义务族回归继续单独保留。

## 负向回归

新增两个本机测试覆盖以下边界

- AX-B01 `correct`、`wrong-add` 和 `wrong-drop-zero` 均能生成并逐字节复核清单
- 不同候选的计划与清单不能交叉绑定
- 追加空白、截断清单和修改字段值均被拒绝

验证命令如下

```text
cargo +1.97.1-aarch64-apple-darwin fmt --all --check
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib verification::batch::tests --locked --offline
cargo +1.97.1-aarch64-apple-darwin clippy -p radishaxiom-ir --lib --locked --offline -- -D warnings
```

结果为 `2 passed`，Clippy 在 `-D warnings` 下通过。

随后执行 `cargo +1.97.1-aarch64-apple-darwin test --workspace --locked --offline`，工作区所有测试通过，`axiom-ir` 单元测试为 326 passed、2 ignored。`cargo +1.97.1-aarch64-apple-darwin clippy --workspace --all-targets --locked --offline -- -D warnings` 和 `./scripts/check-repo.sh --base-ref origin/dev` 也通过。

实现和文档已在提交 `0661614`（`feat(verification): 增加离线批次清单`）中交付，未启动 solver、未修改远程状态。

## 证据边界

本轮只证明清单生成、身份绑定和本机重放观察的字节一致性。没有运行 solver，没有读取真实模型响应，没有生成 Evidence 五态，没有完成独立 Go Checker 消费，也没有开启正式模型调用。

## 后续

在单候选离线清单边界内已补充多候选批次级汇总、独立整批交接核对和诊断宿主清单门控：

- [`verification::batch`](../../crates/axiom-ir/src/verification/batch.rs) 新增 `OfflineBatchSummaryLimits`、`OfflineBatchCandidate`、`OfflineBatchHandoffItem`、`OfflineBatchSummary` 与 `build_offline_batch_summary` / `check_offline_batch_summary` / `check_offline_batch_handoff`，导出并逐字节复核 `axiom-offline-verification-batch-summary` v0.1。
- 汇总按输入顺序绑定各候选的单候选清单摘要、结构材料数、待求解请求数、四类本机重放观察计数（`input-rejected` / `pre-rejected` / `target-not-violated` / `target-violated`）及缺失后端结果计数，并固定 `backend_result` 为 `missing`。AX-B01 三候选在手算输入上汇总为 39 项义务 = 12 项结构材料 + 27 项待求解请求（25 未违反 / 2 违反，0 输入拒绝 / 0 前置拒绝，27 项后端结果缺失）。
- [`StartupDeclarationPlan::from_offline_batch`](../../crates/solver-diagnostic-host/src/bootstrap_start.rs) 在规划单目标启动声明前同步逐字节核对单候选离线清单，再走既有 `from_verification_batch` 请求/查询原件核对，不授予执行许可也不覆盖宿主指定的身份与预算。
- [`verification::tests::batch`](../../crates/axiom-ir/src/verification/tests/batch.rs) 新增 4 项回归，覆盖三候选批次汇总与整批交接往返、同 IR 不同世界的 `InputRejected` / `PreRejected` 计数、空批 / 重复 `(ir_artifact, world_artifact)` / 重排 / 缺漏 / 超限 / 跨候选错绑 / 清单与请求查询变异拒绝，以及 AX-B02 至 AX-B04 仍保持在 `plan_compact_verification` 拒绝；[`bootstrap_start::verification`](../../crates/solver-diagnostic-host/tests/bootstrap_start/verification.rs) 新增 1 项回归，核对 3 候选 × 9 目标共 27 份启动声明与清单变异、跨候选清单、超限和查询变异拒绝。

本轮复核命令与实测结果（macOS arm64，Rust `1.97.1-aarch64-apple-darwin`）：

```text
cargo +1.97.1-aarch64-apple-darwin fmt --all --check
cargo +1.97.1-aarch64-apple-darwin clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-aarch64-apple-darwin test --workspace --all-targets --locked --offline
cargo +1.97.1-aarch64-apple-darwin test --workspace --doc --locked --offline
./scripts/check-repo.sh --base-ref origin/dev
```

- `fmt --all --check` 与 `clippy --workspace --all-targets --all-features --locked --offline -- -D warnings` 通过；
- 全工作区测试通过：41 个测试目标共 `718 passed; 0 failed; 2 ignored`（其中 `radishaxiom-ir` 单元测试 `330 passed; 2 ignored`，`radishaxiom-solver-diagnostic-host` 的 `bootstrap_start` 为 `9 passed`），文档测试 `3 passed; 0 failed`；
- `./scripts/check-repo.sh --base-ref origin/dev` 通过（3,319 个文件检查通过）。

未变化边界：仍未启动 solver，未生成真实后端结果、Evidence 五态或独立 Checker 复核，未开启正式模型调用；对 AX-B02 至 AX-B04，仍须先按专题完成 join、group 和双世界 query / replay 支持，再扩展清单与汇总范围。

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

继续在同一边界内补充批次级汇总和独立交接格式。对 AX-B02 至 AX-B04，先等 join、group 和双世界 query / replay 支持按专题完成，再扩展清单范围，不能通过清单格式提前宣称这些目标已执行。

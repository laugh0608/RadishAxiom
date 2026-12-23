---
maintenance: frozen
---

# 横向第三批 · AX-B01 订单离线批次文件复核

2026-12-23，macOS arm64，Rust 1.97.1。主仓 `dev` 本地提交 `aca936e` 完成[工单双世界重放](2026-12-23-pair-replay.md)。本次在该提交后的工作区把[既有批次组件](2026-12-20-offline-verification-batch.md)接入 [`offline_review batch`](../../crates/axiom-ir/examples/offline_review/batch.rs)。从仓根执行[操作指南](../../crates/axiom-ir/guides/offline-review.md#batch)可复跑。

## 哪些目标需要实际后端结果

按下表顺序给定三个候选，共用[三行合成订单](../../crates/axiom-ir/examples/offline_review/orders.world.jcs)。原容量下每份计划 13 项义务，4 项结构材料与 9 份请求分列。39 项义务中有 27 项仍缺后端结果。下表的违反数只统计这次直接输入上的 P4-B 观察。

| 候选 | 未违反 | 违反 | 违反的目标 | 实际后端结果缺失 |
| --- | ---: | ---: | --- | ---: |
| `correct` | 9 | 0 | 无 | 9 |
| `wrong-add` | 8 | 1 | 减法净额保证 | 9 |
| `wrong-drop-zero` | 8 | 1 | 已结算的零净额行缺失，违反保证 | 9 |

输入拒绝和前提拒绝各 0 项。只保留订单 `b` 时，漏零版的 9 项具体观察均未违反，仍缺 9 项实际结果。按[订单修正对照](../../crates/axiom-ir/guides/order-results.md#ax-b01-订单修正前后对照)可见该输入没有触发原错。

## 如何复核文件身份

1. 按编译时嵌入的三份迁移后 IR 原字节限定本示例的批次范围。候选顺序取自参数。所有候选均须通过身份、去重和外部字段要求检查，随后才读共同输入。底层组件的支持范围未改。
2. 每份 IR 分别进入 [`plan_compact_verification`](../../crates/axiom-ir/src/verification.rs) 和附该计划的 [`preview_verification`](../../crates/axiom-ir/src/verification/preview.rs)。P3 map/filter v0.5 与 P4-A v0.2 重新准备请求，P4-B 单世界 v0.1 在原输入上重放。示例按[显式预算](../../crates/axiom-ir/examples/offline_review/limits.rs)对每个候选的计划、预览各计 16 MiB 材料。每份查询 stdin、每个外部文件、单清单、汇总与文本报告均各限 1 MiB。
3. `--manifest` 和 `--summary` 原样输出[现有 v0.1 组件](../../crates/axiom-ir/src/verification/batch.rs)生成的规范字节。`--check` 调用 `check_offline_batch` 和 `check_offline_batch_summary`，逐份核对清单，再核对整批顺序与汇总。外来字节不修补，错配仅指出位置。请求与查询由计划本地重建，示例未接收外部请求或查询文件。组件另有 `check_offline_batch_handoff` 核对那类原件。
4. [入口](../../crates/axiom-ir/examples/offline_review/main.rs)声明自身文件摘要。工具采用与[组件回归](../../crates/axiom-ir/src/solver/tests.rs)相同的合成 `macos-arm64` 声明，载荷和接受记录的摘要分别用 64 个 `b` 和 64 个 `c` 构造。它们不认证工具来源、构建或执行资格。

下列 SHA-256 对应本次指南命令生成的原件。改变入口声明、候选顺序或输入后需按实际材料重建。

| 原件 | SHA-256 |
| --- | --- |
| `main.rs` | `6baca0c79e777583d7de3be165f508a57772d1f13f0f8a93966cb67724faca11` |
| `orders.world.jcs` | `b2d8ab56ef13109125ed2faf68905380bf95f31d9d45edb271e8ad36e5d3bde7` |
| `correct.jcs` | `cfec1ed19cf49cfe049b889d82d1bd204b2014d6762fbac7add612bd0bd5f31c` |
| `wrong-add.jcs` | `1ddc45651343bfcb87ea559eee2fb8177e5c7d3fab0b6530ebee2dc38520f19c` |
| `wrong-drop-zero.jcs` | `61e1dfa0eaabe1f8380eb4a150fb4725daada6f4007e4097208dbc6acd528762` |
| `summary.jcs` | `3a5a83cf25ec86fe9659b4ca9d53ed794c761efbb2a4767a684452378d633f9f` |

## 进程回归与限制

- [进程回归](../../scripts/test-offline-review.py)在空工作目录运行示例，另按漏零、正确、错加的顺序对照[冻结 P2](../../contracts/ir-derived-obligations-v0.2/sets/)的 39 项定义与 ID，以及[冻结测量](../query/compact-query-production-validation/ax-measurements.tsv)的 27 项查询摘要、类型和目标。预期材料仅由测试读取。对三个候选各导出一份清单，复核相应汇总与人读报告。
- 改名原件通过。同名库存、B02–B04、重复候选、清单缺漏、跨候选清单、换世界沿用旧件、改写 `missing` 和汇总追加换行均拒绝。候选与清单配对后一起倒序也被旧汇总拒绝。失败无部分成功输出，未回显合成标记。重复主键与不满足前提分别计 9 项输入拒绝和 9 项前提拒绝，各自仍缺 9 项后端结果。
- 按[验证入口](../status/current.md#验证入口)跑格式、全目标 Clippy 及离线工作区测试，761 项通过，0 项失败，旧版导出与库存文件操作两项按原设置忽略。Rust 文档测试 3 项通过。另行构建示例、跑进程回归并复跑指南。手算合成案例与字节核对只覆盖本机行为。
- 文档回归 7 项通过。仓库基线及相对 `origin/dev` 的检查各覆盖 3,473 个文件。对照 `aca936e`，[架构图](../architecture/architecture-map.html)的 129 个节点 ID 保持不变，离线审阅工具新增订单原件、验证计划、离线批次三个直接上游。共 213 条直接依赖，静态检查无环。未做页面交互验收。

所有离线材料保留 `backend_result=missing`。本轮未运行真实求解器、虚拟机、分仓 Checker 或远程 CI，未生成 Evidence 或独立证明。首题第一出口仍缺实际结果、完整 Evidence 与同摘要独立复核。干净副本的独立库存复跑及真人试读另行记录。

---
maintenance: frozen
---

# 横向第一批 · 从规范文件到义务清单与修正对照

2026-12-22，主仓路线基线 `14aa3c8` 上的本地实现，macOS arm64，Rust `1.97.1`。按[首批验收条件](../development-plan.md#offline-review)复核[仓内示例](../../crates/axiom-ir/examples/offline_review/main.rs)。维护者可以换一份本地合成文件直接运行，无需修改测试代码。[操作指南](../../crates/axiom-ir/guides/offline-review.md)提供可复制的仓根命令。

## 查看候选

`inspect` 严格读取 IR v0.2，重建 P2 全集。过去调用方需要自行解析规范定义字节才能定位检查对象。新增的[义务主体读取](../../crates/axiom-ir/src/obligations.rs)按需从同一份定义解析，不改变义务生成、排序或身份。[位置展示](../../crates/axiom-ir/examples/offline_review/inventory.rs)把主体连回本次规范 IR 中的节点、契约、表达式、输出字段、程序或文档。

[进程回归](../../scripts/test-offline-review.py)按各题[冻结文件](../../contracts/ir-derived-obligations-v0.2/sets/)的文件名顺序取三个候选。验收端独立计算原件摘要、按主体 ID 或输出类型关系反查位置，逐项比较种类、ID、顺序及路径。每份文件改名后输出不变。

| 题目 | 各候选义务数 | 实际核对项数 |
| --- | --- | ---: |
| AX-B01 订单 | 13 / 13 / 13 | 39 |
| AX-B02 连接 | 8 / 8 / 8 | 24 |
| AX-B03 汇总 | 14 / 17 / 17 | 48 |
| AX-B04 工单 | 10 / 13 / 10 | 33 |

共 144 项。以 `ax-b01-correct` 为例，保证位于 `/contracts/1/definition`，其数值范围目标指向 `/contracts/1/definition/expression/body/then/some/right`。这两项共享契约身份、各有独立义务 ID。尚未建立到源码的映射。

## 比较修正

两侧分别经[预览](../../crates/axiom-ir/src/verification/preview.rs)重建 IR 与 P2，计划参数为 `None`。[对照](../../crates/axiom-ir/src/verification/explanation/change.rs)绑定同一世界原件与生成器声明，沿用 `MapFilterV0_1`。本次声明为示例 `main.rs` 的 SHA-256，值为 `6083a398c0010429e08165d623da2e5340d2b311bd2addd97ecc58b2d693131b`，只标识入口源文件。

| [合成订单](../../crates/axiom-ir/guides/order-results.md#ax-b01-订单修正前后对照) | 错加改正 | 漏零改正 |
| --- | --- | --- |
| 三行，1,446 字节 | 首处 `a` 从 20 分恢复为 0 分 | `a` 从缺行恢复为 0 分 |
| 仅 `b`，562 字节 | `b` 从 25 分恢复为 15 分 | 原本未触发，归因未确定 |

恢复金额取自同键候选的逐行等式，原始缺行不补值。[非零恢复回归](../../crates/axiom-ir/src/verification/tests/explanation/mixed.rs)另核 `x` 的 20 减 6 得 14。合成库存案例中的前提收窄和保证削弱均未计为实现修正。[底层对照](../../crates/axiom-ir/src/verification/tests/stock.rs)另拒绝更换输入或生成器。

## 拒绝和披露边界

- 标准输出只写完整报告。缺文件、目录、非规范 IR、未知成员、无效标签和不支持的能力均以非零状态退出。未知成员仅定位父对象。重放失败保留目标 ID 与适用的偏移或原因。
- 1 MiB 文件仍进入规范检查，多一字节在读取阶段停止。另验 129 层 JSON、P2 恰好 256 项和超出一项、长键耗尽重放预算以及转义后超过 1 MiB 的报告。失败时标准输出为空。
- 重复主键为输入拒绝，库存前提不成立为前提拒绝，订单加法越界为程序故障。三者都能生成观察，不能仅凭退出 0 判定修复。
- [外部标签要求](../../crates/axiom-ir/src/verification/explanation/labels.rs)有独立计数。任一侧漏标时，世界路径即使不存在也先报漏标。单侧含非公开字段时，两边省略行值和表达式。交换两侧、使用带合成标记的键、未知字段和截断世界，标准输出和错误均未出现该标记。未指定要求的字段仍未确定。
- 连接与汇总明确拒绝 `lookup_join`、`group`。用[双世界向量生成器](../../scripts/generate-p4b-noninterference-vectors.py)的合法左世界核对三份 B04 候选，都停在各自 `noninterference` 目标。未启动索引试验。

## 复跑与结论范围

按[操作指南](../../crates/axiom-ir/guides/offline-review.md)复跑四段命令，确认四组订单输出、预期漏标拒绝和独立启动的 Python 进程回归。进程回归须另行运行，Cargo 只自动运行其中的 Rust 测试。

[本机门禁](../status/current.md#验证入口)通过。Rust 格式、全目标 Clippy 严格检查通过。初次集成测试误把 `/contracts/0` 的前提当作保证，按冻结原件纠正了新增测试的预期位置。全工作区重新运行，753 项通过，0 项失败，2 项显式导出或本地复核测试按原设置忽略。文档测试 7 项通过，仓库检查覆盖 3,461 个文件。仅核对架构图数据，129 个节点 ID 保持不变，207 条直接依赖无环。未做真人独立试读或远端 CI。

每侧订单仍缺 9 项实际后端结果，独立规则或证书验证为 0/12。此次未生成请求计划或 Evidence，未调用真实求解器或分仓 Checker。没有新增五态结论，没有解除 AX-B01 第一出口、G0、C3 或 P6 的限制。

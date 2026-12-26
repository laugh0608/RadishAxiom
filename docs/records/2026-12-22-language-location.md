---
maintenance: frozen
---

# 横向第二批 · 从义务定位原条件

2026-12-22，主仓第一批本地提交 `9e880eb` 上的工作区，macOS arm64，Rust `1.97.1`。按[横向路线](../development-plan.md#horizontal)复用[仓内示例](../../crates/axiom-ir/guides/offline-review.md#target)。先从订单漏行定位到实际条件，再按[四题对照](../research/obligation-location.md)核查同一条件的三种写法。

## 定位范围

`inspect IR --target FULL_ID` 先重建本候选的完整 P2。保留原序号、种类、义务 ID 与主体位置，再由[定位组件](../../crates/axiom-ir/src/verification/explanation/location.rs)核对 IR 文档与原件身份，沿接口和上游节点展开。[表达式回读](../../crates/axiom-ir/src/verification/explanation/location/expression.rs)列出规范路径、操作、数值范围及绑定来源。文档和程序义务停在对应范围。对有非公开字段的 IR，只看结构与依赖。报告沿用 1 MiB 上限。

[进程回归](../../scripts/test-offline-review.py)逐项对照[冻结集合](../../contracts/ir-derived-obligations-v0.2/sets/)和未筛选的清单，四题分别核对 39、24、48、33 项。逐项检查身份、顺序与位置，另对代表性绑定和分支核对内容。错用短前缀、契约 ID 或修正后目标均被拒绝。工单报告未出现被检查的端口名、字段名或邮箱值。[组件回归](../../crates/axiom-ir/src/verification/tests/explanation/location.rs)另查 IR 与集合错配、解析与输出预算，以及原数组逆序后规范位置不变。

## 四项区分

| 合成案例 | 静态定位 | 具体输入观察 |
| --- | --- | --- |
| 订单漏零 | 保证从原订单查输出，筛选却排除了金额相等的订单 | 三行中漏掉 `a`，本侧两项行覆盖未违反，保证违反。修正后恢复 0 分。仅保留 `b` 时原错未触发 |
| 连接按地区 | 订单与客户的编号查找不同于按地区投影 | 同区多客户使程序求值失败。唯一错连仍可通过覆盖检查，但等级不符 |
| 汇总前改值 | 分组直接来源已把用量改成 1，保证从原事件求和 | A1 的 4 和 6 汇总为 2，直接来源守恒，原始保证违反 |
| 工单导出 | 非干扰与逐行等式契约分立，敏感分支由合成原件人工核对 | 公开输入相同，T1 可在一侧消失或改变优先级。只改备注时两错均未触发 |

订单用 `compare` 的单世界 map/filter v0.1。后三题按[复跑命令](../research/obligation-location.md#如何验证以上观察)分别调用连接 v0.2、分组 v0.3、双世界 v0.1 既有组件测试，四项选中回归通过。`inspect` 本身不求值。生成器声明随示例 `main.rs` 更新为 `628c71417be4bc841cc6457e84b50e9df3c56bc039b8c0679780f7a47dc2d287`，只标识该入口文件。第一批摘要仍对应当时的入口。

## 结论边界

按[本机命令](../status/current.md#验证入口)检查 Rust 格式、全目标 Clippy 与工作区测试。756 项通过，0 项失败，2 项按原设置忽略。另行构建示例、执行进程回归并复跑定位指南。文档测试 7 项通过，仓库检查覆盖 3,466 个文件。[架构图](../architecture/architecture-map.html)仅更新数据，129 个节点 ID 和 207 条直接依赖保持不变，依赖无环。

三种写法仅作人工对照，已整理[前端原型接受与拒绝用例](../research/obligation-location.md#prototype)。未实现源码翻译或源码区间映射，未做真人独立试读、远端 CI 或正式实验。未接入真实求解器，未生成 Evidence 或执行分仓 Checker。无新增五态结论。AX-B01 第一出口与 G0、C3、P6 状态不变，AX-B04 八项索引试验继续暂停。

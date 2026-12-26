---
maintenance: living
authority: reference
---

# Blood 进展追踪

供语言与验证工具维护者复核 [Anomaly 的 Blood](https://github.com/anomalyco/blood) 公开变化。各期快照记录上游事实和局限，借鉴与取舍归[语言设计备忘](agent-oriented-language-design-evidence.md#blood)，本仓的检验方法归[研究计划](research-plan.md#blood-plan)。

## 复核节奏

沿用 [Rattle 的周期](rattle-tracking.md#频率与触发条件)，由维护者在日常文档复核中执行。每四周检查一次，重大变化提前复核，每季度汇总两项对标的发现。首份快照后的常规复核预计在 **2027-01-21**。未执行的检查不计入记录，不创建外部定时任务。

每次先把上次快照与 [`dev` 提交](https://github.com/anomalyco/blood/commits/dev/)和[版本发布记录](https://github.com/anomalyco/blood/releases)分别对照。按[共用格式](rattle-tracking.md#快照记录格式)追加快照，附上能区分不同结论的本仓用例。无相关变化也注明查过的范围。若无法核实，保留疑点，不推断上游没有变化。

| 提前复核的变化 | 当次要查的问题 |
| --- | --- |
| 语言、编译器或目标平台调整 | 精化类型何时静态拒绝，何时显式检查？服务需求、失败与实际提供者是否仍能分辨？ |
| `pkg/verify`、测试引擎或重放格式变化 | 缩减是否保留所选失败？原见证能否重放？未触达、抽样、搜索截断和模型结论分别如何报告？ |
| 增量检查或内置指南变化 | 哪些测试可以复用，什么变化会使旧结果失效？指南和示例如何随工具更新？ |
| 信任边界、安全公告、分发或许可变化 | 哪些结论需要撤回或缩小范围？核对主仓许可和第三方声明，采纳、引入依赖与兼容决策另审。 |

## 复核记录

### 2026-12-24 · 首次对照

**来源与范围。** 静态查阅 `dev` 提交 [`ace65a3d88fa65017cdff9783bb3189b9ce610e8`](https://github.com/anomalyco/blood/commit/ace65a3d88fa65017cdff9783bb3189b9ce610e8) 的文档和部分源码。[v0.0.22 发布说明](https://github.com/anomalyco/blood/releases/tag/v0.0.22)另列构建提交 `0d07ddcf`，下述源码观察只归于所读开发快照。未安装、构建或执行 Blood，未复现性能数字。

**公开状态。** [项目说明](https://github.com/anomalyco/blood/blob/ace65a3d88fa65017cdff9783bb3189b9ce610e8/README.md)将 Blood 定位为面向原生代码和 WebAssembly 的系统语言。上游标注 early pre-alpha，1.0 前不保证向后兼容，所有权检查仍有已知缺口，密码学与 TLS 实现未经审计。Anomaly 以 [MIT](https://github.com/anomalyco/blood/blob/ace65a3d88fa65017cdff9783bb3189b9ce610e8/LICENSE) 发布项目，另有[第三方声明](https://github.com/anomalyco/blood/blob/ace65a3d88fa65017cdff9783bb3189b9ce610e8/THIRD-PARTY-NOTICES.md)。本仓仅保留引用与分析。

**首轮发现。** [验证库](https://github.com/anomalyco/blood/blob/ace65a3d88fa65017cdff9783bb3189b9ce610e8/pkg/verify/README.md)记录生成输入时所做的选择，支持重放，并在预算内寻找能复现同一错误的更小输入。[测试缓存分类](https://github.com/anomalyco/blood/blob/ace65a3d88fa65017cdff9783bb3189b9ce610e8/compiler/query/close/test_schema.blood#L9-L39)还区分依赖目标平台、宿主环境或本次运行的测试。后续重点核对怎样识别同一错误，以及哪些检查需要从头执行。

**决定。** 纳入长期对标。先对照[双输入订单缩减](../../crates/axiom-ir/guides/order-rows.md#双输入下的反例缩减)与[工单双世界重放](../records/2026-12-23-pair-replay.md#同一输入对上的两个问题)。抽样通过、缓存命中和模型内结论均不能补齐 AX-B01 的实际后端结果或独立复核。后续按[开发计划](../development-plan.md#blood-plan)判断是否值得另做试验。

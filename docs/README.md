# RadishAxiom 文档

## 默认入口

| 要回答的问题 | 从这里开始 |
| --- | --- |
| 为什么创造这门语言 | [初心原文](records/2026-12-28-founding-intent.md) · [设计目标与总体架构](architecture/language-design.md) · [长期规划](development-plan.md#language-roadmap) · [方向复审五问](architecture/language-design.md#course-check) |
| 语言工程接下来做什么 | [第五阶段计划](language-engineering-phase-five.md) · [资源与兼容性审查](records/language-engineering/phase-five-01-replay-resources.md) · [计算结构与原路径差分](records/language-engineering/phase-five-02-aggregate-comparison.md) · [开发体验](language-engineering-phase-five.md#experience) · [连续维护](language-engineering-phase-five.md#maintenance) |
| 为什么提前验收连续维护 | [第五至第八阶段](development-plan.md#language-next) · [修改范围与分层反馈](architecture/language-design.md#edit-scope) · [算子规划与影片修改](research/agent-oriented-language-design-evidence.md#planning-and-editing) |
| 第四阶段交付了什么 | [第四阶段计划](language-engineering-phase-four.md) · [交接决策](adr/0040-typed-application-handoff.md) · [进程内约定](typed-table-composition.md) · [普通构建验收](records/language-engineering/phase-four-02-ordinary-build.md) · [复盘单迁移](records/language-engineering/phase-four-03-application.md) · [独立维护与阶段总结](records/language-engineering/phase-four-04-independent-maintenance.md) |
| 第三阶段交付了什么 | [第三阶段计划](language-engineering-phase-three.md) · [同槽查找决策](adr/0039-same-slot-lookup.md) · [P3 编码](records/language-engineering/phase-three-02-same-slot.md) · [P4-A 计划与复跑](records/language-engineering/phase-three-03-slot-plan.md#run) · [P4-B 合成重放与阶段总结](records/language-engineering/phase-three-04-slot-replay.md#retrospective) |
| 前两阶段交付了什么 | [第一阶段总结](records/language-engineering/phase-one-retrospective.md) · [第二阶段计划](language-engineering-phase-two.md) · [第 19 行查询超限实测](records/language-engineering/phase-two-01-select-rendering.md) · [失败与源码定位](records/language-engineering/phase-two-02-source-diagnosis.md) · [保键查找试算](records/language-engineering/phase-two-03-lookup-slots.md) · [独立接手与阶段总结](records/language-engineering/phase-two-04-independent-handoff.md) |
| 如何独立修复一份表程序 | [维护者操作指南](../crates/axiom-ir/guides/rax-repair.md) · [准备副本与验收](../crates/axiom-ir/guides/rax.md#repair) · [接手记录与原保证复验](records/language-engineering/03-source-repair.md) |
| 第一阶段能复用什么，还缺什么 | [第一阶段计划](language-engineering-phase-one.md) · [类型化交接](records/language-engineering/01-typed-handoff.md) · [最小核心与百条资源边界](records/language-engineering/02-minimal-core.md) · [44 项义务](records/language-engineering/04-verification-alignment.md#targets) · [管线缺件](records/language-engineering/04-verification-alignment.md#pipeline) |
| 第一个 Demo 怎样使用 | [第一轮总结](records/language-design/01-39-review.md) · [收官章与反例](records/language-design/40-demo.md) · [最小开发计划](agent-review-demo-plan.md) · [运行与回查](../crates/axiom-ir/examples/rax/review/README.md) · [独立接手与默认展示](records/2027-01-01-agent-review-handoff.md) · [完整复盘单](records/2027-01-01-agent-review-page.md) |
| 应用能否走向真实试用 | [首个应用阶段总结](records/2027-01-01-agent-review-retrospective.md) · [真实来源可行性审查](agent-review-real-source-feasibility.md) |
| 现在做什么，何时停下 | [当前状态](status/current.md) · [恢复依据](status/current.md#实际验证恢复条件) · [验证命令](status/current.md#验证入口) · [日终交接](records/README.md#closeouts) |
| 如何贯通语言和开发工具 | [架构与能力缺口审阅](records/2026-12-22-architecture-review.md) · [横向开发路线](development-plan.md#horizontal) · [四题文件操作](query/verification-coverage.md#files) · [对照库存修正与契约变化](../crates/axiom-ir/guides/offline-review.md#stock) · [从义务回到原条件](research/obligation-location.md) |
| 为谁解决什么问题，怎样验收 | [产品定义](product-definition.md) · [开发目标与两个出口](development-plan.md#里程碑与完成标准) |
| 哪个专题负责，依赖什么 | [能力专题地图](topics.md) · [架构与进度图（离线 HTML）](architecture/architecture-map.html) |
| 查决策与替代关系 | [ADR 索引](adr/README.md) |

## 正式规范与实验

- 语义与 IR · [语义 v0.2](semantics/keyed-finite-table-semantics-v0.2.md) · [IR v0.2](ir/axiom-ir-v0.2.md) · [P1 支持边界](ir/p1-support-boundary-review.md) · [显式迁移](ir/ir-v0.1-to-v0.2-migration.md)
- 历史读取 · [旧语义](semantics/keyed-finite-table-semantics.md) · [IR v0.1](ir/axiom-ir-v0.md)
- [P2 义务、Evidence v0.1、v0.2 候选与独立复核](evidence/README.md)
- [四题语料](benchmarks/keyed-finite-table-corpus-v0.md) · [实验注册、材料与维护者试读](experiments/README.md)
- [表面语法、四题写法与 Rattle、Blood 对标](research/README.md)

## 实现架构导航

- [AX-B01 首切片的 P0–P9 依赖](axiom-pipeline-first-slice-dependency-review.md)
- [四题覆盖、查询、模型解码、具体重放与诊断](query/README.md)
- [执行资格、工具来源、宿主、Checker 隔离与交付](runtime/README.md)

## 内部实现入口

- [运行带注释的 .rax 示例与查看错误位置](../crates/axiom-ir/guides/rax.md)
- 复现订单错误 · [定位与缩减](../crates/axiom-ir/guides/order-diagnosis.md) · [修正前后对照](../crates/axiom-ir/guides/order-results.md) · [更换输入](../crates/axiom-ir/guides/order-inputs.md)
- 审阅规范质量 · [库存案例](semantics/stock-review-acceptance.md) · [材料导出与复核](../crates/axiom-ir/guides/stock-review.md#导出与复核)
- [Axiom IR 组件与使用指南](../crates/axiom-ir/README.md) · [共享摘要](../crates/digest/README.md) · [监督规则](../crates/solver-supervision-core/README.md)

## 机器契约

- [版本、生成入口与指定态材料](../contracts/README.md)

## 按需读取的切片审阅与历史记录

- [验收、失败记录与交接归档](records/README.md)
- [旧片段替代入口与历史快照定位](governance/link-errata.md)

## 仓库入口

- [AGENTS.md 协作入口](../AGENTS.md) · [CLAUDE.md 三行指针](../CLAUDE.md) · [协作细则](governance/agent-collaboration.md)
- [文档标准](STANDARDS.md) · [仓库治理](governance/repository-governance.md) · [PR 模板](../.github/PULL_REQUEST_TEMPLATE.md) · [Ruleset](../.github/rulesets/README.md)
- [产品首页](../README.md) · [参与贡献](../CONTRIBUTING.md) · [行为准则](../CODE_OF_CONDUCT.md) · [安全报告](../SECURITY.md) · [许可证与生态](licensing-strategy.md)

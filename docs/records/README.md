# 历史记录索引

[文档总览](../README.md) · [当前状态与下一步](../status/current.md) · [构建、Linux 诊断、G0 宿主与原始回执](runtime/README.md) · [日终交接](#closeouts)

**语言设计起点** · [12-28 初心原文](2026-12-28-founding-intent.md) · [真实问题](2026-12-28-founding-intent.md#problems) · [四个目标](2026-12-28-founding-intent.md#goals) · [有限上下文下的可靠软件演化](2026-12-28-founding-intent.md#evolution)

**语言设计讨论** · [逐章推导、反例与方向确认](language-design/README.md)

**第一阶段语言工程** · 2027-01-01 [类型化结果交接与两段程序验收](language-engineering/01-typed-handoff.md) · [三份表程序的最小核心与百条资源边界](language-engineering/02-minimal-core.md) · [独立修复错绑与原保证复验](language-engineering/03-source-repair.md) · [正式管线对齐](language-engineering/04-verification-alignment.md) · [第一阶段总结](language-engineering/phase-one-retrospective.md)

**第二阶段语言工程** · 2027-01-01 [select 保证查询的字节开销与首次拒绝](language-engineering/phase-two-01-select-rendering.md) · [从失败回查表程序源码](language-engineering/phase-two-02-source-diagnosis.md) · [保键查找的隔离测算](language-engineering/phase-two-03-lookup-slots.md) · [独立接手与阶段总结](language-engineering/phase-two-04-independent-handoff.md)

**第三阶段语言工程** · 2027-01-01 [同槽查找设计审查](../query/same-slot-lookup-review.md) · [P3 编码与独立对照](language-engineering/phase-three-02-same-slot.md) · [P4-A 配对与完整计划](language-engineering/phase-three-03-slot-plan.md) · [P4-B 合成重放与阶段总结](language-engineering/phase-three-04-slot-replay.md)

**第四阶段语言工程** · 2027-01-01 [应用级类型化交接设计审查](../agent-review-typed-handoff-review.md) · [现有调用、跨窗与改版反例](language-engineering/phase-four-01-application-handoff.md) · [普通构建的类型化交接与差异](language-engineering/phase-four-02-ordinary-build.md) · [复盘单应用迁移](language-engineering/phase-four-03-application.md) · [独立维护与阶段总结](language-engineering/phase-four-04-independent-maintenance.md)

**第五阶段语言工程** · 2027-01-02 [分组重放资源与兼容性审查](language-engineering/phase-five-01-replay-resources.md) · [聚合重复量、首错和原路径差分](language-engineering/phase-five-02-aggregate-comparison.md)

**离线 Agent 查阅复盘单** · 2027-01-01 [合成来源核对](2027-01-01-agent-review-source.md) · [两段表程序与交接](2027-01-01-agent-review-tables.md) · [完整复盘单与 R1–R8](2027-01-01-agent-review-page.md) · [独立接手与 R9](2027-01-01-agent-review-handoff.md) · [阶段总结与语言工程起点](2027-01-01-agent-review-retrospective.md)

2026 年各批记录只反映当时的计划与验收范围，后续执行须另核权限。

架构与工程 · [12-22 整体架构、能力缺口与暂停范围](2026-12-22-architecture-review.md) · [12-22 PR #10 的 Linux 测试耗时与合并核对](2026-12-22-pr10-ci.md)

<a id="validation"></a>

## 四题义务、查询与重放

| 日期 | 范围 | 本机记录 |
| --- | --- | --- |
| 12-28 | 维护者反馈 | [单行库存的无提示首读材料与分阶段试读](2026-12-28-stock-first-read.md) |
| 12-28 | 离线审阅 | [原保证复核选项、生成器变化与跨版本对照](2026-12-28-original-guarantees.md) |
| 12-27 | 规范审阅 | [行键、规范子句与三类冲突来源](2026-12-27-reference-requirements.md) · [首对冲突、删行身份与资源预算](2026-12-27-reference-first.md) · [冲突双方的源码位置与执行首错](2026-12-27-reference-locations.md) · [同次预览中的规范冲突与剩余预算](2026-12-27-reference-preview.md) |
| 12-27 | 本机预览 | [规范冲突检查、源码位置与内部展示预算](2026-12-27-reference-internal.md) · [终端输出对照与完整提示预算](2026-12-27-reference-terminal.md) · [仓内表转换显式提示](2026-12-27-rax-show-conflict.md) · [六份候选与单式反例](2026-12-27-reference-changes.md) · [同次候选输出与原保证复核](2026-12-27-original-guarantees.md) · [完整对照报告与预算降级](2026-12-27-compare-report.md) |
| 12-27 | 引用与修正 | [跨行减法合取、来源绑定与班次修正对照](2026-12-27-reference-repair.md) · [同一输出的多行要求与冲突见证](2026-12-27-reference-consistency.md) · [逐次删行与冲突复核](2026-12-27-reference-conflict.md) · [指定行对与编码前预算](2026-12-27-reference-pair.md) |
| 12-26 | 诊断反馈 | [越界与适用性](2026-12-26-replay-feedback.md) · [连接投影](2026-12-26-join-projection.md) · [分组与预算](2026-12-26-group-sources.md) · [前提拒绝定位](2026-12-26-precondition-location.md) · [查找前提](2026-12-26-lookup-precondition.md) · [查找简写与显式分支](2026-12-26-short-precondition.md) · [保证输出查找](2026-12-26-output-lookup.md) · [非主键引用](2026-12-26-output-reference.md) |
| 12-26 | 首域审阅 | [三题诊断与返回路径](2026-12-26-table-diagnostics.md) |
| 12-26 | 实参反馈 | [转运签绑定差异与试读](2026-12-26-argument-feedback.md) |
| 12-26 | 合成修复 | [图书转运签](2026-12-26-transfer-repair.md) · [灯光排练单](2026-12-26-lighting-review.md) · [失败等式](2026-12-26-lighting-equality.md) · [删行与合取首错](2026-12-26-reduction-equality.md) · [失败等式源码定位](2026-12-26-source-equality.md) |
| 12-26 | 编辑对照 | [位置、局部符号与直接源码](2026-12-26-reference-edits.md) · [逐项计数](2026-12-26-reference-edits.tsv) |
| 12-26 | 第四批 · 测试内机器入口 | [位置引用、原保证和资源边界](2026-12-26-machine-entry.md) |
| 12-26 | 纯文本函数 | [问候程序的调用、保证与投影](2026-12-26-greet-bindings.md) |
| 12-25 | 仓内语言示例 | [中文注释、行输入、连接与分组源码对照](2026-12-25-rax-examples.md) |
| 12-25 | 仓内语言原型 | [订单源码翻译、义务定位与 Hello World](2026-12-25-rax-prototype.md) |
| 12-23 | 横向第三批 · 库存 | [干净副本复跑、契约变化与工具拒绝](2026-12-23-stock-files.md) |
| 12-23 | 横向第三批 · 订单 | [离线批次文件导出与错绑复核](2026-12-23-order-batch.md) |
| 12-23 | 横向第三批 · 双世界 | [工单非干扰重放、左右观察与同步缩减](2026-12-23-pair-replay.md) |
| 12-23 | 横向第三批 · 单世界 | [连接与汇总的目标重放、诊断和缩减](2026-12-23-direct-replay.md) |
| 12-22 | 横向第二批 | [从义务定位原条件、三种写法与反例](2026-12-22-language-location.md) |
| 12-22 | 横向第一批 | [离线审阅示例、四题义务清单与订单修正](2026-12-22-offline-review.md) |
| 12-22 | AX-B04 | [四个单世界总性目标与筛选故障传播](2026-12-22-b04-totality.md) · [十二组数据](2026-12-22-b04-totality.tsv) |
| 12-22 | AX-B02 | [三个双向行覆盖目标与 12 项原容量对照](2026-12-22-b02-coverage.md) · [九项数据](2026-12-22-b02-coverage.tsv) |
| 12-22 | AX-B02 | [三个键与容量目标的完整索引查询试验](2026-12-22-b02-cardinality.md) · [九项数据](2026-12-22-b02-cardinality.tsv) |
| 12-22 | AX-B02 | [三个连接节点总性的完整索引查询试验](2026-12-22-b02-totality.md) · [九项数据](2026-12-22-b02-totality.tsv) |
| 12-21 | AX-B04 | [三个单世界保证的完整索引查询试验](2026-12-21-b04-index.md) · [九项数据](2026-12-21-b04-index.tsv) |
| 12-21 | AX-B02 | [三个保证的完整索引查询试验](2026-12-21-b02-index.md) · [九项数据](2026-12-21-b02-index.tsv) |
| 12-21 | P4-A 配对 | [原容量标量与输入世界](2026-12-21-p4-scalar-worlds.md) · [函数模型试验](2026-12-21-p4-uf-pairing.md) · [分项计数](2026-12-21-p4-uf-pairing.tsv) |
| 12-21 | AX-B02 / AX-B04 | [原容量字节分解与索引片段测量](2026-12-21-p3-capacity.md) · [27 项明细](2026-12-21-p3-capacity.tsv) |
| 12-21 | P3 连接 | [容量 2 全二值赋值](2026-12-21-p3-join-assignments.md) · [B02 容量 3 与满表样例](2026-12-21-p3-join-cap3.md) · [匹配与下游容量边界](2026-12-21-p3-join-boundaries.md) |
| 12-21 | 查询勘误 | [AX-B02 与 AX-B04 查询验收勘误](2026-12-21-query-validation-errata.md) · [容量 2 小域补测](2026-12-21-p3-join-cap2.md) |
| 12-20 | 跨题 | [四题义务族回归](2026-12-20-four-benchmark-obligation-family-regression.md) |
| 12-20 | AX-B01 | [离线批次清单与交接](2026-12-20-offline-verification-batch.md) |
| 12-20 | AX-B02 | [P3 `lookup_join` 查询原记录](2026-12-20-p3-lookup-join-query-validation.md) · [P4-B `lookup_join` 重放 v0.2](2026-12-20-p4b-lookup-join-validation.md) |
| 12-20 | AX-B03 | [P4-B `group` 与聚合重放 v0.3](2026-12-20-p4b-group-validation.md) |
| 12-20 | AX-B04 | [P4-B 双世界 `noninterference` 重放 v0.1](2026-12-20-p4b-noninterference-validation.md) · [双世界预览与单世界查询尺寸原记录](2026-12-20-ax-b04-dual-world-preview-and-query-size.md) |

[暂停轨道与已完成顺位归档](2026-12-20-paused-tracks-archive.md)中的离线批次仅描述当时 AX-B01 的 `verification::batch` 范围。AX-B02 至 AX-B04 的查询、重放与预览分别见上表。

## AX-B01 管线与独立复核

| 日期 | 环节 | 原始记录 |
| --- | --- | --- |
| 10-05 | P3-A | [首批查询与日终复核](2026-10-05-closeout.md) |
| 10-08 | P3-B 至 D | [节点总定义性](2026-10-08-p3b-validation.md) · [局部键与基数](2026-10-08-p3c-validation.md) · [双向行覆盖](2026-10-08-p3d-validation.md) |
| 10-08 | P3-E 至 F | [空效果](2026-10-08-p3e-validation.md) · [字段来源与保守标签](2026-10-08-p3f-validation.md) |
| 10-12 至 13 | P4 | [P4-A 请求、响应与模型解码](2026-10-12-p4a-validation.md) · [P4-B 具体目标重放](2026-10-13-p4b-validation.md) |
| 10-17 | 紧凑查询 | [表示试验](2026-10-17-query-compaction-validation.md) · [实现与 P4 接入](2026-10-17-compact-query-production-validation.md) |
| 11-07 | P5 样本 | [入口](2026-11-07-ax-b01-p5-entry-review.md) · [本地执行](2026-11-07-ax-b01-p5-execution-review.md) · [用例关联与工具](2026-11-07-ax-b01-p5-case-review.md) |
| 11-07 | P5 回执 | [新旧宿主封套配对](2026-11-07-ax-b01-p5-pairing-review.md) · [公开回执 v0.2](2026-11-07-ax-b01-p5-receipt-v02-review.md) · [Darwin arm64 release](2026-11-07-ax-b01-p5-darwin-release-review.md) · [本机生产接受](2026-11-07-ax-b01-p5-darwin-release-review.md#本机生产接受) |
| 11-07 | Evidence v0.2 | [M1 迁移准备](2026-11-07-ax-b01-evidence-m1-preflight.md) |
| 11-13 | 后端与交换 | [结果绑定审查](2026-11-13-evidence-backend-review.md) · [后端候选实施](2026-11-13-evidence-backend-implementation.md) · [独立交换与离线复核](2026-11-13-evidence-exchange-review.md) |
| 11-14 | 两仓适配 | [Rust batch 与结构化中止](2026-11-14-evidence-structured-backend.md) · [分仓 Go checker 首批交换](2026-11-14-evidence-checker-v0.2-exchange.md) |
| 11-22 | 复核交接 | [独立复核与真实 solver 路径裁决](2026-11-22-ax-b01-checker-and-solver-path-review.md) |
| 12-13 | 早期运行 | [候选交接与准备](2026-12-13-ax-b01-handoff-history.md) |
| 12-23 | 第一出口 | [Checker 源码清单核正与真实来源接入审阅](2026-12-23-checker-source.md) · [原件交付与复核预算](2026-12-23-ax-b01-delivery.md) |
| 12-23 | 中止归因 | [AX-B01 查询发送中止的跨仓对照](2026-12-23-ax-b01-stdin.md) |
| 12-23 | 中止契约 | [AX-B01 输入前缀与缺件的跨仓回归](2026-12-23-stdin-contract.md) |
| 12-24 | 输出中止 | [AX-B01 两流跨限、来源差异与跨仓容量预检](2026-12-24-ax-b01-output.md) |
| 12-24 | 接收保全 | [AX-B01 残帧留存、请求错绑与两端离线对照](2026-12-24-ax-b01-receiver.md) |
| 12-24 | 输出来源 | [AX-B01 stderr 缺件、可见矛盾与截止对照](2026-12-24-ax-b01-stderr.md) |
| 12-24 | 输出交付 | [AX-B01 stdout 声明、缺件与 4 MiB 前缀交付审阅](2026-12-24-ax-b01-stdout.md) |
| 12-24 | 尝试归属 | [AX-B01 重试的 stdout 归属与同摘要多用途](2026-12-24-ax-b01-stdout-ownership.md) |
| 12-24 | 交付预算 | [AX-B01 末项超限、目录枚举、重读与计费](2026-12-24-ax-b01-preflight.md) |
| 12-24 | 回执资格 | [AX-B01 集合项不足、实读上限与失败诊断](2026-12-24-ax-b01-receipt.md) |
| 12-25 | 工具身份 | [AX-B01 三份原件、启动错绑与缺件对照](2026-12-25-ax-b01-launch.md) |

## 库存案例与 Agent 实验

- 12-19 · [库存案例试读](2026-12-19-stock-review.md)
- 12-20 · [执行锁材料准备](2026-12-20-agent-experiment-materials-preparation.md) · [执行锁离线预检](2026-12-20-agent-experiment-execution-lock-preflight.md) · [离线请求装配](2026-12-20-agent-experiment-offline-assembly.md)

<a id="closeouts"></a>

## 规划快照与日终交接

[旧「明日事项」的历史定位](../governance/link-errata.md#dated-history)

| 月份 | 规划与状态快照 | 日终回顾（按日） |
| --- | --- | --- |
| 9 月 | [03 日状态归档](status-through-2026-09-03.md) · [29 日顺位整理](2026-09-29-core-realignment.md) | [06](2026-09-06-closeout.md) · [10](2026-09-10-closeout.md) · [12](2026-09-12-closeout.md) · [16](2026-09-16-closeout.md) · [25](2026-09-25-closeout.md) · [29](2026-09-29-closeout.md) |
| 10 月 | — | [05](2026-10-05-closeout.md) · [08](2026-10-08-closeout.md) · [17](2026-10-17-closeout.md) · [23](2026-10-23-closeout.md) · [27](2026-10-27-closeout.md) |
| 11 月 | [01 日整理前快照](status-before-planning-alignment-2026-11-01.md) · [01 日规划与来源](2026-11-01-planning-alignment.md) · [10 日首题收口](2026-11-10-planning-closeout.md) | [01](2026-11-01-closeout.md) · [07](2026-11-07-closeout.md) · [14](2026-11-14-closeout.md) · [22](2026-11-22-closeout.md) · [29](2026-11-29-closeout.md) |
| 12 月 | [20 日暂停轨道与顺位归档](2026-12-20-paused-tracks-archive.md) | [05](2026-12-05-closeout.md) · [08](2026-12-08-closeout.md) · [13](2026-12-13-closeout.md) · [19](2026-12-19-closeout.md) · [21](2026-12-21-closeout.md) · [22–23](2026-12-23-closeout.md) · [24](2026-12-24-closeout.md) · [26](2026-12-26-closeout.md) · [27](2026-12-27-closeout.md) |

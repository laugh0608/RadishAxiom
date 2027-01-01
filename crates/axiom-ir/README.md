# Axiom IR、验证管线与 Evidence 内部组件

[当前状态](../../docs/status/current.md) · [语义与 IR](../../docs/topics.md#semantics-ir) · [验证管线](../../docs/topics.md#verification-pipeline) · [源码](src/lib.rs)

| 要做的事 | 从这里开始 |
| --- | --- |
| 从源码入手 | [运行 Hello World、订单、连接与分组示例](guides/rax.md) · [仓内前端](src/surface.rs) · [示例驱动](examples/rax/main.rs) |
| 在普通构建中交接两段表程序 | [进程内约定](../../docs/typed-table-composition.md) · [Rust 入口](src/surface/composition.rs) · [合成示例](examples/typed_handoff/main.rs) · [复跑](../../docs/records/language-engineering/phase-four-02-ordinary-build.md#run) |
| 在隔离副本修改上游计数列名 | [维护题](../../scripts/agent-review-maintenance/README.md) · [准备、交回与对照](../../docs/records/language-engineering/phase-four-04-independent-maintenance.md#run) |
| 运行复盘单 | [应用与回查](examples/rax/review/README.md) · [专用进程](examples/agent_review_handoff/main.rs) · [放行与故障回归](../../docs/records/language-engineering/phase-four-03-application.md#run) |
| 直接审阅文件 | [查看完整义务与比较修正](guides/offline-review.md) · [按义务 ID 查回绑定与原条件](guides/offline-review.md#target) · [重放连接与分组、缩减反例](guides/offline-review.md#replay) · [工单双世界与同步缩减](guides/offline-review.md#pair) · [订单批次导出与复核](guides/offline-review.md#batch) · [示例源码](examples/offline_review/main.rs) |
| 接入 IR | [规范化与迁移](guides/ir-inputs.md) · [资源与回归](guides/ir-validation.md) |
| 复核验证管线 | [义务与查询](guides/obligations-and-queries.md) · [请求、计划与重放](guides/verification.md) · [回执与 Evidence](guides/receipts-and-evidence.md) |
| 排查订单错误 | [定位和缩减](guides/order-diagnosis.md) · [解释和对照](guides/order-results.md) · [逐键核对](guides/order-rows.md) · [换输入与越界](guides/order-inputs.md) |
| 审阅库存契约 | [从文件区分修正与保证削弱](guides/offline-review.md#stock) · [前提、标签和保证](guides/stock-review.md) · [报告导出与复核](guides/stock-review.md#导出与复核) |

## 读取和校验 IR

### 输入与输出

[从 JSON、类型与节点图读到契约和文档身份](guides/ir-inputs.md#输入与输出)

### 版本与显式迁移

[核对 v0.1 源、v0.2 目标及迁移记录](guides/ir-inputs.md#版本与显式迁移)

### 资源与诊断

[查找预算、字节位置和 JSON Pointer](guides/ir-validation.md#资源与诊断)

### 实现与验收边界

[定位独立向量与本机回归命令](guides/ir-validation.md#实现与验收边界)

## 生成义务与查询

### P2：IR 派生义务

[生成完整集合并核对遗漏、身份与顺序](guides/obligations-and-queries.md#p2ir-派生义务)

### P3-A / B / C / D：map / filter 查询

[按 v0.1–v0.6 选择目标和预算](guides/obligations-and-queries.md#p3-a--b--c--dmap--filter-查询) · [lookup_join 查询仅到 P3](guides/obligations-and-queries.md#p3-的-lookup_join-查询) · [J5 预选输入对照与待补小域穷举](../../docs/records/2026-12-21-query-validation-errata.md)

### 空效果结构推导

[核对 P3-E 空效果推导](guides/obligations-and-queries.md#空效果结构推导)

### P3-F：字段来源与保守标签内部组件

[检查 P3-F 字段来源、控制依赖与标签缺口](guides/obligations-and-queries.md#p3-f字段来源与保守标签内部组件)

## 准备请求和重放输入

### P4-A 请求与模型解码

[核对请求版本、模型与输入世界候选](guides/verification.md#p4-a-请求与模型解码)

### 本地验证计划

[准备紧凑查询和整批请求](guides/verification.md#本地验证计划) · [同槽计划验收](../../docs/records/language-engineering/phase-three-03-slot-plan.md) · [离线批次交接](guides/verification.md#离线批次交接)

### P4-B 具体目标重放

[选择单世界或双世界重放入口](guides/verification.md#p4-b-具体目标重放) · [请求 0.3 合成重放](../../docs/records/language-engineering/phase-three-04-slot-replay.md#run) · [连接与分组](guides/verification.md#单世界连接与分组) · [双世界预览](guides/verification.md#双世界非干扰与预览)

## 核对宿主回执和 Evidence

### P5 夹具、宿主封套与回执

[核对同案封套、回执与接受范围](guides/receipts-and-evidence.md#p5-夹具宿主封套与回执)

### Evidence v0.2 候选读回

[比较本仓三种读回入口](guides/receipts-and-evidence.md#evidence-v02-候选读回)

## 复现 AX-B01 订单错误

### AX-B01 本机逐行诊断

[从手算输入定位首个失败键](guides/order-diagnosis.md#ax-b01-本机逐行诊断)

### AX-B01 反例缩减

[保留原目标、诊断与缩减见证](guides/order-diagnosis.md#ax-b01-反例缩减)

### AX-B01 本地验证预览

[按 P2 顺序读取结构项与待求解目标](guides/order-diagnosis.md#ax-b01-本地验证预览)

## 解释订单结果与修正范围

### AX-B01 验证结果解释

[查看三候选的逐行结果与三类覆盖](guides/order-results.md#ax-b01-验证结果解释)

### AX-B01 订单修正前后对照

[在同一输入上对照程序修正](guides/order-results.md#ax-b01-订单修正前后对照)

### 多项保证的修正归因

[分别核对两张输出表的保证](guides/order-results.md#多项保证的修正归因)

### 双输出越界的分步修正

[区分单处恢复和整图恢复](guides/order-results.md#双输出越界的分步修正)

## 逐键核对订单的缺行、错值和来源

### 同一条保证下的部分修正

[逐行判断原错误是否消失](guides/order-rows.md#同一条保证下的部分修正)

### 同一保证下缺行与净额错误并存

[分别检查补回的行和净额](guides/order-rows.md#同一保证下缺行与净额错误并存)

### 未结算订单被错误列出

[定位不应出现的订单键](guides/order-rows.md#未结算订单被错误列出)

### 输出键来源与保证的查找范围

[判断原保证能检查哪些键](guides/order-rows.md#输出键来源与保证的查找范围)

### 补充输出键保证与修正筛选来源

[区分增加保证和修正筛选](guides/order-rows.md#补充输出键保证与修正筛选来源)

### 双输入下的反例缩减

[逐轮核对删行与反向查找](guides/order-rows.md#双输入下的反例缩减)

## 对照不同输入和算术边界

### 同一程序换输入后的逐目标观察

[按目标对照原输入与两轮删行](guides/order-inputs.md#同一程序换输入后的逐目标观察)

### 从算术越界定位关联目标

[沿故障位置关联范围观察](guides/order-inputs.md#从算术越界定位关联目标)

### 同一输入下修正映射越界

[区分错误金额与未产出金额](guides/order-inputs.md#同一输入下修正映射越界)

## 审查库存契约与导出报告

### 零库存见证与契约差异

[比较实现修正、收紧前提和削弱保证](guides/stock-review.md#零库存见证与契约差异)

### 逐行前提冲突与非空见证

[分开检查空表与合法非空输入](guides/stock-review.md#逐行前提冲突与非空见证)

### 输入字段标签审查

[对照外部要求和 IR 声明](guides/stock-review.md#输入字段标签审查)

### 库存值与遗漏的业务约束

[比较只检查键与同时检查库存值的保证](guides/stock-review.md#库存值与遗漏的业务约束)

### 库存案例离线审阅

[阅读输入拒绝、库存不符和修正三案](guides/stock-review.md#库存案例离线审阅)

### 导出与复核

[导出本机审阅材料并核对原件](guides/stock-review.md#导出与复核)

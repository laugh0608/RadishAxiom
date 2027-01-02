---
maintenance: living
---

# 能力专题地图

[产品定义](product-definition.md)说明工作流，[开发计划](development-plan.md)定义两个出口与最终完成条件。[当前状态](status/current.md)决定顺位与恢复，[架构图](architecture/architecture-map.html)展示模块关系。这里按五条主线定位子专题、输入输出、拒绝条件和验收依据。P / E / F / C / G / L 是各自的实施切片。

[初心原文](records/2026-12-28-founding-intent.md)保留问题来源。[八个研究问题](architecture/language-design.md#questions)从 Agent 表达、正确性和维护成本等角度审视下列五条能力主线。跨模块演化的设计由[语言设计纲要](architecture/language-design.md#change)承接，验收归[长期规划](development-plan.md#language-roadmap)。

<a id="semantics-ir"></a>

## 语义、IR 与义务

负责把业务约束变为有类型、可定位和可规范化的候选。向验证管线与独立检查交付同一份定义。

| 子专题 | 输入、输出与拒绝条件 | 核对依据 |
| --- | --- | --- |
| [首域语义](semantics/keyed-finite-table-semantics-v0.2.md)与 [P1](ir/axiom-ir-v0.2.md) | 候选字节 → 规范 IR 与身份。类型、图、Unicode、预算和版本失败分别定位 | [支持矩阵](ir/p1-support-boundary-review.md) · [显式迁移](ir/ir-v0.1-to-v0.2-migration.md) |
| [P2 派生义务](evidence/ir-derived-obligations-v0.2.md) | IR 与 profile → 全集及稳定 ID。拒绝遗漏、额外、错绑及混用分组覆盖和守恒 | [独立材料](../contracts/ir-derived-obligations/v0.2/README.md) · [十二候选回归](records/2026-12-20-four-benchmark-obligation-family-regression.md) |
| [规范质量](development-plan.md#规范质量与资源可行性) | 原要求、契约与区分输入 → 差异与见证。排除见证或削弱保证不能算修复 | [库存用例](semantics/stock-review-acceptance.md) · [本机指南](../crates/axiom-ir/guides/stock-review.md) · [班次缺行与冲突](records/2026-12-27-reference-consistency.md) · [冲突复核试验](records/2026-12-27-reference-conflict.md) · [指定行对与预算](records/2026-12-27-reference-pair.md) · [三类要求来源](records/2026-12-27-reference-requirements.md) · [首对选择](records/2026-12-27-reference-first.md) · [双方源码定位](records/2026-12-27-reference-locations.md) · [同次预览](records/2026-12-27-reference-preview.md) · [受限实现](records/2026-12-27-reference-internal.md) · [终端对照](records/2026-12-27-reference-terminal.md) · [显式提示](records/2026-12-27-rax-show-conflict.md) · [修改前后对照](records/2026-12-27-reference-changes.md) |
| [原保证复核](research/table-diagnostic-feedback.md#consistency) | 原保证与同次预览的公开候选表 → 仅限本次输入的补充判断。仓内 `compare` 默认关闭，材料不全或超限保留主报告 | [材料与取表](records/2026-12-27-original-guarantees.md) · [选项与边界](../crates/axiom-ir/guides/offline-review.md#original-guarantees) · [身份与回归](records/2026-12-28-original-guarantees.md) |
| [表面语法](research/surface-syntax.md) | [A 类原型](../crates/axiom-ir/guides/rax.md)从表源码生成 IR 与义务，订单、连接与汇总可反查源码。工单与其余写法人工核对。误译、静默补值、漏契约时停止比较 | [四题对照](research/surface-syntax-examples.md) · [定位与原型用例](research/obligation-location.md) · [简写评审](research/concise-rax.md) · [研究退出条件](research/research-plan.md#surface-syntax) |
| [类型化结果交接](typed-table-composition.md) | 普通构建的单段、两段与顺序核对。精确目标、受限改名、同次取表和剩额计费 | [原组件](records/language-engineering/01-typed-handoff.md#budget) · [进程内验收](records/language-engineering/phase-four-02-ordinary-build.md) · [私有通信](../contracts/agent-review-handoff/v0.1/README.md) |
| [三份表程序的最小核心](records/language-engineering/02-minimal-core.md#core) | 复盘单与账户汇总共 44 项 P2 可定位。改名和改范围按实际声明检查。容量 100 内仍可能在保证检查或构造观察时超限 | [分阶段计量](records/language-engineering/02-minimal-core.md#budget) · [合成复跑](records/language-engineering/02-minimal-core.md#run) |
| [独立修复表程序](../crates/axiom-ir/guides/rax.md#repair) | 从失败保证回查源码与字段来源，手算区分错绑，按原保证复验同次候选输出。缺少复核段时不能认定满足 | [一次无前文接手](records/language-engineering/03-source-repair.md#process) · [新旧要求对照](records/language-engineering/03-source-repair.md#requirements) |
| [纯文本函数与投影](semantics/pure-functions.md) | [无参入口](semantics/pure-text-entry-design.md)可调用辅助函数。求值、对照和可读投影共用同一绑定。拒绝表输入与核心 IO，不进入表 IR 或 P2 | [机器输入与绑定路线](research/agent-program-representation.md#route) · [实参反馈对照](records/2026-12-26-argument-feedback.md) · [转运签修复与复核](records/2026-12-26-transfer-repair.md) · [三组编辑对照](records/2026-12-26-reference-edits.md) · [位置引用基线](records/2026-12-26-machine-entry.md) · [同值换绑与投影](records/2026-12-26-greet-bindings.md) · [注释示例](../crates/axiom-ir/examples/rax/greet.rax) · [程序对照](../scripts/test-rax-compare.py) · [投影回译](../scripts/test-rax-functions.py) |

<a id="verification-pipeline"></a>

## 验证管线与反例

负责 P0–P9 的逻辑交接与故障归因，牵头[仓内离线审阅工具](../crates/axiom-ir/guides/offline-review.md)及其[验收](development-plan.md#offline-review)。[语义与 IR](#semantics-ir)负责命题回读和语言绑定。按[四题矩阵](query/verification-coverage.md)区分支持范围，工具和宿主资格由[运行交付](#runtime-delivery)提供。

| 子专题 | 输入、输出与拒绝条件 | 核对依据 |
| --- | --- | --- |
| [语言工程与管线对齐](records/language-engineering/04-verification-alignment.md) | 44 项义务逐项回查。具体观察、结构材料、合成请求分别计数，整份计划在首个错误处停止 | [四题归属](records/language-engineering/04-verification-alignment.md#benchmarks) · [正式出口缺件](records/language-engineering/04-verification-alignment.md#pipeline) |
| [第二阶段语言工程](language-engineering-phase-two.md) | 四项完成。[独立接手与总结](records/language-engineering/phase-two-04-independent-handoff.md) | [第一阶段总结](records/language-engineering/phase-one-retrospective.md) · [渲染计量](records/language-engineering/phase-two-01-select-rendering.md) · [源码诊断](records/language-engineering/phase-two-02-source-diagnosis.md) · [保键查找](records/language-engineering/phase-two-03-lookup-slots.md) |
| [第三阶段语言工程](language-engineering-phase-three.md) | 四项完成，限仓内离线组件和合成重放 | [决策](adr/0039-same-slot-lookup.md) · [P3 对照](records/language-engineering/phase-three-02-same-slot.md) · [同次规划与复跑](records/language-engineering/phase-three-03-slot-plan.md#run) · [P4-B 与阶段总结](records/language-engineering/phase-three-04-slot-replay.md#retrospective) |
| [第四阶段语言工程](language-engineering-phase-four.md) | 四项完成。复盘单逐段核对与放行，隔离改名另验同值错绑 | [审查](agent-review-typed-handoff-review.md) · [决策](adr/0040-typed-application-handoff.md) · [迁移验收](records/language-engineering/phase-four-03-application.md) · [独立维护与总结](records/language-engineering/phase-four-04-independent-maintenance.md) |
| [第五阶段语言工程](language-engineering-phase-five.md) | 分组资源审查与差分完成。保留原求值和计费，下一项验证接手者的开发流程 | [资源审查](records/language-engineering/phase-five-01-replay-resources.md) · [差分](records/language-engineering/phase-five-02-aggregate-comparison.md) · [开发体验](language-engineering-phase-five.md#experience) · [连续维护](language-engineering-phase-five.md#maintenance) |
| [P0 与首题依赖](axiom-pipeline-first-slice-dependency-review.md) | invocation 固定模式、保证、工具与限额。缺身份即止，P1/P2 内部入口不补签 P0 | [两级出口](development-plan.md#里程碑与完成标准) |
| [P3 查询](query/README.md) | 义务 → 显式 profile 的查询。map / filter 与 join 分开，超限或不支持时拒绝 | [原容量分解](records/2026-12-21-p3-capacity.md) · [双端点索引审阅](query/high-capacity-index-review.md) · [B02 双向行覆盖](records/2026-12-22-b02-coverage.md) · [B02 键与容量](records/2026-12-22-b02-cardinality.md) · [B02 总性](records/2026-12-22-b02-totality.md) · [B02 连接保证](records/2026-12-21-b02-index.md) · [B04 单世界总性](records/2026-12-22-b04-totality.md) · [B04 单世界保证](records/2026-12-21-b04-index.md) · [J5 分组复核](query/verification-coverage.md#j5) |
| [P3-E 空效果](query/core-empty-effects-v0.1.md)与 [P3-F 字段来源](query/core-field-origin-v0.1.md) | IR 与目标 → 结构推导。分析缺口不能作反例或独立证明 | [结构目标分流](query/p3-structural-obligations-and-p4-review.md) |
| [P4-A](query/p4-request-response-model-v0.2.md)与 [P4-B](query/README.md#p4-请求与具体目标重放) | 请求与响应 → 候选世界，或直接给定世界 → WF、前提与精确目标重放。拒绝错配或用其他目标替代 | [版本与重放指南](../crates/axiom-ir/guides/verification.md) · [现有拒绝路径](query/high-capacity-model-review.md) · [UF 配对与来源审阅](query/uf-pairing-review.md) · [分题记录](records/README.md#validation) |
| [本地验证计划](../crates/axiom-ir/guides/verification.md#本地验证计划) | 同一候选的计划与预览 → 离线清单。核整批原件后只选一个目标，缺项或错绑即止 | [组件交接](records/2026-12-20-offline-verification-batch.md) · [文件批次](records/2026-12-23-order-batch.md) · [宿主入口](query/solver-execution-implementation-plan.md#验证计划与单目标启动声明) |
| [反例与诊断](semantics/keyed-finite-table-semantics-v0.2.md#反例要求) | 具体失败 → 行、键、原因和缩减见证。不得换目标或把缩减写成全局最小 | [首域诊断反馈](research/table-diagnostic-feedback.md) · [保证输出查找与合取边界](research/table-diagnostic-feedback.md#output-lookup) · [四题文件重放](query/verification-coverage.md#files) · [逐行诊断](../crates/axiom-ir/guides/order-diagnosis.md) · [双输出验收](query/ax-b01-diagnostic-acceptance.md#dual-output-reduction) |
| [预览与解释](query/ax-b01-diagnostic-acceptance.md#claim-review) | 结构材料、观察与缺项 → 按命题核对修正，不能把未触发误报为全称成立 | [订单对照](../crates/axiom-ir/guides/order-results.md) · [双世界预览](../crates/axiom-ir/guides/verification.md#双世界非干扰与预览) |
| [实际后端结果](query/solver-execution-implementation-plan.md#e6-scope) | 接收 E 轨道的认证观察。首题按 `correct` 逐项绑定九个真实结果，校准与错误候选尝试均不补项 | [M1 阻断](records/2026-11-07-ax-b01-evidence-m1-preflight.md#阻断与恢复顺序) |
| [P5 夹具与回执](../contracts/pipeline-artifacts/v0.2/README.md) | 夹具 → 同案宿主封套与回执。invalid、前提拒绝与实现错误分列 | [七案受限接受](records/2026-11-07-ax-b01-p5-darwin-release-review.md#本机生产接受) |
| [P6–P9 与恢复](adr/0007-first-verification-first-compilation-pipeline.md) | P4/P5 满足门控后才发射，P7 按输入隔离，P8 对照独立黄金，P9 装配真实制品、失败及恢复历史。unknown 不放行 | [执行一致性](development-plan.md#target-comparison) · [独立交接](#independent-checker) |

<a id="independent-checker"></a>

## Evidence 与独立 Checker

负责格式、策略、证据范围与跨仓交接。主仓生产自检不能替代独立实现。

| 子专题 | 输入、输出与拒绝条件 | 核对依据 |
| --- | --- | --- |
| [v0.1 读取](evidence/axiom-evidence-v0.md) | 按旧身份与策略验证原件，不混配新 IR、P2、查询或结果 | [验证说明](evidence/axiom-evidence-v0-validation.md) · [ADR 0009](adr/0009-axiom-evidence-v0-drift-and-migration.md) |
| [v0.2 候选与迁移](evidence/README.md) | M1 核四项结构与九项实际结果，M2 分核 group 覆盖和守恒，M3 保留历史状态与角色。公共入口另验版本拒绝 | [迁移矩阵](evidence/evidence-v0.2-minimal-support-review.md#adr-0009-迁移演练) |
| [独立交换](evidence/evidence-v0.2-independent-check-review.md) | 同摘要离线包 → 逐目标独立结论。能形成回执时保留缺件和预算不足，已知矛盾优先拒绝。Evidence 在场但不可测时调用失败 | [合成范围](records/2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核) · [发送中止契约](evidence/ax-b01-stdin-v0.2.md) · [回执资格](evidence/ax-b01-delivery-plan.md#receipt) · [跨仓职责](development-plan.md#独立-checker-语义验收与跨仓交接) |
| [AX-B01 真实原件交付](evidence/ax-b01-delivery-plan.md) | 工具与宿主材料、执行历史 → 有界只读交付。分别核算求解、交付与独立复核预算 | [容量边界](records/2026-12-23-ax-b01-delivery.md#boundaries) · [中止与复核验收](evidence/ax-b01-delivery-plan.md#acceptance) |
| [结果消费](runtime/checker-runtime-result-consumer-slice-review.md) | 分开展示程序结论、接受状态、逐项覆盖及外层运行保证。`accepted-with-trust` 不增加证明数 | [覆盖分母](development-plan.md#真实管线与证明覆盖) |

<a id="runtime-delivery"></a>

## 运行资格与产品交付

[运行索引](runtime/README.md)按对象组织设计与历史回执。每条执行路径分别核定工具、制品、宿主、资源和授权。

| 子专题 | 输入、输出与拒绝条件 | 核对依据 |
| --- | --- | --- |
| [E0–E6 执行层](query/solver-execution-implementation-plan.md) | [E0 制品与用途](query/solver-tool-acceptance-plan.md)，E1–E3 计划、控制与监督，E4 宿主，E5 至多八份校准，E6 单次 wrong-add。诊断与真实 Evidence 分别审定 | [单台 Mac 路线复审](query/solver-execution-implementation-plan.md#single-mac-review) · [ADR 0028](adr/0028-bounded-solver-calibration-entry.md) |
| [F1 / F2 原生监督](query/solver-bootstrap-ffi-implementation-plan.md) | 规则、FD 与 syscall → 协议与监督。分开核对观察量、尾帧写入和已收正文。真实终止与回收另验 | [FFI 审阅](query/solver-bootstrap-ffi-review.md) · [输出跨限](query/solver-bootstrap-native-supervisor.md#output-limit) · [离线接收](query/solver-bootstrap-wire-v0.1.md#receive) |
| [C0–C5 工具来源](query/solver-cvc5-no-poly-offline.md) | 无 Poly 固定输入 → 受控构建和稳定链接对账。C1 不授予 E0，按 ADR 0031 撤下完整逐次读取声明 | [C1 限定输入](records/2026-11-22-cvc5-no-poly-c1-acceptance.md) · [A1–A10](query/solver-local-cvc5-build-provenance-review.md#必需验收矩阵) |
| [G0 控制面](query/solver-local-cvc5-control-plane-plan.md#g0-scope) | Linux 构建宿主准入。块与 inode 硬限、冻结、独立终止和只读回查分别取证 | [功能与计时](query/solver-local-cvc5-control-plane-plan.md#g0-budget) · [历史暂停决定](records/2026-12-13-ax-b01-g0-block-segmented-v2.md#实际准入评审与暂停决定) |
| [L1–L5 管理通道](query/solver-linux-channel-build-and-delivery-plan.md) | 采集和传输 → 固定来源的目标制品 → 真实负载。修订版须重做 L3 / L4 和 Mac 绑定回归 | [L5 裁决](records/2026-12-08-linux-channel-l5-path-review.md) |
| [P7 运行资格](records/2026-12-08-ax-b01-p7-preflight.md) | Node 来源与外层硬限分验。V8 参数不替代进程硬限制 | [恢复条件](status/current.md#实际验证恢复条件) |
| [Checker 产品化](checker-runtime-productization-dependency-review.md) | 来源、逐次隔离、真实负载和维护预算分别验收。native 旁路与特权 broker 不列入执行计划 | [ADR 0013](adr/0013-darwin-checker-hard-isolation.md) |
| [安装与持久化](checker-runtime-linux-install-slice-review.md) | 登记 → 安装、启动、结果持久化与授权激活。不得从登记推定可用 | [制品](../contracts/checker-runtime-payloads/v0.1/README.md) · [Evidence 存储](checker-runtime-evidence-store-slice-review.md) |

<a id="evaluation"></a>

## 实验评估与用户反馈

| 子专题 | 输入、输出与拒绝条件 | 核对依据 |
| --- | --- | --- |
| [四题语料](benchmarks/keyed-finite-table-corpus-v0.md)与[预注册](experiments/agent-representation-preregistration-v0.md) | 固定注册、装置与执行锁 → 分层 H1/H4。装配检查不计为 trial，失败不剔除 | [执行锁缺项](records/2026-12-20-agent-experiment-execution-lock-preflight.md) |
| [维护者反馈](development-plan.md#agent-装置与人类反馈) | 合成报告 → 定位、修正理解与剩余信任。区分引导试读和自主定位，不改 `strict_success` | [有提示的库存值试读](records/2026-12-19-stock-review.md#维护者体验) · [无提示首读步骤](../crates/axiom-ir/guides/stock-review.md#first-read) · [单行材料复核](records/2026-12-28-stock-first-read.md) |
| [离线 Agent 查阅复盘单](agent-review-demo-plan.md) | 核对来源 → 汇总 → 筛选 → 默认或完整视图。保留全部事件与已知复核 | [运行指南](../crates/axiom-ir/examples/rax/review/README.md) · [新旧路径对照](records/language-engineering/phase-four-03-application.md#run) · [来源](records/2027-01-01-agent-review-source.md) · [表程序](records/2027-01-01-agent-review-tables.md) · [完整页](records/2027-01-01-agent-review-page.md) · [独立接手](records/2027-01-01-agent-review-handoff.md) · [真实来源审查](agent-review-real-source-feasibility.md) |
| [Rattle 与 AnTT](research/agent-oriented-language-design-evidence.md#rattle) | 契约与证明 → 核对实际命题和剩余信任，外部示例不计入本仓验收 | [Rattle 追踪](research/rattle-tracking.md) |
| [Blood](research/agent-oriented-language-design-evidence.md#blood) | 反例缩减与增量反馈 → 核对失败身份、未触达分支与复用条件，测试结果不替代独立复核 | [Blood 追踪](research/blood-tracking.md) · [区分用例](research/research-plan.md#blood-plan) |

## 任务来源与维护

按[规划层级](governance/agent-collaboration.md#planning-hierarchy)指定一个主责专题，跨线只引用交接契约。规范定义标准，实施清单限定任务，[记录](records/README.md)保存实际结果。涉及依赖与验收变化时[同批同步架构图](governance/agent-collaboration.md#architecture-map)。

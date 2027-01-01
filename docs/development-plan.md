---
maintenance: living
status: partial
statusNote: 已确认统一语义模型和长期表达方向，有限上下文下的维护收益与真实验证交付待验
---

# RadishAxiom 开发目标与验收计划

更新日期：2027-01-01

本计划供项目所有者、实现者与复核者判断交付是否完成。产品工作流见[产品定义](product-definition.md)，归属见[能力专题地图](topics.md)，排期与暂停条件只查[当前状态](status/current.md)。本页不授予执行权限，不改变语义、信任、公共格式或[既有决策](adr/README.md)。

<a id="language-roadmap"></a>

## 长期规划 · 在有限上下文中可靠地修改程序

[初心原文](records/2026-12-28-founding-intent.md)记录了问题从何而来。[语言设计纲要](architecture/language-design.md)从一次修改推导出人机转译、约束和依赖的职责。**以统一语义模型为核心，长期重点探索机器原生表达。** 下面按需要回答的问题安排研究。它们可以和已有的首域工程相互提供证据，具体顺位见[当前状态](status/current.md)。

| 长期问题 | 优先取得的依据 | 何时调整方向 |
| --- | --- | --- |
| 换一个 Agent，怎样保留原要求？ | 从[转运签](records/2026-12-26-transfer-repair.md)的一处修改开始，纸面列出原要求、已编码保证、实际绑定、可见上下文和调用方依赖。用同值错绑和变化后的输入检查缺项 | 仅凭已有声明无法决定时，先写清缺少的承诺和由谁确认 |
| 哪种表示适合 Agent 和维护者？ | 固定任务、保证、反馈和预算，对照直接源码与[机器输入](research/agent-program-representation.md#edit-review)。检查转译后的绑定、错误定位、附带编辑与人类可读性 | 若收益来自额外提示，或抵不过编码、转译和审阅成本，保留更简单的入口 |
| 怎样让局部修改不破坏远端调用方？ | 在同一程序上连续做插入、重命名、实现修改和契约变更。每轮让接手者看有限材料，工具对照完整重建，找出被遗漏的依赖与失效结论 | 发现漏检就扩大复核范围。没有充分依据时保留完整检查，不沿用旧证明 |
| 怎样确认长期维护确实受益？ | 在新版本实验中控制模型、任务、可用上下文和反馈，记录首次正确率、修复轮数、总 token、连带改动、回归错误和审阅成本 | 分开报告表示、诊断和工具带来的收益。跨语言、模型和领域推广需要各自的证据 |

### 先用两组既有事实校准设计

- [12 次结构编辑](records/2026-12-26-reference-edits.md#results)中，位置引用需要额外改写 16 处，局部符号与直接源码都为 0。专用机器编码的 17 份符号版原件都比直接源码长。把改写负担和传输成本一起比较，不能从字节数推算模型 token 或正确率。
- [同值实参修复](records/2026-12-26-transfer-repair.md#review)中，三份候选都满足原样例。要独立考察接手者能否找到所需声明、看出绑定变化、选出区分输入，并发现原保证没有覆盖的要求。对单个样例的成功不能外推至多轮维护。

这些研究问题不改写[72 组预注册实验](experiments/agent-representation-preregistration-v0.md)。新增多轮任务、指标或模型对照须另行设计。机器表示、模块系统和增量检查的具体方案仍待审阅。

**第一个仓内应用。** [第一轮总结](records/language-design/01-39-review.md)与[第四十章](records/language-design/40-demo.md)把接手问题落到离线 Agent 查阅复盘单。[最小开发计划](agent-review-demo-plan.md)已完成两份公开合成资料的复盘和[一次无前文的独立接手](records/2027-01-01-agent-review-handoff.md)。这次只改了 Python 展示策略，保留完整候选与逐事件复核。

**第一阶段语言工程。** [四项任务](language-engineering-phase-one.md)完成。[阶段总结](records/language-engineering/phase-one-retrospective.md)从一次错绑修复回看类型化交接、最小核心、原保证与[正式管线缺件](records/language-engineering/04-verification-alignment.md#pipeline)。同一条保证在具体输入上能复验，在原容量下仍可能无法生成查询。

**第二阶段语言工程。** [开发计划](language-engineering-phase-two.md)从 `select.rax` 第 19 行保证的渲染超限出发。已对照两项范围义务[查明渲染开销及首次拒绝](records/language-engineering/phase-two-01-select-rendering.md)。[源码诊断](records/language-engineering/phase-two-02-source-diagnosis.md)已核对四类失败、原件错配与定位边界。[保键查找试算](records/language-engineering/phase-two-03-lookup-slots.md)支持另行评审。[无前文接手与阶段总结](records/language-engineering/phase-two-04-independent-handoff.md)记录了四案复验及两次自行修正。四项完成。沿用原容量、限额与版本。应用的[真实来源审查](agent-review-real-source-feasibility.md)、日常收益和两个正式出口分别验收。

**第三阶段语言工程。** [同槽查找方案](adr/0039-same-slot-lookup.md)获确认后，[P3 编码与独立对照](records/language-engineering/phase-three-02-same-slot.md)在容量 100 与原预算下逐项生成 `select.rax` 的 11 份查询。[P4-A 0.3 完整计划](records/language-engineering/phase-three-03-slot-plan.md)已在同一次规划中覆盖 5 项结构义务和 11 项动态义务。v0.5 仍在第 10 项拒绝。[P4-B 合成重放](records/language-engineering/phase-three-04-slot-replay.md)核对了 288 次直接世界和 240 次模型候选观察。四项完成，限离线组件。按[阶段总结](records/language-engineering/phase-three-04-slot-replay.md#retrospective)保留现行准入，扩展应用形状或真实求解另审。

**第四阶段语言工程。** [类型化程序组合与应用级交付](language-engineering-phase-four.md)已完成[设计审查](agent-review-typed-handoff-review.md#decision)与[普通构建验收](records/language-engineering/phase-four-02-ordinary-build.md)。按 [ADR 0040](adr/0040-typed-application-handoff.md)保留汇总和实际绑定的两次核对。[Python 复盘单](records/language-engineering/phase-four-03-application.md)已切换并逐段复查进程保护。[独立维护与阶段总结](records/language-engineering/phase-four-04-independent-maintenance.md#retrospective)记录无前文改名和六窗对照。四项完成，改名仅限隔离副本。

**工程验收仍沿用同一份义务串起定位、重放与缩减。** [横向开发路线](#horizontal)贯通架构、语言和工具链。生产验收先完成[首题两个出口](#里程碑与完成标准)，再以同一生产路径覆盖四题。语言收益、真实验证交付与运行资格分别验收。

<a id="language-next"></a>

### 第四阶段以后的建议路线

以下为建议顺序，尚未立项。按[方向复审五问](architecture/language-design.md#course-check)复核后维持下列顺序。改名已有同值错绑的拒绝依据，同组百条的分布变化仍可能阻断应用。每次保留受阻程序、已有做法、能区分结果的输入和停止条件。实际顺位以[当前状态](status/current.md#下一步)为准。

| 建议方向 | 先查什么 | 如何决定是否继续 |
|---|---|---|
| 第五阶段 · 分组程序重放资源治理 | 从 [tally 同组百条](records/language-engineering/02-minimal-core.md#budget)开始，固定容量与原限额，对比分布变化下的重复计数、求和、十进制运算和观察构造。分开计量目标求值与取表 | 对照完整重算，检查动态可达性、严格求值、故障首因、观察身份与成本。若改动会改变计费或既有拒绝，先审查版本和兼容边界。未证实收益前保留原路径 |
| 第六阶段 · 分组查询与守恒义务 | 按 [tally、usage 的完整 P2](records/language-engineering/04-verification-alignment.md#targets)分别核对普通目标缺少分组编码、守恒目标缺少对应查询两类缺口。用漏组、错值和空输入区分守恒与业务保证 | 先审语义范围、资源和版本，再对照手算、原 IR 与实际断言。仅在预算和独立对照均通过的范围考虑请求配对。具体重放成功不补记查询覆盖 |
| 后续工程 · 多轮软件演化 | 沿用[独立维护](records/language-engineering/phase-four-04-independent-maintenance.md#process)的上下游，连续做插入、改名、实现修改和契约变更。记录每轮局部阅读、连带编辑、依赖和失效结论 | 用完整重建查漏。没有可靠失效依据就继续完整复查。只有实测重复工作足以影响维护时，再评估持久索引与增量验证 |
| 长期研究 · 机器原生表达与人机双向转译 | 对同一维护任务固定要求、反馈与上下文预算，比较直接源码、机器表达及工程师读回的类型、绑定和契约 | 同时计入转译、修复、回归与人工审阅成本。受控 Agent 实验另做设计和授权，不修改[既有预注册](experiments/agent-representation-preregistration-v0.md) |

[真实来源可行性](agent-review-real-source-feasibility.md#scope)可单独停止，先经授权核对一个既有窗口，再决定是否试用。[正式验证与交付](#里程碑与完成标准)仍先验 AX-B01 的真实结果和同摘要独立复核，再验 P0–P9。上述建议不解除工具、宿主、来源或执行限制。

<a id="horizontal"></a>

## 横向开发路线

[架构与缺口审阅](records/2026-12-22-architecture-review.md)发现，维护者换文件检查候选时依赖测试助手。横向交付以维护者能从自己的合成文件回答[三个问题](product-definition.md#维护者如何审阅一次修正)为标准。每批都要留下可运行的用例、可定位的失败和仍未验证的范围。阶段名称只用于安排工作，沿用 P0–P9 原义。

| 交付次序 | 用户可做的事 | 可验收结果与下一步 |
| --- | --- | --- |
| 一 · 仓内离线审阅 | 从文件查看候选的检查范围，用相同输入比较一次修正 | 四题十二候选可列出完整义务，订单能区分修复、未触发与契约变化。见[首批验收](#offline-review) |
| 二 · 语言与定位 | 用 `inspect --target` 回读规范 IR，人工核对三种写法 | [本机验收](records/2026-12-22-language-location.md)覆盖 144 项定位。见[四题误读与原型用例](research/obligation-location.md) |
| 三 · 开发工具链 | 在同一工具中按支持范围选取具体目标，重放、缩减、复核，查看尚缺什么 | [连接与汇总](records/2026-12-23-direct-replay.md)、[工单双世界](records/2026-12-23-pair-replay.md)已验文件重放。[订单批次](records/2026-12-23-order-batch.md)已验清单、汇总和错绑拒绝。[独立库存案例](records/2026-12-23-stock-files.md)已从干净副本复现，第三批本机范围完成 |
| 四 · 真实验证与交付 | 追溯真实结果、独立复核与受控执行 | 按[两个出口](#里程碑与完成标准)验收，再补齐四题生产路径。工具、运行时和实验仍各自验收 |

前两批共用输入和命题。第三批复用仓内示例，不依赖前端获批。真实执行条件有新证据就复审。每批交接核对是否解决实际使用问题、是否有新证据解除首题阻塞。仅在影响正确性、已遇到的资源边界或后续接入决策时追加局部优化。

<a id="offline-review"></a>

### 首批验收 · 一个仓内入口，两种操作

[`offline_review`](../crates/axiom-ir/examples/offline_review/main.rs) 已在本机用合成文件完成[首批验收](records/2026-12-22-offline-review.md)。[操作指南](../crates/axiom-ir/guides/offline-review.md)列出仓根命令、版本、生成器声明和资源预算。沿用 [ADR 0016](adr/0016-core-semantic-slice-entry.md#决策及适用范围) 的内部组件范围。此示例不注册公共 `raxc` 命令、第三种生产 mode、报告协议或额外依赖。

1. **查看一个候选。** 从规范 IR v0.2 原件经 [`check_canonical_document`](../crates/axiom-ir/src/document.rs) 和 [`generate_obligations`](../crates/axiom-ir/src/obligations.rs) 生成完整集合。列出 IR 与集合身份、义务类型、ID、对应节点或契约等适用位置。按各自的 P2 顺序与[冻结集合](../contracts/ir-derived-obligations/v0.2/sets/)对照。四题分别为 13/13/13、8/8/8、14/17/17、10/13/10 项。不得按文件名选择答案，改名不影响同一份字节的结果。清单不赋予五态。
2. **比较一次修正。** 从两份规范 IR 和一份直接输入世界分别调用 [`preview_verification`](../crates/axiom-ir/src/verification/preview.rs)，首批使用 `None` 不附请求计划。复用 [`explain_change`](../crates/axiom-ir/src/verification/explanation/change.rs) 展示原条件、实现差异、失败键、修正范围和缺失材料。两个候选独立重建 IR 与义务，输入原字节和生成器声明必须相同。先验收 B01 的 map/filter，其他场景保留准确的能力拒绝。

| 验收用例 | 应能观察到的事实 |
| --- | --- |
| [三行订单与仅保留 b](../crates/axiom-ir/guides/order-results.md#ax-b01-订单修正前后对照) | 错加修正时三行输入首处 `a` 从 20 分恢复为 0 分，单行 `b` 从 25 分恢复为 15 分。漏零修正时 `a` 从缺行恢复为 0 分，仅有 `b` 时原错未触发，归因未确定 |
| 只改契约、输入或生成器 | 收紧前提、削弱保证不能算实现修复。底层对照拒绝不同输入或生成器。展示两侧实际缺项，B01 每侧仍缺九个真实后端结果 |
| 非规范字节、非法结构、重复主键、前提拒绝、超预算或不支持 | 区分文件读取、IR 结构、义务生成、具体输入、前提与程序违反。保留已有阶段、目标和位置，失败不输出半份成功报告，不自动改写输入或降限重试 |
| 非公开字段与漏标 | 任一侧非公开时，修正对照只列结构差异。按[外部字段要求](../crates/axiom-ir/guides/stock-review.md#输入字段标签审查)审查漏标，报告生成成功不授予披露权限。检查正常输出及错误输出均无敏感原值 |

合成输入从[手算向量生成入口](../scripts/generate-p4b-hand-vectors.py)取得，附可复用的世界文件及生成说明。工具运行时只读显式输入，`expected` 只用于验收。文件读取、解析和报告构造均须有界。用手算结果和冻结向量对照示例进程的输出、错误和退出行为，保留组件回归，不复制测试解释器。

参数和文件读写留在示例，判断依据和诊断由内部组件生成。缺接口时记录具体阻塞，不绕过绑定。以后接入生产管线时复用组件与验收用例，按 ADR 0007 重新核验 P0、模式和制品交接，示例文本不作为 Evidence。

### 从可读命题到可复核工具

- **语言。** [翻译审阅](research/research-plan.md#surface-syntax)把义务 ID 反查到节点、契约与表达式路径，用同一基线区分改程序和改约束。[仓内 A 类原型](records/2026-12-25-rax-examples.md)已核对订单、连接、汇总九份规范 IR 和完整 P2，可通过[带注释的示例](../crates/axiom-ir/guides/rax.md)在给定输入上重放保证。来源映射与源码、IR 身份绑定，错配时拒用映射，仍可按 IR 定位。`.rax` 定稿与公开兼容另审。
- **工具链。** 按[四题矩阵](query/verification-coverage.md#四题矩阵)显式选择直接重放版本，用错连、多匹配、错误汇总和敏感字段影响去留或值来验收。在支持范围内缩减后用原义务重放，保留未缩减输入。B04 核对成对输入的公开等价性。只对已有支持的 B01 另行准备计划，复核[离线批次](records/2026-12-20-offline-verification-batch.md)与错绑拒绝，不为其他题补占位请求。
- **可用性。** 用[同一操作说明](../crates/axiom-ir/guides/offline-review.md#stock)从文件复跑[独立库存案例](semantics/stock-review-acceptance.md)，操作不依赖测试私有函数。自动检查区分修正实现、收窄前提和削弱保证，核对可重复输出和拒绝路径。真人首次定位另按[试读标准](#agent-装置与人类反馈)记录。不给正式实验单侧增加提示。

## 里程碑与完成标准

下表定义完成标准；当前推进位置由当前状态维护。一个中间切片完成不能升级为整个里程碑完成。

| 目标 | 必须取得的证据 | 不足以作为完成依据 |
| --- | --- | --- |
| 工程回归入口 | 已有 Rust 实现的格式、Clippy、测试进入真实 CI 聚合；Darwin 原生检查有明确执行平台，故障能使聚合失败 | 只运行 Python 契约检查、仅配置 job、非目标平台跳过原生代码 |
| 第一出口 · AX-B01 验证与 Evidence 接通 | `correct` 的 9 项实际后端结果与 4 项结构支持装配为完整 Evidence v0.2，精确错误目标归因、来源、信任及同一 Evidence 摘要经独立路径核对；公共读取仍满足 ADR 0009 的迁移/拒绝要求 | 只完成 S1–S3、后端合成投影、生产 strict 自检或手填指定状态；不等于 P6–P9 或完整编译器完成 |
| 第二出口 · 首个真实纵向闭环 | AX-B01 从 candidate 经实际 P0–P9 形成制品与独立结果；correct、两个 wrong、invalid、timeout 和篡改路径符合已有场景契约 | 手写 query / 输出 / Evidence、只重生成 fixture、生产实现自报成功 |
| 四题语义闭环 | 同一生产路径覆盖 AX-B01–AX-B04、八个错误候选及对应 readiness 失败矩阵；义务与结果由独立路径核对 | 为单题硬编码特殊路径、只通过公开输入 |
| 产品 checker runtime | 来源验收、精确 payload、身份迁移、真实安装、相同 launcher 边界下的三条 qualification、结果持久化和授权激活连续闭合 | immutable Release、inactive 登记、合成 guest、单一 store / consumer 测试 |
| Agent 价值验证 | 装置审计、完整 execution lock、预注册正式运行和保留失败的分析；分别回答 H1 与 H4 | 单次演示、公开样例、模型自述、临时修改阈值 |

首题的两个出口均保留 ADR 0002 的四题范围。ADR 0016 仅调整组件实施顺序，跨平台规范字节和完整管线其他入口仍须最终验收。完整动态矩阵沿用现有 readiness ID，不在本计划另造一套成功码。

### 首题收口与运行投入边界

2026-11-10 所有者确认按“结果契约/独立检查 → 真实 solver 路径裁决与校准 → 全义务 Evidence → P6–P9”收口。P7 Node 的来源、实际宿主与硬资源限制须与 solver 共同列入剩余阻塞清单，不能等 P4 完成后才发现另一条环境准备链；提前审阅不允许在 P4/P5 真结果不足时打开 target gate。

首题的[本地验证准备](../crates/axiom-ir/guides/verification.md#本地验证计划)可与运行条件验收分开推进。正确候选和两个错误候选共用同一入口，从规范 IR 推导全部义务，逐项准备结构材料或后端请求。用冻结向量核对目标和字节，用手算输入核对错误归因。[诊断宿主](query/solver-execution-implementation-plan.md#验证计划与单目标启动声明)先核同一候选的计划、预览和离线清单，再核整批义务 ID、请求正文与查询原字节，再按独立指定的身份和预算重建单目标请求。缺项、错绑、不支持或预算不足均停止交接。实际求解仍须通过原有执行门槛。

**按单人、单台 Mac 的维护能力评估运行路线。** [G0](query/solver-local-cvc5-control-plane-plan.md#g0-scope) 是原 Linux 构建方案的宿主资格检查。首题的交付标准按上表验收，离线工作不依赖专用虚拟机。按[单机选型原则](query/solver-execution-implementation-plan.md#single-mac-review)比较候选，分别列明工具来源、运行资格、一次性投入和长期维护成本。任何改选须先审清对既有决策、信任与兼容性的影响，不能移用旧宿主资格。

**第一出口先交付一个完整批次。** 按[真实原件交付计划](evidence/ax-b01-delivery-plan.md)分别核算单次求解、整批交付和独立复核。[E0](query/solver-tool-acceptance-plan.md) 先限定本地诊断。取得工具与宿主资格、完成校准和诊断后，同一制品可沿用来源材料，须为真实 Evidence 增量复审 C1 和 E0。另获授权后，串行处理 `correct` 九个目标，按需重放，默认不自动重试。原件按摘要去重，实际尝试逐次保留。并行调度、远程制品服务和通用分块协议均后置。

输出中止按[来源候选要求](evidence/ax-b01-delivery-plan.md#output-source)分开核对监督端观察、接收端留存和独立归因。[stderr](records/2026-12-24-ax-b01-stderr.md) 与 [stdout](records/2026-12-24-ax-b01-stdout.md) 已跨仓核对限内可见矛盾及缺件。[同请求重试](records/2026-12-24-ax-b01-stdout-ownership.md)已验证原字节可以共享，每次调用仍须单独绑定捕获与观察记录，逐用途检查限额。完整前缀、实际观察量和失败时间区间按同次尝试封存，独立复核后才能支持相应中止原因。

[整批预检](evidence/ax-b01-delivery-plan.md#preflight)及[回执资格](records/2026-12-24-ax-b01-receipt.md)已在合成包上核对。清单件数、单文档硬限与累计工作分别验收。两仓的件数准入差异留给真实入口的版本审阅。完整 4 MiB 前缀仍超交换限额。[E0 三份原件](query/solver-tool-acceptance-plan.md#readback)已核对声明和读回位置。[启动身份回归](records/2026-12-25-ax-b01-launch.md)区分可见错绑与单纯缺件。已确认[保留无 Poly 的 Linux 自建路线](query/solver-execution-implementation-plan.md#first-exit-review)，G0 继续后置。制品和运行宿主分别验收，取得实物后再校准容量和读取上限。

运行准备只服务具名 AX-B01 查询和实际执行范围。每批列明输入、负责角色、投入上限和复核点，再决定接受、改选或等待。沿用既有 8,000 行自有新增生产 TCB 预警、最多 10 人日合成装置及每周 4 小时维护预算，先核实实际投入与剩余估算。缺失工时记录不代表超支或尚有余额。没有新依据不重复下载或取证，也不自动递归重建工具链。

首题闭合前不增加新领域、IR 能力或额外平台；通用安装/更新、guest/runner 产品化、SDK/IDE 和正式 Agent 实验按各自恢复条件后置。必须支撑本次真实执行的隔离、身份与来源条件仍需满足；不能把“产品包装后置”解释为免除受控 launcher、工具接受或 OS 硬限制。实际校准不可行时保留失败，重新裁决资源/表示/候选范围，不自行加限或缩小声明容量。

首条独立正向证明另列研究成果，不是允许 attestation 的基本流程前置。独立复核仍是上述两个出口的要求；`accepted-with-trust` 不得升级为独立 proof，`certificate-required` 必须拒绝缺少可检查支持的声明。四题、group 迁移、旧版本及失败矩阵仍按原标准完成，不能用本中间交付豁免。

校准与完整求解之间需要独立决策。[E5 / E6](query/solver-execution-implementation-plan.md#e6-scope)只覆盖最多八份小查询和一次原容量错误候选诊断。首个出口要求 `correct` 的九项实际结果和四项结构支持。公共读取再核 [M2 分组、M3 历史与角色及版本拒绝](evidence/evidence-v0.2-minimal-support-review.md#adr-0009-迁移演练)。

## 两类目标与依赖

核心能力要求候选转换经过真实义务生成、验证、反例分析、受控执行与独立复核后，向 Agent 和维护者提供可采取行动的结果。产品运行要求通过受验收的安装、隔离、身份、更新和故障处理路径向用户交付这些能力。两类目标分别报告，不能用安装成功代替语义正确，也不能用研究运行代替产品 qualification。

每个切片在实施前写明要解除的具体不确定性、输入与输出、依赖的已有证据、完成标准、剩余信任和停止条件。只因工作先后发生而形成的依赖应重新审阅；规范、工具供应链、隔离和授权要求则必须保留。可独立准备的设计、合成测试和装置审计不必等待其他线全部结束，但这不授权并行写入、分仓修改或真实工具执行。

ADR 0007 的完整管线入口与 ADR 0011–0014 的 launcher / isolation 边界仍然有效；核心组件仅适用下述 ADR 0016 例外。若现行要求阻断核心能力验收，应提出精确的替代决策和影响分析，不增加 native、warm VM、未登记工具或降级信任的旁路。

核心组件按自身依赖组织交付，产品运行工作按目标制品组织验收。来源取证须说明它要解除哪个具体构建 / 执行阻断、投入上限以及成功或失败后的决定，不能自动把新发现的每个传递依赖都升级为全项目下一步。实际顺位仍只由当前状态维护。

### 核心组件的分阶段入口

[四题矩阵与组件验收标准](query/verification-coverage.md)按 P1–P5 列明版本、支持范围与拒绝项。沿[首题依赖](axiom-pipeline-first-slice-dependency-review.md)接到 P6–P9。每次交付同时给出独立期望、适用版本、实际材料、未覆盖范围和仍被阻断的下游。

### AX-B01 本地诊断与验证预览

[诊断验收指南](query/ax-b01-diagnostic-acceptance.md)按订单输入核对诊断、预算内缩减、离线预览和修正。先复现原失败，再按契约 ID、目标和原输入比较两侧，保留改错位置及未恢复项。

<a id="claim-review"></a>

#### 验证结果解释的验收用例

[逐案判断标准](query/ax-b01-diagnostic-acceptance.md#claim-review)覆盖遗漏、错误金额、越界、前提拒绝与换输入。报告应能说明检查了什么、为何失败、缺什么证据。

<a id="dual-output-reduction"></a>

#### 双输出反例缩减验收用例

[双输出缩减标准](query/ax-b01-diagnostic-acceptance.md#dual-output-reduction)按所选保证分别保留算错与缺行，禁止换目标或用占位值补缺行。

## 真实管线与证明覆盖

实际管线必须从绑定输入生成义务和 query，不以读取 expected outcome 决定生产结果。错误候选产生的 model 必须重建并重放为规范反例；`unknown` 与资源失败不能放开 target gate；具体输入拒绝与程序错误分别报告。独立检查使用离线制品，不能复用生产 parser、normalizer、义务生成器或解释器。

证明能力以三类计数分别呈现，并绑定分母、义务 ID、工具、支持材料和版本：

- 已独立重放的具体输入、反例或输出检查；
- 仍依赖 `backend-attestation` 的证明声明与剩余 trust；
- 已由独立规则或 certificate 检查路径验证的证明义务。

[AX-B01 的三类覆盖对照](../crates/axiom-ir/guides/order-results.md#ax-b01-验证结果解释)按直接输入、合成 Evidence 和同摘要回执分别列出分子与分母。[回执解释](../scripts/check-evidence-exchange-result.py)只统计接受回执所报告的覆盖。具体重放要求同一条检查同时引用目标、输入和观察。分母为零表示不适用，缺件和拒绝不能折算成接受。

生产 `proved`、checker 接受、结构一致和独立证明不合并统计。空 kernel / certificate 能力不能因安装或 CLI 完成而解除；新增能力先明确 theorem / query 绑定、规则全集、side condition、hole / trust step 拒绝与正负例，再按正式契约进入支持集合。

自有 SHA-256、ASCII canonical JSON 和严格 USTAR 保持各自用途边界。后续测试优先增加有独立期望的差分、输入变异、深度 / 大小 / 截断边界与拒绝路径；不能用同一 helper 同时产生实际值和唯一期望值。当前 runtime ASCII parser 不直接升级为完整 Unicode Axiom IR parser。

<a id="target-comparison"></a>

### 同一规范下的执行一致性

不同候选分别对照同一业务契约，保留各自的 IR、义务和结果。按 [ADR 0006](adr/0006-first-target-runtime-and-execution-path.md) 与 [ADR 0007](adr/0007-first-verification-first-compilation-pipeline.md)，只有满足 P6 门控的候选才能进入目标路径。首题的两个错误候选均不得生成或执行目标。对获准执行的同一 IR 和具体输入，分别核对 Node.js 执行与参考语义的一致性、严格解码的输出与独立黄金结果的一致性。

验收覆盖零净额保留、输入行重排、键集合及数值差异。用独立手算期望或受控的比较器测试材料检查错行、错值与运行失败的区别。保留可重放的差异及实际工具身份，沿用原有 `implementation_inconsistent` 和 `inconclusive` 归因。研究参考解释器或优化实现时，有限比较不提供全输入等价证明，也不在宿主不可用时替代目标执行。

### 独立 Checker 语义验收与跨仓交接

首个交接点是 AX-B01 的真实 Evidence 包。Checker 先核对包外绑定和同一份 Evidence 摘要，独立重建 13 项核心义务，逐项核对 9 项实际后端结果与 4 项结构支持。等待期间保留合成基线。若 v0.1 仍用于实际判断，优先补验旧版反例目标归因。若仅作历史重放，保留已知限制，不能用 v0.2 的结论替代。

后续按分仓[开发计划](https://github.com/laugh0608/RadishAxiomChecker/blob/dev/docs/development-plan.md)核对同域新题与接口改名、首条完整正向证明链和结果解释。以分仓[状态页](https://github.com/laugh0608/RadishAxiomChecker/blob/dev/docs/status/current.md)维护具体进度。开发链接只供导航，规范或 fixture 导入仍绑定精确提交与摘要，不能形成可变运行依赖。

本仓负责跨仓涉及的正式语义与公共契约决策。反例需确认所声明义务确实违反，验收应包含“其他义务失败、声明目标成立”的区分例，并重算完整 bundle 身份以抵达目标检查。静态发现局部特征与其他 guarantee 失败被组合，只构成待复现疑点；不能据此宣布历史结果失效，也不能把锁定场景通过外推为一般归因成立。若覆盖、分组或来源义务缺少唯一的目标谓词，先明确规范及迁移影响，再修实现。

首条正向证明须连接独立重建的义务、正确的逻辑编码与可检查证明，尤其拒绝“有效证明对应错误命题”。同域新材料保留为独立合成验收集，不改四题 fixture 和正式实验注册；需要泛化数据绑定、诊断字段或支持集合时先走版本化决策。

按[缓存与离线重放规则](adr/0007-first-verification-first-compilation-pipeline.md#缓存恢复与离线重放)设计对照。先在无旧缓存的环境中从同一只读包重建命题，核对目标、假设、支持材料和剩余信任，再与允许复用材料时的逐项判定比对。分别改变契约、工具身份、策略或限额，检查受影响阶段是否按新身份重新判定。旧回执保留历史归属，不能作为新目标的依据。

按 [ADR 0008](adr/0008-independent-checker-isolation-and-artifact-exchange.md) 保持 Evidence 原件不变，分别为两种策略构造请求。若某项证明仅有绑定完整的后端声明，其余检查均通过且剩余信任获准，`attestation-allowed` 应得到 `accepted-with-trust`，`certificate-required` 应得到 `incomplete`。两次均不得增加独立证明计数。

结果消费与 launcher 联调同时核对程序结论、证据接受四态、逐义务覆盖和外层运行保证。允许接受正确报告 `violated` 的 Evidence，不等于全部 proof claim 已验证；Checker 自身 `isolation-report` 不能替代 launcher 的 OS 隔离证据。当前 companion 无法承载的细节先从引用材料解释，正式扩展另行迁移。

这条语义线不改变下文产品隔离前置。Checker 文档也参与 `checker.source`；源码更新不重绑既有 binary、acceptance、Release 或 inactive 登记，新 payload 另行验收。

## 规范质量与资源可行性

在现有四题之外规划独立的规范审查材料，覆盖矛盾前置条件、过弱后置条件、漏标敏感字段、仅空表有效和遗漏业务约束。每份材料保留所有者给出的要求、原契约、变更后的契约或实现、区分输入及独立期望。分别记录形式判断和需要人工确认的意图。

[库存契约验收用例](semantics/stock-review-acceptance.md)逐项区分修实现、缩小输入域、削弱保证、标签缺失与遗漏业务约束。用相同见证核对规范差异，业务意图由维护者确认。

[班次规范一致性](records/2026-12-27-reference-consistency.md)已在固定契约下分开核对某个合法输入有无合规输出、候选实际是否满足。[逐次删行复核](records/2026-12-27-reference-conflict.md)已验两条冲突来源，发现保留首错和保留冲突需要不同的行。原输入和选择分别绑定，维持现有首错诊断。

[指定行对与全量枚举](records/2026-12-27-reference-pair.md)逐步一致，测试能在编码候选正文前拒绝超限。[三类冲突来源](records/2026-12-27-reference-requirements.md)按行键和规范子句区分两条要求。相同删行记录仍可能属于多对冲突。[首对选择](records/2026-12-27-reference-first.md)已在两份班次契约内核对顺序、试删和预算。[双方源码定位](records/2026-12-27-reference-locations.md)已验共用等式、重复、换边和缺行，保留执行首错。[同次预览试验](records/2026-12-27-reference-preview.md)已验公开限制、缺行算术和六项预算隔离。[本机预览](records/2026-12-27-reference-internal.md)已在受限范围内分别记录执行首错和规范冲突，位置与内部提示按剩余预算计量。[终端对照](records/2026-12-27-reference-terminal.md)已验默认输出、首错和完整提示预算。[仓内表转换](records/2026-12-27-rax-show-conflict.md)已开放 `--show-conflict`，默认关闭，不改变缩减规则。若需改变契约或扩展观察格式，另行审阅。

[修改前后对照](records/2026-12-27-reference-changes.md)中，九次提示消失都涉及前提或保证变化。单式仍可矛盾，退出 0 也可能只满足较弱保证。[同次预览复核](records/2026-12-27-original-guarantees.md)已在 Rust 测试内验证候选表复用、原保证全集、故障区分与预算隔离。[完整报告试验](records/2026-12-27-compare-report.md)已逐字节核对 35 份主报告，超限整段撤回，保留原错误。[仓内显式选项](records/2026-12-28-original-guarantees.md)默认关闭。已核对生成器变化与旧批次拒绝。验收时分别判断候选自身保证、原保证和原输入能否进入转换，保留原归因规则。

前置条件可满足性、非空性见证和约束覆盖先作为本机诊断能力。本计划不新增义务种类，不修改 `strict_success` 或改变已有五态。若决定纳入正式语义或评分，先做版本化决策、正负例与兼容性迁移。尤其不得原地改写已被摘要绑定的语义、IR、Evidence 或实验协议。

真实后端可用后，以预先定义的容量、节点数、连接 / 分组结构和非干扰双世界规模形成资源曲线，记录 query / proof bytes、墙钟、峰值内存、返回状态与反例重放成本。资源限制失败保留为失败或未知的原有类别，不通过减小声明容量取得成功。新的压力材料与正式 Agent 任务隔离，不能泄漏或改变锁定语料。

## Darwin 隔离决策的产品化审查

在 ADR 0013 / 0014 现行方案下，下一设计应同时回答以下问题，而非只扩充包装和身份字段：

| 问题 | 审查产物与判定依据 |
| --- | --- |
| 保护什么、攻击者能做什么 | 列出不可信 bundle / checker、同用户路径替换、宿主与内核等威胁角色；区分强制隔离和 TCB 自身义务 |
| `128 MiB` 究竟约束什么 | 对照现行 `process-outer`，按 ADR 0015 的已接受边界区分 guest 可寻址上界与整个 host footprint；完成公共迁移前不重解释旧 profile 为满足 |
| 新增 TCB 是否可维护 | 分列 runner、VMM、kernel、init、transport 的职责、源码范围、依赖、来源、更新、许可证材料和审阅负责人；按已确认的规模预警线、维护预算与唯一负责人验收可维护性 |
| 实际负载能否完成 | 设计真实 checker 加代表性 / 上限 bundle 的冷启动、内存、deadline、输出上限、异常 teardown 和重复运行矩阵；执行须通过前置门槛并单独授权 |
| 是否能分发并持续复核 | 明确最低 macOS / Apple Silicon、生产签名 / entitlement、host / guest 身份、container 基线和请求增量审计、失效与回滚行为 |

隔离更强与可信实现更小分别评价。真实负载矩阵应尽早暴露可行性问题，但仍需先完成必要来源验收、公共迁移和执行授权。若资源、维护规模或签名条件失败，保持 runtime unavailable 并按 ADR 0013 的重新评估条件处理；不自动扩大限制或启用替代执行路径。

架构实验按[协作规则](governance/agent-collaboration.md)保留可复现材料。历史 probe 只剩摘要和叙述时，应标为历史观察，不能据此声称第三方已能复现；后续生产实验另建可留存的输入和运行入口。

具体的来源 / 构建 / 维护方案、资源兼容性、身份迁移和真实容量矩阵见[产品化依赖审阅](checker-runtime-productization-dependency-review.md)；P0–P9 的阶段前置与首个纵向验收集合见[AX-B01 首切片依赖审阅](axiom-pipeline-first-slice-dependency-review.md)。两份审阅区分已确认的资源 / 维护决定与其余待验收设计，不替代 ADR，也不解除工具、公共迁移或执行门槛。

虚拟执行的 guest 128 MiB 硬限与宿主总内存保证缺口已由 [ADR 0015](adr/0015-virtualized-checker-resource-profile.md) 于 2026-09-10 正式接受。它仅窄替代 checker 虚拟路径的资源 / 选择边界；公共迁移、来源和实际执行仍分别验收与授权，既有 v0.1 记录不被重解释，cvc5 / Node 不受该决定豁免。维护投入与唯一负责人由[产品化依赖审阅](checker-runtime-productization-dependency-review.md#许可证与维护责任)维护。

## Agent 装置与人类反馈

正式模型调用继续遵循[实验预注册](experiments/agent-representation-preregistration-v0.md)。执行锁前重点审计三种表示的等价任务信息、适配器能力和错误判定；语义等价的正确 / 错误候选应得到相同评分事实，避免把 adapter 差异误归因于表示。非正式装置 smoke 不使用四个正式任务的模型回答。

[首域诊断审阅](records/2026-12-26-table-diagnostics.md)后已完成[三批反馈对照](research/table-diagnostic-feedback.md)。[首批测试与试读](records/2026-12-26-replay-feedback.md)能区分数值越界、连接故障和检查不适用。[唯一匹配对照](records/2026-12-26-join-projection.md)能在测试内区分直接投影的来源，普通成功观察未留通用配对。[分组对照](records/2026-12-26-group-sources.md)确认守恒只核对直接来源，首个失败事件未必改值。已修复键比较耗尽预算时的误报。

[灯光排练单](records/2026-12-26-lighting-review.md)两角色试读通过普通差异和补测区分了实现修正、前提收窄、保证削弱及混合改动。[失败等式试读](records/2026-12-26-lighting-equality.md)在测试内复用求值上下文，较拆行提前看见失败字段和两侧值，最终修复和审阅判断相同。[删行复核](records/2026-12-26-reduction-equality.md)后，排练单按当前行主键查直接 `map` 输出时，整数减法合取已接入本机诊断和自动缩减。分组计数与求和也按规范子句下标区分同字段、同值的失败。[源码定位](records/2026-12-26-source-equality.md)只回指来源唯一的失败等式，歧义时只标保证。[直接比较](records/2026-12-26-precondition-location.md)与[单次查找](records/2026-12-26-short-precondition.md)能定位导致输入被排除的条件。简写和显式 `match` 均按实际分支区分缺行、命中后比较失败与意外命中。前提拒绝不做保证违例缩减。

保证最外层查保键映射的输出时，可用[本行主键](records/2026-12-26-output-lookup.md)或[本行的其他直接文本字段](records/2026-12-26-output-reference.md)。后者区分被引用行不存在、被筛掉、意外命中和单条减法比较失败。非主键单式来源有歧义时只标保证，隐藏行详情。每次试删和末轮复核都核对首个失败行、查询字段、实际查找键、命中行或缺行原因及完整比较详情。

[非主键查找命中后的直接减法合取](records/2026-12-27-reference-repair.md)已从[隔离审阅](records/2026-12-26-closeout.md#multi)进入本机回归。按规范子句下标找回原式和原文左右值，用最初的源码复核缩减结果。不能唯一定位时只标保证，隐藏行详情和相关实现。多式未命中、混合比较与嵌套查找维持原范围。

[班次修正对照](records/2026-12-27-reference-repair.md#trips)用六份源码、五次比较和 100 项动态观察区分局部修正、同值错绑、收窄前提和削弱保证。只看缩减输入会放过一处错绑。[八个行子集](records/2026-12-27-reference-consistency.md#subsets)还显示，缩减可能删掉与首错不同字段的冲突。原契约允许无解输入，保留作规范审阅材料，不用它评定全域修复成功。

逐目标反馈先用独立合成案例检查。让审阅者从失败义务定位到原条件、键、期望与观察，区分修复实现、排除输入和削弱保证。Agent 只提出候选，修正后按原要求重建完整义务集并重放原见证，不能凭单项错误消失宣布修复成功。正式 H4 仍比较携带相同事实的 `F-TEXT` 与 `F-EVIDENCE` 两轮内修复率。人类可读说明、额外提示和契约差异诊断不得单独注入任一分支，扩展实验需另行注册。

首轮按原协议报告模型和任务分层、原始分母、失败层级、token / 时间与配对修复结果。四题重复只能支撑该范围内结论；新任务、跨模型系列或跨领域确认另行注册。H4 有效而 H1 不支持时，按原协议保留反馈研究、重新评估表示；不为维持语言优势叙事修改阈值。

人类反馈验收使用合成失败场景。维护者应能定位失败义务及行、键和字段，区分输入错误与实现错误，看清剩余信任和未覆盖范围，并沿引用打开完整制品。摘要投影不产生第二套状态或语义，也不把“已缩减”显示为“已证明最小”。该体验验收不计入原实验 `strict_success`。

先用[库存案例离线审阅](../crates/axiom-ir/guides/stock-review.md#库存案例离线审阅)检查材料关联。固定实现更换输入，再固定输入与保证更换实现。逐项核对 IR、P2、直接输入、结构材料和观察原件，错换同结果的不同目标、同目标的不同输入或不同候选均应被拒绝。

维护者试读的目的是检查报告能否帮助定位问题。根据[库存案例的试读反馈](records/2026-12-19-stock-review.md#维护者体验)，先说明项目用途、实现语言、为什么选这个例子以及希望读者反馈什么。报告应直接解释检查规则和结论范围。按行展示可公开的合成输入，明确区分原值和本机观察。需要核对时再沿引用找原件。

试读时一次只提供一个具体动作，遇到困难时记录停下的位置和已经给出的提示。背景不清时先补足说明，避免反复要求读者复述结论。

记录者对照[产品定义的三个问题](product-definition.md#维护者如何审阅一次修正)，分别记录维护者如何判断、首次定位到的原件、误读和无法由材料回答的问题。区分任务说明不清、无法打开材料和读到内容后仍无法判断。自动重建字节的结果只用于核对材料，维护者的理解另行记录。

[三行库存值试读](records/2026-12-19-stock-review.md#维护者体验)仅支持提示下识别重复键与值差异。[单行库存首读](records/2026-12-28-stock-first-read.md)已将原程序、匿名候选、主报告与原保证复核分开。一次 Agent 试读在主报告前识别三种变化，未主动查原件。真人首读停在 01。读者先反馈不清楚任务，补充背景后仍看不懂报告含义。未取得独立定位、修正判断或取证结果。将工程师代入商店经营者，无法据此评价开发者审阅 Agent 改动的能力。

保留[试读材料与记录步骤](../crates/axiom-ir/guides/stock-review.md#first-read)作回归参考。今后评估开发者审阅能力时，优先围绕真实修改决策，提供原要求、可编辑程序、实际差异和工具反馈，区分材料理解与正确性判断。[实验材料](experiments/README.md)中的 48 组装配检查不计入 72 个正式 trial。

## 研究与候选表达

<a id="rattle-plan"></a>

### Rattle 长期技术对标

按[研究计划](research/research-plan.md#rattle-plan)复核 Rattle 与 AnTT 的信任分层、契约表达和证明边界。用[首题结果解释](#claim-review)核对源码意图、实际命题和独立复核范围。

<a id="blood-plan"></a>

### Blood 长期技术对标

以[可重放的失败与开发反馈](research/research-plan.md#blood-plan)为重点。语言设计审阅用[相差一分的订单](research/surface-syntax.md#blood)区分输入前提、运算范围和结果保证。诊断研究用双输入订单检验缩减后是否仍是同一失败、其他目标是否失去检查机会。复用材料时先与全量重算逐项对照，再讨论提速。指南的帮助程度留给[维护者试读](#agent-装置与人类反馈)检验。

[Rattle](research/rattle-tracking.md) 与 [Blood](research/blood-tracking.md) 按[相同周期](research/research-plan.md#tracking)分别记录，每四周复核，重大变化提前检查，每季度汇总。两项研究均不增加首题依赖、不改变验收条件。引入工具、修改语义或调整正式实验均须另审。

<a id="surface-syntax"></a>

### `.rax` 表面语法与程序表达设计

[候选比较与退出条件](research/research-plan.md#surface-syntax)先核对同一语义与翻译，再比较生成、修复和审阅成本。A 类子集已覆盖三题的仓内翻译与离线重放。[查找与同名投影](research/concise-rax.md)已核对。[无参纯文本入口](semantics/pure-text-entry-design.md)能独立返回文本并核对保证，与表程序对照了 13 组要求。[纯函数原型](semantics/pure-functions.md)复用内部结构检查参数绑定、运行调用、对照修正并生成可回译的源码。

[机器入口基线](records/2026-12-26-machine-entry.md)已验原保证与资源边界。[编辑对照](records/2026-12-26-reference-edits.md#results)中，局部符号和直接源码均免去位置重写，二者仍可同值错绑。[转运签修复](records/2026-12-26-transfer-repair.md)用现有源码完成。[实参差异反馈](records/2026-12-26-argument-feedback.md)有助于看源码前定位漏改，该反例用普通差异可定位返回表达式，暂不扩展追踪。暂停新增机器语法与机器 CLI。首域映射、使用成本、公共兼容、核心 IO、敏感输入与正式实验另审。

## 待决策事项的归位

- 隔离宿主替代、memory 语义、host / guest 公共身份：按 ADR 0013 / 0014 与 runtime 契约迁移处理。
- 规范非空性、新义务或证明能力：进入语义 / Evidence 专题；Evidence v0.2 同时遵守 ADR 0009 的既有修正与迁移要求。
- 新 benchmark、表示、模型、反馈指标或样本量：进入新版本实验，不改原注册。
- 规范文档字节与编辑说明的身份拆分：仅在将来版本设计中评估，保留现行精确摘要与旧消费者行为。
- 安装、依赖、分仓实现、真实进程、发布与激活：按具体切片说明目标、影响和验证，再取得对应授权。

路线规划不提供上述动作的执行授权，也不改变首域、许可证、分仓隔离或发布治理。

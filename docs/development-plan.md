# RadishAxiom 开发目标与验收计划

更新日期：2026-12-13

状态：开发规划；涉及正式语义、信任、公共格式或架构替代的事项仍需专题决策。

用途：把产品价值、真实管线、独立复核和运行基础设施连接到可验收的目标，避免以组件数量代替产品进展。

读者：项目所有者、实现者、验证者与实验维护者。

不包含：当前实现状态、逐日流水、外部动作授权、新的语义或公共格式。当前顺位与停止线只见[当前状态](status/current.md)，长期决策以[ADR](adr/README.md)为准。

规划导航：[能力专题地图](topics.md)按语义 / IR、验证管线、Evidence / Checker、运行交付、实验评估组织子专题，并关联原实施清单和验收来源。P / E / F / C / G / L 是交付切片，不取代能力归属；2026-11-10 的收口调整只明确首题中间交付与完整闭环的顺序，不改变语义、公共格式或原完整验收范围。

## 两类目标与依赖

核心能力目标是：候选转换经过真实义务生成、验证、反例分析、受控执行与独立复核后，向 Agent 和维护者提供可采取行动的结果。产品运行目标是：这些能力能通过受验收的安装、隔离、身份、更新和故障处理路径提供给用户。两类目标分别报告，不能用安装成功代替语义正确，也不能用研究运行代替产品 qualification。

每个切片在实施前写明：要解除的具体不确定性、输入与输出、依赖的已有证据、完成标准、剩余信任和停止条件。只因工作先后发生而形成的依赖应重新审阅；规范、工具供应链、隔离和授权要求则必须保留。可独立准备的设计、合成测试和装置审计不必等待其他线全部结束，但这不授权并行写入、分仓修改或真实工具执行。

ADR 0007 的完整管线入口与 ADR 0011–0014 的 launcher / isolation 边界仍然有效；核心组件仅适用下述 ADR 0016 例外。若现行要求阻断核心能力验收，应提出精确的替代决策和影响分析，不增加 native、warm VM、未登记工具或降级信任的旁路。

核心组件按自身依赖组织交付，产品运行工作按目标制品组织验收。来源取证须说明它要解除哪个具体构建 / 执行阻断、投入上限以及成功或失败后的决定，不能自动把新发现的每个传递依赖都升级为全项目下一步。实际顺位仍只由当前状态维护。

### 核心组件的分阶段入口

[ADR 0016（Accepted）](adr/0016-core-semantic-slice-entry.md)已接受 P1–P2 的窄入口例外，仅替代 ADR 0007 的组件实施先后要求。先交付真实 P1 IR / 类型检查组件，再在义务版本入口闭合后交付 P2；P3 的限定切片已另经 [ADR 0019](adr/0019-map-filter-query-encoding.md) / [ADR 0020](adr/0020-map-filter-node-totality.md) / [ADR 0021](adr/0021-map-filter-key-cardinality.md) / [ADR 0022](adr/0022-map-filter-row-coverage.md) / [ADR 0023](adr/0023-core-empty-effect-derivation.md) / [ADR 0024](adr/0024-core-field-origin-derivation.md) 接受，完整 P0–P9 与产品运行仍按原标准验收。

| 中间交付 | 必须展示的实际结果 | 不得外推的能力 |
| --- | --- | --- |
| P1 组件 | candidate bytes 到 canonical IR / 内容身份或可定位诊断；四题与同域新输入、Unicode / 数学整数 / 图结构负例及独立期望 | 验证义务成立、完整 Evidence、生产 invocation / receipt、六平台已通过 |
| P2 组件 | 从 IR 与明确义务 profile 生成完整义务定义及稳定 ID；遗漏、多余、错配与 group 区分例 | solver 已执行、独立 checker 已接受、形式证明 |
| P3-A 组件 | 从严格匹配的 IR / P2 集合生成 map / filter 的 numeric-range / contract-guarantee 查询；规范字节、完整绑定、资源 / 未支持拒绝及独立有限求值比较 | 完整 P3、真实 solver / 模型 / proof、新 Evidence 或独立 checker 集成 |
| P3-B 组件 | 在显式 v0.2 query profile 中增加指定节点 totality；区分依赖 / 无关 / 契约故障，保持 v0.1 支持及字节，独立有限比较与预算拒绝 | 其他义务、完整 P3、solver / proof / Evidence 或独立 checker 集成 |
| P3-C 组件 | 在显式 v0.3 query profile 中增加 key-cardinality；Ready 守卫容量前候选，独立有限比较、局部唯一键注入与旧三类字节 / 预算回归 | row-coverage 等其余义务、完整 P3、solver / proof / Evidence 或独立 checker 集成 |
| P3-D 组件 | 在显式 v0.4 query profile 中增加 row-coverage；Ready 守卫双向恰好一次键关系，中间观察 / 局部变异及旧四类字节与预算回归 | effect-empty 等其余义务、结构证书、完整 P3、solver / proof / Evidence 或独立 checker 集成 |
| P3-E 组件 | 从全部 P1 v0.2 纯构造与原 P2 effect-empty 目标生成版本化结构推导记录；规则 / 前提 / 路径完整、预算拒绝、独立字节与变异核对 | field-origin、公共 kernel / certificate support、五态、完整 P3 / P4 或独立 checker 集成 |
| P3-F 组件 | 全部五种节点与逐行表达式的来源 / 保守标签推导；字段值、控制、求值上下文与声明边分开，完整绑定 / 预算 / strict，独立材料保留缺口 | 公共 field-origin prove support、非干扰或反例、完整 P3 / P4 / Evidence 与独立 checker 集成 |

[ADR 0017](adr/0017-ir-v0.2-support-boundaries-and-migration.md)扩展 P1 的精确输入范围为 v0.1 既有支持子集与 v0.2，闭合四项边界并增加显式迁移；它不接受新 Evidence profile，也不改变组件与完整生产阶段的区分。

[ADR 0018](adr/0018-ir-derived-obligation-profile.md) 已按 ADR 0016 的更窄入口接受 P2 的 IR v0.2 / ir-derived profile；完整 Evidence v0.2 仍保留 ADR 0009 的规范、迁移与独立验收门禁，不能把旧 checker 的受限 v0.1 profile 外推到新格式。[P3-A](query/map-filter-query-v0.1.md) 仅编码 map / filter 的 numeric-range 与 contract-guarantee，[P3-B](query/map-filter-query-v0.2.md)在显式新 profile 增加节点 totality，[P3-C](query/map-filter-query-v0.3.md)再增加局部 key-cardinality，[P3-D](query/map-filter-query-v0.4.md)增加双向 row-coverage；[P3-E](query/core-empty-effects-v0.1.md)单独生成空效果结构记录，不扩张 query profile 或填证明状态；[P3-F](query/core-field-origin-v0.1.md)生成来源与标签分析记录，缺口不冒充反例；其余目标保留。这些组件都是中间里程碑，最终首域仍覆盖四题，不为单题建立硬编码路径。

每次交接分别报告：新增的实际能力、规范与独立期望、未覆盖范围、解除或保留的阻断，以及下一切片的直接依赖。检查数量、文档数量和取证成功数只说明各自验证范围，不能作为产品完成度。

P4 接续拆分为请求 / 响应 / 模型解码的 P4-A，与直接解释原 IR 的 WF / Pre / 五类精确目标重放的 P4-B。[ADR 0025（Accepted）](adr/0025-p4-request-response-model-decoding.md)及[规则](query/p4-request-response-model-v0.1.md)接受并实现 P4-A 的内部范围；纯协议 / 世界候选不产生 attempt、反例或 Evidence 五态，范围接受、真实工具校准与完整管线验收分别处理。AX-B01 原容量的旧四版 query 与保留的 1 MiB stdin 上限有实际尺寸阻断，旧字节及拒绝行为继续保留。

[P4-B 精确范围](query/p4-concrete-target-replay-v0.1.md)与 [ADR 0026（Accepted）](adr/0026-p4-concrete-target-replay.md)已接受并完成本机内部组件验收，见[验收记录](records/2026-10-13-p4b-validation.md)；[查询尺寸审阅](query/ax-b01-query-size-review.md)保留原容量测量与压缩仍超限的实际结果。先验收具体重放不授权真实 solver 或新资源范围。

[ADR 0027（Accepted）](adr/0027-compact-query-and-p4-binding.md)已另行接受 v0.5 紧凑查询 / query0.3 与 P4-A v0.2 的显式配对、规则绑定和独立 compact 预算。验收须同时核对实际新字节的有限语义、符号恢复、旧四版兼容及完整模型候选接续；本批 AX-B01 已通过原容量字节门槛，真实 128 MiB / 6 s 求解可行性仍须单独校准。不得把单批压缩结果外推为任意输入可行或形式等价证明。

真实后端的窄诊断入口按 [ADR 0028](adr/0028-bounded-solver-calibration-entry.md)、Linux 监督按 [ADR 0029](adr/0029-solver-linux-supervision-and-capabilities.md)、bootstrap / 构建来源按 [ADR 0030](adr/0030-solver-bootstrap-ffi-and-build-provenance.md)分别验收；本地固定 cvc5 新构建候选的来源保证由 [ADR 0031](adr/0031-local-cvc5-build-provenance-boundary.md)限定替代为受控输入集合、阶段来源与稳定链接输入对账，不再声明完整逐次读取历史。模拟组件、原生源码、离线材料核对、工具输入接受、目标制品和实际能力是不同交付；来源与构建工作必须直接服务受限校准，不替代真实 P0–P9 或独立 checker 验收。

## 里程碑与完成标准

下表定义完成标准；当前推进位置由当前状态维护。一个中间切片完成不能升级为整个里程碑完成。

| 目标 | 必须取得的证据 | 不足以作为完成依据 |
| --- | --- | --- |
| 工程回归入口 | 已有 Rust 实现的格式、Clippy、测试进入真实 CI 聚合；Darwin 原生检查有明确执行平台，故障能使聚合失败 | 只运行 Python 契约检查、仅配置 job、非目标平台跳过原生代码 |
| AX-B01 验证与 Evidence 接通（中间交付） | 全部 13 项核心义务有实际后端结果或独立规则支持，精确错误目标归因、来源、信任及同一 Evidence 摘要经独立路径核对；公共读取仍满足 ADR 0009 的迁移/拒绝要求 | 只完成 S1–S3、后端合成投影、生产 strict 自检或手填指定状态；不等于 P6–P9 或完整编译器完成 |
| 首个真实纵向闭环 | AX-B01 从 candidate 经实际 P0–P9 形成制品与独立结果；correct、两个 wrong、invalid、timeout 和篡改路径符合已有场景契约 | 手写 query / 输出 / Evidence、只重生成 fixture、生产实现自报成功 |
| 四题语义闭环 | 同一生产路径覆盖 AX-B01–AX-B04、八个错误候选及对应 readiness 失败矩阵；义务与结果由独立路径核对 | 为单题硬编码特殊路径、只通过公开输入 |
| 产品 checker runtime | 来源验收、精确 payload、身份迁移、真实安装、相同 launcher 边界下的三条 qualification、结果持久化和授权激活连续闭合 | immutable Release、inactive 登记、合成 guest、单一 store / consumer 测试 |
| Agent 价值验证 | 装置审计、完整 execution lock、预注册正式运行和保留失败的分析；分别回答 H1 与 H4 | 单次演示、公开样例、模型自述、临时修改阈值 |

首个任务只是中间验收；不得因此删除 ADR 0002 的四题范围。ADR 0016 仅调整组件实施顺序，跨平台规范字节和完整管线其他入口仍须最终验收。完整动态矩阵沿用现有 readiness ID，不在本计划另造一套成功码。

### AX-B01 本地诊断与验证预览

这组本机功能的目标是让开发者用规范 IR v0.2 和一份具体输入（`world`）定位违反契约的原因。沿用 P1、完整 P2 和 [P4-B 直接重放](../crates/axiom-ir/README.md#p4-b-具体目标重放)，显式绑定目标 ID、源码身份和预算。无需构造求解器身份、请求或模型。诊断依据见[首域反例要求](semantics/keyed-finite-table-semantics-v0.2.md#反例要求)，近期顺位见[当前状态](status/current.md#近期顺位)。

首批**具体错误诊断**覆盖 AX-B01 中程序和公式均求值成功、契约保证为假的情形。[原观察](query/p4-concrete-target-replay-v0.1.md)保留公式根位置。利用同一次求值中的行键、所选分支、查找结果和比较两端，另行解释哪条表达式在什么数据上失败。只呈现能从契约和实际求值推出的期望与观察值。遇到缺行时报告键和缺失事实，不为不存在的行填值。

以[手算输入](../scripts/generate-p4b-hand-vectors.py)中的已结算订单 `a`（小计 10、折扣 10）和 `b`（小计 20、折扣 5）为对照，金额单位为分。以下是验收期望，候选名称、冻结摘要、黄金输出均不得参与求值或选择目标。

| 用例 | 应能从诊断或重放确认的事实 |
| --- | --- |
| `correct` | 两笔净额分别为 0 和 15。该输入未违反保证，不生成失败诊断 |
| `wrong-add` | 订单 `a` 的契约要求 0，实际为 20。单独保留 `b` 时应定位到该键，要求 15，实际为 25 |
| `wrong-drop-zero` | 按键查找 `a` 时输出缺行，违反业务保证。实际过滤谓词的 `row-coverage` 在该输入上仍未违反。单独保留 `b` 时不应报告丢行 |

用改键、另一项保证为假而所选目标成立等对照排除硬编码与错误归因。重复键和折扣超过小计分别走输入拒绝与前置拒绝。保留程序故障、公式故障、错绑和资源错误的真实原因。诊断也须有界，失败时不得拼出不完整见证。核对原重放观察的规范字节与摘要不变。

| 后续能力 | 验收标准 |
| --- | --- |
| 反例缩减 | 保留原输入和目标。在显式预算内按固定顺序尝试删行，每次重验输入有效性、全部前置条件和同一目标的失败原因。用例须覆盖多余行、必要行、失败原因改变和预算耗尽。只把经重放确认且确实更小的输入称为[已缩减见证](evidence/axiom-evidence-v0.md#最小性)，不声称最小性 |
| 本地验证预览 | 按 P2 顺序列出各候选的 13 项义务，区分 4 项结构类与 9 项后端目标。按 ID 关联已有结构材料、具体输入观察及错误诊断。明确标出尚未实际求解的目标。若提供已有[验证计划](../crates/axiom-ir/README.md#本地验证计划)，须拒绝缺项、重复或跨候选错绑的材料 |
| 验证结果解释 | 对同一目标分别说明具体输入上观察到了什么、尚缺哪些实际结果、哪些声明依赖后端信任、独立复核覆盖哪些材料。按[证明覆盖口径](#真实管线与证明覆盖)展示依据及分母，缺材料时不推定通过 |

范围限于本仓内部分析。保留原始见证与来源，缩减输入只按直接输入重放。诊断、缩减和预览均不写入既有规范制品，不新增公共 CLI、语义规则或 Evidence 状态。若需要改变格式、信任或结果支持范围，单独评审。真实后端和独立复核仍按以下标准验收。

### 首题收口与运行投入边界

2026-11-10 所有者确认按“结果契约/独立检查 → 真实 solver 路径裁决与校准 → 全义务 Evidence → P6–P9”收口。P7 Node 的来源、实际宿主与硬资源限制须与 solver 共同列入剩余阻塞清单，不能等 P4 完成后才发现另一条环境准备链；提前审阅不允许在 P4/P5 真结果不足时打开 target gate。

首题的[本地验证准备](../crates/axiom-ir/README.md#本地验证计划)可与运行条件验收分开推进。正确候选和两个错误候选共用同一入口，从规范 IR 推导全部义务，逐项准备结构材料或后端请求。用冻结向量核对目标和字节，用手算输入核对错误归因。[诊断宿主](query/solver-execution-implementation-plan.md#验证计划与单目标启动声明)先核整批义务 ID、请求正文与查询原字节，再按独立指定的身份和预算重建单目标请求。缺项、错绑、不支持或预算不足均停止交接。实际求解仍须通过原有执行门槛。

运行准备只服务具名 AX-B01 查询和实际执行范围；每批有输入、负责角色、投入上限、复核点与接受/改选/等待决定。沿用既有 8,000 行自有新增生产 TCB 预警、最多 10 人日合成装置及每周 4 小时维护预算，先核实实际投入与剩余估算，不从缺失工时记录推定超支或余额。没有新依据不重复下载/取证，也不自动递归重建工具链。

首题闭合前不增加新领域、IR 能力或额外平台；通用安装/更新、guest/runner 产品化、SDK/IDE 和正式 Agent 实验按各自恢复条件后置。必须支撑本次真实执行的隔离、身份与来源条件仍需满足；不能把“产品包装后置”解释为免除受控 launcher、工具接受或 OS 硬限制。实际校准不可行时保留失败，重新裁决资源/表示/候选范围，不自行加限或缩小声明容量。

首条独立正向证明另列研究成果，不是允许 attestation 的基本流程前置。独立复核仍是上述两个出口的要求；`accepted-with-trust` 不得升级为独立 proof，`certificate-required` 必须拒绝缺少可检查支持的声明。四题、group 迁移、旧版本及失败矩阵仍按原标准完成，不能用本中间交付豁免。

## 真实管线与证明覆盖

实际管线必须从绑定输入生成义务和 query，不以读取 expected outcome 决定生产结果。错误候选产生的 model 必须重建并重放为规范反例；`unknown` 与资源失败不能放开 target gate；具体输入拒绝与程序错误分别报告。独立检查使用离线制品，不能复用生产 parser、normalizer、义务生成器或解释器。

证明能力以三类计数分别呈现，并绑定分母、义务 ID、工具、支持材料和版本：

- 已独立重放的具体输入、反例或输出检查；
- 仍依赖 `backend-attestation` 的证明声明与剩余 trust；
- 已由独立规则或 certificate 检查路径验证的证明义务。

生产 `proved`、checker 接受、结构一致和独立证明不合并统计。空 kernel / certificate 能力不能因安装或 CLI 完成而解除；新增能力先明确 theorem / query 绑定、规则全集、side condition、hole / trust step 拒绝与正负例，再按正式契约进入支持集合。

自有 SHA-256、ASCII canonical JSON 和严格 USTAR 保持各自用途边界。后续测试优先增加有独立期望的差分、输入变异、深度 / 大小 / 截断边界与拒绝路径；不能用同一 helper 同时产生实际值和唯一期望值。当前 runtime ASCII parser 不直接升级为完整 Unicode Axiom IR parser。

### 独立 Checker 语义验收与跨仓交接

Checker 语义线按其[开发计划](https://github.com/laugh0608/RadishAxiomChecker/blob/dev/docs/development-plan.md)依次核实反例目标归因、同域新题与接口改名、首条完整正向证明链和结果解释。该链接仅作开发导航；规范或 fixture 导入仍绑定精确提交与摘要，不能形成可变运行依赖。Checker 的当前能力与待复核项由其[状态页](https://github.com/laugh0608/RadishAxiomChecker/blob/dev/docs/status/current.md)维护，不在本仓另存完整矩阵。

本仓负责跨仓涉及的正式语义与公共契约决策。反例需确认所声明义务确实违反，验收应包含“其他义务失败、声明目标成立”的区分例，并重算完整 bundle 身份以抵达目标检查。静态发现局部特征与其他 guarantee 失败被组合，只构成待复现疑点；不能据此宣布历史结果失效，也不能把锁定场景通过外推为一般归因成立。若覆盖、分组或来源义务缺少唯一的目标谓词，先明确规范及迁移影响，再修实现。

首条正向证明须连接独立重建的义务、正确的逻辑编码与可检查证明，尤其拒绝“有效证明对应错误命题”。同域新材料保留为独立合成验收集，不改四题 fixture 和正式实验注册；需要泛化数据绑定、诊断字段或支持集合时先走版本化决策。

结果消费与 launcher 联调同时核对程序结论、证据接受四态、逐义务覆盖和外层运行保证。允许接受正确报告 `violated` 的 Evidence，不等于全部 proof claim 已验证；Checker 自身 `isolation-report` 不能替代 launcher 的 OS 隔离证据。当前 companion 无法承载的细节先从引用材料解释，正式扩展另行迁移。

这条语义线不改变下文产品隔离前置。Checker 文档也参与 `checker.source`；源码更新不重绑既有 binary、acceptance、Release 或 inactive 登记，新 payload 另行验收。

## 规范质量与资源可行性

在现有四题之外规划独立的规范审查材料，覆盖矛盾前置条件、过弱后置条件、漏标敏感字段、仅空表有效和遗漏业务约束。每个材料区分形式结论是否成立与业务意图是否被充分描述。

前置条件可满足性、非空性见证和约束覆盖先作为待设计的诊断能力；本计划不新增义务种类、修改 `strict_success` 或改变已有五态。若决定纳入正式语义或评分，先做版本化决策、正负例与兼容性迁移。尤其不得原地改写已被摘要绑定的语义、IR、Evidence 或实验协议。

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

首轮按原协议报告模型和任务分层、原始分母、失败层级、token / 时间与配对修复结果。四题重复只能支撑该范围内结论；新任务、跨模型系列或跨领域确认另行注册。H4 有效而 H1 不支持时，按原协议保留反馈研究、重新评估表示；不为维持语言优势叙事修改阈值。

人类反馈验收使用合成失败场景：维护者能定位失败义务及行 / 键 / 字段，区分输入错误与实现错误，看清剩余 trust 和未覆盖范围，并沿引用打开完整制品。摘要投影不产生第二套状态或语义，也不把“已缩减”显示为“已证明最小”。该体验验收不计入原实验 `strict_success`。

## 待决策事项的归位

- 隔离宿主替代、memory 语义、host / guest 公共身份：按 ADR 0013 / 0014 与 runtime 契约迁移处理。
- 规范非空性、新义务或证明能力：进入语义 / Evidence 专题；Evidence v0.2 同时遵守 ADR 0009 的既有修正与迁移要求。
- 新 benchmark、表示、模型、反馈指标或样本量：进入新版本实验，不改原注册。
- 规范文档字节与编辑说明的身份拆分：仅在将来版本设计中评估，保留现行精确摘要与旧消费者行为。
- 安装、依赖、分仓实现、真实进程、发布与激活：按具体切片说明目标、影响和验证，再取得对应授权。

路线规划不提供上述动作的执行授权，也不改变首域、许可证、分仓隔离或发布治理。

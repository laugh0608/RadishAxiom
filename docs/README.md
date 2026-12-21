# RadishAxiom 文档

用途：按任务导航正式规范、开发目标、实现记录与机器契约。读者为项目协作者；本索引不承载当前顺位、授权或完整实施流水。

`docs/` 是正式文档源。日常任务先读当前状态，再进入相关专题；记录仅在追溯事实时读取。

## 默认入口

| 任务 | 入口 |
| --- | --- |
| 现状、下一步、停止线、验证命令 | [当前状态](status/current.md) |
| 用一份订单定位错误、缩减反例和核对修正 | [本地验证预览](../crates/axiom-ir/README.md#ax-b01-本地验证预览) · [结果解释](../crates/axiom-ir/README.md#ax-b01-验证结果解释) · [同输入换程序](../crates/axiom-ir/README.md#ax-b01-订单修正前后对照) · [同程序换输入](../crates/axiom-ir/README.md#同一程序换输入后的逐目标观察) |
| 全局架构树、模块上下游、阶段与验收依据 | [架构与进度图（离线 HTML）](architecture/architecture-map.html) |
| 能力主线、子专题、任务与验收来源 | [能力专题地图](topics.md) |
| 产品定位、首批工作流与价值验收 | [产品定义](product-definition.md) |
| `.rax` 将来怎样写，如何核对语义 | [表面语法与程序表达设计](research/surface-syntax.md) · [四题写法对照](research/surface-syntax-examples.md) · [研究计划](development-plan.md#surface-syntax) |
| 核心闭环、运行能力、证明覆盖与实验验收 | [开发目标与验收计划](development-plan.md) |
| 工作区、授权、实施、验证、实验留存与交接 | [Agent 协作与执行规则](governance/agent-collaboration.md) |
| 分支、PR、CI 与 Rulesets | [仓库治理](governance/repository-governance.md) |
| 文档编写标准、元数据与 A/B/C 同步 | [STANDARDS.md](STANDARDS.md) |
| 开放核心、用户产物与商业边界 | [许可证与生态策略](licensing-strategy.md) |
| 长期决策及其替代关系 | [ADR 索引](adr/README.md) |

## 正式规范与实验

- [IR v0.2 语义快照](semantics/keyed-finite-table-semantics-v0.2.md)：值、表、转换、契约及四项闭合边界；[旧语义](semantics/keyed-finite-table-semantics.md)保留原字节与历史绑定。
- [Axiom IR v0.2](ir/axiom-ir-v0.2.md)、[显式迁移规则](ir/ir-v0.1-to-v0.2-migration.md)：canonical JSON、版本化身份、记录构造与兼容边界；[v0.1](ir/axiom-ir-v0.md)继续供旧制品读取。
- [Axiom Evidence v0.1](evidence/axiom-evidence-v0.md)：义务、五态、反例、trust 与结论。
- [Evidence 验证说明](evidence/axiom-evidence-v0-validation.md)：现有规范验证与检查边界。
- [四题基准语料](benchmarks/keyed-finite-table-corpus-v0.md)：任务、候选、合成数据和预期断言。
- [Agent 实验预注册](experiments/agent-representation-preregistration-v0.md)：三表示、配对反馈、执行锁、评分与停止规则。
- [语言设计研究备忘](research/agent-oriented-language-design-evidence.md)收录外部研究与待验证假设。[Rattle 与 AnTT 长期对标](research/agent-oriented-language-design-evidence.md#rattle)列出成熟度、借鉴项和信任边界，[Rattle 进展追踪](research/rattle-tracking.md)保存周期快照，[开发计划](development-plan.md#rattle-plan)说明借鉴范围与验收安排。

已被摘要绑定的规范和实验材料不得为同步阶段措辞而直接改写。Evidence v0.1 的已知 group 义务漂移与 v0.2 迁移见 ADR 0009。

## 实现架构导航

| 边界 | 决策 |
| --- | --- |
| 首域、版本、生产实现语言 | [ADR 0002](adr/0002-first-target-domain-and-benchmarks.md)、[0003](adr/0003-version-identities-and-compatibility-layers.md)、[0004](adr/0004-raxc-production-implementation-language.md) |
| 验证后端、目标执行、生产管线 | [ADR 0005](adr/0005-first-verification-backend.md)、[0006](adr/0006-first-target-runtime-and-execution-path.md)、[0007](adr/0007-first-verification-first-compilation-pipeline.md) |
| 独立 checker 与 Evidence 迁移 | [ADR 0008](adr/0008-independent-checker-isolation-and-artifact-exchange.md)、[0009](adr/0009-axiom-evidence-v0-drift-and-migration.md) |
| payload 发布、launcher、产品宿主 | [ADR 0010](adr/0010-checker-runtime-payload-durable-registration.md)、[0011](adr/0011-checker-runtime-launcher-installation-and-activation.md)、[0012](adr/0012-product-checker-runtime-host-and-persistence-interface.md) |
| Darwin 强隔离与 container 状态 | [ADR 0013](adr/0013-darwin-checker-hard-isolation.md)、[0014](adr/0014-darwin-app-sandbox-container-state.md) |
| 虚拟 checker 资源保证与迁移边界 | [ADR 0015（Accepted）](adr/0015-virtualized-checker-resource-profile.md) |
| 核心语义组件、IR 与义务版本范围 | [ADR 0016（Accepted）](adr/0016-core-semantic-slice-entry.md)、[0017（Accepted）](adr/0017-ir-v0.2-support-boundaries-and-migration.md)、[0018（Accepted）](adr/0018-ir-derived-obligation-profile.md) |
| 空效果结构推导 | [ADR 0023（Accepted）](adr/0023-core-empty-effect-derivation.md) |
| map / filter 限定查询编码 | [ADR 0019（Accepted）](adr/0019-map-filter-query-encoding.md)、[ADR 0020（Accepted）](adr/0020-map-filter-node-totality.md)、[ADR 0021（Accepted）](adr/0021-map-filter-key-cardinality.md)、[ADR 0022（Accepted）](adr/0022-map-filter-row-coverage.md) |
| P4 模型解码、具体重放与 P3 紧凑查询扩展 | [ADR 0025（Accepted）](adr/0025-p4-request-response-model-decoding.md)、[0026](adr/0026-p4-concrete-target-replay.md)、[0027](adr/0027-compact-query-and-p4-binding.md)、[0035](adr/0035-p4-lookup-join-concrete-replay.md)、[0036](adr/0036-p4-group-concrete-replay.md)、[0037](adr/0037-p4-noninterference-concrete-replay.md)、[0038](adr/0038-p3-lookup-join-query-encoding.md) |

ADR 定义决策和重评条件，不表示相关生产能力已完成；实现进度由当前状态维护。

## 内部实现入口

- [Axiom IR 组件](../crates/axiom-ir/README.md)：JSON、类型 / 图 / 契约分析与身份、完整文档规范化、strict 检查及显式 v0.1 → v0.2 迁移。
- [P1 支持边界与验收矩阵审阅](ir/p1-support-boundary-review.md)：初次缺口审阅、已接受决定与版本化矩阵对照；不替代规范。
- [IR 派生义务 profile v0.2](evidence/ir-derived-obligations-v0.2.md)：已接受的 P2 范围、版本 / 身份、group 目标和 strict 完整性；[审阅](evidence/p2-obligation-profile-review.md)与[正负例](../contracts/ir-derived-obligations-v0.2/README.md)保留来源和兼容边界。
- [map / filter 查询编码](query/map-filter-query-v0.1.md)：[ADR 0019](adr/0019-map-filter-query-encoding.md)接受的 P3-A 内部范围、故障 / 资源与字节规则；[独立验收](../contracts/map-filter-query-v0.1/README.md)和[初始审阅](query/p3-query-encoding-review.md)分别保留动态材料与决策来源。
- [map / filter 查询 v0.2](query/map-filter-query-v0.2.md)：ADR 0020 接受的节点 totality、显式 profile 与旧版兼容；[独立材料](../contracts/map-filter-query-v0.2/README.md)与[剩余义务审阅](query/p3-node-totality-review.md)分别提供验收和决策来源。
- [map / filter 查询 v0.3](query/map-filter-query-v0.3.md)：ADR 0021 接受的 key-cardinality、Ready 故障归因与目标比较预算；[独立材料](../contracts/map-filter-query-v0.3/README.md)与[设计审阅](query/p3-key-cardinality-review.md)。
- [map / filter 查询 v0.4](query/map-filter-query-v0.4.md)：ADR 0022 接受的 row-coverage、双向行关系及独立观察；[验收材料](../contracts/map-filter-query-v0.4/README.md)和[设计审阅](query/p3-row-coverage-review.md)分别保留复现与决策依据。
- [纯核心空效果推导 v0.1](query/core-empty-effects-v0.1.md)：ADR 0023 接受的 P3-E 规则记录、预算与兼容边界；[独立材料](../contracts/core-empty-effects-v0.1/README.md)。
- [剩余结构义务与 P4 接续审阅](query/p3-structural-obligations-and-p4-review.md)：保留 P3-E 实施前的判断；P3-E / F 内部范围现已接受，P4 单目标 / 完整管线依赖接续下项审阅。
- [字段来源推导 v0.1](query/core-field-origin-v0.1.md)：[ADR 0024](adr/0024-core-field-origin-derivation.md) 接受的 P3-F 来源、标签与带角色前提的内部记录；[独立材料](../contracts/core-field-origin-v0.1/README.md)与[接续审阅](query/field-origin-and-p4-interface-review.md)分别提供验收和 P4 待接受接口。
- [P4-A 请求 / 响应 / 模型解码](query/p4-request-response-model-v0.1.md)：[ADR 0025（Accepted）](adr/0025-p4-request-response-model-decoding.md) 的精确绑定、模型文法、Text 类、世界候选和预算 / 验收；[内部实现](../crates/axiom-ir/src/solver.rs)与[合成独立材料](../contracts/solver-model-v0.1/README.md)不构成真实工具校准或目标重放。
- [P4-B 具体目标重放](query/p4-concrete-target-replay-v0.1.md)：[ADR 0026（Accepted）](adr/0026-p4-concrete-target-replay.md) 的原 IR 求值、WF / Pre、五类精确归因与预算；[内部实现](../crates/axiom-ir/src/replay.rs)及[本机验收](records/2026-10-13-p4b-validation.md)只产生有限观察。[P4-B v0.2（`lookup_join` 扩展）](query/p4-concrete-target-replay-v0.2.md)已按 [ADR 0035（Accepted）](adr/0035-p4-lookup-join-concrete-replay.md)冻结并完成[本机有限验收](records/2026-12-20-p4b-lookup-join-validation.md)（决策审阅见[窄切片审阅](query/p4-lookup-join-replay-review.md)）；[P4-B v0.3（`group` 与聚合扩展）](query/p4-concrete-target-replay-v0.3.md)已按 [ADR 0036（Accepted）](adr/0036-p4-group-concrete-replay.md)冻结并完成[本机有限验收](records/2026-12-20-p4b-group-validation.md)（决策审阅见[窄切片审阅](query/p4-group-replay-review.md)）；[P4-B 双世界 `noninterference` v0.1](query/p4-noninterference-replay-v0.1.md)已按 [ADR 0037（Accepted）](adr/0037-p4-noninterference-concrete-replay.md)冻结并完成[本机有限验收](records/2026-12-20-p4b-noninterference-validation.md)（决策审阅见[窄切片审阅](query/p4-noninterference-replay-review.md)）。单世界 v0.1 / v0.2 / v0.3 冻结边界保持不变，不自动开放批次清单、P4-A 扩展或未冻结查询 profile。
- [AX-B01 P5 夹具、封套及回执](../crates/axiom-ir/README.md#p5-夹具宿主封套与回执)：范围见 [ADR 0032](adr/0032-ax-b01-p5-component-entry.md)、[0033](adr/0033-p5-host-data-ir-v02-pairing.md) 与 [0034](adr/0034-p5-case-receipt-v02.md)。[本机生产接受](records/2026-11-07-ax-b01-p5-darwin-release-review.md#本机生产接受)限定精确 Darwin release 制品、宿主和受保护入口。
- [AX-B01 Evidence v0.2 候选](evidence/evidence-v0.2-machine-contract/README.md)：S1–S3 本仓读回、后端绑定和 [M1 迁移准备](records/2026-11-07-ax-b01-evidence-m1-preflight.md)。正式公共读取及独立验收按 ADR 0009。
- [AX-B01 查询尺寸审阅](query/ax-b01-query-size-review.md)：原容量 72 份查询的实际尺寸与有界压缩估算，保留 stdin 阻断与可重跑入口。
- [AX-B01 紧凑查询表示方案](query/ax-b01-query-compaction-review.md)：同一有类型公式的紧凑表示、模型映射与生产接入门槛；[本地验收](records/2026-10-17-query-compaction-validation.md)保留实际尺寸及有限检查，不接受新生产 profile。
- [紧凑查询与 P4 接入设计](adr/0027-compact-query-and-p4-binding.md)：ADR 0027（Accepted）明确已接受的版本、预算与实施范围；[query v0.5](query/map-filter-query-v0.5.md)及 [P4-A v0.2](query/p4-request-response-model-v0.2.md)规定固定表示、规则绑定和新旧配对；A–C 已完成[生产组件本机验收](records/2026-10-17-compact-query-production-validation.md)，含实际 Rust 字节、独立有限比较与新候选重放，不包含真实 solver；[P3 `lookup_join` 紧凑查询 v0.1](query/map-filter-join-query-v0.1.md)已按 [ADR 0038（Accepted）](adr/0038-p3-lookup-join-query-encoding.md)冻结并完成[独立有限语义验收与 AX-B02 原容量尺寸实测](records/2026-12-20-p3-lookup-join-query-validation.md)（决策审阅见[窄切片审阅](query/p3-lookup-join-query-review.md)，P4-A 暂保持隔离）。
- [真实 solver 窄入口](adr/0028-bounded-solver-calibration-entry.md)：ADR 0028（Accepted）与[执行层设计](query/solver-execution-preparation.md)提出有界校准、单目标尝试、宿主与资源范围；[准备记录](records/2026-10-17-solver-preparation.md)保存现有 Linux arm64 宿主只读观察及精确 cvc5 ZIP 静态检查，工具接受与运行资格尚未闭合。
- [精确 CLI 依赖与许可证补证](records/2026-10-17-cvc5-cli-dependencies.md)：固定上游配方、版本化许可、实际 ELF 线索与系统库缺口；[执行层实施清单](query/solver-execution-implementation-plan.md)划分 E0–E6、纯组件交付和真实执行硬门禁，不授权构建或运行。
- [共享 SHA-256](../crates/digest/README.md)：runtime / IR 共用的自有摘要实现与独立复核边界。

- [E1–E2 纯诊断组件与模拟规则](query/solver-diagnostic-simulation-v0.1.md)：私有模拟身份 / 计划 / 观察、单次状态机与有界传输；[本机验收](records/2026-10-17-solver-simulation-validation.md)覆盖原容量合成 P4-B、失败与旧字节，E0 / E3 仍阻断真实执行。

- [E3 Linux 监督设计](query/solver-linux-supervision-design.md)及 [syscall 策略](query/solver-linux-syscall-policy.md)：[ADR 0029（Accepted）](adr/0029-solver-linux-supervision-and-capabilities.md)具体化独立终止、时间握手、cgroup 事实与可信首次装载；[设计审阅记录](records/2026-10-17-solver-e3-design-review.md)不代表运行资格。

- [E3 具体 ABI](query/solver-linux-abi-v0.1.md)、[内部封套](query/solver-bootstrap-wire-v0.1.md)、[S 运行策略](query/solver-supervisor-policy-v0.1.md)与[监督模拟](query/solver-supervisor-simulation-v0.1.md)：纯组件和原容量合成 P4-B 已完成[离线验收](records/2026-10-17-solver-e3-components-validation.md)；E0 与真实运行资格继续阻断外部执行。

- [真实 bootstrap / FFI 实施方案](query/solver-bootstrap-ffi-implementation-plan.md)：[ADR 0030（Accepted）](adr/0030-solver-bootstrap-ffi-and-build-provenance.md)列出原生宿主、真实绑定 / 观察和新构建候选三项已接受决定；F1 纯共享边界 / [启动描述](query/solver-bootstrap-start-v0.1.md)已完成[本机验收](records/2026-10-17-solver-f1-validation.md)；F2 [原生边界](query/solver-bootstrap-native-boundary.md) / [监督实现](query/solver-bootstrap-native-supervisor.md)接续私有源码与本机脚本后端检查，D3 [构建候选方案](query/solver-cvc5-build-candidate-plan.md)接续 [C0 输入选择](query/solver-cvc5-c0-input-selection.md)，实际范围见[F2 / C0 验收](records/2026-10-17-solver-f2-validation.md)与后续[SDK 元数据复核](records/2026-10-17-cvc5-c0-sdk-metadata.md)、[完整源码 / Production / patch 静态审阅](records/2026-10-17-cvc5-c0-source-review.md)；配套[独立审阅](query/solver-bootstrap-ffi-review.md)与 [E0 后续补证](records/2026-10-17-cvc5-provenance-followup.md)，不授权构建或真实执行；[方案批验收](records/2026-10-17-solver-bootstrap-plan-review.md)记录此前设计与补证的范围和检查。

- [C1 输入接受与 C2 离线准备](query/solver-cvc5-input-preparation.md)：原包、内容库存与限定历史签名已核对，LibPoly 许可仍未接受；[SDK 组装与构建监督接线设计](query/solver-cvc5-execution-preparation.md)记录布局 / 事件检查和真实适配器缺口，未安装、组装或构建 SDK / solver。

- [ADR 0031（Accepted）：本地 cvc5 构建来源保证边界](adr/0031-local-cvc5-build-provenance-boundary.md)：选项二的限定替代已接受，保留 / 减少的保证、三类材料、信任、验收和停止条件明确；[阶段拆分与有限实施计划](query/solver-local-cvc5-phase-plan.md)已完成静态核定，[私有 v0.2 离线切片](query/solver-local-cvc5-offline-v0.2.md)已按授权完成，实际检查见[本批记录](records/2026-10-27-cvc5-offline-phases.md)；旧入口及实际执行门禁仍有效。
- [本地 cvc5 控制面与真实资格方案](query/solver-local-cvc5-control-plane-plan.md)涵盖宿主候选、代码接线、阶段冻结与资源资格。专用宿主已通过路径预检和无盘首启。第二批样盘已封盘，并由新实例只读挂载。G0 的块与 inode 写入硬限、冻结与独立终止仍待验收。
- [新 Linux 管理通道最小方案](query/solver-linux-management-channel-minimum-plan.md)：同一 daemon 的一次性非 root 只读诊断候选，明确精确镜像、权限 / 输入、资源和 CID 清理；镜像与执行未接受，环境未创建，不替代独立终止 / 冻结资格。
- [诊断镜像与宿主权限离线核对](records/2026-11-01-linux-channel-offline-review.md)：固定平台字节链、原始 rootfs / 包与许可声明、参考内核路径；保留真实差异并修正直接 PID 1 timeout 假设，没有创建 / 启动环境或接受运行资格。
- [诊断 PID 1 启动器源码切片](records/2026-11-01-linux-channel-init-review.md)：初始库内监督 / 回收与合成验证；后续 L2 已有默认关闭的诊断 leaf，L3 已接严格输入捕获，仍无 Linux 制品 / 镜像接入或实际环境。
- [诊断启动器目标构建与交付方案](query/solver-linux-channel-build-and-delivery-plan.md)：精确 Rust / musl / linker 候选、正文绑定、只读单文件交付、PID 1 帧报告与 raw exit；目标 std 未安装，L1 / L2 源码已形成，实际构建 / 交付与入口仍未接受执行。
- [诊断通道 L1](query/solver-linux-channel-l1.md)：固定采集正文、离线源绑定、Rust / Python 报告纯组件及独立合成互操作；未运行正文或接受真实执行。
- [诊断通道 L2](query/solver-linux-channel-l2.md)：内部 pipe / FD 所有权、唯一首时钟与 18 / 19.8 / 20 s 截止、非阻塞传输 / 回收、panic / allocator 与最终 raw exit 源码；仅宿主静态 / 脚本验证，未构建或执行 Linux 制品。
- [诊断通道 L3](query/solver-linux-channel-l3.md)：精确 Rust musl target 的既有原包 / 66 文件重核、单组件安装副作用与清理、私有完整输入 v0.2 / sidecars / native 捕获 / 有界构建包装器实现及静态验证；无真实完整 root、target 安装或 Linux 构建。

## 机器契约

[契约总入口](../contracts/README.md)说明生成入口、指定态材料与实现证据的区别。

- [Independent Check](../contracts/independent-check-v0.1/README.md)：request / bundle / result。
- [Execution Profiles](../contracts/execution-profiles-v0.1/README.md)：options、limits 与 certificate 支持边界。
- [Toolchain & Adapter Registry](../contracts/toolchain-adapters-v0.1/README.md)：精确工具与候选 payload。
- [Toolchain Payload Acceptance](../contracts/toolchain-payload-acceptance-v0.1/README.md)：逐制品来源与局部验收。
- [Checker Runtime Payload Registration](../contracts/checker-runtime-payloads-v0.1/README.md)：payload 身份、登记、安装与激活契约。
- [Pipeline Artifacts](../contracts/pipeline-artifacts-v0.1/README.md)：义务、query、target、receipt 与失败门控。
- [Implementation Readiness](../contracts/implementation-readiness-v0.1/README.md)：实现入口与场景矩阵。
- [Checker Bundles](../contracts/keyed-finite-table-checker-bundles-v0.1/README.md)：完整指定态离线 bundle 与预期结果。

## 按需读取的切片审阅与历史记录

下列审阅单保存相应切片的事实、验证和当时边界，不承载统一的当前顺位，也不延续历史授权。

| 主题 | 记录 |
| --- | --- |
| Rust 初始身份 / 选择、USTAR、receipt | [首切片](checker-runtime-rust-first-slice-review.md)、[USTAR](checker-runtime-rust-ustar-slice-review.md)、[receipt](checker-runtime-rust-receipt-slice-review.md) |
| store 与 Darwin 文件系统 | [最小事务](checker-runtime-rust-store-slice-review.md)、[原语审阅](checker-runtime-darwin-filesystem-review.md)、[Darwin store](checker-runtime-darwin-store-slice-review.md) |
| qualification / attempt、result、manifest、spawn plan | [证据持久化](checker-runtime-evidence-store-slice-review.md)、[result consumer](checker-runtime-result-consumer-slice-review.md)、[manifest parser](checker-runtime-manifest-parser-slice-review.md)、[spawn plan](checker-runtime-spawn-plan-slice-review.md) |
| process 与隔离可行性 | [native process](checker-runtime-darwin-process-isolation-review.md)、[强隔离与 synthetic Linux 观察](checker-runtime-darwin-hard-isolation-review.md) |
| 隔离产品化与核心闭环依赖 | [产品化设计审阅](checker-runtime-productization-dependency-review.md)、[AX-B01 首切片依赖](axiom-pipeline-first-slice-dependency-review.md) |
| guest 来源与构建入口 | [kernel / builder / init 与 Linux checker 交接审阅](checker-runtime-guest-source-build-review.md) |
| Linux builder 隔离安装 | [精确安装范围、命令、中间核对与清理审阅](checker-runtime-linux-install-slice-review.md) |
| Linux 来源实际核验 | [摘要 / 签名与 builder 库存](records/linux-6.18.49-source-review/README.md)、[归档文件盘点与精确缺失包候选](records/linux-6.18.49-archive-inventory/README.md) |
| Linux 构建包来源与安装差异 | [Debian 签名摘要链、控制脚本审阅与安装模拟](records/linux-builder-source-chain/README.md) |
| 2026-10-22 C1 / C2 离线准备 | [输入接受缺口、精确原包清单与构建输入预检](records/2026-10-22-cvc5-c1-c2-preparation.md) |
| 2026-10-22 C1 获取 | [六项取得、第七项编码拒绝、首错停止与剩余缺口](records/2026-10-22-cvc5-c1-acquisition.md) |
| 2026-10-22 C1 接续 | [修正后从第七项获取、累计四十项匹配与第 41 项超时](records/2026-10-22-cvc5-c1-continuation.md) |
| 2026-10-22 C1 超时分析 | [原材料保护、尾部请求与按大小计时的待确认方案](records/2026-10-22-cvc5-c1-timeout-review.md) |
| 2026-10-22 C1 Range 准备 | [受限尾部获取、分阶段限时与多目录核对的离线实施](records/2026-10-22-cvc5-c1-range-preparation.md) |
| 2026-10-22 C1 代理获取 | [Range 成功、速度仍慢后主动停止与四十六项复核](records/2026-10-22-cvc5-c1-proxy-acquisition.md) |
| 2026-10-23 C1 第三次接续 | [第 47 项断点、用户第 48 项复用及后续获取](records/2026-10-23-cvc5-c1-continuation.md) |
| 2026-10-23 C1 输入审阅 | [留存、SDK 内容、历史三签名与许可缺口](records/2026-10-23-cvc5-c1-input-review.md) |
| 2026-10-23 LibPoly 许可历史 | [声明冲突引入、Polyxx / memstream 来源与待补依据](records/2026-10-23-libpoly-license-history.md) |
| 2026-10-23 LibPoly 澄清草稿 | [给上游的固定版本许可、Polyxx 覆盖与旧 memstream 来源问题（10 月 27 日已发送）](records/2026-10-23-libpoly-upstream-clarification-draft.md) |
| 2026-10-23 C2 离线入口 | [阶段配方、输入预检、日志 / 链接清单与失败保留](records/2026-10-23-cvc5-c2-offline-entry.md) |
| 2026-10-23 C2 执行准备 | [SDK 布局、构建事件检查与接线设计](records/2026-10-23-cvc5-c2-execution-review.md) |
| 2026-10-23 日终回顾 | [全天提交、代码 / 文档复核与下一次接续](records/2026-10-23-closeout.md) |
| 2026-10-27 C2 边界审阅 | [布局拒绝修正、有限执行缺口与 LibPoly 澄清发送](records/2026-10-27-cvc5-c2-boundary-review.md) |
| 2026-10-27 日终回顾 | [全天提交、离线实现与文档核对及下一次接续](records/2026-10-27-closeout.md) |
| 2026-11-01 控制面方案 | [代码职责、宿主只读更新、冻结 / 资格矩阵及后续 G0 范围](records/2026-11-01-cvc5-control-plane-review.md) |
| 2026-11-01 G0 能力盘点 | [前批提交、现有入口 / 共享视图观察与证据不足的结束决定](records/2026-11-01-cvc5-g0-capability-review.md) |
| 2026-11-01 新通道方案 | [G0 提交、最小诊断通道、镜像只读元数据与权限 / 资源 / 清理设计](records/2026-11-01-linux-channel-minimum-review.md) |
| 2026-11-01 新通道离线核对 | [最小方案提交、精确镜像 / 来源 / 许可与读取权限核对、PID 1 超时设计缺口](records/2026-11-01-linux-channel-offline-review.md) |
| 2026-11-01 L3 实现 | [v0.2 / native 捕获 / 有界包装器、Cargo 解析输入补正与宿主进程组身份修正](records/2026-11-01-linux-channel-l3-implementation.md) |
| 2026-11-01 日终回顾 | [全天提交、代码对应文档复核与下一批有限输入接受审阅](records/2026-11-01-closeout.md) |
| 2026-11-10 收口规划 | [首题两级出口、有限运行投入与后置范围](records/2026-11-10-planning-closeout.md) |
| 2026-11-07 日终回顾 | [全天提交、L3／P5／Evidence 代码与文档复核](records/2026-11-07-closeout.md) |
| 2026-11-22 日终回顾 | [两仓提交、L3／L4 实际回执与 G0 首启交接](records/2026-11-22-closeout.md) |
| 2026-11-29 G0 宿主预检 | [一次性降权、实际访问对照、原签名启动器退出与清理结果](records/2026-11-29-ax-b01-g0-credential-preflight.md#宿主验收结果) |
| 2026-11-29 G0 首启入口 | [固定调用、制品摘要与受保护交付回执](records/2026-11-29-ax-b01-g0-first-boot-entry.md) |
| 2026-11-29 G0 单次无盘首启 | [来宾回执、同一实例退出与现场留存](records/2026-11-29-ax-b01-g0-first-boot-result.md) |
| 2026-11-29 G0 私有存储评审 | [格式化工具来源、容量核算、合成样盘几何与独立终止缺项](records/2026-11-29-ax-b01-g0-storage-review.md) |
| 2026-11-29 G0 样盘启动输入 | [制备工具运行根、只读来宾、整盘核对与交付预算](records/2026-11-29-ax-b01-g0-storage-inputs.md) |
| 2026-11-29 G0 样盘一次性入口 | [专用身份、实例退出与封盘交接](records/2026-11-29-ax-b01-g0-storage-entry.md) · [七件制品的宿主交付回执](records/2026-11-29-ax-b01-g0-storage-delivery.txt) |
| 2026-11-29 G0 样盘单次制备 | [实例退出、双分区原件及封盘拒绝](records/2026-11-29-ax-b01-g0-storage-prepare.md) · [本次回执](records/2026-11-29-ax-b01-g0-storage-prepare-receipt.json) |
| 2026-11-29 G0 封盘分配对照 | [原件和副本的分阶段验收提案、保留失败现场的峰值预算](records/2026-11-29-ax-b01-g0-storage-allocation.md) |
| 2026-11-29 G0 第二批样盘入口 | [分阶段封盘、负例与实物预算](records/2026-11-29-ax-b01-g0-storage-02-entry.md) · [签名制品清单](records/2026-11-29-ax-b01-g0-storage-02-entry.json) · [本机交付与分配量回执](records/2026-11-29-ax-b01-g0-storage-02-delivery.txt) |
| 2026-11-29 G0 第二批制备与封盘 | [实例退出与满分配副本交接](records/2026-11-29-ax-b01-g0-storage-02-prepare.md) · [本次回执](records/2026-11-29-ax-b01-g0-storage-02-prepare-receipt.json) |
| 2026-11-29 G0 第二批单次只读启动 | [双分区可用空间、实例退出与封盘身份](records/2026-11-29-ax-b01-g0-storage-02-read.md) · [读回回执](records/2026-11-29-ax-b01-g0-storage-02-read-receipt.json) |
| 2026-11-29 日终回顾 | [全天提交、两批样盘的源码与回执核对、下次耗尽用例评审](records/2026-11-29-closeout.md) |
| 2026-12-02 G0 耗尽与留证评审 | [块和 inode 耗尽用例、独立回执、并存预算与下一批准入](records/2026-12-02-ax-b01-g0-storage-exhaustion-review.md) |
| 2026-12-03 G0 块耗尽启动包和宿主 | [合成绑定、可重复构建与 macOS 宿主交接](records/2026-12-03-ax-b01-g0-block-boot-inputs.md) |
| 2026-12-03 G0 首份块耗尽样盘制备 | [专用入口签名、交付和分段准入](records/2026-12-03-ax-b01-g0-block-preparation-preflight.md) · [本次交付回执](records/2026-12-03-ax-b01-g0-block-prepare-delivery.txt) |
| 2026-12-03 G0 首案新样盘与实际启动包 | [单次制备、启动包、制品交付和初始样盘发布](records/2026-12-03-ax-b01-g0-block-01-prepare.md) · [制备回执](records/2026-12-03-ax-b01-g0-block-01-prepare-receipt.json) · [制品交付回执](records/2026-12-03-ax-b01-g0-block-01-delivery.txt) · [样盘复制回执](records/2026-12-03-ax-b01-g0-block-01-initial-copy.json) |
| 2026-12-03 G0 首案单次块耗尽写入 | [工作进程期限失败与保留现场](records/2026-12-03-ax-b01-g0-block-01-write.md) · [写入回执](records/2026-12-03-ax-b01-g0-block-01-write-receipt.json) |
| 2026-12-03 G0 块耗尽首案期限复核 | [隔离探针、样盘制备、诊断交付与计时结果](records/2026-12-03-ax-b01-g0-block-timing-review.md) · [诊断制备交付回执](records/2026-12-03-ax-b01-g0-block-timing-01-prepare-delivery.txt) · [诊断样盘制备回执](records/2026-12-03-ax-b01-g0-block-timing-01-prepare-receipt.json) · [四件诊断制品交付回执](records/2026-12-03-ax-b01-g0-block-timing-01-delivery.txt) · [12 月 5 日初始样盘复制回执](records/2026-12-05-ax-b01-g0-block-timing-01-initial-copy.json) · [单次计时 VM 原始回执](records/2026-12-05-ax-b01-g0-block-timing-01-write-receipt.json) |
| 2026-12-05 L5 单次诊断运行前决定与来源复核 | [固定镜像与宿主执行条件](records/2026-12-05-linux-channel-l5-execution-review.md) · [发布登记、源归档验签及包来源缺项](records/2026-12-05-linux-channel-l5-source-review.md) · [执行文件、补丁及镜像输入决定](records/linux-channel-l5-runtime-2026-12-05/README.md) · [16 个签名包与 514 条镜像路径](records/linux-channel-l5-runtime-2026-12-05/README.md#全部安装包与镜像路径) · [固定 OCI 摘要的发布者签署复核](records/linux-channel-l5-runtime-2026-12-05/oci-signing.md) · [OrbStack 宿主与八项进程调用](records/linux-channel-l5-runtime-2026-12-05/host-seccomp.md) · [四个宿主绑定源与七项内存事件](records/linux-channel-l5-runtime-2026-12-05/host-mounts.md) · [Mac 交付源与本批独占](records/linux-channel-l5-runtime-2026-12-05/host-mounts.md#mac-交付源与本批独占) · [单 CID 存储计量与停止条件](records/linux-channel-l5-runtime-2026-12-05/storage-accounting.md) · [单容器创建、退出与移除回执](records/linux-channel-l5-runtime-2026-12-05/lifecycle.md) |
| 2026-12-05 日终回顾 | [19 笔提交、G0 计时回执、L5 模拟端点与下次 daemon 身份读回](records/2026-12-05-closeout.md) |
| 2026-12-08 日终回顾 | [PR #8 回流、10 笔提交、F2 / L5、Evidence、P7 和 C2 交接](records/2026-12-08-closeout.md) |
| 2026-12-13 G0 分段步长与私有回执 v2 | [批次、工作进程摘要、分段计数与离线构建复核](records/2026-12-13-ax-b01-g0-block-segmented-v2.md) · [实际准入评审与暂停决定](records/2026-12-13-ax-b01-g0-block-segmented-v2.md#实际准入评审与暂停决定) |
| 2026-12-13 日终回顾 | [AX-B01 验证计划、逐行诊断、反例缩减与本地预览](records/2026-12-13-closeout.md) |
| 2026-12-19 库存审阅 | [三份合成报告、原件关联和引导试读的范围](records/2026-12-19-stock-review.md) |
| 2026-12-19 日终回顾 | [订单修正归因、规范审查、表面语法研究与本机回归](records/2026-12-19-closeout.md) |
| Rust Linux 与静态目标输入 | [签名 / 归档盘点、安装候选与 kernel 许可审阅](records/rust-linux-input-review/README.md) |
| 2026-10-17 日终回顾 | [紧凑查询、监督组件与 C0 全天提交、代码 / 文档复核及接续事项](records/2026-10-17-closeout.md) |
| 2026-10-08 日终回顾 | [P3-B–F 全天提交、代码与文档核对及明日交接](records/2026-10-08-closeout.md) |
| 2026-10-08 P3-F | [字段来源 / 保守标签、独立规则、手算与篡改验收](records/2026-10-08-p3f-validation.md) |
| 2026-10-08 P3-E | [空效果结构推导、独立规则与预算 / 兼容验收](records/2026-10-08-p3e-validation.md) |
| 2026-10-08 P3-D | [双向行覆盖、独立中间观察与局部关系变异验收](records/2026-10-08-p3d-validation.md) |
| 2026-10-08 P3-C | [局部键 / 基数、独立容量前观察与预算兼容验收](records/2026-10-08-p3c-validation.md) |
| 2026-10-08 P3-B | [节点 totality、独立比较、兼容性与失败修复验收](records/2026-10-08-p3b-validation.md) |
| 2026-10-05 日终回顾 | [P1 / P2 / P3-A 全天提交、代码与文档核对及明日交接](records/2026-10-05-closeout.md) |
| 2026-09-29 日终回顾 | [全天提交、代码与文档核对及明日交接](records/2026-09-29-closeout.md) |
| 2026-09-29 阶段整理 | [投入审阅、核心语义顺位调整与保留资产](records/2026-09-29-core-realignment.md) |
| 2026-09-25 日终回顾 | [MPFR / MPC 接受、剩余来源材料及 GMP 失败诊断的提交与文档复核](records/2026-09-25-closeout.md) |
| 2026-09-16 日终回顾 | [musl 限定验收、备份及 MPC / MPFR 材料提交与文档复核](records/2026-09-16-closeout.md) |
| 2026-09-12 日终回顾 | [musl 验证环境提交、文档复核与日终验证](records/2026-09-12-closeout.md) |
| 2026-09-10 日终回顾 | [来源诊断提交、文档修正与日终验证](records/2026-09-10-closeout.md) |
| 2026-09-06 日终回顾 | [提交、代码 / 文档核对与验证边界](records/2026-09-06-closeout.md) |
| 早期状态、完整批次身份与实施流水 | [截至 2026-09-03 的原状态归档](records/status-through-2026-09-03.md) |

架构 probe 的历史观察与可重跑材料分别判断；强隔离审阅单已注明原 probe 源码未留存的复现缺口。

## 仓库入口

- [AGENTS.md](../AGENTS.md) / [CLAUDE.md](../CLAUDE.md)：逐字一致的启动规则与任务路由。
- [CONTRIBUTING](../CONTRIBUTING.md)、[行为准则](../CODE_OF_CONDUCT.md)、[安全报告](../SECURITY.md)。
- [PR 模板](../.github/PULL_REQUEST_TEMPLATE.md)、[Ruleset 说明](../.github/rulesets/README.md)、[分支治理 ADR 0001](adr/0001-branch-and-pr-governance.md)。

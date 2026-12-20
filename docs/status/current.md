# RadishAxiom 当前状态

更新日期：2026-12-20（AX-B01 本机分析四项、双输出修正归因与反例缩减、库存五类规范审查、AX-B04 纸面审阅和四题义务族边界回归已限定验证。首题仍缺实际结果、完整 Evidence 和同摘要独立复核。G0 暂停，C3 受阻，P6 关闭）

用途：供日常协作者读取现状、顺位、停止线和验证入口。整体目标见[开发计划](../development-plan.md)，归属与任务来源见[能力专题地图](../topics.md)；历史流水见[整理前快照](../records/status-before-planning-alignment-2026-11-01.md)与[早期归档](../records/status-through-2026-09-03.md)。

## 当前阶段

项目处于设计到受控实现阶段，首域为有键有限表的确定性纯转换。核心能力与产品运行分别按[开发计划](../development-plan.md)验收；完整 `raxc` 管线、产品 runtime 与 Agent 收益尚未验收。

12 月 13 日已提交从规范 IR 生成验证计划、向诊断宿主离线交接请求的实现，以及逐行诊断、反例缩减和本地验证预览。范围见[日终回顾](../records/2026-12-13-closeout.md)。C2 的 Editline 离线核对已随 `f91451f` 提交，实际链接对账留在 C3。

## 能力与证据边界

| 主线 | 已有基线与未关闭范围 | 任务 / 验收来源 |
| --- | --- | --- |
| 语义与 IR | P1 / P2 内部组件已有本机证据；四题十二候选现有义务族数量回归，AX-B04 三候选保持 `noninterference` 与 `contract-guarantee` 分离；不等于完整生产阶段或 Evidence v0.2 | [语义与义务来源](../topics.md#semantics-ir) · [四题义务族回归](../records/2026-12-20-four-benchmark-obligation-family-regression.md) · [义务测试](../../crates/axiom-ir/tests/obligations.rs) |
| 验证管线 | AX-B01 三候选均已从规范 IR 自动准备 P2 全集、结构推导与 P4-A 请求，并完成单候选离线清单、三候选批次级汇总、独立整批交接核对及诊断宿主清单门控回归。P4-B v0.2（[ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md)）与 v0.3（[ADR 0036](../adr/0036-p4-group-concrete-replay.md)）已分别扩展 `lookup_join` 与 `group` / `group-conservation` / `count_where` / `sum_where`，并完成 AX-B02、AX-B03 及合成边界的独立 Python 交叉验收（v0.1 / v0.2 冻结不变；P3 仅支持 `map` / `filter`）。诊断宿主已离线核对整批原件、离线清单和逐目标启动声明。本机报告可逐项核对契约、转换、P4-B 观察、结构材料与复核缺口。P5 已完成限定本机生产接受。真实 solver、P6 和完整 P0–P9 仍待验收 | [本地验证计划](../../crates/axiom-ir/README.md#本地验证计划) · [离线批次记录](../records/2026-12-20-offline-verification-batch.md) · [P4-B v0.2 验收](../records/2026-12-20-p4b-lookup-join-validation.md) · [P4-B v0.3 验收](../records/2026-12-20-p4b-group-validation.md) · [管线与反例来源](../topics.md#verification-pipeline) |
| Evidence / Checker | v0.1 有受限离线消费。v0.2 已完成合成 AX-B01 的 P1 / P2、S1–S3、P4-A、五类 P4-B、attestation 历史与消费策略、结论聚合和三类结构化中止验收。真实结果的独立验收、M1 和公共读取待完成 | [独立复核来源](../topics.md#independent-checker) |
| 运行交付 | G0 两批逐块写入都在耗尽前触及期限，当前路径暂停。11 月交付的 L4 静态启动器已离线验收，兼容第七项内存事件的新版仅完成 L1 源码验证。L5 的 Mac 端已在模拟端点验证创建前的 daemon 身份读回、单批编排、中断恢复、终值计量和清理顺序，镜像与真实宿主仍待验收 | [运行与交付来源](../topics.md#runtime-delivery) · [身份读回](../records/linux-channel-l5-runtime-2026-12-05/lifecycle.md#创建前的端点身份读回) |
| 实验评估 | 三表示、两模型、四任务、72 个 trial bundle 已预注册。12 月 20 日完成注册预检，准备材料并通过 48 个 P0/P1 离线请求装配组合检查；`execution-lock.json`、真实 adapter、完整装置、正式模型与收益仍未验收 | [实验来源](../topics.md#evaluation) · [execution lock 预检](../records/2026-12-20-agent-experiment-execution-lock-preflight.md) · [材料准备记录](../records/2026-12-20-agent-experiment-materials-preparation.md) · [离线装配记录](../records/2026-12-20-agent-experiment-offline-assembly.md) |

独立 checker 的产品制品与动态基线沿用历史记录。M1 的旧包已完成源码级核验，独立证明数为 0。合成 AX-B01 v0.2 完整包的五类精确归因已有独立验收。旧 v0.1 与首题以外的一般归因仍待复核。跨仓交接见[开发计划](../development-plan.md#独立-checker-语义验收与跨仓交接)，group 义务版本边界见 [ADR 0009](../adr/0009-axiom-evidence-v0-drift-and-migration.md)。

工具 pin 为 Rust `1.97.1` / Rust 2024、Go `go1.26.7`、cvc5 `1.3.4`、Node.js `24.19.0`；身份和实际验收分别见[工具登记](../../contracts/toolchain-adapters-v0.1/README.md)、[payload 验收](../../contracts/toolchain-payload-acceptance-v0.1/README.md)。runtime policy `0.3` 仍为 `specified-not-implemented`，制品以[精确登记](../../contracts/checker-runtime-payloads-v0.1/README.md)为准。

## 近期顺位

2026-12-13 所有者确认优先推进 AX-B01 本机分析。前三项见[12 月 13 日验证](../records/2026-12-13-closeout.md#本机验证)，第四项于 12 月 19 日完成[本机限定验证](../../crates/axiom-ir/README.md#ax-b01-验证结果解释)，`06c3c97` 已提交契约、逐项观察与复核覆盖解释。12 月 20 日补齐双输出同键反例的目标级缩减和完整预览回归，完成 AX-B04 三候选的纸面 IR、成对输入和控制输入审阅，并以 P2 回归锁住非干扰与逐行保证的分离，随后为四题十二候选固定完整义务族数量，并完成 AX-B01 三候选的单候选离线清单、多候选批次汇总、独立交接核对与诊断宿主清单门控回归。后续见[下次开发顺位](#下次开发顺位)，验收标准见[开发计划](../development-plan.md#ax-b01-本地诊断与验证预览)。

| 顺位 | 开发内容 | 开发者能核对的结果 |
| --- | --- | --- |
| 1 | [具体错误诊断](../../crates/axiom-ir/README.md#ax-b01-本机逐行诊断)（本机限定已验） | 三候选已核对契约、表达式路径、订单键与原观察摘要。能区分净额不符与整行缺失，另用合成候选核对禁止出现的键和输出键查回输入失败 |
| 2 | [反例缩减](../../crates/axiom-ir/README.md#ax-b01-反例缩减)（本机限定已验） | 两个错误候选均从三行缩到订单 `a`，双输出的 `net_orders` 与 `net_copy` 也分别按完整目标 ID 缩到 `a`，多余行合成候选缩到 `c`，双输入合成案例经两轮缩到 `other` 的 `x`。保留原输入、来源与观察，删行后仅按直接输入重放，不声称最小性 |
| 3 | [本地验证预览](../../crates/axiom-ir/README.md#ax-b01-本地验证预览)（本机限定已验） | 三候选各按 P2 顺序列出 13 项义务。已核对四项结构材料、九项具体观察及可选计划绑定，九项实际结果仍缺 |
| 4 | [验证结果解释](../../crates/axiom-ir/README.md#ax-b01-验证结果解释)（本机限定已验） | 同输入核对净额、缺行与映射越界的修正，区分局部映射恢复和整图保证执行。同程序换输入时核对逐目标观察、查找分支与算术实例数。分列直接输入、合成 Evidence 和回执报告的依据、信任及三类覆盖 |

2026-11-10 确定的[两级验收目标](../axiom-pipeline-first-slice-dependency-review.md#收口顺序与两级出口2026-11-10)保持不变。AX-B01 仍须取得实际验证结果、装配完整 Evidence 并由独立 Checker 复核同一摘要，随后接通完整 P0–P9。本地诊断不产生实际求解记录，不改变 Evidence 五态或 P6 门控。

日常语义、编译与契约开发使用本机 macOS。Linux / Windows 宿主移植与兼容验收留到功能完善、准备正式发布并转入长期维护时开展。

宿主可用性在验证前实查。需要容器或模拟器时先核对授权、隔离范围和空间，结束或中止只清理本批资源，保留共享卷、原文件和已有模拟器。

[`.rax` 表面语法研究](../development-plan.md#surface-syntax)已完成四题三种候选写法的草案，并按现有 IR 与 P2 核对 [AX-B01 查键与筛选](../research/surface-syntax-examples.md#order-bindings)、[AX-B02 嵌套查找与连接投影](../research/surface-syntax-examples.md#customer-bindings)和 [AX-B03 分组与聚合](../research/surface-syntax-examples.md#usage-bindings)。仍限纸面设计，未实现翻译或验证等价性，不改变首题顺位和实验注册。

Rattle 已纳入长期技术对标。当前公开仓库属于有编译器、证明器、目标模型和示例的研究型工具链，仍标注 Research preview、未经安全审计且存在未闭合的源码翻译、平台、包管理和信任边界问题。按[进展追踪](../research/rattle-tracking.md)每四周复核一次，重大上游变化提前记录。该追踪不引入上游依赖，不改变 AX-B01 顺位、停止线或既有版本决策。

后置：通用 guest/runner 产品化、安装/更新与额外平台，非当前实际构建所需的来源链，新领域/IR 扩展，表面语法定稿与前端实现、SDK/IDE 与正式 Agent 实验。首条独立正向证明单列研究成果，不额外阻塞允许 attestation 的首个流程；独立复核仍必需，accepted-with-trust 不等于独立 proof，certificate-required 对缺支持材料仍拒绝。

项目所有者确认暂无可靠工时账，G0 已用人工时、可用预算和新增维护承接能力均未知。按[原计划](../query/solver-local-cvc5-control-plane-plan.md#投入维护与本批结束决定)，G0 单次路径决定建议最多投入 0.5 人日。G0 通过后的接线、负向资格和独立来源复核初估共 4–8 人日，置信度低，需按新宿主方案重估。

**运行准备暂停。** 保留[合成独立复核](../records/2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)和[无 Poly 候选 C1 接受范围](../records/2026-11-22-cvc5-no-poly-c1-acceptance.md)。仅在[恢复条件](#实际验证恢复条件)有新依据时复审，每批对应一项必需输入或一次路径决定。若无合格路径，记录决定人、具体缺项与恢复条件。失败不得自动追加取证链、提高资源上限、缩小声明容量或开放 native 旁路。真实求解仍须验收 Linux 隔离、硬资源限制与独立证据。

原 P1/P2/query 顺位见[历史快照](../records/status-before-planning-alignment-2026-11-01.md#下一步)。11 月 10 日规划确认不改变 ADR、IR/Evidence/fixture 原字节、候选接受或执行授权；下述记录提供证据与恢复入口。

### AX-B01 当前交付

[本机分析](../../crates/axiom-ir/README.md#ax-b01-验证结果解释)已覆盖原题三候选的逐行诊断、缩减、预览和修正对照。每侧 13 项义务中有 4 项结构材料、9 项本机观察，仍缺 9 项实际后端结果。直接输入的三类覆盖为 0/9、0/12、0/12。[双输出测试](../../crates/axiom-ir/README.md#双输出越界的分步修正)另用合成图区分局部恢复、整图恢复与剩余违反，未改动原题。双输出缩减回归分别绑定两条 `contract-guarantee` 目标，均从三行缩到 `a`，重建 24 项完整预览并确认删去 `b` 后只是不再检查该键。

AX-B01 的 P5 已有输入检查、宿主封套 v0.2 和同案公开回执。所有者已批准精确 Darwin arm64 release 制品及本机 macOS 27.0.1（26A434）宿主范围。受保护入口从仓库外独立受信配置读取接受摘要，实际七案通过独立规范字节重建、Schema 与 Rust 读回。本地 P5 工具为 `accepted`，P6 保持 `closed / p6-not-evaluated`。Evidence 和 P7 / P8 各自审阅。 [本机生产接受](../records/2026-11-07-ax-b01-p5-darwin-release-review.md#本机生产接受)

Evidence v0.2 的结构材料与合成回执已分批核对，不能替代真实后端结果或产品 payload 接受。按需追溯[分仓交接与早期准备](../records/2026-12-13-ax-b01-handoff-history.md)及[合成交接判定](../records/2026-11-22-ax-b01-checker-and-solver-path-review.md)。

<a id="下一步"></a>

### 接下来的事项

#### 下次开发顺位

**1. AX-B04 纸面研究与义务边界（本机限定已完成）。** [`.rax` 工单导出](../research/surface-syntax-examples.md#ax-b04)已分别定位逐行保证和非干扰契约，核对三种写法、三份 IR、完整契约 ID、义务数量、成对输入和只改内部备注的控制对照。`crates/axiom-ir/tests/obligations.rs` 现以回归测试固定四题十二候选的完整义务族数量，并固定 AX-B04 三候选中两类契约的独立目标及错误筛选候选的额外结构义务。`wrong-sensitive-filter` 与 `wrong-sensitive-priority` 的行为差异仍只属于静态读图和夹具推演，未启动前端实现或正式实验。[四题义务族回归记录](../records/2026-12-20-four-benchmark-obligation-family-regression.md)

**2. AX-B01 离线批次交接（本机限定已完成）。** `verification::batch` 现支持单候选 canonical manifest（`axiom-offline-verification-batch` v0.1）、多候选批次级汇总（`axiom-offline-verification-batch-summary` v0.1）及整批独立交接核对（`check_offline_batch_handoff`），并已接入诊断宿主 `StartupDeclarationPlan::from_offline_batch`。汇总固定 IR、P2、单候选清单摘要、结构材料数、请求数、四类本机重放观察计数，且把 `backend_result` 固定为 `missing`。AX-B01 三候选已有正例重建（39 义务 = 12 结构 + 27 待求解请求，25 未违反 / 2 违反）和空批、重复、重排、超限、跨候选错绑、请求/查询/清单/汇总变异拒绝回归。AX-B02 至 AX-B04 的 join、group 和双世界目标仍未进入 query / replay 支持集合，不生成占位清单或汇总。[离线批次记录](../records/2026-12-20-offline-verification-batch.md)

**3. AX-B02 `lookup_join` 具体目标重放 v0.2 与嵌套查找诊断（本机限定已完成）。** 所有者已按 [ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md) 批准 D1–D4 并冻结 [P4-B v0.2](../query/p4-concrete-target-replay-v0.2.md)。`radishaxiom-ir` 已实现显式 `ReplayProfile::MapFilterJoinV0_2`（`axiom-p4-map-filter-join-replay-v0.2`）、闭合 `join-match` 原因、逐左行可达性、双上游先 `left` 后 `right` 与双行上下文，并与扩展后的独立 Python 解释器逐字节核对 34 组用例（含 AX-B02 三候选 × 七组场景、复合/可选 `pairs`、左键重命名换序、连接内算术越界、双上游故障及诊断边界）及差一预算边界。本机逐行诊断已扩展支持嵌套 `match_option(lookup(...))` 枚举不符（`LookupEnumMismatch`）、缺行与缺关联输入（`MissingReferenceRow`），保持规范观察字节与用量不变并在敏感字段下返回 `Unavailable`；`reduce_witness` 在 `wrong-constant-tier` 基础 4 行上经两轮缩减到 2 行（`C1` + `O1`），在 `wrong-unique-match` 3 行上确认全部必要。既有 v0.1 冻结字节与 `lookup_join` 拒绝、`group` / 聚合拒绝及 `verification::batch` 边界均保持不变。[P4-B v0.2 验收记录](../records/2026-12-20-p4b-lookup-join-validation.md)

**4. AX-B03 `group` 与聚合表达式重放 v0.3（本机限定已完成）。** 所有者已按 [ADR 0036](../adr/0036-p4-group-concrete-replay.md) 批准 G1–G5 并冻结 [P4-B v0.3](../query/p4-concrete-target-replay-v0.3.md)。`radishaxiom-ir` 已实现显式 `ReplayProfile::MapFilterJoinGroupV0_3`（`axiom-p4-map-filter-join-group-replay-v0.3`）、`group` 节点、`group-conservation` 义务、`count_where` / `sum_where` 聚合表达式及 `matched_rows` 聚合越界见证，并与扩展后的独立 Python 解释器逐字节核对 21 组用例（含 AX-B03 三候选 × 五组手算区分输入、聚合越界与兄弟可达性、空 `aggregates`、`sum_where` 条件可达性、复合分组键与容量超限、上游依赖故障），另覆盖 5 组局部守恒/覆盖注入负例与七项差一预算边界。v0.1 / v0.2 冻结边界、v0.3 对 `exists_rows` 与 `noninterference` 的拒绝及 `verification::batch` 边界均保持不变。[P4-B v0.3 验收记录](../records/2026-12-20-p4b-group-validation.md)

后续若进入正式实验，须先按[研究计划](../research/surface-syntax.md#evaluation)单独登记版本、提示、评分、预算和停止条件，并完成[execution lock 预检](../records/2026-12-20-agent-experiment-execution-lock-preflight.md)、[材料准备记录](../records/2026-12-20-agent-experiment-materials-preparation.md)与[离线装配记录](../records/2026-12-20-agent-experiment-offline-assembly.md)列出的核对。当前不自动进入模型调用。

双输出缩减已完成本机限定验收。其结果仍只属于有限输入上的直接重放和解释，未产生 solver 结果、Evidence 或独立证明，也未声称缩减输入具有数学最小性。

[12 月 19 日日终回顾](../records/2026-12-19-closeout.md)记录逐笔提交、验证与未覆盖边界。[库存试读](../records/2026-12-19-stock-review.md#维护者体验)已结束，补充背景后的版本仅自动核对，尚未确认读者能否独立理解修正内容和结论范围。

#### 实际验证恢复条件

1. **AX-B01 离线请求交接已核对。** 三候选各有四项结构材料和九份后端请求。27 份查询与冻结摘要一致，合成身份下逐项通过宿主声明核对。取得实际核定的身份和预算后须从 IR 重建整批，再按授权范围选择目标。无新缺口时不扩展合成装置。 [验证入口](../../crates/axiom-ir/README.md#本地验证计划) · [宿主交接](../query/solver-execution-implementation-plan.md#验证计划与单目标启动声明) · [合成回执逐义务复核](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#后端回执逐义务覆盖复核)
2. **G0 维持暂停。** 原宿主保留分段候选。16 KiB 前段、近耗尽尾段、启动与收尾开销及目标卷峰值均待核定。保留两批现场，不重复原配置或追加外围取证。有新宿主或时间依据且能说明投入上限和维护承接时，再复核原容量、60 秒期限、块和 inode 硬限、写别名、冻结、失联独立终止及只读回查方案。修改约束须另审，实际执行仍需单次授权。 [准入评审与暂停决定](../records/2026-12-13-ax-b01-g0-block-segmented-v2.md#实际准入评审与暂停决定) · [原宿主与工作期限复核](../records/2026-12-13-ax-b01-g0-block-segmented-v2.md#原宿主与工作期限复核)
3. **取得首题实际结果并独立复核。** G0 通过后按 C3–C5、E0、E4–E6 的既定顺序和各自授权推进，保持原容量及 128 MiB / 6 s。C3 对照[离线符号关系](../query/solver-cvc5-no-poly-offline.md#editline-静态归档符号核对)核实实际链接，特别是引用 `libmd.a` 符号的 `libbsd.a` 成员是否被抽取。AX-B01 的 9 项后端实际结果和 4 项结构支持齐备后，由独立 Checker 对同一份 Evidence 摘要逐项核对 13 项核心义务、目标归因和剩余信任。L5 和 P7 仅在各自镜像或宿主条件有新依据时恢复评审，P7 实际执行仍受 P6 门控。

#### L5 身份读回和日志恢复

固定 Docker CLI 29.8.2 在同一批次的临时 Unix socket 上只读查询 daemon ID。匹配的完整 CLI 回执同步后，模拟端点收到本批唯一一次创建。缺失、歧义、截短、不符、超时、CLI 错误和身份回执未完整写入时均观察到零次创建。新版登记可只读恢复完整身份回执，旧版继续按原范围读回。 [模拟端点验收](../records/linux-channel-l5-runtime-2026-12-05/lifecycle.md#创建前的端点身份读回)

日志恢复会从完整回执和结束时间复核 90 秒截止，涵盖移除回执已到但缺席仍未确认的情形。版本 1 和 2 的边界回归均通过。 [截止读回](../records/linux-channel-l5-runtime-2026-12-05/lifecycle.md#恢复时复核批次截止)

Mac 交付源通过调用方独立核定的 ELF 和验收回执两项摘要进行只读核对。显式摘要路径已用留存 L4 复跑，实际批次的交付源独占和 daemon 侧挂载仍待确认。 [交付源读回](../records/linux-channel-l5-runtime-2026-12-05/host-mounts.md#按指定的-l4-交付读回)

真实诊断路径复核结论为**等待**。固定镜像仍缺发布者授权与签署正文。六份旧制品回执和文件的摘要已重核。F2 完成时钟和清理修复后，53 项旧来源绑定中有十项字节变化。收到可核定的新材料后先复审镜像，再按精确输入重建及验收新版启动器，复核宿主资格与单次执行授权。 [路径裁决与剩余工作](../records/2026-12-08-linux-channel-l5-path-review.md)

#### G0 块耗尽验收与后续前置条件

1. **G0 块耗尽与独立只读回查仍待验收。** `g0-block-timing-01` 的 8 个完整检查点确认至少 7,168 个成功步。最后一个检查点经过 59.248 秒，其中来宾 `fsync` 占 59.046 秒（99.66%）。触及 60 秒期限时仍有 7,473 个可用块。两批写入登记均已消耗，暂存样盘和串行帧已保留。 [诊断结果与停止决定](../records/2026-12-03-ax-b01-g0-block-timing-review.md#单次计时-vm-结果2026-12-05) · [原始串行帧回执](../records/2026-12-05-ax-b01-g0-block-timing-01-write-receipt.json)

   `g0-block-segmented-01` 仅作离线候选。私有 v2 前 48 MiB 每步 16 KiB，尾段每步 4 KiB。回执按批次绑定工作进程摘要和两段成功步数，保留全程 4 KiB 的 v1。写入循环和记录器已补截止检查。到期首错保留诊断，拒绝发布。修正后的启动包重复构建一致，未签名宿主入口仍在登记前拒绝候选。离线读回已区分计时和耗尽批次，核对发布前留证预算及各区间计时。原诊断结果不变。G0 维持 `evidence-insufficient-stop-before-wiring`，C3 继续受阻。 [v2 截止与验证](../records/2026-12-13-ax-b01-g0-block-segmented-v2.md#截止边界修正与离线验证) · [诊断与耗尽读回](../records/2026-12-13-ax-b01-g0-block-segmented-v2.md#计时诊断与耗尽回执的离线核对) · [合成预算与反例](../records/2026-12-03-ax-b01-g0-block-timing-review.md#合成预算与反例) · [退出码复核](../records/2026-12-02-ax-b01-g0-storage-exhaustion-review.md#工作进程退出码复核)

2. **L5 真实诊断仍暂缓。** 16 个已签名 APK 和固定镜像的 514 条路径已比对。三个发布索引均绑定平台 manifest，仍缺能关联该摘要或其父索引的发布者授权与签署正文，镜像维持 `not-accepted`。旧 L4 遇到七项全零的 `memory.events` 退出 125，修订版用于 L5 前须重新审阅输入并完成 L3 / L4。真实实例的有效 seccomp、UID 65532 读取 `children`、宿主挂载来源及交付目录独占仍待核对。单 CID 可写快照的基线和终值不能覆盖 daemon 元数据、inode 和峰值。模拟端点完成清理顺序验证，真实清理仍待单次执行回执。 [镜像与宿主复核](../records/2026-12-05-linux-channel-l5-execution-review.md) · [采集器版本与交付源](../records/linux-channel-l5-runtime-2026-12-05/host-mounts.md) · [宿主 seccomp](../records/linux-channel-l5-runtime-2026-12-05/host-seccomp.md) · [存储计量边界](../records/linux-channel-l5-runtime-2026-12-05/storage-accounting.md)

#### AX-B01 Evidence v0.2

本仓离线入口按包外 request 和 batch 摘要读回交接包，核对原件、实际缺件和回执。后端接受回执须绑定 Evidence 与 IR 原件，逐义务核对目标、支持制品和信任引用，并按核心义务状态核对程序结论及所列目标。15 份固定合成回执均保持原判定。 [合成回执读回](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#合成交接回执读回) · [后端批次回归](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#后端批次与回执范围回归) · [逐义务覆盖](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#后端回执逐义务覆盖复核) · [原件与结论绑定](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#后端回执的原件与结论绑定)

**资格和实际结果齐备后恢复 M1。** AX-B01 correct 九项后端实际执行须覆盖相应制品、宿主和目标。以实际结果和 trust 装配全部 13 项核心义务，取得绑定新 Evidence 原始与文档域摘要的独立结果。再按 ADR 0009 补 M2 group 与 M3 旧历史的迁移、版本拒绝矩阵，进入公共读取审阅。P6 保持 `closed / p6-not-evaluated`。 [M1 阻断与恢复](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#阻断与恢复顺序) · [ADR 0009](../adr/0009-axiom-evidence-v0-drift-and-migration.md)

#### P7 的发布元数据与宿主前置

Node.js `24.19.0` 官方摘要清单已按版本公布的发布密钥验签，七个登记条目均逐字匹配。本机 macOS `26A434` 的合成探针对三种内存 `rlimit` 请求均返回 `EINVAL`。P7 选型暂缓，恢复需具名宿主提供符合现行契约的 OS 强制依据，或由所有者单独评审逐次 guest 的资源计量域与授权范围。宿主确定后再限定精确归档验收，真实 P7 仍受 P6 门控与具体执行授权约束。 [探针结果与恢复条件](../records/2026-12-08-ax-b01-p7-preflight.md#p7-宿主选型结论)

#### Solver 与运行交付

共用证据基线：**500 / 500 文件、691,605,464 bytes** 已取得并独立复核。172 包内容、copyright 路径及 101 `.dsc` 关联已核对。历史三角色签名与五负例按有限信任范围通过，旧失败保留。20 个短时验签容器均已退出并删除，验签宿主的限定接受仅适用于该验签批次。C2 已交付离线配方、布局与事件检查，`build_ready=false`。原启用 Poly 候选的 C1 仍为 `not-accepted`。 [SDK 输入审阅](../records/2026-10-23-cvc5-c1-input-review.md) · [LibPoly 剩余许可缺口](../records/2026-10-23-libpoly-upstream-clarification-draft.md)

唯一待审路线为固定版本 cvc5 `1.3.4`、Linux AArch64 glibc Production 静态 CLI、`USE_POLY=OFF`。固定输入及其许可范围已获 C1 限定接受，用于本地诊断。诊断启动器已完成 L3 构建与 L4 离线验收。solver 的 C3 构建仍等待 G0 的存储硬限、冻结与独立终止资格，以及该批执行授权。E0/E4/E5/E6 继续按序。 [C1 接受记录](../records/2026-11-22-cvc5-no-poly-c1-acceptance.md) · [候选离线入口](../query/solver-cvc5-no-poly-offline.md)

已从固定 SDK 原包核对四个 Editline 相关静态归档的 141 个对象，记录 `libedit.a` 对 tinfo、libbsd 以及 `libbsd.a` 对 libmd 的跨归档符号关系。C3 仍须核对实际 pkgconf、链接顺序与成员抽取。 [静态归档核对](../query/solver-cvc5-no-poly-offline.md#editline-静态归档符号核对)

1. **原启用 Poly 的候选保留暂停。** 若未来重新审议该候选，须取得 LibPoly 固定版本的许可澄清后再作 C1 接受审阅。 [历史核对](../records/2026-10-23-libpoly-license-history.md)已收敛为整体许可冲突、Polyxx 覆盖与旧 `open_memstream.c` 来源授权三项；[issue #113](https://github.com/SRI-CSL/libpoly/issues/113)已按 10 月 27 日明确授权发送。后续依据须适用固定提交并覆盖这些缺口；不重复查同一历史、下载已匹配材料或把风险接受写成许可事实。未安排自动轮询，不自动追加消息。
2. **L3 构建与 L4 离线制品验收完成。** `cf49e07` 的真实 v0.2 root、五份 sidecar 和外部摘要通过独立复核。单次包装器退出 0，快照前后两次通过 `xcrun` 守卫，四个编译单元及链接完成，观测峰值 120,829,772 bytes。ELF 为 6,263,080 bytes，SHA-256 `a888541af00efe30f85ef4222f2914266d864d156045fc28dde90b45caaccbcc`。两轮失败回执和日志保留于本机忽略的 `.tmp/linux-channel-build-l3-01/records/` 和 `.tmp/linux-channel-build-l3-02/records/`。 [输入限定信任](../records/2026-11-22-linux-channel-l3-limited-trust.md)

   L4 核对了静态 AArch64 ELF、内嵌 root / 正文、启动与失败分支、329 个归档成员及对应许可材料。三个编译器临时对象沿用实测 argv、链接 trace 与 map 或抽取关系的关联，原始对象字节未留存。单文件 `runtime/` 与 `records/l4-acceptance.json` 位于本机忽略的 `.tmp/linux-channel-delivery/<ELF-SHA-256>/`。 [交付边界](../query/solver-linux-channel-build-and-delivery-plan.md#交付一个只读-runtime-目录)

   AX-B01 专用 Linux AArch64 虚拟机的首启配置对象已通过离线校验。`_raxcg0`、同名组（UID/GID `850`）、受保护路径和三个固定制品已部署。在 macOS `26A434` 上，一次性入口将进程组降至 `[850]`，四个额外组的样本读打开均被拒绝，原签名启动器的 `--preflight-paths` 退出 0。同日的一次无盘首启返回 `boot-report-confirmed`，同一实例已停止且串行通道读到 EOF。随后第二批样盘完成制备，新的读回实例只读挂载了两个 ext4 分区，宿主核对封盘副本后生成 `read.ok`。G0 维持 `evidence-insufficient-stop-before-wiring`，块与 inode 硬限、写别名和独立终止仍待验收。 [G0 宿主决定](../records/2026-11-22-ax-b01-g0-linux-host-decision.md) · [Alpine 发布验签](../records/2026-11-22-ax-b01-g0-alpine-release-signatures.md) · [无盘首启制品与离线复核](../records/2026-11-22-ax-b01-g0-diskless-first-boot.md) · [宿主验收结果](../records/2026-11-29-ax-b01-g0-credential-preflight.md#宿主验收结果) · [单次首启结果](../records/2026-11-29-ax-b01-g0-first-boot-result.md) · [样盘读回结果](../records/2026-11-29-ax-b01-g0-storage-02-read.md)

   L5 已复核 514 项相对路径、16 个包和 L4 的 83 项绑定文件。10 份配方的 139 项 SHA-512 输入已有 100 项按字节匹配，上一批为 38 项。全部 16 个 APK 与同版发布索引已验签，包载荷、成像变换和安装状态文件已对回固定镜像，固定摘要的 OCI 发布者签署身份仍未建立，镜像为 `not-accepted`。 [OCI 签署回执](../records/linux-channel-l5-runtime-2026-12-05/oci-signing.json) · [执行文件复核](../records/linux-channel-l5-runtime-2026-12-05/README.md) · [包来源缺项](../records/2026-12-05-linux-channel-l5-source-review.md#16-个安装包的来源与许可缺项) · [L5 单次执行决定](../records/2026-12-05-linux-channel-l5-execution-review.md)
3. **F2 已完成时钟与描述符清理回归。** 准备、监督和 cgroup 采样共用绝对期限与时钟基线。暂存描述符清理保留首错和每次关闭错误，clone 成功后出现关闭错误仍按已记录的 pidfd 尝试终止并回收。AArch64 调用约定和 FD 交接已完成有限静态复核，目标工具链、outer setup policy、精确实例读回和 Mac adapter 接线仍待核对。Linux 目标构建、实际 syscall 与真实负向矩阵按各自资格及授权验收。 [清理回归](../records/2026-11-07-linux-channel-l3-input-acceptance-review.md#f2-暂存描述符的失败记录)
4. **条件闭合后按原顺序进入实际路径。** C1 与构建环境资格闭合后，按[C3–C5](../query/solver-cvc5-build-candidate-plan.md#批次占用授权与停止线)先构建依赖、审阅实际 ABI / Editline 有序闭包和 manifest，再配置 / 构建主目标；C4 决定 E0，实际 E4 通过后才进入 E5 的最多八份校准，随后单独评审 E6 的一次精确 wrong-add guarantee 尝试。保持原容量、128 MiB / 6 s 和旧四版字节 / 拒绝，不因不足增限或绕过门禁；这仍不等于完整 P0–P9 / Evidence / 独立 checker 验收。

### 暂缓工作与恢复条件

| 工作 | 保留状态 | 恢复条件 |
| --- | --- | --- |
| headers / GCC / Binutils 等新增来源取证 | 原包、失败与本机留存不动；[来源状态表](../checker-runtime-guest-source-build-review.md#rust-配方剩余输入状态)继续报告未闭合部分 | 指定真实构建 / 执行目标确实需要该输入，先提交有投入上限及结束决定的精确补证范围，再取得必要授权 |
| guest / runner 产品化与公共迁移 | ADR 0013–0015 有效，Darwin payload 保持 inactive；来源、容量、签名和许可尚未完整验收 | 重核成本与维护能力，明确最小批次及实际负载验收，分别完成工具 / 公共迁移 / 外部执行前置 |
| 备份增量与转移 | 后续批次有本机留存，异盘恢复未确认，见[日终材料状态](../records/2026-09-16-closeout.md#本机材料与外部影响) | 作为独立恢复任务指定目标与范围，不作为 P1 开工前置，不删除原材料 |

musl / MPFR / MPC / GMP 的既有限定来源决定保留；headers 的 GitHub 元数据报告 unsigned 且无签名载荷，GCC / Binutils 强认证缺口继续阻断相应产品构建，不能由暂缓任务解释为已接受。

已确认的 8,000 行自有新增生产 TCB 预警线、最多 10 人日合成装置投入及每周 4 小时维护预算见[产品化责任](../checker-runtime-productization-dependency-review.md#许可证与维护责任)。没有实际工时账，不声称已超支或仍有足够余额；恢复前先说明实际投入、剩余估算和唯一负责人的承受能力。一次取证失败后保留结果并决定停止、改选或另立信任决策，不自动串接下一条来源链。

Checker 语义线的目标归因、同域泛化与独立证明链仍待独立验收；不因本仓优先级调整自动授权跨仓工作。正式 Agent 实验、表面语法定稿与前端实现、SDK / IDE 与平台扩张仍后置。

## 当前停止线与待决策

- ADR 0027 与 query v0.5 / P4-A v0.2 已 Accepted，A–C 已完成本机组件验收。保持原容量、旧 profile 字节及 1 MiB；不启动真实 solver，不 push。紧凑字节与有限比较不代表实际求解、运行资源资格或证明。
- ADR 0028 D1–D3 与执行层设计范围已 Accepted；E1–E2 已完成纯组件与模拟验收，并已[核对捕获事实与 P4 交接](../records/2026-10-17-solver-simulation-validation.md#捕获事实与-p4-交接复核)。真实适配与运行资格尚未闭合。cvc5 Linux arm64 ZIP 静态检查通过但未 accepted，OrbStack 宿主仅选为候选；完整依赖 / 许可证、固定加载与能力限制、128 MiB / 6 s 资格尚未闭合。准备授权不扩大为安装、构建镜像、容器探针、solver 执行或系统配置。
- ADR 0029 D1–D3 已 Accepted；E3 离线组件已验收。ADR 0030 D1–D3 已 Accepted；F1 / F2、C0 与后续 C1 / C2 离线改动已提交。无 Poly 候选的 C1 固定输入已限定接受，原 Poly 候选的 LibPoly 许可、两条路径的构建宿主、实际配置 / 链接输入与运行资格仍未闭合。不得用布局或事件检查宣称 SDK 已组装，也不得用 PID 1 / timerfd 的纸面方案宣称失联回收或 6 s 资格；不能以 USER_NOTIF 检查不可信 pathname 后放行。真实路径继续受 E0、ABI 审查、实际资格及精确执行授权约束。
- 精确 CLI 补证保持系统库和实际构建输入缺口，不因固定配方、许可文本或 CI success 转为 accepted。日志 403 路径停止，不自动申请上游管理权限、联系发布者、换工具或展开全工具链取证；执行层按 E0–E6 清单分别收口。
- P1、限定 P2 与 P3-A / B / C / D / E / F 已完成本机组件验收；完整生产阶段尚未验收。P3 进一步扩展须明确目标范围；新 IR / P2 / query 不能配给旧 Evidence 结果，完整 Evidence v0.2 仍须按 ADR 0009 补齐。
- P4-A 按 ADR 0025 已完成本机组件验收；没有真实 cvc5 校准。纯 parser / 世界候选不认证响应来源，不产生 attempt、反例或 Evidence 五态；旧四版 AX-B01 stdin 尺寸拒绝保持，新 v0.5 已通过字节门槛。
- P4-B 的 `target-violated` 只表示 WF / 全部 Pre 成立的这一有限输入违反精确目标；`target-not-violated` 不是普遍证明。资源、绑定和格式错误不产生部分成功制品；本仓 strict 重建不等于独立 checker。
- Darwin payload 保持 `registered-inactive`、`NativeIsolationStatus = RequiredNotProven`。不能重标为 Linux，也不能静默将 native spawn 转为虚拟执行。
- 产品隔离继续遵循 ADR 0013–0015；不启用 native best-effort、root broker、URL boot 或 warm VM fallback，不自动放宽 memory / deadline。
- 来源接受、fetch / install、payload 执行、公共迁移、生产签名、qualification、激活和远程写入仍分别处理；历史授权不延续。
- 规范、IR / Evidence、被绑定 ADR 与实验原文字节不因整理改动。新义务、非空性或公共格式须单独审阅，Evidence v0.2 保留 ADR 0009 要求。
- 表面语法、公开 CLI / SDK、安装路径与最低支持矩阵尚未冻结；测试、结构检查、attestation 与独立 proof 分别报告。

## 验证入口与本次审阅

原逐批测试、失败和环境记录保留于[验证快照](../records/status-before-planning-alignment-2026-11-01.md#验证入口与本次审阅)。L3 实现验证见[实现记录](../records/2026-11-01-linux-channel-l3-implementation.md)。各批测试数按当时执行范围解释。 [12 月 5 日 G0 与 L5](../records/2026-12-05-closeout.md#交接复核) · [12 月 8 日日终复核](../records/2026-12-08-closeout.md#代码与文档复核) · [12 月 13 日代码与文档复核](../records/2026-12-13-closeout.md#代码与文档复核)

仓库级契约、生成一致性与文本检查：

```bash
./scripts/check-repo.sh
```

日常 PR 的 Rust 命令在标准 Linux amd64 runner 上使用显式工具链。PR #8 首跑有三项 Darwin Store 用例在 Linux 失败，`Candidate Quality` 随之失败。`7477af5` 修正平台断言后，四个 job 全部通过，Linux Rust 测试 job 用时 18 分 25 秒。PR 已用 `50d4703` 合入 `master`，该合并提交已快进回流至 `dev`。 [失败传播](https://github.com/laugh0608/RadishAxiom/actions/runs/48045162345) · [通过记录](https://github.com/laugh0608/RadishAxiom/actions/runs/48045967594) · [PR #8](https://github.com/laugh0608/RadishAxiom/pull/8)

```bash
cargo +1.97.1-x86_64-unknown-linux-gnu fmt --all --check
cargo +1.97.1-x86_64-unknown-linux-gnu clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-x86_64-unknown-linux-gnu test --workspace --all-targets --locked --offline
```

[PR #9](https://github.com/laugh0608/RadishAxiom/pull/9) 四项检查通过，合并提交 `2918186` 已回流至 `dev`。原配置下 [Linux amd64 测试任务](https://github.com/laugh0608/RadishAxiom/actions/runs/50448283470/job/155660327602) 耗时 19 分 23 秒，其中 IR 单元测试 677.42 秒、查询集成测试 369.09 秒。12 月 19 日调整仅作用于测试步骤，保留全部目标、调试断言、溢出检查和 20 分钟上限。下一次 PR 需核对 Linux 上的编译、两项主要测试及任务总耗时，确认 `Candidate Quality` 聚合结果。

`b717aec` 的优化前后对照使用 macOS 27.3 arm64、Rust 1.97.1，将上面测试命令的工具链替换为 `1.97.1-aarch64-apple-darwin`。调整前后均有 609 项通过，1 项旧材料导出按配置跳过。IR 单元测试从 435.41 秒降至 88.24 秒，查询集成测试从 304.93 秒降至 18.88 秒。新配置从空 `CARGO_TARGET_DIR` 起共 153.90 秒，含编译 40.69 秒。两轮编译缓存不同，仅比较测试目标用时。

[12 月 19 日日终回归](../records/2026-12-19-closeout.md#本机验证)核对了 `7a26ac7` 的完整工作区。在同一 macOS 工具链上，`--workspace --all-targets` 通过 708 项，忽略 2 项显式导出，另跑 `--workspace --doc` 通过 3 项。早先的 609 项用于比较测试配置，两批源码和测试数量不同。

Linux ARM64 musl 默认功能的测试代码改用目标平台的 `c_char` 读取 C 字符串。下列命令在 macOS arm64 上通过全工作区交叉 Clippy 和测试程序链接。该程序未在目标机运行。两个测试文件计入 Linux 通道的 53 份源码输入，已重新核对离线导出和合成报告。旧构建回执仅对应原源码，专用 `linux-channel-entry` 仍需单独核定编译输入。

```bash
cargo +1.97.1-aarch64-apple-darwin clippy --workspace --all-targets --target aarch64-unknown-linux-musl --locked --offline -- -D warnings
lld="$(rustc +1.97.1-aarch64-apple-darwin --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin/rust-lld"
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="$lld" cargo +1.97.1-aarch64-apple-darwin test \
  -p radishaxiom-solver-bootstrap-linux --lib --target aarch64-unknown-linux-musl --no-run --locked --offline
```

涉及 Darwin Store、Checker 的 Darwin 持久化或进程恢复时，在已验收的本机 macOS arm64 环境复跑原生测试，并在 PR 登记实际宿主和结果。 [Darwin 文件系统审阅](../checker-runtime-darwin-filesystem-review.md)

```bash
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-checker-runtime -p radishaxiom-checker-runtime-darwin-store --all-targets --locked --offline
```

本机命令以工具和依赖已安装为前提。

## 按需阅读

- [产品定义](../product-definition.md)、[开发目标与验收计划](../development-plan.md)
- [文档索引](../README.md)、[ADR 索引](../adr/README.md)、[机器契约索引](../../contracts/README.md)
- [协作与执行](../governance/agent-collaboration.md)、[仓库治理](../governance/repository-governance.md)
- [Darwin 强隔离审阅与历史观察](../checker-runtime-darwin-hard-isolation-review.md)
- [原状态与实施流水归档](../records/status-through-2026-09-03.md)

---
maintenance: living
status: blocked
statusNote: 已划定本地诊断的接受范围，仍缺实际制品、独立对账和接受决定
---

# E0 求解器制品接受计划

2026-12-25。E0 确定**哪一份可执行文件可供哪种用途**。相同制品和构建信任条件下，保留一份可独立复核的来源材料。每次使用仍须核对实际字节、适用范围、当前资格与授权。本计划没有接受任何 cvc5 制品，也没有开放新的机器入口。下载、安装、构建及执行均须单独授权。

## 用途与复用

| 用途 | 可沿用的材料 | 还须取得的决定与证据 |
| --- | --- | --- |
| 本地诊断 | [C1](../records/2026-11-22-cvc5-no-poly-c1-acceptance.md) 仅接受固定输入。C3 受控构建后由 C4 独立核对产物 | 所有者按下文决定 E0。通过后还要验 E4 宿主和实际装载，分别授权 [E5 至多八份校准和 E6 一次原容量错误候选诊断](solver-execution-implementation-plan.md#e6-scope)。不产生 Evidence 或证明 |
| AX-B01 真实 Evidence | 同一制品可引用原输入、构建、组成与许可材料，无须仅因用途变化再编译 | 按新用途增量复审 **C1 和 E0**，明确扩围依据、允许范围与排除项。新决定另存，重建请求。另审实际宿主、来源版本、执行授权与完整历史。[第一出口](../evidence/ax-b01-delivery-plan.md)仍需原容量 `correct` 九项实际结果、四项结构支持与同摘要分仓复核。诊断结果不能补项 |
| 对外交付 | 只引用与交付物一致的来源和组成事实 | 按[许可策略](../licensing-strategy.md)核对实际随附的 CLI、库、镜像、SDK 或含工具原件的 Evidence，逐项确认声明、对应源码、可重链接材料和例外适用性。前两种用途均不授予分发资格 |

归档、成员、平台、配方、工具链、可访问输入、构建宿主或信任前提变化时，旧决定不自动覆盖变更后的对象，须复核受影响的身份和资格。仅执行宿主变化时重审 E4 和相关校准，核对 E0 适用性。缺材料、冲突或无法确定用途均不得放行。

## 从来源到接受决定

当前只评估[无 Poly 候选](solver-cvc5-no-poly-offline.md)。固定 cvc5 `1.3.4`、Linux AArch64 LE、glibc/GCC、Production 静态、non-GPL、Editline、`USE_POLY=OFF`。构建先过 [G0](solver-local-cvc5-control-plane-plan.md#g0-scope) 和实际环境验收，再单独授权 C3。以下各项沿用 [ADR 0031](../adr/0031-local-cvc5-build-provenance-boundary.md) 的保证范围。

1. **核对来源。** 绑定 C1 原件、配方、补丁、全部可访问输入、阶段输出和构建控制记录。列明受信任的编译器、SDK、控制面与内核，分别记录签名已验、未验及其适用范围。保留工具观察的覆盖限制。无需递归重建 GCC、完整追踪每次系统调用或强制第二次构建，不能据此宣称可复现。
2. **核对组成。** 独立从冻结原件复算长度和 SHA-256，按实际配置、生成来源、头文件、对象、有序链接命令、响应文件、map 和 trace 双向对账。分清可访问、观察到使用、实际抽取的归档成员，逐项绑定来源、许可及归属。核对 strip 前后 ELF、架构、入口、段权限、解释器与动态加载限制，列出运行时可能需要的能力，交给 E4 验证。未知组成或冲突即停。[产物与验收清单](solver-cvc5-build-candidate-plan.md#从输入到新-bytes-的留证与验收)
3. **封存一份本地工具归档。** [冻结配方](../records/solver-cvc5-no-poly-2026-11-22/offline-build-recipe.json)的末段只列出 strip 前后 ELF 的生成与检查。待最终 ELF 冻结并核对后，计划单独封装一份只含选定 CLI 与必要许可、归属材料的本地归档。重开归档，逐字节核对唯一指定成员与已核 ELF。另存清单和接受决定，保留全部构建证据。不得冒用发布包身份。格式、路径、封装工具与实际打包另审，不改写 C1 配方。
4. **登记决定。** 拟用独立版本的私有记录绑定规则版本、工具和平台、来源与构建信任、组成及许可清单、归档与成员身份、独立复核依据、决定人、用途和排除项。调用方在生产者之外固定获准记录的原始摘要。记录不含自身摘要，也不反向引用将来使用它的请求。没有实际字节时不填占位摘要。

### 来源备选

[原发布 ZIP](../adr/0030-solver-bootstrap-ffi-and-build-provenance.md#d3e0-公开来源不足时的下一候选)仍为 `not-accepted`。若发布者提供绑定精确 CLI 的系统库与实际依赖证据，可按 [B1–B3](../records/2026-10-17-cvc5-cli-dependencies.md#剩余缺口与有界接续)另审，满足同等身份、组成与许可要求后可省去自建。仅版本、发布摘要、通用配方或同平台包清单均不足。当前不并行推进两条路线。

旧含 Poly 候选仍暂停。上游在 [PR 123](https://github.com/SRI-CSL/libpoly/pull/123) 合入的[许可说明](https://github.com/SRI-CSL/libpoly/blob/0f99e0ab61e736349c24c6040d43cd8de0eee387/LICENSING.md)中明确，LibPoly v0.2.1 及其 Polyxx 封装适用 LGPL-3.0-or-later，同时保留第三方条款。上游区分了 memstream 实现与旧版开头注释，未追溯授予旧注释权限。此澄清不改变已选输入。

<a id="identity"></a>

## 三份原件如何交接

| 原件 | 独立核对与绑定 |
| --- | --- |
| 完整工具归档 | 独立核对整包长度，P4 `tool.payload_digest` 绑定整包原始 SHA-256。不能填裸 ELF、源码或 SDK 摘要 |
| 归档内 CLI | 指定成员路径、长度和原始 SHA-256 对回最终 ELF。执行时再核实际装载字节，真实 Evidence 的工具原件须对回该文件。CLI 与归档摘要必须不同 |
| 精确接受记录 | 核对外部指定的记录原字节、长度、用途及全部引用。P4 `tool.acceptance_record_digest` 绑定该记录。扩围决定变化时重新绑定，禁止向旧请求回填 |

沿用 [P4 工具字段](p4-request-response-model-v0.1.md)与[后端身份关系](../../crates/axiom-ir/src/evidence_review/backend/source.rs)。[旧八份接受记录](../../contracts/toolchain-payload-acceptance-v0.1/README.md)、登记生成器、[模拟入口](solver-diagnostic-simulation-v0.1.md)及 v0.2 合成包保持原样。真实接受类型和读取规则另审，不能靠字段形状、生产者自报或模拟标签授予资格。

**实施时的最小回归。** 同一受审归档按获准用途重复复核须一致。分别拒绝换成员、等长换件、重复路径、归档与 CLI 互换、遗漏链接成员、变更许可、重算摘要后擅改用途、诊断记录用于真实批次、换宿主沿用旧资格。另验缺件或预算不足时不启动，旧记录和模拟结果逐字节不变。

<a id="readback"></a>

## 从请求追到独立读回

2026-12-25 核对主仓 `362052b` 与 RadishAxiomChecker `1c74bef`。下表的外部依据是实物到位后必须满足的条件。目前只能在合成材料上核对各处声明是否一致。

| 原件及外部依据 | 请求与启动 | 按次核对的依据和缺口 |
| --- | --- | --- |
| 归档。封装方保留整包，C4 复核方独立复算长度和摘要，调用方按获准记录固定 | [P4](../../crates/axiom-ir/src/solver/request.rs) 的 `tool.payload_digest` 对应 [E1](../../crates/solver-diagnostic-host/src/plan.rs) 的 `archive_raw_digest`。F1 通过整个请求的摘要间接绑定 | `capture.launch.archive` 指向 `tool-archive`，与本次 P4 对照。无 Poly 成品尚未封装，路径、格式、整包字节数待核 |
| CLI。C4 复核方重开归档，按唯一成员路径与冻结 ELF 逐字节核对，执行端另留装载事实 | P4 无单独 CLI 摘要。[模拟身份](../../crates/solver-diagnostic-host/src/identity.rs)分别读入归档和 CLI，记录 `cli_member` 及每件长度、摘要。计划另存 `cli_raw_digest` | 从 execution 的 tool ID 查 `tools[].definition.artifact`，与 `capture.launch.cli` 的 `tool-executable` 对照。监督器也用此格式。尚缺成员实际长度、归档内对应关系、装载字节和加载闭包 |
| 接受记录。所有者裁定用途，调用方在生产者之外固定获准记录的原始摘要，复核方检查全文及引用 | `tool.acceptance_record_digest` 对应 E1 的 `acceptance_raw_digest` 和 [F1](../../crates/solver-diagnostic-host/src/bootstrap_start.rs) 的 `cli_acceptance`。后者指记录，不指 ELF | `capture.launch.acceptance` 指向 `tool-acceptance`，与本次 P4 对照。未取得新记录正文、长度、引用清单及用途决定。诊断许可不得转用到真实批次 |

**独立性。** F1 只核启动声明与查询，E1 是单独的模拟路径。[主仓读回](../../crates/axiom-ir/src/evidence_review/backend/source.rs)按包外批次摘要核对有序调用、请求及 capture。分仓调用方另给交换请求、契约和适用的批次摘要。[独立读取器](https://github.com/laugh0608/RadishAxiomChecker/blob/1c74bef5365438a1206f1c9a6c5b8ea13d6feb6b/internal/bundle/v02.go)按清单预检、读在场原件、验长和验摘要。[完整语义路径](https://github.com/laugh0608/RadishAxiomChecker/blob/1c74bef5365438a1206f1c9a6c5b8ea13d6feb6b/internal/bundle/v02_replay.go)对适用的完成和截止中止核对三项关系。交换入口没有独立的真实 E0 决定输入。以上检查不能确认归档内容、实际执行或授权有效性。

**计量。** 按[导出方法](../records/2026-12-23-ax-b01-delivery.md)复跑后端测试 46 项，60 份机器文件一致。按[固定指纹](../evidence/evidence-v0.2-machine-contract/independent-check-v0.2/handoff-fingerprints.json)读回 `attestation` 的 101 件、5,738,838 字节。逐件复算长度和 SHA-256，沿九条调用逐次核对上述三项，均共用下列合成内容。其余五种启动材料合计 95 字节。真实交付另计监督器、依赖、宿主、执行策略和资格材料，不能将合成长度套入[真实预算](../evidence/ax-b01-delivery-plan.md#budgets)。

| 合成内容 | 字节 | 原始 SHA-256 |
| --- | ---: | --- |
| archive | 37 | `7c88f13de4f6c5b31a3fb8a1d639071a364e1ff1318017864b39015e2f83cd7b` |
| cli | 27 | `b3550b8fa4b32577dea1ebd135b4eb11b321407ed6ef724a41fdcfa16492a9fc` |
| acceptance | 35 | `0ec483d340c794adf081f4ec5097a88e38707f870a5a7783b165f1476b0f53ec` |

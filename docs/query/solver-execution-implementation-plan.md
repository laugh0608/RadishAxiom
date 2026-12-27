---
maintenance: living
status: blocked
statusNote: 实际工具与宿主资格未闭合，保留模拟及离线组件
---

# P4 窄入口执行层实施清单

初版 2026-10-17，2026-12-25 复核首题实际结果的阻塞与投入。依据 [ADR 0028（Accepted）](../adr/0028-bounded-solver-calibration-entry.md)及[执行设计](solver-execution-preparation.md)。本文供项目所有者与实现者核对实施范围，不授予执行权限，也不代表闭合格式与 syscall 策略均已冻结。

本清单最初随精确 CLI 补证提交为 `ff2e4ed`；随后项目所有者授权 E1–E2 纯组件与模拟测试，具体内部类型和边界以[模拟规则](solver-diagnostic-simulation-v0.1.md)为准。下文真实执行类型仍须取得 E0 / E4 资格并检验 E3 的运行前提，不能把模拟记录解释为这些能力。原容量、query / P4 旧字节、十二项参数、stdin 1 MiB、stdout 4 MiB、stderr 64 KiB、内存 128 MiB、外层 6 s、内部 5 s / 1,000,000 steps 全部保持。

2026-10-27 接续：[ADR 0031 D1–D3（Accepted）](../adr/0031-local-cvc5-build-provenance-boundary.md)仅对本地 cvc5 新构建候选的来源要求作限定替代：完整逐次读取观察改由受控输入集合、阶段来源、稳定链接输入与独立对账验收；不重解释原发布 CLI 的缺口，保留旧配方字节与默认 v0.1 拒绝；[私有 v0.2 离线入口](solver-local-cvc5-offline-v0.2.md)已显式接续。C1、实际构建环境资格、E0 / E4 / E5 及外部动作授权保持独立；有限离线切片已按后续授权完成，见[本批记录](../records/2026-10-27-cvc5-offline-phases.md)；没有组装、构建或运行 solver。

<a id="single-mac-review"></a>

## 单台 Mac 上的求解器路线复审

目标是为 AX-B01 原容量请求找到可持续维护的真实求解路径。先做书面比较，分开回答“制品从哪里来”和“由谁约束执行”。原 Linux 候选的接受范围见[停止线](solver-cvc5-no-poly-offline.md#停止线)。下列备选均未取得新的工具或宿主资格。

| 比较对象 | 首先查明的条件 |
| --- | --- |
| macOS 原生执行 | 能否独立强制内存、时间和进程限制，限制输入与副作用，失联后终止并确认回收。逐项标出当前 Linux 监督策略缺少的对应证据。 |
| macOS 制品来源 | 分别核对现成离线制品与本地受控构建的来源、许可、精确组成、身份和复核成本。不能把 Linux 的 C1 接受移给 macOS，旧发布包仍未接受。 |
| 按需 Linux 环境 | 仅在本机原生方案存在明确缺口时比较。列明每次重建、隔离、留证、清理与复验成本。保留的 Linux 自建路线仍须满足 [G0](solver-local-cvc5-control-plane-plan.md#g0-scope)。 |

单台 Mac 的构建审阅仅考虑[无 Poly 固定输入](solver-cvc5-no-poly-offline.md)的最小 Linux 环境。按 [E0 接受计划](solver-tool-acceptance-plan.md)核对来源与制品，分别评估存储独占、硬限、冻结和失联终止的可行性与成本。G0 限于这条构建路线，E4 另验运行环境。没有恢复专用虚拟机或改选执行宿主。

对可组合的候选沿用相同的查询、限额和失败判据。逐项列出已有证据、缺口、须重审的 ADR、最小验证范围、新增可信代码和持续维护责任。结论可为提请审定某一候选或保留阻塞。条件不明时不自动安装、构建、重建虚拟机或启动求解器。后续 E0、E4、校准与真实目标执行分别验收。

选型还须对照[首题交付预算](../evidence/ax-b01-delivery-plan.md#budgets)。工具侧分列实际归档、可执行文件、加载依赖和资格材料的字节数与共用范围。宿主侧核对实际写入与关闭、stdout 和 stderr 同块跨限时的必留前缀、实测字节数及首因。[F2 脚本回归](../records/2026-12-24-ax-b01-output.md#streams)和[两端离线对照](../records/2026-12-24-ax-b01-receiver.md#paired)分别核对本地观察、尾帧实写和接收量。真实环境仍须验收[原件送达和中止原因复核](../evidence/ax-b01-delivery-plan.md#acceptance)，不为此预先恢复旧环境。

<a id="first-exit-review"></a>

### 首题第一出口还缺什么

**2026-12-25，项目所有者确认保留无 Poly 的 Linux 自建路线，G0 继续后置。** 沿用[固定候选](solver-cvc5-no-poly-offline.md)（cvc5 `1.3.4`、Linux AArch64、`USE_POLY=OFF`）。本次仅确认构建方向，具体宿主、投入上限与维护责任仍待核定。

[三份原件](solver-tool-acceptance-plan.md#readback)的引用关系已核清，[55 组合成对照](../records/2026-12-25-ax-b01-launch.md)解决了缺件时可见的错绑。当前卡在如何取得合格成品及运行宿主，继续添加同类合成包无法解决这两项。

| 决定点 | 现有依据与最小交付 | 何时停下 |
| --- | --- | --- |
| 构建宿主 G0 | [C1](../records/2026-11-22-cvc5-no-poly-c1-acceptance.md)限定 Linux AArch64 诊断输入，C2 完成离线核对。复审前须列明具体宿主、维护人、块与 inode 硬限、冻结和防写方案、失联回收时间上界与留证预留 | [原实例已删除](solver-local-cvc5-control-plane-plan.md#g0-scope)。旧串口、只读 cgroup2 和存储试验不授予新资格。反向信号、SDK 链接或权限取舍须先审信任影响 |
| 成品 C3、C4、E0 | 构建获准后留存配置、GCC/CRT/ABI、Editline 实际链接闭包、map 与 strip 前后 ELF。独立复核组成和许可，重开归档逐字节核对 CLI，由所有者裁定诊断用途 | 当前未构建。缺原件、用途或对应关系即停。旧 ZIP 缺精确组成依据，macOS 制品没有可移用的 C1 |
| 运行 E4 | 单独核对具体宿主、装载文件、受控启动、128 MiB / 6 秒限制、三流留存、首因、失联终止与回收。按[旧 L3 来源差异](../records/2026-12-24-ax-b01-output.md#sources)重审修订版 | 旧 53 项中 13 项已变化。G0 通过也不能取得 E4。现无 macOS 原生等效硬限与整树回收依据 |
| 诊断 E5、E6 | 分别授权至多八份校准、一次原容量 wrong-add 保证诊断，核对原始输出和具体重放 | 失败即保留原因，停止后续尝试。不自动重试，不为 correct 补项 |
| 真实批次 | 增量复审 C1、E0 与真实来源版本。按[实物计量](../evidence/ax-b01-delivery-plan.md#tool-budget)核定交付和复核预算。批准后用真实身份重建九份请求，逐目标串行封存，与四项结构支持共同交付，分仓复核同一 Evidence 摘要 | 九项实际结果仍缺全部。缺任何资格、完整历史、容量或复核材料都不得宣称第一出口完成。另保留公共迁移检查 |

**投入建议。** 单台 Mac 上按批启动的专用 Linux ARM64 来宾仍是待评估的宿主方案。明确维护责任与单批预算后，建议沿用[原估算](solver-local-cvc5-control-plane-plan.md#投入维护与本批结束决定)，最多用 0.5 人日核定一次可行性。须有新的宿主或资源依据，交付一份可接线、证据不足或不可行的结论。先核对 SDK 实际布局和挂载权限、峰值空间、检测至回收留证的四段上界。4 个任务、8 GiB 内存、20 GiB 可写空间和 90 分钟仅是旧估算。四段无法合计落入 60 秒或无法独占存储就保留阻塞，不重开旧试验。

G0 通过后，接线、负向资格和独立复核合计约 4–8 人日，投入达到 4 人日重评。此估算不覆盖真实交付版本、E4 以后各批或新增依赖。[运行预算](../development-plan.md#首题收口与运行投入边界)没有可据以扣减的可靠历史工时。实际探测、增加通道、构建、运行和扩容须分别审定。没有新条件时只维护已验收的离线入口。第二出口另保留 [P7 Node 宿主硬限](../records/2026-12-08-ax-b01-p7-preflight.md#p7-宿主选型结论)，P6 继续关闭。

<a id="link-review"></a>

### 单台 Mac 的失联终止审阅

**2026-12-24 纸面结论。G0 继续后置，C3 仍受阻。** [旧串口](../../scripts/cvc5-build-support/block-storage/host/storage_config.m)在创建与读回时均禁止 Mac 向来宾发送数据。[旧首启](../records/2026-11-29-ax-b01-g0-first-boot-result.md)的 cgroup2 为只读。现有材料既不能确认来宾能及时识别控制端失联，也不能确认来宾能独立回收工作树。此次未重建实例、组装 SDK 或运行探针。E4 运行资格另验。

| 故障 | 仍缺什么证据 |
| --- | --- |
| Mac 控制端退出 | 来宾须能在限定时间内观察到与本批实例绑定的失联。Mac 收到来宾报告或 EOF 不能证明反方向成立 |
| 控制端仍在但无响应 | 固定总期限只能限制批次时长。若另审 Mac → Linux 的固定心跳，须绑定启动身份和批次，限定失效时间，拒绝旧批、重复和积压消息续命。不得传命令、重设总期限或由无关进程代发 |
| 来宾暂停后恢复 | 须核定暂停期间的时钟行为与恢复时首个检查的顺序。无法界定消息新鲜度或剩余期限时停止，不能靠恢复后收到的积压消息继续工作 |
| daemon 卡住 | 即使 Mac 心跳正常，来宾工作树外的监督者仍须独立识别停滞、终止并回收，不能等 daemon 返回 |

**终止验收。** 按[原控制面](solver-local-cvc5-control-plane-plan.md#资源记录与终止)，在同一 Linux 时间轴上分别界定检测、调度与通信、终止确认、留证的最坏耗时。四项之和须在正式构建末尾预留的 60 秒内，目前没有各项上界。逐项故障都要按指定 cgroup 身份确认 `populated=0` 及受管子进程回收结果，缺一项就记录残留未知并阻止新阶段与新批次。旧存储计时不抵用。

**投入与责任。** 可复用 C1 清单与四阶段设计。[已有估算](../records/2026-12-23-closeout.md#linux)的 4 个任务、8 GiB 内存、20 GiB 可写空间、90 分钟未经实测。818,929,664 字节只覆盖已计数据和留证预留，尚缺编译、冻结、封盘副本与日志并存的峰值和 inode 上界。Mac 端须负责[启动文件和磁盘防写](../records/2026-11-29-ax-b01-g0-storage-review.md)，发布前撤销写句柄与可写映射，排除替换及别名写入。Linux 端须负责监督预留、整树回收与独立留证。未明确维护人和单批投入上限前，不为心跳单独恢复环境。

[SDK 布局](solver-cvc5-execution-preparation.md)仍缺 `etc/rmt` 的目标，省略该链接尚未获准，不能借用宿主补齐。候选中 `su`、`newgrp` 去掉 setuid，`unix_chkpwd`、`wall`、`var/local` 去掉 setgid，五处均须按对象复核。隔离内 `65532:65532` 的实际映射待验。只有补齐上述前提、明确反向信号所需的信任变更并另获授权，才考虑最小宿主验证。

## 已有入口与复用范围

- `crates/axiom-ir/src/solver.rs` 已提供 immutable SolverRequest、strict 重建、响应与候选；`SolverToolIdentity::new` 只核对形状，不能承担真实工具认证。
- `SolverResponseInput` 能承载 request digest、两流 bytes / complete、`ProcessExit` 与 `OuterTermination`；执行层须认证这些观察。P4 现有失败优先级和模型文法直接复用，不新增“宽松真实 solver”入口。
- P4-B 沿 `ReplayWorldInput::ModelCandidate` 重建世界、完整 WF / Pre 和精确目标，复用既有求值语义；不依赖 solver 派生项回答目标。
- `checker-runtime/src/spawn.rs` 是 checker 的指定态 plan / policy 路径，不能借它的资格或资源口径启动 cvc5；不修改 checker 激活、Darwin store 或公共 runtime policy。
- 现有 `axiom-ir` 全 crate `forbid(unsafe_code)` 且不含 OS spawn。私有 `crates/solver-diagnostic-host` 承载本次纯内存模拟控制，只有现有工作区 path 依赖；不在其中重写 IR、query、模型或通用调度框架，也没有实际副作用入口。

### 验证计划与单目标启动声明

[离线批次交接](../records/2026-12-20-offline-verification-batch.md)从同一候选的计划和预览重建清单。[`StartupDeclarationPlan::from_offline_batch`](../../crates/solver-diagnostic-host/src/bootstrap_start.rs)先逐字节核对清单，错配即止，再交给下述整批入口。此路径限 AX-B01 map / filter，不把三候选混成一批。预览和清单都不能提供实际 `backend_result`，也不能替宿主指定身份或预算。

2026-12-13 已接通 [`StartupDeclarationPlan::from_verification_batch`](../../crates/solver-diagnostic-host/src/bootstrap_start.rs)。原有 [`from_request_bytes`](solver-bootstrap-start-v0.1.md#宿主-strict-规划入口) 只检查一次声明。单独核对整批请求正文再调用它时，其他目标实际交付的查询即使损坏也不会被发现。新入口按以下顺序交接。

1. 调用方用规范 IR、指定的生成器和工具身份、显式预算生成[本地验证计划](../../crates/axiom-ir/guides/verification.md#本地验证计划)。按计划的后端目标顺序交接每项的义务 ID、请求正文和独立传输的查询原字节。先核数量和所有正文，再逐项核对 ID 和查询。即使错配发生在其他目标，也会停止本次交接。符号和布局由 P4-A 重建，外送副本不在这批输入中。
2. 宿主只按指定的精确义务 ID 选择一项。结构义务和计划外 ID 均拒绝。原单项入口从计划中的 IR、P2 全集与紧凑查询重建请求，使用宿主另行指定的生成器、工具身份与 P4-A 预算。载荷、接受记录、平台、基础或 compact 预算不匹配均拒绝。沿用原 `linux-arm64` 限定、固定参数和 `PROCESS_LIMITS`，再核对实际 stdin 长度和摘要。
3. 成功只返回一个 `external-declaration-check-and-plan` 对象。E1 模拟仍单独使用 `SimulationIdentity`。真实交接须用实际核定的身份与预算重建计划，不能沿用合成请求。E0、E4、E5 和 E6 的资格、范围及授权不变。

[离线回归](../../crates/solver-diagnostic-host/tests/bootstrap_start/verification.rs)用合成身份逐项核对 AX-B01 三候选的 27 份声明和[冻结查询](compact-query-production-validation/ax-measurements.tsv)。`correct` 和 `wrong-add` 在 totality、key-cardinality、row-coverage 各有一对查询原字节完全相同，三对互换请求正文均被拒绝。保留 [F1 来源清单核对](../records/2026-10-17-solver-f1-validation.md#验证入口与保留材料)，重新导出时清单绑定当前宿主源码，历史记录保持原字节。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-solver-diagnostic-host --test integration --release --locked --offline -- bootstrap_start::
```

## 分批实施与交付门禁

| 批次 | 精确交付 | 完成证据 / 停止线 |
| --- | --- | --- |
| [E0 工具接受](solver-tool-acceptance-plan.md) | C4 从冻结产物独立核对 ELF、组成和许可。本地另封归档，分验归档、CLI 和外部指定的接受记录 | 仅规划本地诊断。实际制品未接受。真实 Evidence 增量复审 C1 与 E0，分发另审。原发布包保留 B1–B3 缺口 |
| E1：纯执行计划 / 观察格式 | 定义下表类型与闭合本地记录；从同一 SolverRequest 生成执行计划，strict 检查身份、资源、argv、stdin；不启动外部进程 | 纯模拟组件已随 `a0150c6` 提交并验收。已补[流超限事实、P4 响应与重放原件核对](../records/2026-10-17-solver-simulation-validation.md#捕获事实与-p4-交接复核)。真实接受与观察格式仍须 E0 和 E3，不把 Simulation 类型改名复用 |
| E2：控制端与传输 | 新私有 crate 中分开 identity / observation / controller / transport；参数数组、精确 Docker CLI / context / daemon / image 身份，独立控制诊断流，单次容器状态机 | 内存状态机和模拟传输已验收。[E3 封套接收](solver-bootstrap-wire-v0.1.md#receive)按尝试分开保存两流、残帧和诊断。真实适配器、持久留存与宿主资格待验 |
| E3：Linux bootstrap 与兜底终止设计收口 | 固定 ELF 装载、空环境、FD、权限、syscall 白名单、资源读回和独立终止机制；提交具体 Linux ABI / unsafe 审阅表 | [ADR 0029（Accepted）](../adr/0029-solver-linux-supervision-and-capabilities.md)与[具体设计](solver-linux-supervision-design.md)已形成；D1–D3 已接受并提交为 `e2d36ce`；具体 ABI / W 与 S 过滤器 / 封套 / 监督及 cgroup 纯组件已完成[离线验收](../records/2026-10-17-solver-e3-components-validation.md)，B4 / B5 / B6 未取得实际资格前不执行 |
| E4：精确构建与宿主资格 | 先列 Linux arm64 Rust 工具 / 依赖接受与构建 recipe，再生成最小镜像；随后运行自有负向探针矩阵 | 构建、镜像写入与容器探针均须另行精确授权；当前禁止。任何宿主配置缺口报告，不修改系统或启用 privileged |
| E5 · 最多八份小型协议校准 | 先生成并冻结 C1–C8 输入、完整请求、期望与清理清单，再分别用同一执行器 / host qualification 运行 | 当前禁止。任何身份、模型文法、完整性或资源失败停止；不追加选项 / 修改 parser 求通过 |
| E6：一次目标尝试 | 校准通过后冻结原容量 wrong-add contract-guarantee 请求，单次运行并接既有 P4-B 与独立有限世界核对 | 当前禁止且须单独授权；目标与 query 摘要沿执行设计，成功也不升级 proved / Evidence |

E1–E3 是最小私有执行切片，不扩大到 installer、产品 launcher、公开 CLI / SDK、六平台或全 P0–P9。涉及新 crate / 本地依赖的 lockfile 变化，应在实施授权中明列；不借实施清单自动安装新 crate 或 Linux 工具链。

<a id="e6-scope"></a>

### 从校准到首题实际结果

[ADR 0028](../adr/0028-bounded-solver-calibration-entry.md)限定 E5 为最多八份小查询，校准通过后 E6 仅允许另行申请一次原容量 `wrong-add` 的 `contract-guarantee`。不能合并计为 `correct` 的九项实际结果。任何失败按原停止条件留存，不自动重试。

进入[首题完整验证](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#阻断与恢复顺序)前，须先[复审 C1 和 E0 的适用范围](solver-tool-acceptance-plan.md#用途与复用)，再审正确候选的九个义务与请求、工具和宿主身份、限额、逐项结果 / 失败与信任绑定、独立复核材料和执行授权。与四项结构支持共同装配后，按同一 Evidence 摘要交接。旧校准、合成声明和 `target-not-violated` 均不能补项。当前安排见[恢复条件](../status/current.md#实际验证恢复条件)。

## E1 的具体接口与记录清单

下列是真实执行的拟议内部类型与责任，实施前以具体字段稿和正负例审阅，不向现行公共格式追加成员。本次只实现显式 `SimulationIdentity` / `SimulationPlan` / `SimulationObservation`，不构造真实接受、宿主资格或认证捕获类型。

| 类型 / 记录 | 必须承载 | 必须拒绝 |
| --- | --- | --- |
| `AcceptedSolverPayload` | [三份原件](solver-tool-acceptance-plan.md#identity)与成员路径、平台、构建来源、依赖和许可库存、适用范围 | 形状合法但未核对的记录、归档与成员错绑、SDK 替换、生产者自批、用途越界 |
| `SolverHostQualification` | 选定 daemon / kernel / runtime / image / bootstrap / 策略 / 工具摘要及负向探针结果 | 只拿 docker info、历史主机或另一镜像作资格；未知 / 未通过项 |
| `SolverExecutionPlan` | immutable request raw、完整身份链、argv 顺序、stdin raw / bytes、所有固定资源、一次运行状态 | 任意参数、shell、环境、路径、隐式默认、current context 跟随和容量缩减 |
| `CapturedSolverResponse` | 来自同一已启动计划的完整 stdout / stderr、各自摘要、exit、外层终止、完成与清理认证 | 把纯 parser 的合成 `SolverResponseInput` 标为真实；调用方随意声称 exited=0 |
| 本地失败观察 | request / plan raw、失败阶段、实际启动与否、完整流或截断前缀的区别、所有终止信号、可归因 OOM / 时间 / 清理状态 | 用日志猜 OOM、丢弃早期失败、截断摘要冒充完整流、清理失败仍继续 |

E1 首先冻结本地观察的 format / version、闭合字段、canonical JSON、大小预算、摘要域以及枚举映射；复用现有 JSON / digest 能力。运行定位信息（容器 ID、路径、宿主信息）仅进入本地诊断，不改变规范 query 或既有请求。身份型记录和运行定位分开绑定，缺失信息显式 unknown，不能填默认成功。

纯测试至少包含：新旧 profile 错配、acceptance / CLI / host / image / request 任一摘要漂移；预算恰等 / 差一 / 溢出；同 stdout 对应不同 exit / truncation / request 不同身份；OOM 与 timeout / stream limit 同时发生时所有事实保留且沿既有主要失败优先级；失败流不能物化候选；正常模型逐字节交给原 P4 decoder。

## E2 状态机与边界

计划校验 → create → attach → start → 发送 stdin / EOF 与并发捕获 → wait / inspect → 终止或正常收尾 → 确认空树与清理 → 发布本地观察。每个状态都绑定精确容器 ID 和剩余单调时限；不使用名字模糊匹配、重试、restart、pull 或自动切换宿主。

未来真实 Docker CLI 子命令及参数模板应在 E2 内集中维护；本次只提供类型化模拟意图，不生成 E3 尚未冻结的可执行 create 配方。真实 create 不得传 shell、host mount、设备或秘密。stdout / stderr 的 transport 与 Docker 控制日志必须分开，坏帧 / 断连 / 缺退出事件失败。控制命令自身有界，停止客户端不能替代容器终止；不得让 cleanup 的失败被解析出来的 sat 覆盖。

默认不新增第三方 Rust 依赖；若现有标准库不能可靠处理期限 / I/O / OS 接口，先提出最小依赖或 FFI 审阅，不私下引入 runtime。纯 IR crate 的 unsafe 禁止保持；原生调用仅能落在明确的 Linux bootstrap 边界，列明 ABI、内存安全前提和架构限制。

## E3 设计收口与真实路径门禁

| 缺口 | 必须形成的具体决定 | 对实施的影响 |
| --- | --- | --- |
| B4：控制端失联后的终止 | 已接受容器 PID 1 监督器、唯一子进程、不可续期 READY / ARM 剩余时间握手；本地 timerfd / pidfd 与父死 namespace 收束 | 增加显式 TCB，全部计入原 128 MiB；跨系统时钟误差 / 运行假设尚需资格，VM 停顿不伪装成实时保证 |
| B5：实际 cgroup / syscall 能力 | 已接受只读私有 cgroup 观测、memory / swap 原值和 pids.max=2；逐阶段 [syscall 策略](solver-linux-syscall-policy.md)；退出后以 PID namespace / runtime 资格确认整树 | 不写 cgroup、不挂入宿主目录；不能把内部 populated=1 写成事后空树；OOM 事件缺失 / 时序歧义保留未知 |
| B6：首次装载与禁止再次执行 | 本次发现 AT_EMPTY_PATH 不强制空 pathname；已接受仅对可信 B 的固定初次调用作一次性通知协调，W 的再次 exec 一律拒绝 | USER_NOTIF 不作不可信 pathname 检查 / 代理；可信阶段、FD / 过滤器不变量须先接受并审查，不能只靠 fd 匹配与 CLOEXEC |

Linux ABI 清单须至少覆盖 memfd / seal、固定 FD 的 execveat、FD 清理、UID / capability / no-new-privileges、seccomp 装载、计时 / 信号与终止观察；[数值 ABI](solver-linux-abi-v0.1.md)、W / [S 过滤器](solver-supervisor-policy-v0.1.md)已形成纯实现并作离线有限核对；setup / FFI、Linux 内核安装和真实适配仍未实现或验证。CLI 已发现 Editline / terminfo / glibc 线索，不能假设“静态链接即不调用文件接口”。实际需要能力但 profile 禁止时记录失败，不自动开放。

时限资格必须覆盖真实启动 / 捕获 / 终止路径；只能做到“超时后最终回收”时不报告 6 s 成功。Linux cgroup 的已接受记账口径不取消内核暂时超额语义，也不把 daemon / VM / Mac 开销计入 128 MiB。

## 后续授权清单与当前交接

补证与清单为 `ff2e4ed`，E1–E2 纯组件与验收已提交为 `a0150c6`。项目所有者随后授权 E3 设计收口，形成 ADR 0029 D1–D3 与具体能力边界；项目所有者随后明确接受三项决定，并授权具体 ABI、内部传输格式、离线纯组件与模拟测试，实际资格仍未取得。E0 缺口、E3 时钟 / cgroup / 装载前提继续作为真实路径硬门禁；本次没有镜像、探针、solver、系统配置或 push 授权。

E3 纯组件与验收已提交为 `c489ec2`。bootstrap / FFI 的所有权、调用顺序、错误处理及构建来源见[实施方案](solver-bootstrap-ffi-implementation-plan.md)与[独立审阅](solver-bootstrap-ffi-review.md)。[ADR 0030](../adr/0030-solver-bootstrap-ffi-and-build-provenance.md) 的 D1–D3 已接受，方案与补证已提交为 `f2ad466`。F1 共享纯规则与[启动描述](solver-bootstrap-start-v0.1.md)已完成[本机验收](../records/2026-10-17-solver-f1-validation.md)，D3 [构建候选方案](solver-cvc5-build-candidate-plan.md)已形成。F1 离线清单只绑定资源、W/S 策略与当前来源，不能确立完整策略或构建资格。[E0 后续补证](../records/2026-10-17-cvc5-provenance-followup.md)保留原发布 CLI 的来源缺口。

截至 2026-12-13，[F2 原生监督源码](../records/2026-12-08-closeout.md#代码与文档复核)已有本机脚本后端回归。[无 Poly 候选](solver-cvc5-no-poly-offline.md)已取得 C1 限定输入接受和 C2 离线核对，该 Linux 路线的 C3 仍缺 [G0 宿主资格](solver-local-cvc5-control-plane-plan.md#g0-scope)。12 月 20 日接续的[整批交接](#验证计划与单目标启动声明)仅核对清单、请求、查询与声明。实际身份、宿主资格、校准及目标执行的顺序见[实际验证恢复条件](../status/current.md#实际验证恢复条件)。

在镜像构建、探针或 solver 授权前，必须交付具体制品 / 容器配置、精确命令与目标、预计持续时间与占用、失败保留目录和按精确 ID 清理办法；此时才申请对应外部动作。当前不列可直接复制运行的 docker 命令，避免尚未合格的组合被误当成已验收执行配方。

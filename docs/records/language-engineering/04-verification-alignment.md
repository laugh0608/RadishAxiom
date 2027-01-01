---
maintenance: frozen
status: done
---

# 语言工程第四项 · 从三份表程序核对正式验证管线

2027-01-01 · 起点 `5f1804b` · macOS arm64 · Rust 1.97.1 · Python 3.14.5 · [第一阶段计划](../../language-engineering-phase-one.md) · [四题矩阵](../../query/verification-coverage.md#四题矩阵) · [两个出口](../../development-plan.md#里程碑与完成标准)

**第一阶段四项工程任务完成，两个正式出口均未通过。** 三份程序的 44 项 P2 义务中，15 项走结构检查，29 项可在指定输入上直接重放。按原容量逐项试编，只有 `select` 的 10 项能生成离线请求。三份程序都无法交出完整的紧凑验证计划。未启动求解器或目标程序，未生成正式 Evidence，独立证明数仍为 0。

[逐项记录](#targets) · [四题归属](#benchmarks) · [逐阶段缺口](#pipeline) · [下一次接手](#handoff) · [复跑](#run)

## 前三批怎样进入这次核对

| 已交付的原件或操作 | 本次复用与核对 | 仍然缺什么 |
|---|---|---|
| [第一项 · Rust 库内交接](01-typed-handoff.md) | 用 [W02 实收投影](../../../crates/axiom-ir/tests/fixtures/agent-review/second.json)重跑 `tally`，用绑定后实际发送的五列行构造 `select` 世界。先对照 J、K 手算和两个原保证观察，再逐目标复核 | 私有交接限库测试。Python 仍按终端文本取值，尚未迁移。窗口身份、全键集、固定政策与复核清单仍由调用方检查 |
| [第二项 · 共用能力和资源边界](02-minimal-core.md) | 加入 [账户输入](../../../crates/axiom-ir/examples/rax/usage.json)，三份原件都重新严格读 IR、生成完整 P2 并按 ID 定位。账户三版另与 B03 冻结原件逐字对照 | 百条的 `Evaluation / Output` 失败发生在具体重放的 `ValueCells` 计量。下文的 `Rendering / OutputBytes` 来自 P3 查询编码。两者不可互相解释 |
| [第三项 · 修复与原保证](03-source-repair.md#requirements) | [修复回归](../../../scripts/test-rax-repair.py)从题面重新构造故障、修复、只改要求、只改排版四版。A 同值，B 和 W02 可区分错绑。用原要求核对同次候选表。修复版恰是下文的 `select` | 故障版与修复版保证契约同为 `bf7127d716f4`，目标从 `e2c3d04ffb3d` 变为 `94d6d00aa176`。只改要求的目标 `416ea2e30e04` 仍违反 B 和 W02 的原要求。变体不增加正式候选数 |

### 同一目标的两份观察

[对齐测试](../../../crates/axiom-ir/src/surface/tests/review/pipeline.rs)沿用两个入口各自的生成器声明与原限额。表内 SHA-256 只列前 12 位供检索，实际检查使用完整 ID 或原始字节。IR 列为文档身份，P2 列为完整集合原件，世界列为规范输入摘要。最后两列均只看对应的 `contract-guarantee`。

| 源码 | IR | P2 | 世界 | P4-B | 保证目标 | rax 观察 | offline_review 观察 |
|---|---|---|---|---|---|---|---|
| [tally](../../../crates/axiom-ir/examples/rax/review/tally.rax) | `03b8f51ce1ec` | `35f55a70f315` | `07f9790e52d3` | v0.3 | `ae38adc2c2c9` | `9734c8028ac8` | `e1a0f6e9ced1` |
| [select](../../../crates/axiom-ir/examples/rax/review/select.rax) | `eadbfb14073b` | `0f98913f7e54` | `cc61db96ae4f` | v0.1 | `94d6d00aa176` | `c2c71dbf8867` | `e0eda6d338a0` |
| [usage](../../../crates/axiom-ir/examples/rax/usage.rax) | `1ef9446471f8` | `d8da55ae20b2` | `78df3bb897b1` | v0.3 | `ff7a2353f94b` | `4e7066b1fd92` | `018238e27170` |

每份程序在两种生成器声明下的 `result_bytes` 一致。观察还绑定 [rax](../../../crates/axiom-ir/examples/rax/main.rs) 或 [offline_review](../../../crates/axiom-ir/examples/offline_review/main.rs) 入口原字节的摘要。将前者的观察交给后者的生成器声明重建，三次均得 `NonCanonicalObservation`。入口摘要只代表该文件。重建使用同一生产组件，只支持一致性判断。

<a id="targets"></a>

## 44 项逐项记录

按各自 P2 顺序排列。位置指当前源码。结构行的第四列分别为规范 IR 原件摘要、[空效果推导](../../../crates/axiom-ir/src/effects.rs)或[字段来源推导](../../../crates/axiom-ir/src/origins.rs)的摘要。三次严格读取和十二份推导重建均成功。其余行列出以离线入口声明得到的直接观察，29 项均为 `TargetNotViolated`，只限表中世界。

末列使用 [v0.5 查询](../../../crates/axiom-ir/src/query.rs)、P4-A v0.2 的 `query0.3` 配对和[原预算](../../../crates/axiom-ir/examples/offline_review/limits.rs)。成功时列 stdin 字节数及请求摘要，工具身份沿用[订单示例](../../../crates/axiom-ir/examples/offline_review/batch.rs)的合成声明，未发送请求。结构行无需查询。

- `tally`、`usage` 各有 8 项被 `UnsupportedFeature(group)` 拒绝，另 1 项为 `UnsupportedKind(GroupConservation)`。固定 v0.1 的整份预览同样拒绝分组，逐目标直接重放须使用 v0.3。
- `select` 的 v0.1 预览在无计划时可列出全部 11 项待定目标，均未附请求。另逐项生成查询时，第 19 行保证渲染触及 1,048,576 字节上限，未取得完整正文长度。其余 10 项逐项规划成功。
- [完整计划](../../../crates/axiom-ir/src/verification.rs)按顺序遇错即停。实测三者首错分别为 `tally` 第 20 行分组不支持、`select` 第 19 行渲染超限、`usage` 第 27 行分组不支持。逐项试编在单独调用中核对后续目标，不拼成部分成功的批次。

### tally · 14 项

| 行列 | 义务族 | 目标 ID | 结构原件或观察 | P3 与 P4-A 逐项结果 |
|---|---|---|---|---|
| 20:28 | `numeric-range` | `1b569ad3a05f` | `8bd98488aa73` | 不支持 `group` |
| 13:11 | `effect-empty` | `20dca3b8f5a5` | `c3d403839691` | 结构 |
| 27:29 | `field-origin` | `445167bde2a7` | `c734a04db095` | 结构 |
| 27:29 | `totality` | `5b6b331c1e1d` | `2f5eec644a51` | 不支持 `group` |
| 21:33 | `numeric-range` | `664f5bfe7708` | `de1c249798be` | 不支持 `group` |
| 28:16 | `numeric-range` | `75a4440e0106` | `32b67892e901` | 不支持 `group` |
| 28:33 | `field-origin` | `77928cbd2bf9` | `58540ddb92b6` | 结构 |
| 27:29 | `key-cardinality` | `7d11bbd71757` | `bccd0799f2a1` | 不支持 `group` |
| 28:33 | `numeric-range` | `aa69cbc1cbf5` | `8c324127b5bb` | 不支持 `group` |
| 16:5 | `contract-guarantee` | `ae38adc2c2c9` | `e1a0f6e9ced1` | 不支持 `group` |
| 27:29 | `group-conservation` | `c4a3959e4243` | `01c1cb6c3a1a` | 不支持守恒目标 |
| 13:11 | `ir-structure` | `dc22f48dc876` | `f965468c8185` | 结构 |
| 27:29 | `row-coverage` | `f7f822c2225e` | `7f023526ffb8` | 不支持 `group` |
| 28:16 | `field-origin` | `fdd044d69a90` | `d682d53eaf34` | 结构 |

### select · 16 项

| 行列 | 义务族 | 目标 ID | 结构原件或观察 | P3 与 P4-A 逐项结果 |
|---|---|---|---|---|
| 37:26 | `numeric-range` | `06b2bba720d3` | `56528c86e1db` | 288,587 B · `ea5bf5fcc54b` |
| 34:12 | `totality` | `0b6b637b5124` | `702249e6d470` | 293,968 B · `ac15032691e6` |
| 33:38 | `row-coverage` | `17d30fb38e46` | `498b5d4dda6c` | 746,649 B · `9fa6e3606296` |
| 13:11 | `ir-structure` | `23e89fddd903` | `2c064b8498e3` | 结构 |
| 33:38 | `key-cardinality` | `390f4ad30a42` | `fb5cbcbc3d39` | 513,429 B · `c3dfbb68d8c7` |
| 13:11 | `effect-empty` | `4794aa1e5149` | `ee9e01f33da5` | 结构 |
| 36:18 | `numeric-range` | `5b34bd56d4d9` | `730c537b57ec` | 288,587 B · `769c6bc1408f` |
| 37:26 | `field-origin` | `697f91844867` | `f7d6477333d3` | 结构 |
| 25:46 | `numeric-range` | `8f2c5514a4b2` | `cc8f9a858d86` | 557,363 B · `f1427099784c` |
| 19:5 | `contract-guarantee` | `94d6d00aa176` | `e0eda6d338a0` | 渲染超限 |
| 24:34 | `numeric-range` | `9e2547c0e102` | `cf0a0aeb61df` | 557,363 B · `88dd817663bb` |
| 33:38 | `totality` | `9fb6484e5be2` | `ec165a73f749` | 278,201 B · `453d7b1f4706` |
| 35:9 | `field-origin` | `ba092ec0bbd7` | `69b4f03278d3` | 结构 |
| 36:18 | `field-origin` | `dc154a065cc6` | `4546b4982c8e` | 结构 |
| 34:12 | `row-coverage` | `e325f5ea796b` | `8c8c0cf3a242` | 762,247 B · `c09a2293c766` |
| 34:12 | `key-cardinality` | `ea0ca8e1b366` | `e326dc7a6096` | 526,705 B · `29bd05380592` |

### usage · 14 项

| 行列 | 义务族 | 目标 ID | 结构原件或观察 | P3 与 P4-A 逐项结果 |
|---|---|---|---|---|
| 27:34 | `numeric-range` | `1843b3402e66` | `da2451da6b9a` | 不支持 `group` |
| 38:44 | `numeric-range` | `3a5cf79d76c5` | `e0c5af1f299a` | 不支持 `group` |
| 36:35 | `field-origin` | `40958429fc7f` | `9e0d3c730307` | 结构 |
| 36:35 | `group-conservation` | `42b663a02cdf` | `8dc43421ad7f` | 不支持守恒目标 |
| 36:35 | `key-cardinality` | `52a6a97c8d76` | `3e1ae76ce65c` | 不支持 `group` |
| 38:22 | `numeric-range` | `5d3edd0e3b5a` | `5da83d1b1850` | 不支持 `group` |
| 36:35 | `row-coverage` | `6c331b23e678` | `76d82ab8c166` | 不支持 `group` |
| 38:22 | `field-origin` | `98bb7c7fd27b` | `af6ce8f62de2` | 结构 |
| 17:11 | `ir-structure` | `b85925ee3af5` | `dd7c95e3b1ba` | 结构 |
| 17:11 | `effect-empty` | `b9a11597304d` | `77f1eb7a967f` | 结构 |
| 36:35 | `totality` | `d40235001e87` | `ae6011f3ed6c` | 不支持 `group` |
| 38:44 | `field-origin` | `db261a17fac2` | `77f555648b81` | 结构 |
| 29:38 | `numeric-range` | `f3fa67fc11f2` | `db9b017b57a9` | 不支持 `group` |
| 21:5 | `contract-guarantee` | `ff7a2353f94b` | `018238e27170` | 不支持 `group` |

<a id="benchmarks"></a>

## 四题如何衔接

以[迁移后的 IR](../../../crates/axiom-ir/tests/fixtures/v0.2/migrated/)与[冻结 P2](../../../contracts/ir-derived-obligations/v0.2/sets/)为准。按 `correct`、两个错误候选的顺序列数。12 个候选共 144 项，按义务族分成 54 项结构、87 项单世界动态和 3 项双世界。这里是分类计数，不能据此签发 54 份结构支持。前三题九份源码覆盖 111 项，B04 另有 33 项从 IR 进入。

| 候选与 P2 数量 | 复用的材料和本机复验 | 正式路径还缺什么 |
|---|---|---|
| AX-B01 订单，`wrong-add`、`wrong-drop-zero`，13 / 13 / 13 | [订单批次](../2026-12-23-order-batch.md)逐候选 4 项结构、9 项动态。共 27 份原容量请求，已核对顺序、清单与汇总。复盘单只复用相同的映射、筛选和原保证检查能力 | 27 项后端结果全为 `missing`。首批专取 `correct` 的 9 项，不得混入错案或复盘单请求。订单批次拒绝基准外程序 |
| AX-B02 连接，`wrong-constant-tier`、`wrong-region-join`，8 / 8 / 8 | [连接 v0.2](../2026-12-23-direct-replay.md)重放 12 个动态目标 × 7 个世界。三份源码与 IR 可对照。枚举输出仍会被[第一阶段交接](02-minimal-core.md#core)拒绝 | [join 查询 v0.1](../../query/verification-coverage.md#j5) 的 12 份原容量正文均超限。P4-A 还会拒绝该版本，即使缩小正文也不解除版本阻塞 |
| AX-B03 汇总，`wrong-single-group`、`wrong-unit-sum`，14 / 17 / 17 | `usage` 及两错误版与 B03 逐字一致。[分组 v0.3](../2026-12-26-group-sources.md)重放 (9 + 12 + 12) × 9 = 297 项。`tally` 复用分组能力，键和保证另有身份 | 缺分组查询和对应请求。按当前直接来源守恒仍可能违反原输入上的业务要求。M2 须分别核对覆盖和守恒 |
| AX-B04 工单，`wrong-sensitive-filter`、`wrong-sensitive-priority`，10 / 13 / 10 | [35 组双世界输入](../2026-12-23-pair-replay.md)含工单和补充对照。单世界动态 4 / 7 / 4，另各 1 项非干扰。原容量单世界可规划 3 / 6 / 3 项 | 3 项单世界保证超限，双世界查询与请求缺失。两边同样漏行时，公开输出仍可能相同。公开表交接和单世界保证均不能替代非干扰复核 |

[标量请求复跑](../2026-12-21-p4-scalar-worlds.md)的 27 项是 B02 的 12 项加 B04 的 15 项。只有后者中的 12 项配出请求，按合成帧复核恢复和拒绝分支，与订单 27 份分开。[隔离索引试验](../../query/high-capacity-index-review.md)历史上有 B02 的 12 份与 B04 的 7 份正文在限内，未纳入现行配对，本轮未重做。B04 其余八项保持暂停。

<a id="pipeline"></a>

## 按正式管线查缺件

阶段职责沿用[首切片依赖](../../axiom-pipeline-first-slice-dependency-review.md#ax-b01-的真实-p0p9-依赖)。前三批的源码输入和具体观察能支持以下工程复核。工具资格、实际执行和独立验收分别判断。

| 阶段 | 可复用与已验范围 | 缺件、受阻原因或进入条件 |
|---|---|---|
| P0 调用与身份 | [两个示例](../../../crates/axiom-ir/guides/rax.md#repair)可重建给定源码、IR、生成器声明和输入的关系 | 尚无一次贯通的正式调用。需捕获实际入口、模式、保证策略、工具、限额及字节，缺身份即停 |
| P1 严格读取 | [规范文档入口](../../../crates/axiom-ir/src/document.rs)检查 IR v0.2、类型、键、标签与效果。九份源码回译匹配，另两份应用源码已重读 | [组件例外](../../query/verification-coverage.md#核心组件的分阶段入口)不解除正式 P0 和跨平台要求。公开语法和生产 CLI 未交付 |
| P2 派生义务 | [生成器](../../../crates/axiom-ir/src/obligations.rs)按 IR 重建全集。四题 144 项和本次三份 44 项分别核对 | `usage` 的 14 项已包含在 144 项中。两套分母不可直接相加。迁移不能转贴旧目标 ID 或状态 |
| P3 查询和结构推导 | [订单紧凑查询](../../query/verification-coverage.md)可逐目标生成。上方 15 项结构和 10 份请求可按原件重建 | 分组不支持，连接配对受限，部分保证超限。缺同一路径的全域覆盖和跨平台验证 |
| P4-A 请求与响应 | [请求规划和解码](../../../crates/axiom-ir/src/solver.rs)可核对绑定、预算及合成帧 | 仍缺合格 cvc5 1.3.4、执行宿主、真实三流和受控尝试历史。未知、超时、模型与诊断各自留证 |
| P4-B 具体重放 | [直接重放和严格重建](../../../crates/axiom-ir/src/replay.rs)可核对指定世界的目标。原保证另核对同一次候选输出 | 直接给定世界没有真实模型来源。需要模型时，须回到同一请求、响应、目标和世界恢复链，不能拿手写反例替代 |
| P5 输入交付 | [Darwin arm64 七案](../2026-11-07-ax-b01-p5-darwin-release-review.md#本机生产接受)已有指定制品、宿主和回执。本轮只重跑本地回执与门控测试 | `--rows` 与 Rust 私有交接不产生正式 host-data 回执。真实批次仍需同案、同身份的 P5 核验 |
| P6 目标生成 | 可复用[门控条件](../../development-plan.md#里程碑与完成标准)及拒绝回归 | 真实 P4 与 P5 尚未共同闭合，维持 `closed / p6-not-evaluated`。未生成正式 Node 模块，生成物许可另审 |
| P7 受控执行 | [Node.js 24.19.0 预检](../2026-12-08-ax-b01-p7-preflight.md#p7-宿主选型结论)已有阻塞记录 | 本机三种内存上限设置均返回 `EINVAL`。需合格来源、每输入新进程、权限和外层硬限及回收证据 |
| P8 输出核对 | [黄金结果与错误区分](../../development-plan.md#里程碑与完成标准)作为验收依据 | 缺真实 P7 输出，尚不能核对严格解码、宿主一致性与独立黄金结果。应用整页一致只验证该应用 |
| P9 与独立复核 | [S1–S3 和后端支持](../../evidence/README.md)有候选读回与合成负例 | 当前后端来源限 `simulation`。真实装配、失败与恢复记录、受控 Checker 和同摘要复核仍缺。生产重建不能自证，带信任接受不增加独立证明 |

### 两个出口分别判定

1. **第一出口受阻。** [真实原件交付](../../evidence/ax-b01-delivery-plan.md)须在生产者之外固定批次身份，按真实工具声明重建 `correct` 的九份有序请求。逐目标串行封存全部尝试、三流、首因、回收和必要重放，默认不重试。与 IR 结构、空效果、两项字段来源一并装配完整 Evidence v0.2，独立核对同一原始摘要、文档身份、全部 13 项和剩余信任。不得回填合成清单。公共迁移另按 [M1–M3](../../evidence/evidence-v0.2-minimal-support-review.md)验收全集、分组与旧状态移植拒绝。
2. **第二出口未贯通。** 按[既有场景](../../../contracts/implementation-readiness/v0.1/manifest.jcs)验 `correct` 的 base 和 boundary 实际 P0–P9。两个错误候选须精确定位，并保留其他义务失败而指定目标成立的反例。`wrong-drop-zero` 的筛选覆盖可成立，业务丢行仍违反保证。P5 非法输入、P4 真实超时均须挡住目标生成，错误候选不得进入 P6–P8。还缺门控绕过、伪造缓存命中、摘要和义务篡改、宿主不符及恢复记录的实际端到端验收。随后仍需同一路径覆盖四题和八个错误候选。

<a id="handoff"></a>

## 下一次接手清单

- **可立即复核。** 从下方两项测试取回原件身份、全部目标 ID 与各自首错。若继续语言工程，建议只读分析 `select` 第 19 行保证，在同一 IR、同一容量与同一预算下对照第 24、25 行的范围义务，区分查询展开和重放成本。保留本次拒绝作为基线，尚未决定修改编码或限额。
- **第一出口的前置材料。** 按[恢复顺序](../../query/solver-execution-implementation-plan.md#first-exit-review)先列具体宿主、维护人、时间、磁盘块和 inode 硬限、输入写保护、失联终止与回收、留证空间。无 Poly 路线只到 C1 限定诊断输入与 C2 离线核对。G0 后置，旧实例已删除。缺获准的构建环境与精确 C3/C4 制品时停在资料审查。
- **执行另审。** E0 限本地诊断，E4 另验实际装载和宿主硬限。E5 至多八份校准、E6 一次原容量 `wrong-add` 诊断分别待授权，不能给 `correct` 补项。真实批次再复审 C1/E0 用途、真实来源版本及[归档和回执预算](../../evidence/ax-b01-delivery-plan.md#budgets)。不得沿用历史执行授权。
- **应用和试用分开。** Python 迁移前审查末端结果接口、独立核算、每段 10 秒与各流 64 KiB 的约束。[真实来源](../../agent-review-real-source-feasibility.md#scope)限另获授权的单一已结束窗口，目前未读取。正式模型实验未启动。本批未改变 P6、五态、信任政策或运行资格。

<a id="run"></a>

## 从仓根复跑

使用已有本机工具链与离线依赖。前两项库测试输出上方逐项记录的完整身份。[四题进程回归](../../../scripts/test-offline-review.py)使用公开合成世界，[原容量请求回归](../../../scripts/review-p4-scalar-worlds.py)在独立临时目录编译，使用合成帧。二者都不执行求解器。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline surface::tests::review::pipeline -- --show-output
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --test integration --locked --offline four_benchmark_candidates_keep_their_semantic_obligation_families
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --example offline_review --locked --offline
bin="${CARGO_TARGET_DIR:-target}/debug/examples"
python3 -B scripts/test-rax-example.py "$bin/rax"
python3 -B scripts/test-rax-repair.py "$bin/rax"
python3 -B scripts/test-offline-review.py "$bin/offline_review"
python3 -B scripts/review-p4-scalar-worlds.py
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- \
  host_data::execution::case::tests evidence_review::backend::tests::review::stdout
```

上述命令已在本机通过。按[验证入口](../../status/current.md#验证入口)运行格式检查、Clippy 和保留调试断言与溢出检查的工作区测试，1,019 项通过，3 项按原标记忽略。标量帧对照为 Python 正例 30、负例 57，Rust 正例 60、负例 126。P5 原制品接受、独立 Checker、P7 宿主预检与隔离索引只引用对应历史记录，未重新执行。

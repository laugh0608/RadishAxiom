---
maintenance: living
---

# 四题验证覆盖与交接

供实现者和复核者按候选核对义务、查询、请求与重放。本页是[首切片依赖审阅](../axiom-pipeline-first-slice-dependency-review.md)的现行补充，仅列主仓有限证据。验收出口见[开发计划](../development-plan.md#里程碑与完成标准)，实际顺位见[当前状态](../status/current.md)。

<a id="files"></a>

## 从文件复核四题

[仓内示例](../../crates/axiom-ir/guides/offline-review.md)用 `inspect --target` 从候选的完整义务 ID [定位规范条件](../records/2026-12-22-language-location.md)。下表区分用具体输入能做的操作和需要后端结果的工作。

| 输入 | 已复核的操作 | 容易混淆的边界 |
| --- | --- | --- |
| [B01 订单](../../crates/axiom-ir/guides/offline-review.md#batch) | [批次入口](../records/2026-12-23-order-batch.md)可从三份规范 IR 原件中选择一至三份，不能重复。`--manifest` 一次导出一个候选，`--check` 按 IR 顺序核对等量清单和汇总 | 请求和查询在本地重建。即使直接重放未违反目标，`backend_result` 仍为 `missing` |
| [B02 连接与 B03 汇总](../../crates/axiom-ir/guides/offline-review.md#replay) | 按显式版本和目标重放、诊断及缩减。[首轮 84 次连接和 165 次分组观察](../records/2026-12-23-direct-replay.md)，分组现扩至[九组输入共 297 项](../records/2026-12-26-group-sources.md) | 连接的多匹配故障与唯一错连分列。对直接来源守恒仍可能违反原始业务保证 |
| [B04 工单](../../crates/axiom-ir/guides/offline-review.md#pair) | [35 组输入对](../records/2026-12-23-pair-replay.md)先查良构、前提及公开等价。拒绝时不运行左右单世界目标。非干扰违例可同步删行后复核 | 两侧同时漏行时，公开输出可能一致。另列单世界保证，双世界报告隐藏键和取值 |

[独立库存案例](../../crates/axiom-ir/guides/offline-review.md#stock)复用文件入口，单独核对修正、收窄前提与削弱保证。七份库存候选不计入四题十二候选。[真人首读](../development-plan.md#agent-装置与人类反馈)停在任务理解阶段，未完成独立定位。

## 四题矩阵

[第一阶段语言工程第四项](../records/language-engineering/04-verification-alignment.md#benchmarks)按目标将三份表程序与下表对照。`usage` 与 B03 正确版的 IR、P2 逐字节匹配，`tally` 和 `select` 是基准外程序。`select` 在 v0.5 下的 10 份逐项离线请求不计入 B01。保证查询超限时整份计划停止，仍可做[指定输入的具体重放](../records/language-engineering/04-verification-alignment.md#targets)。[第二阶段实测](../records/language-engineering/phase-two-01-select-rendering.md#stop)显示，同一 IR 的两份范围查询各为 557,363 字节，保证在追加定义时触发 P3 累计输出上限。

[源码诊断对照](../records/language-engineering/phase-two-02-source-diagnosis.md)另验同长请求错配、指定输入上的保证违反和两种重放超限。`tally` 的计划先停在计数范围目标，P3 拒绝的特性是分组。上述诊断仅在库测试内复跑，不改变下表的覆盖。 [保键查找试算](../records/language-engineering/phase-two-03-lookup-slots.md)仅在临时副本渲染。第三阶段另用 [v0.6 与请求 0.3](../records/language-engineering/phase-three-03-slot-plan.md)一次规划 `select` 的 16 项义务。[P4-B 合成对照](../records/language-engineering/phase-three-04-slot-replay.md#cases)检查八版的保证及两个范围目标。11 份待求解请求和合成重放均不进入四题统计，未执行求解器。

P2 数量按表中候选顺序，第一项均为 `correct`。见[十二候选测试](../../crates/axiom-ir/tests/obligations.rs)、[义务族记录](../records/2026-12-20-four-benchmark-obligation-family-regression.md)与[映射后的规范输入](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/)。P4-B 可以由具体世界直接进入。得到有限观察不要求已经从 P4-A 获得模型。

| 题目及两个错误候选 | P2 | P3 查询与 P4-A | P4-B 与后续缺口 |
| --- | --- | --- | --- |
| B01 订单 · `wrong-add` / `wrong-drop-zero` | 13 / 13 / 13 | 每候选 4 项结构支持、9 份 v0.5 请求，配 P4-A v0.2。27 份原容量查询在限内 | [单世界 v0.1](../records/2026-10-13-p4b-validation.md)，[离线批次](../records/2026-12-20-offline-verification-batch.md)。实际结果未取得，[E6](solver-execution-implementation-plan.md#e6-scope)不能替代正确候选 |
| B02 连接 · `wrong-constant-tier` / `wrong-region-join` | 8 / 8 / 8 | [ADR 0038](../adr/0038-p3-lookup-join-query-encoding.md)独立 join v0.1，每候选 4 份，12 份原容量全超限。即使缩小字节，P4-A 仍拒绝此 profile | [单世界 v0.2](../records/2026-12-20-p4b-lookup-join-validation.md)按 [ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md)重放。J5 见下，不进入 B01 批次 |
| B03 分组 · `wrong-single-group` / `wrong-unit-sum` | 14 / 17 / 17 | 缺 group 查询和请求配对，不能借用 map / filter | [单世界 v0.3](../records/2026-12-20-p4b-group-validation.md)按 [ADR 0036](../adr/0036-p4-group-concrete-replay.md)重放。覆盖和守恒分别归因，守恒查找键超预算返回 `ResourceLimit`。公共迁移另核 M2 |
| B04 敏感字段 · `wrong-sensitive-filter` / `wrong-sensitive-priority` | 10 / 13 / 10 | v0.5 单世界 15 份中 12 份在限内，3 份 `contract-guarantee` 超限。双世界查询与后端请求仍缺 | [双世界非干扰 v0.1](../records/2026-12-20-p4b-noninterference-validation.md)按 [ADR 0037](../adr/0037-p4-noninterference-concrete-replay.md)重放，[本机预览](../records/2026-12-20-ax-b04-dual-world-preview-and-query-size.md)不替代单世界保证 |

[原容量逐项尺寸与勘误](../records/2026-12-21-query-validation-errata.md#capacity)给出 B02 / B04 的 27 项测量，与首题的 27 份请求是两组材料。尺寸、profile 接受、工具与宿主资格、实际结果、独立复核逐层判断。[分项复测](../records/2026-12-21-p3-capacity.md)定位了输入主键、连接和契约查找的展开成本。[P4-A 探针](high-capacity-model-review.md)复现了函数定义的拒绝，现有 profile 与 1 MiB 限额维持。

[索引试验](high-capacity-index-review.md)已在原容量隔离核对 19 份完整正文，均在 1 MiB 内。容量 2、3 的限定二值域逐赋值与原判定一致。B04 剩余八项[暂停新增索引试验](../status/current.md#b04-index-pause)。试验独立计量，表中 join v0.1 和 v0.5 的尺寸与配对结论不变。

- B02 的 [连接总性](../records/2026-12-22-b02-totality.md)、[键与容量](../records/2026-12-22-b02-cardinality.md)、[双向行覆盖](../records/2026-12-22-b02-coverage.md)和[连接保证](../records/2026-12-21-b02-index.md)各三份。零匹配和多匹配由总性报告，唯一匹配后的错值由保证报告。键与容量、双向行覆盖另核对了就绪输入集合，用合成副本检验超限、删行、增行、重键与换序。
- [B04 单世界保证](../records/2026-12-21-b04-index.md)三份核对筛选空洞、公开字段、命中守卫及两种错误的违反集合。[四个节点总性](../records/2026-12-22-b04-totality.md)核对逐槽活动位与筛选故障传播。两批均保留完整 P2，未编码非干扰目标。

[原容量请求复核](../records/2026-12-21-p4-scalar-worlds.md)逐项确认 B02 的 12 个版本拒绝、B04 的 3 个尺寸拒绝和 12 个可规划请求。后 12 项用合成 stdout 核对世界与拒绝原因。[新配对试验](../records/2026-12-21-p4-uf-pairing.md)另用六个候选的标量构造函数模型，未生成新请求。恢复相同输入仍需独立核验[模型来源和重放配对](uf-pairing-review.md#handoff)。

<a id="j5"></a>

## J5 连接查询分组复核

以 [ADR 0038](../adr/0038-p3-lookup-join-query-encoding.md)、[冻结规则](map-filter-join-query-v0.1.md#严格检查与独立验收)和[审阅矩阵](p3-lookup-join-query-review.md)为准。以下只核对现有 join v0.1。原来的 [161 次预选比较](../records/2026-12-21-query-validation-errata.md#join)与 [494,022 次规范化世界比较](../records/2026-12-21-p3-join-cap2.md)仍可复查。新一批按每个原始符号赋值计数，不能与前两批相加。

| 组 | 本机复核材料 | 结果及边界 |
| --- | --- | --- |
| 1 · B02 三候选 | [容量 2](../records/2026-12-21-p3-join-assignments.md)与[容量 3](../records/2026-12-21-p3-join-cap3.md)各 12 目标 | 二值域内逐赋值一致。正确候选全假，常量错只违反保证，区域错可违反总性和保证。二值主键无法形成三行合法满表，另用 A / B / C 定向比较 48 次 |
| 2 · 匹配与 D2 | 容量 2 二值全赋值及[容量 3 边界](../records/2026-12-21-p3-join-boundaries.md) | 0 / 1 / 2 / 3 个匹配、唯一匹配越界和混合故障可区分。另一行匹配失败不会遮蔽可达的越界 |
| 3 · 上游、复合键与容量 | 容量 2 双上游、双键与 Option，另有容量 3 连接接容量 2 筛选 | 非激活与 None 载荷二值组合保留。左表容量为 3 时，连接输出容量 2 / 4 均在 P1 拒绝。合法下游超限 12 例只违反筛选总性与键容量。容量 3 边界组限于 1,028 份配置 |
| 4 · 严格检查与预算 | [原 Rust 测试](../../crates/axiom-ir/src/query/tests/join.rs)、[临时测试模块](../../scripts/review-p3-join-boundaries.rs)与[原容量数据](../records/2026-12-21-p3-capacity.tsv) | 核对逐字节重建、单字节篡改、旧版本与 P4-A 拒绝、group 和非干扰拒绝。另补 join 对 `exists_rows`、`count_where`、`sum_where` 的拒绝及超大输入的 `InputSlots` 失败 |

第 4 组在七个边界目标上将六项基础和七项紧凑预算同时设为实测值，全部重现相同字节及用量。分别减一，91 次均按对应资源和义务 ID 拒绝，覆盖 `IntegerDigits`。未测操作系统峰值内存。原容量审计使用测试预算生成完整正文，交付给 P4-A 的硬限始终不变。

容量 2 六组 30 目标共 14,352,384 次，容量 3 的 B02 三候选 12 目标共 201,326,592 次。前者检出七项定向变异，后者检出三项。**在声明的二值域内可以逐目标判定是否存在违反赋值。** 容量 3 的满表、算术和下游容量案例另计。未穷举三值满表、容量 3 复合键或任意类型域。整体验收须按上述分母复核，不能把有限观察升级为一般等价性、实际求解结果或 Evidence。

### 离线复跑

在主仓根使用本机已有的 Rust `1.97.1-aarch64-apple-darwin` 与启用断言的 Python。三条命令共用[临时副本构建入口](../../scripts/p3_review_workspace.py)，从原导出测试或补充模块重建输入。前两条逐字节对照留档的 TSV，第三条核对边界计数与拒绝分支。原容量与 P4-A 分别按上方专题复跑。

```sh
python3 -B scripts/check-p3-join-assignments.py --check
python3 -B scripts/review-p3-join-cap3.py --check
python3 -B scripts/review-p3-join-boundaries.py
```

## P5 与目标执行

[ADR 0032](../adr/0032-ax-b01-p5-component-entry.md)、[ADR 0033](../adr/0033-p5-host-data-ir-v02-pairing.md)和[ADR 0034](../adr/0034-p5-case-receipt-v02.md)分别限定夹具入口、IR 配对和同案回执。[Darwin arm64 七案](../records/2026-11-07-ax-b01-p5-darwin-release-review.md#本机生产接受)只接受指定 release 与宿主。P4 / P5 门控、P7 宿主、P8 输出黄金比较、P9 真实装配与独立交接见[完整依赖](../axiom-pipeline-first-slice-dependency-review.md#ax-b01-的真实-p0p9-依赖)。

## 核心组件的分阶段入口

[ADR 0016（Accepted）](../adr/0016-core-semantic-slice-entry.md)已接受 P1–P2 的窄入口例外，仅替代 ADR 0007 的组件实施先后要求。先交付真实 P1 IR / 类型检查组件，再在义务版本入口闭合后交付 P2；P3 的限定切片已另经 [ADR 0019](../adr/0019-map-filter-query-encoding.md) / [ADR 0020](../adr/0020-map-filter-node-totality.md) / [ADR 0021](../adr/0021-map-filter-key-cardinality.md) / [ADR 0022](../adr/0022-map-filter-row-coverage.md) / [ADR 0023](../adr/0023-core-empty-effect-derivation.md) / [ADR 0024](../adr/0024-core-field-origin-derivation.md) 接受，完整 P0–P9 与产品运行仍按原标准验收。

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

[ADR 0017](../adr/0017-ir-v0.2-support-boundaries-and-migration.md)扩展 P1 的精确输入范围为 v0.1 既有支持子集与 v0.2，闭合四项边界并增加显式迁移；它不接受新 Evidence profile，也不改变组件与完整生产阶段的区分。

[ADR 0018](../adr/0018-ir-derived-obligation-profile.md) 已按 ADR 0016 的更窄入口接受 P2 的 IR v0.2 / ir-derived profile；完整 Evidence v0.2 仍保留 ADR 0009 的规范、迁移与独立验收门禁，不能把旧 checker 的受限 v0.1 profile 外推到新格式。[P3-A](map-filter-query-v0.1.md) 仅编码 map / filter 的 numeric-range 与 contract-guarantee，[P3-B](map-filter-query-v0.2.md)在显式新 profile 增加节点 totality，[P3-C](map-filter-query-v0.3.md)再增加局部 key-cardinality，[P3-D](map-filter-query-v0.4.md)增加双向 row-coverage；[P3-E](core-empty-effects-v0.1.md)单独生成空效果结构记录，不扩张 query profile 或填证明状态；[P3-F](core-field-origin-v0.1.md)生成来源与标签分析记录，缺口不冒充反例；其余目标保留。这些组件都是中间里程碑，最终首域仍覆盖四题，不为单题建立硬编码路径。

每次交接分别报告：新增的实际能力、规范与独立期望、未覆盖范围、解除或保留的阻断，以及下一切片的直接依赖。检查数量、文档数量和取证成功数只说明各自验证范围，不能作为产品完成度。

P4 接续拆分为请求 / 响应 / 模型解码的 P4-A，与直接解释原 IR 的 WF / Pre / 五类精确目标重放的 P4-B。[ADR 0025（Accepted）](../adr/0025-p4-request-response-model-decoding.md)及[规则](p4-request-response-model-v0.1.md)接受并实现 P4-A 的内部范围；纯协议 / 世界候选不产生 attempt、反例或 Evidence 五态，范围接受、真实工具校准与完整管线验收分别处理。AX-B01 原容量的旧四版 query 与保留的 1 MiB stdin 上限有实际尺寸阻断，旧字节及拒绝行为继续保留。

[P4-B 精确范围](p4-concrete-target-replay-v0.1.md)与 [ADR 0026（Accepted）](../adr/0026-p4-concrete-target-replay.md)已接受并完成本机内部组件验收，见[验收记录](../records/2026-10-13-p4b-validation.md)；[查询尺寸审阅](ax-b01-query-size-review.md)保留原容量测量与压缩仍超限的实际结果。先验收具体重放不授权真实 solver 或新资源范围。

[ADR 0027（Accepted）](../adr/0027-compact-query-and-p4-binding.md)已另行接受 v0.5 紧凑查询 / query0.3 与 P4-A v0.2 的显式配对、规则绑定和独立 compact 预算。验收须同时核对实际新字节的有限语义、符号恢复、旧四版兼容及完整模型候选接续；AX-B01 已通过原容量字节门槛，真实 128 MiB / 6 s 求解可行性仍须单独校准。不得把单批压缩结果外推为任意输入可行或形式等价证明。

真实后端的窄诊断入口按 [ADR 0028](../adr/0028-bounded-solver-calibration-entry.md)、Linux 监督按 [ADR 0029](../adr/0029-solver-linux-supervision-and-capabilities.md)、bootstrap / 构建来源按 [ADR 0030](../adr/0030-solver-bootstrap-ffi-and-build-provenance.md)分别验收；本地固定 cvc5 新构建候选的来源保证由 [ADR 0031](../adr/0031-local-cvc5-build-provenance-boundary.md)限定替代为受控输入集合、阶段来源与稳定链接输入对账，不再声明完整逐次读取历史。模拟组件、原生源码、离线材料核对、工具输入接受、目标制品和实际能力是不同交付；来源与构建工作必须直接服务受限校准，不替代真实 P0–P9 或独立 checker 验收。

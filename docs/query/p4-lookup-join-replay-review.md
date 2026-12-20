# P4-B `lookup_join` 具体目标重放与诊断窄切片审阅

日期：2026-12-20。状态：**已审阅采纳（D1–D4 已按 [ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md) 接受，正式规则冻结于 [P4-B v0.2](p4-concrete-target-replay-v0.2.md)）**。

用途：为推进四题语义闭环中 AX-B02（`lookup_join` 与嵌套查找）的具体输入重放与本机行诊断，先明确新显式 profile 的语义边界、归因待决项、预算规则、独立手算区分矩阵与兼容性约束，供项目所有者审阅决策。

目标读者：项目所有者、P4-B 重放与诊断实现者、独立验收作者。

明确不包含：

- 不修改已接受的 [P4-B v0.1 规范](p4-concrete-target-replay-v0.1.md)、[ADR 0026](../adr/0026-p4-concrete-target-replay.md) 或其冻结 `rule_digest`；
- 不定义 `lookup_join` 的 P3 SMT 查询编码（P3 查询与 `verification::batch` 扩展另行审阅）；
- 不包含 `group`、`exists_rows`、`count_where`、`sum_where` 或 `noninterference` 双世界重放；
- 不改变 AX-B01 顺位、G0 暂停、C3 阻断、P6 关闭、Evidence 五态或正式 Agent 实验预注册；
- 本草案本身不授予代码实现、新公共格式发布或外部工具执行授权。

## 1. 背景与既有基线

[开发目标与验收计划](../development-plan.md#里程碑与完成标准)要求生产路径最终覆盖 AX-B01 至 AX-B04，不长期停留在 AX-B01 单题。核对仓库现行实现后，AX-B02 的已有组件基线如下：

| 阶段 / 组件 | 对 `lookup_join` 的现状 | 依据 |
| --- | --- | --- |
| P1（规范化与类型分析） | 已支持 `lookup_join` 节点、`pairs` 排序去重、通用相等检查、左键直接双射投影及 `[left_row, right_row]` 环境 | [IR v0.2](../ir/axiom-ir-v0.2.md#lookup_join) · [`nodes.rs`](../../crates/axiom-ir/src/nodes.rs) · [`expressions.rs`](../../crates/axiom-ir/src/expressions.rs) |
| P2（IR 派生义务 v0.2） | 已生成 AX-B02 三候选各 8 项义务并由四题义务族回归锁住 | [P2 v0.2](../evidence/ir-derived-obligations-v0.2.md) · [义务测试](../../crates/axiom-ir/tests/obligations.rs) |
| P3-E / P3-F（结构推导） | 已支持 `lookup_join` 的 `effect-empty` 与 `field-origin` 推导 | [`effects/rules.rs`](../../crates/axiom-ir/src/effects/rules.rs) · [`origins/nodes.rs`](../../crates/axiom-ir/src/origins/nodes.rs) |
| P4-B v0.1（具体目标重放） | 显式拒绝 `lookup_join`（整图支持扫描返回 `UnsupportedFeature`） | [P4-B v0.1](p4-concrete-target-replay-v0.1.md#规范来源与支持集合) |
| P3 查询与 `verification::batch` | 仅支持 `map` / `filter`，继续拒绝 AX-B02 候选 | [离线批次记录](../records/2026-12-20-offline-verification-batch.md) |

AX-B02 三份已迁移的 IR v0.2 原件（[`ax-b02-correct.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-correct.jcs)、[`ax-b02-wrong-region-join.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-wrong-region-join.jcs)、[`ax-b02-wrong-constant-tier.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-wrong-constant-tier.jcs)）共享同一对输入接口（`orders`、`customers`）、同一输出接口（`order_tiers`）、同一 `assume`（`sha256:79085e46...`，要求每笔订单在 `customers` 中按 `customer_id` 可查到）和同一 `guarantee`（`sha256:9e901693...`，嵌套两次 `match_option(lookup(...))` 比较 `order_tiers[o.order_id].tier == customers[o.customer_id].tier`）。

每份候选的 8 项 P2 v0.2 义务中，4 项结构义务（`ir-structure`、`effect-empty` 与两个 `field-origin`）已具备本机实现；剩余 4 项动态义务正是本窄切片要覆盖的目标：

| 候选 | `totality` | `key-cardinality` | `row-coverage` | `contract-guarantee` |
| --- | --- | --- | --- | --- |
| `ax-b02-correct` | `5970af13` | `b0820761` | `a26aa9f0` | `ad668830` |
| `ax-b02-wrong-region-join` | `c8d2f8f5` | `cbc60732` | `80e6e33e` | `6f8efbda` |
| `ax-b02-wrong-constant-tier` | `fa856a22` | `adf93a95` | `30c01775` | `3387a67c` |

完整义务定义与摘要见 [`contracts/ir-derived-obligations-v0.2/sets/`](../../contracts/ir-derived-obligations-v0.2/README.md)。AX-B02 三候选不含算术表达式，但一般 `lookup_join` 节点的 `fields` 允许出现算术，因此本审阅同时覆盖 `numeric-range`。

## 2. 拟议显式 Profile 与兼容边界

1. **严格冻结 v0.1**：`axiom-p4-map-filter-replay-v0.1` 的规格文档、规范字节、`rule_digest` 和对 `lookup_join` 的 `UnsupportedFeature` 拒绝行为必须原样保留，不能原地向 v0.1 塞入新节点或新 `cause` 变体。
2. **新增显式 Profile**：拟议新增 `axiom-p4-map-filter-join-replay-v0.2`（需在审阅确认后由专门 ADR 冻结对应 `p4-concrete-target-replay-v0.2.md` 及其 `rule_digest`）。
3. **精确支持集合**：
   - 节点集合：`input`、`filter`、`map`、`lookup_join`。
   - 表达式集合：沿用 v0.1 全部表达式（不含 `exists_rows`、`count_where`、`sum_where`）；`lookup_join.fields` 表达式环境为 `[left_row, right_row]`（`bound(0)` 为左行，`bound(1)` 为右行）。
   - 目标集合：沿用 v0.1 五类 `prove` 目标（`numeric-range`、`totality`、`key-cardinality`、`row-coverage`、`contract-guarantee`）。
   - 整图支持扫描仍先于输入与目标求值执行；`group`、`exists_rows`、`count_where`、`sum_where` 继续以 `UnsupportedFeature` 拒绝并定位 anchor / 功能；`noninterference` 契约保留身份且不作为单世界 Pre 或 guarantee。
4. **来源与管线隔离**：
   - 在 P3 `lookup_join` 查询编码尚未独立审阅接受前，v0.2 重放入口只开放 `provided-world` 有限输入重放（`model-candidate` 路径对不支持的 query profile 保持原有拒绝，不构造虚构请求或响应）；
   - `verification::plan_compact_verification`、`verification::batch` 和 `solver-diagnostic-host` 不因本草案扩展 AX-B02 占位清单。

## 3. 核心语义与四项待决设计边界

依据[首域语义 v0.2](../semantics/keyed-finite-table-semantics-v0.2.md#恰好一次等值连接)，对 `lookup_join(L, R, pairs)` 的每个左行 `l ∈ L`，定义匹配集合：

`Matches(l) = { r ∈ R | pairs 中每对 (fl, fr) 均满足 l[fl] == r[fr] }`

语义要求对每个左行 `l` 满足 `|Matches(l)| = 1`；零匹配或多匹配均不满足连接契约，且首版不提供外连接、挑第一行或默认填充。落地到 P4-B 内部观察前，须由项目所有者确认以下四项边界（D1–D4）：

### D1：连接匹配失败（`|Matches(l)| != 1`）的 `cause` 与归因模型

P4-B v0.1 的 `cause` 仅有 `range`、`capacity`、`dependency` 三类，无法诚实表达 `|Matches(l)| == 0` 或 `|Matches(l)| > 1`。这里存在两种互斥方案：

| 维度 | 方案 A（推荐）：唯一匹配进入 `Ready`，新增闭合 `cause: join-match` | 方案 B：多匹配扇出写入 `O*`，仅零匹配使 `Ready = false` |
| --- | --- | --- |
| 语义一致性 | 零匹配与多匹配同样缺乏唯一 `[left_row, right_row]` 投影环境，统一判为 `ready = false, ok = false`，绝不构造未定义的 `O*` 占位行 | 多匹配时强行按笛卡尔扇出计算 `fields` 生成多行 `O*`，与零匹配行为分裂；若某匹配右行触发 `fields` 算术越界会混淆归因 |
| `totality` 观察 | 零匹配与多匹配均判 `target-violated`，`cause` 为 `{kind:"join-match", node, left_key, matches, right_keys}`（`matches` 为 `"0"` 或 `>= "2"`） | 仅零匹配判 `totality` 违反，多匹配推给 `key-cardinality` / `row-coverage` |
| `key-cardinality` / `row-coverage` 观察 | `|Matches(l)| != 1` 时 `ready: false` 并携带同一 `join-match` 根因，返回 `target-not-violated`（与 v0.1 `Ready = false` 纪律一致）；`Ready = true` 时按 `left.rows` 直接投影左键核对双向覆盖与基数 | 多匹配在 `O*` 上报重复左键或超容量，但零匹配仍无法生成 `O*` 只能走 `ready: false` |
| `contract-guarantee` 观察 | 零匹配与多匹配均报 `target-violated`，`reason: "program-fault"`，根因指向同一 `join-match` | 多匹配经由 `key-cardinality` / `capacity` 失败仍报 `program-fault`，但根因分裂 |
| 与旧基准标签的关系 | 保持 [P2 v0.2](../evidence/ir-derived-obligations-v0.2.md) 与[四题对照稿](../research/surface-syntax-examples.md#customer-bindings)的边界：不将 v0.1 基准期望 `wrong-region-join -> key-cardinality` 硬搬为 v0.2 归因 | 表面更贴近旧 v0.1 标签，但破坏了“仅在所有输入行有定义时才形成 `O*`”的 v0.1 不变量 |

**推荐选择方案 A**：新增闭合 `cause` 变体：

```json
{
  "kind": "join-match",
  "left_key": [ "..." ],
  "matches": "2",
  "node": "sha256:<join-node-id>",
  "right_keys": [ [ "..." ], [ "..." ] ]
}
```

- `left_key` 按左表主键顺序编码为有类型标量数组；
- `matches` 为规范十进制字符串（`"0"` 或大于等于 `"2"` 的精确匹配数）；
- `right_keys` 按右表规范主键顺序完整列出全部匹配右行的主键（零匹配时为空数组 `[]`），其构造与输出受 `value_cells` 与 `output_bytes` 显式预算约束，绝不静默截断；
- 当多个左行同时匹配失败时，按左表规范主键顺序选择首个失败左行作为确定性首见证。

### D2：`lookup_join.fields` 中 `numeric-range` 的可达性与求值次序

当 `lookup_join.fields` 包含算术表达式时，需要确定某左行 `l1` 匹配失败（`|Matches(l1)| != 1`）是否屏蔽另一左行 `l0`（`|Matches(l0)| == 1`）上的 `numeric-range` 实例：

- **推荐规则（逐左行检查并收集可达实例）**：按左表规范主键顺序遍历每个左行 `l`。先扫描全部右行求 `Matches(l)`：
  - 若 `|Matches(l)| != 1`：记录该节点首个 `join-match` 原因（若尚未记录），不对该行求值 `fields`（不制造假右行），继续扫描其余左行以保持与其他严格构造一致的可达性观察；
  - 若 `|Matches(l)| == 1`：以唯一 `[l, r]` 严格求值所有 `fields`（不因首个字段范围故障跳过同左行的其他兄弟字段，沿用 v0.1 严格兄弟规则），记录所有到达的 `numeric-range` 实例与首个范围故障；
  - 节点最终 `ready = true` 当且仅当两上游均 `ok`、所有左行均满足 `|Matches(l)| == 1` 且所有 `fields` 求值无故障；若同时存在 `join-match` 与 `range` 故障，按左表规范主键顺序（同行先判匹配唯一性再求 `fields`）确定首个节点故障原因。
- 若所有左行均唯一匹配且 `fields` 无故障，则得到容量前候选 `O*`（`selected = left.rows`），随后再按 v0.1 规则检查 `O*` 的重复键与声明容量以决定节点 `ok`。

### D3：双上游依赖失败的确定性先序

`lookup_join` 同时依赖 `left` 与 `right` 两个上游节点。当任一上游 `!ok` 时，本节点不执行连接扫描，标记 `ready = false, ok = false`，`cause` 为 `{ kind: "dependency", node, source, cause }`：

- 仅 `left` 失败 → `source = left`；
- 仅 `right` 失败 → `source = right`；
- **`left` 与 `right` 同时失败 → 固定先取 `left`**（与左表覆盖基准一致，保证确定性见证不依赖哈希或遍历偶然顺序）。

### D4：`location.context` 与本机行诊断边界

1. **规范观察的 `location.context`**：在 `lookup_join.fields` 求值时，动态上下文按“左行在外、唯一匹配右行在内”的顺序压入两项：`[{ node: left_id, key: left_key }, { node: right_id, key: right_key }]`。它唯一确定所求值的行对，与 v0.1 的外到内上下文约定一致。
2. **本机逐行诊断（`RowDiagnosis`）隔离**：AX-B02 的 `contract-guarantee` 在 `forall_rows(orders)` 下嵌套两层 `match_option(lookup(...))`，并在最内层比较 `Enum` 字段 `r.tier == c.tier`（路径深度 6）。后续实现可另行扩展 `DiagnosedReplay` / `RowDiagnosis` 以支持嵌套查找路径和枚举字段不符（如定位 `order_id = O1`，引用 `customers[C1].tier = gold`，实际 `order_tiers[O1].tier = silver`），且必须遵守既有红线：**诊断只读取已发生的求值追踪，绝不改变 `TargetReplayObservation` 的规范字节与摘要**。

## 4. `pairs` 相等语义、扫描与预算规则

1. **通用相等**：`pairs` 中每对 `(fl, fr)` 的类型由 P1 保证一致且属于通用相等支持集合（`bool`、`int`、`fixed`、`text`、`enum` 及嵌套 `Option`；记录及含记录的 `Option` 已由 P1 拒绝）。相等判断复用 v0.1 的精确标量 / `Option` 相等逻辑，不做 Text NFC 或隐式数值转换。
2. **禁止首命中短路**：为可靠识别 `|Matches(l)| > 1`，对每个左行 `l` 必须核对全部活动右行（或在预算内按键值建索引并保留全部重复右行），不得在找到第一条匹配右行后停止。
3. **显式有界收费**：沿用既有 `ReplayLimits` 成员，不新增未受控缓冲：
   - 每次 `(l, r)` 配对循环步先扣 `evaluation_steps`；
   - 每对字段比较先按类型扣 `comparisons`，并按实际访问位数 / 字节扣 `digit_work` / `text_bytes`（长公共前缀文本不得只按一次比较计费）；
   - 记录匹配右行索引与构造 `join-match` 的 `left_key` / `right_keys` 前扣 `value_cells`；
   - 构造 `O*` 与输出记录字段时按实际活动行数扣 `rows` 与 `value_cells`；
   - 最终两遍迭代计字节后检查 `output_bytes`，预算耗尽直接返回 `ReplayError::ResourceLimit`，绝不产生部分观察或降级为 `target-not-violated`。

## 5. AX-B02 独立手算区分矩阵与验收集合

以下五组输入用于 AX-B02 三候选的独立手算验收（基于 [AX-B02 公开夹具](../../benchmarks/keyed-finite-table-v0.1/ax-b02/fixtures/base.input.json) 与[四题对照稿](../research/surface-syntax-examples.md#customer-bindings)的区分输入，不改写既有冻结基准文件）。采用方案 A 时，4 项动态目标的手算预期如下：

| 输入场景 | `ax-b02-correct` | `ax-b02-wrong-region-join` | `ax-b02-wrong-constant-tier` | 检验目的 |
| --- | --- | --- | --- | --- |
| 1. `base`（`O1->C1(north,gold)`、`O2->C2(north,silver)`，订单均 `north`） | 4 项均 `target-not-violated` | `totality` 违例（`join-match`, `O1`, `matches:"2"`, `right_keys:[C1,C2]`）；`contract-guarantee` 违例（`program-fault`）；`key-cardinality` / `row-coverage` 为 `ready:false`（`target-not-violated`） | `totality` / `key-cardinality` / `row-coverage` 均 `target-not-violated`；`contract-guarantee` 违例（`false`，`O1` 要求 `gold`、实际 `silver`） | 区分多匹配故障与常量投影错误 |
| 2. `only-o2`（仅保留 `O2`，两客户均在 `north`） | 4 项均 `target-not-violated` | `totality` 与 `contract-guarantee` 仍因 `O2` 多匹配（`matches:"2"`）违例 | **4 项均 `target-not-violated`**（`C2` 恰为 `silver`） | 验证 `target-not-violated` 仅对当前有限输入成立，绝不外推普遍正确 |
| 3. `zero-match`（仅 `O1`，改 `O1.region="south"`，两客户均在 `north`） | 4 项均 `target-not-violated` | `totality` 违例（`join-match`, `O1`, `matches:"0"`, `right_keys:[]`）；`contract-guarantee` 违例（`program-fault`）；两关系目标 `ready:false` | `contract-guarantee` 违例（`false`，`O1`） | 区分零匹配与多匹配，禁止补默认行 |
| 4. `wrong-unique-match`（仅 `O1(north)` 引 `C1(south,gold)`，另含 `C2(north,silver)`） | 4 项均 `target-not-violated` | `totality` / `key-cardinality` / `row-coverage` **均 `target-not-violated`**（`O1` 按地区唯一命中 `C2`）；**仅 `contract-guarantee` 违例**（`false`，关联错客户得 `silver != gold`） | `contract-guarantee` 违例（`false`，`O1`） | 证明连接唯一匹配不等于业务正确，必须靠 `contract-guarantee` 归因 |
| 5. `invalid`（`OX` 引不存在的 `C404`，客户含 `C1`/`C2`） | 4 项均 `pre-rejected`（`assume 79085e46`, `reason:"false"`） | 4 项均 `pre-rejected` | 4 项均 `pre-rejected` | 验证无效外键在 Pre 拒绝，不执行连接，也不被同区客户掩盖 |

除上述五组 AX-B02 核心对照外，后续实现还须提供独立合成向量与 Python 独立解释器核对：

- **空表边界**：空 `orders` + 非空 `customers`（三候选 4 项均 `target-not-violated`，不暗加非空性）；双空表；非空 `orders` + 空 `customers`（无外键假设时触发 `join-match`, `matches:"0"`）。
- **复合与可选连接键**：双字段 `pairs`（如 `(Int, Option<Text>)`），覆盖 `None == None` 触发多匹配、`Some("a") != None`、长公共前缀 Text 预算。
- **左键重命名与换序投影**：复合左主键在 `lookup_join.fields` 中重命名与换序，核对 `row-coverage` 双向恰好一次键映射与局部变异负例。
- **连接内算术越界**：合成 `lookup_join.fields` 含 `int_add` 越界，覆盖全唯一匹配时 `numeric-range` / `totality` / `contract-guarantee` 归因，以及与另一左行 `join-match` 并存时的 D2 可达性与首见证次序。
- **双上游依赖失败**：构造 `filter`/`map` 上游在 `left`、`right` 与两侧同时故障的合成图，验证 D3 先 `left` 后 `right`。
- **预算与严格重建拒绝**：逐项测试 `comparisons`、`text_bytes`、`value_cells`、`rows`、`output_bytes` 差一边界，验证 `check_target_replay` 拒绝篡改观察与跨 profile 混用（v0.1 继续拒绝全部 `lookup_join` IR）。

## 6. 停止线与后续进入条件

1. 本审阅草案须经项目所有者确认 D1–D4（特别是方案 A 与 `join-match` 闭合形状），再立项专门 ADR 冻结 `docs/query/p4-concrete-target-replay-v0.2.md`，随后才进入 `radishaxiom-ir` 代码实现、独立 Python 解释器验收与本机行诊断扩展。
2. 完成 P4-B v0.2 本机验收后，仍只产生有限输入重放观察与本机预览，不自动开放 `verification::batch`（须另经 P3 `lookup_join` 查询编码审阅后才能构造后端请求与完整离线批次清单）。
3. 本路线与 AX-B01 真实后端路径（G0 / C3 / P6）保持独立，不改变既有停止线、Evidence 五态定义或实验预注册。

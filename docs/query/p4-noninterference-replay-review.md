# P4-B 双世界 `noninterference` 具体目标重放窄切片审阅

日期：2026-12-20。状态：**已审阅采纳（N1–N5 已按 [ADR 0037](../adr/0037-p4-noninterference-concrete-replay.md) 接受，正式规则冻结于 [P4-B 双世界 `noninterference` v0.1](p4-noninterference-replay-v0.1.md)）**。

用途：为补齐四题具体输入重放拼图的最后一块——AX-B04 及一般受保护程序的双世界 `noninterference` 有限重放，明确独立双世界入口、公开等价核验、五类违例归因、敏感值脱敏、预算模型、独立手算区分矩阵与兼容边界（N1–N5），供项目所有者审阅决策。

目标读者：项目所有者、P4-B 重放实现者、独立验收作者。

明确不包含：

- 不修改已接受的单世界 [P4-B v0.1](p4-concrete-target-replay-v0.1.md)（[ADR 0026](../adr/0026-p4-concrete-target-replay.md)）、[v0.2](p4-concrete-target-replay-v0.2.md)（[ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md)）或 [v0.3](p4-concrete-target-replay-v0.3.md)（[ADR 0036](../adr/0036-p4-group-concrete-replay.md)）及其冻结 `rule_digest`；
- 不定义 `noninterference` 的 P3 SMT 双世界查询编码（P3 查询与 `verification::batch` 扩展另行审阅）；
- 不涵盖执行时间、内存占用或宿主日志等侧信道（遵循[首域语义 v0.2](../semantics/keyed-finite-table-semantics-v0.2.md#非干扰语义)未覆盖边界）；
- 不改变 AX-B01 顺位、G0 暂停、C3 阻断、P6 关闭、Evidence 五态或正式 Agent 实验预注册；
- 本草案本身不授予代码实现、新公共格式发布或外部工具执行授权。

## 1. 背景与既有基线

经过 P4-B v0.1–v0.3 后，AX-B01、AX-B02 与 AX-B03 的全部单世界动态目标均已完成独立 Python 交叉验收；AX-B04（工单最小化导出）的 4 / 7 / 4 项单世界动态目标（`totality`、`key-cardinality`、`row-coverage`、`contract-guarantee`）仅使用 `input` / `filter` / `map` 也已由现有单世界入口覆盖。四题具体目标重放仅剩 `noninterference` 一类义务尚未支持：

| 阶段 / 组件 | 对 `noninterference` 的现状 | 依据 |
| --- | --- | --- |
| P1（规范化与类型分析） | 已支持 `noninterference` 契约（`inputs`、`outputs` 排序去重与接口解析）及字段 `public` / `sensitive` 标签 | [IR v0.2](../ir/axiom-ir-v0.2.md#非干扰) |
| P2（IR 派生义务 v0.2） | 已为 AX-B04 三候选各生成独立 `noninterference` 与 `contract-guarantee` 义务，并由四题义务族回归锁住 | [P2 v0.2](../evidence/ir-derived-obligations-v0.2.md) · [义务测试](../../crates/axiom-ir/tests/obligations.rs) |
| P3-E / P3-F（结构推导） | 已支持全部 5 项结构义务（`ir-structure`、`effect-empty`、3 项 `field-origin`） | [`origins/nodes.rs`](../../crates/axiom-ir/src/origins/nodes.rs) |
| P4-B 单世界 v0.1–v0.3 | 显式拒绝 `ObligationKind::Noninterference`（`UnsupportedKind`），单世界无法判断关系性质 | [P4-B v0.3](p4-concrete-target-replay-v0.3.md) |

AX-B04 三份已迁移 IR v0.2 原件（[`ax-b04-correct.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-correct.jcs)、[`ax-b04-wrong-sensitive-filter.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-wrong-sensitive-filter.jcs)、[`ax-b04-wrong-sensitive-priority.jcs`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-wrong-sensitive-priority.jcs)）共享同一 `noninterference` 契约（`sha256:47b4dbff...`，`inputs: ["tickets"]`、`outputs: ["export"]`）与同一逐行 `guarantee`（`sha256:c06ff66a...`），P2 v0.2 中的目标 ID 为：

| 候选 | `noninterference` 义务 ID | `contract-guarantee` 义务 ID | 关键差异 |
| --- | --- | --- | --- |
| `ax-b04-correct` | `sha256:4b6427ff` | `sha256:6375731d` | 直接 `map` 投影 `ticket_id`、`category`、`priority` |
| `ax-b04-wrong-sensitive-filter` | `sha256:5962ab75` | `sha256:94ddccc9` | 上游 `filter` 按敏感字段 `contact_email == "a@example.test"` 筛选 |
| `ax-b04-wrong-sensitive-priority` | `sha256:c394cfd1` | `sha256:c4e46829` | `map` 中用 `contact_email == "a@example.test"` 派生公开字段 `priority` |

## 2. 拟议独立入口与兼容边界

1. **严格冻结单世界 v0.1–v0.3**：`replay_target` / `check_target_replay` 与 v0.1 / v0.2 / v0.3 的规范字节、`rule_digest` 及对 `ObligationKind::Noninterference` 的 `UnsupportedKind` 拒绝保持不变。
2. **新增独立双世界入口（N1）**：
   - 入口：`replay_noninterference` 与 `check_noninterference_replay`，显式接收 `NoninterferenceReplayProfile::PairV0_1`（字符串身份 `axiom-p4-noninterference-replay-v0.1`）、`NoninterferenceReplayInput`（含 `world_left` 与 `world_right` 两份规范 world bytes）及显式 `ReplayLimits`。
   - 制品：`format` 为 `axiom-p4-noninterference-replay-observation`，`version` 为 `"0.1"`，绑定独立规则文档 `p4-noninterference-replay-v0.1.md` 的 `rule_digest`，同时记录 `left_world_raw_digest` 与 `right_world_raw_digest`。
   - 支持节点与表达式：两侧求值直接复用 v0.3 支持集合（`input`、`filter`、`map`、`lookup_join`、`group`、`count_where`、`sum_where`），继续拒绝 `exists_rows`（`UnsupportedFeature`）；目标种类仅接受 `ObligationKind::Noninterference`（其他种类返回 `UnsupportedKind`）。

## 3. 核心语义与五项待决设计边界（N1–N5）

依据[首域语义 v0.2](../semantics/keyed-finite-table-semantics-v0.2.md#非干扰语义)：

`I1 ~=public I2  =>  Eval(P, I1) = Eval(P, I2)`

### N1：独立双世界入口 vs 扩充单世界 `ReplayWorldInput`

- **方案 A（推荐）**：单独提供 `replay_noninterference` / `check_noninterference_replay` 与 `NoninterferenceReplayObservation`。在类型层面彻底隔离单世界与双世界，杜绝“单世界传入 `noninterference`”或“双世界传入单世界目标”的非法组合，且单世界 v0.1–v0.3 零回归风险。
- **方案 B**：在 `ReplayWorldInput` 中增加 `Pair(&[u8], &[u8])` 变体并复用 `replay_target`。会把单/双世界分支混入同一顶层制品格式（`world_raw_digest` vs 双摘要），增加调用方与消费方歧义。

### N2：双世界核验次序与 `I1 ~=public I2` 公开等价检查

确定性拒绝与判定次序固定为：

1. profile / IR v0.2 / 完整 P2 绑定、目标必须为 `noninterference`（`prove`）、整图支持扫描（复用 v0.3 扫描并拒绝 `exists_rows`）；
2. 依次严格解析 `world_left` 与 `world_right`（格式或规范序错误返回 `WorldFormat` / `NonCanonicalWorld`）；
3. 依次核验 `WF(I1)` 与 `WF(I2)`：任一侧不通过即停止，返回 `result.kind = "input-rejected"`，携带 `side: "left" | "right"` 及原 `{interface, rows, path, reason}`；
4. 依次求值全部 `assume` 核验 `Pre(I1)` 与 `Pre(I2)`：任一侧不通过即停止，返回 `result.kind = "pre-rejected"`，携带 `side: "left" | "right"` 及原 `{contract, reason, location}`；
5. **公开等价检查 `I1 ~=public I2`**（按端口名排序遍历全部输入接口）：
   - 对属于 `contract.inputs` 的输入端口：要求两侧行数一致、规范主键序列逐行一致、所有 `public` 字段（含递归嵌套 `Record` / `Option<Record>` 内的 `public` 字段）值完全相等，只允许 `sensitive` 字段值不同；
   - 对不属于 `contract.inputs` 的其余输入端口（多输入程序）：要求两侧**全部字段**（含 `public` 与 `sensitive`）完全相等，防止未声明端口的敏感变化污染判断；
   - 若不满足公开等价，返回独立观察 `result.kind = "pair-not-public-equivalent"`（既不伪装为 `target-violated`，也不伪装为 `target-not-violated`），携带首个差异定位：`{interface, reason ("row-count" | "key-mismatch" | "public-field-mismatch" | "undeclared-input-mismatch"), key, path}`；
   - 公开等价通过时，记录实际发生差异的敏感字段位置列表 `changed_sensitive_locations: [{interface, key, path}]`（`key` 必为 `public`，**不输出敏感字段原始值**；两侧完全相同时该列表为空，仍继续比较输出）。

### N3：两侧程序求值与输出比较归因（含双侧均故障边界）

在 `WF(I1) ∧ WF(I2) ∧ Pre(I1) ∧ Pre(I2) ∧ (I1 ~=public I2)` 成立后，分别在 `I1` 与 `I2` 上完整求值 DAG，然后按以下确定性次序比较：

1. **终止/故障对称性（`ProgramOK(I1)` vs `ProgramOK(I2)`）**：
   - 若 `ProgramOK(I1) != ProgramOK(I2)`（一侧成功、一侧因 `range` / `capacity` / `join-match` / `dependency` 失败）→ 返回 `target-violated`，见证为：
     `{kind:"noninterference", contract, reason:"termination-mismatch", left_ok, right_ok, cause}`（`cause` 为失败一侧拓扑序首个失败节点原因）；
   - **若两侧均失败（`!ProgramOK(I1) && !ProgramOK(I2)`）**：
     - **方案 A（推荐）**：返回 `target-not-violated`，`observation` 显式标明 `program_ok: false` 并携带 `left_cause`、`right_cause` 与 `changed_sensitive_locations`（说明程序本身未通过 `totality`，但此输入对未展示“一侧成功一侧故障”或公开输出差异）；
     - **方案 B**：比较 `left_cause` 与 `right_cause` 字节，不同则报 `fault-mismatch` 违例（会受具体故障位置中的内部节点路径影响，易与单世界 `totality` 归因混淆）。
2. **受保护输出逐表比较（`ProgramOK(I1) && ProgramOK(I2)`）**：按 `contract.outputs` 名称排序逐表核对：
   - **行存在性**：按规范输出主键顺序归并比对两侧键集合；首个仅在一侧出现的键返回 `target-violated`，见证为：
     `{kind:"noninterference", contract, reason:"row-presence-mismatch", output, key, left_present, right_present}`；
   - **字段值比较**：对两侧共有主键，按输出记录字段名排序（嵌套 `Record` / `Option` 深度优先）逐字段比较；首个值差异返回 `target-violated`，见证为：
     `{kind:"noninterference", contract, reason:"field-value-mismatch", output, key, path, field_label, ...}`（公开字段附带 `left_value`、`right_value`；若输出字段本身标注 `sensitive`，按 N4 脱敏处理）；
   - 全部受保护输出一致 → 返回 `target-not-violated`，`observation` 闭合为：
     `{kind:"noninterference", contract, program_ok:true, outputs_checked, changed_sensitive_locations}`。

### N4：输出全字段比较与敏感值脱敏原则

- 对 `contract.outputs` 中的输出表比较**全部输出字段**，既能捕获“由敏感字段派生公开字段”（如 `ax-b04-wrong-sensitive-priority` 改变 `priority`），也能捕获“直接投影敏感字段到输出”（语义明确列为违例）。
- 遵守凭据与敏感输入脱敏红线：
  - 输入侧 `changed_sensitive_locations` 仅记录 `{interface, key, path}`，绝不回显输入敏感值；
  - 输出侧若发生差异的字段自身标注 `sensitive`，见证记录 `field_label: "sensitive"` 与 `values_redacted: true`，不把敏感字段原文写入观察字节；若字段标注 `public`（如 `priority`），完整记录有类型 `left_value` 与 `right_value`。

### N5：双世界预算与独立验收隔离

- 复用 `ReplayLimits`：整次双世界重放共享一份显式 `ReplayLimits`（两侧解析、求值、公开等价核对、输出比对与两遍编码统一扣费并防溢出，预算耗尽返回 `ReplayError::ResourceLimit`，无部分观察）；
- 保持 `verification::batch`、`plan_compact_verification` 与 P3 查询编码边界不变（不因 P4-B 双世界重放支持而为 AX-B04 生成占位批次清单）。

## 4. AX-B04 独立手算区分矩阵与合成验收集合

以下五组输入对用于 AX-B04 三候选的独立手算验收（基于 [AX-B04 公开夹具](../../benchmarks/keyed-finite-table-v0.1/ax-b04/fixtures/base.input.json) 与[离线审阅记录](../research/surface-syntax-examples.md#ax-b04-离线审阅记录)，不修改冻结基准）：

| 输入对 `(I1, I2)` | `ax-b04-correct` | `ax-b04-wrong-sensitive-filter` | `ax-b04-wrong-sensitive-priority` | 检验目的 |
| --- | --- | --- | --- | --- |
| 1. `(base, boundary)`（仅 `T1` 改 `contact_email` 与 `internal_note`） | `target-not-violated`（`program_ok:true`，2 处敏感位置变化） | `target-violated`（`row-presence-mismatch`，`export["T1"]`，`left_present:true, right_present:false`） | `target-violated`（`field-value-mismatch`，`export["T1"].priority`，`high` vs `low`） | 区分行存在性泄漏与公开字段值泄漏 |
| 2. `(base, note-only)`（仅 `T1` 改 `internal_note`，邮箱保持 `a@example.test`） | `target-not-violated`（1 处敏感位置变化） | **`target-not-violated`**（未触发邮箱条件） | **`target-not-violated`**（未触发邮箱条件） | 证明有限输入对未违反不构成普遍非干扰，并验证控制对照 |
| 3. `(base, public-priority-diff)`（`T1.priority` 改为 `low`） | `pair-not-public-equivalent`（`public-field-mismatch`, `tickets["T1"].priority`） | `pair-not-public-equivalent` | `pair-not-public-equivalent` | 拒绝非公开等价输入对，不误报程序违例 |
| 4. `(base, drop-t2)`（右侧缺少 `T2`） | `pair-not-public-equivalent`（`row-count`） | `pair-not-public-equivalent` | `pair-not-public-equivalent` | 拒绝键集合不一致输入对 |
| 5. `(invalid, base)` 与 `(base, invalid)`（重复键 `T1`） | `input-rejected`（分别标 `side:"left"` / `"right"`） | `input-rejected` | `input-rejected` | 区分左右侧输入拒绝，不进入程序求值 |

除 AX-B04 外，后续实现还须配合独立 Python 双世界解释器覆盖合成边界：

- **`pre-rejected` 左右侧区分**：含 `assume` 的程序在左侧或右侧单独违反前置条件；
- **`termination-mismatch` 泄漏**：敏感字段驱动算术越界或 `lookup_join` `join-match`，使左侧成功而右侧失败（验证敏感控制流导致终止差异被捕获）；
- **双侧均故障（N3 方案 A）**：两侧均触发算术越界，返回 `target-not-violated` 且 `program_ok: false` 保留双侧 `cause`；
- **`group` / `lookup_join` 敏感控制流泄漏**：`filter(sensitive)` 接 `group(count)` 改变公开组计数，被 `field-value-mismatch` 捕获；
- **直接投影敏感字段（N4 脱敏）**：输出表直接包含 `sensitive` 字段，捕获 `field-value-mismatch` 且 `field_label: "sensitive"`、`values_redacted: true` 不回显敏感原文；
- **多输入未声明端口差异**：非 `contract.inputs` 端口的敏感字段变化返回 `pair-not-public-equivalent`（`undeclared-input-mismatch`）；
- **空表对照、严格重建与预算边界**：双空表通过、`check_noninterference_replay` 拒绝左右互换与单字节篡改、单世界 v0.1–v0.3 继续拒绝 `noninterference`、以及共享 `ReplayLimits` 的精确差一预算边界。

## 5. 停止线与后续进入条件

1. 本审阅草案须经项目所有者确认 N1–N5，再立项 `ADR 0037` 冻结 `docs/query/p4-noninterference-replay-v0.1.md`，随后进入 `radishaxiom-ir` 双世界重放与独立 Python 解释器实现。
2. 完成后，AX-B01 至 AX-B04 四题的全部核心动态义务均具备独立 Python 交叉核对的 P4-B 有限输入重放能力；P3 扩展查询编码、真实 solver 求解（G0 / C3）、Evidence v0.2、P6–P9 与正式 Agent 实验仍按各自既有门禁独立推进。

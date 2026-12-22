# P4-B 双世界 `noninterference` 具体目标重放 v0.1

日期：2026-12-20。状态：Accepted，依据 [ADR 0037](../adr/0037-p4-noninterference-concrete-replay.md)，在不改动单世界 [v0.1](p4-concrete-target-replay-v0.1.md)、[v0.2](p4-concrete-target-replay-v0.2.md) 与 [v0.3](p4-concrete-target-replay-v0.3.md) 冻结原样的前提下，提供显式独立双世界 `noninterference` 有限重放规则。

用途：供 `radishaxiom-ir` 内部双世界重放器与独立有限 Python 双世界解释器共同遵守，并由 `rule_digest` 绑定其原始 UTF-8 字节。本文不定义 P3 双世界 SMT 查询编码、侧信道（时间/内存/宿主日志）、真实 solver 执行、完整 Evidence、独立 Go checker、产品运行时或 `exists_rows`。

## 规范来源、绑定与支持集合

输入 IR 与义务集合绑定规则沿用 [v0.1](p4-concrete-target-replay-v0.1.md#规范来源与支持集合)：IR 须为规范 `v0.2`，P2 义务集须与同一规范 IR 字节及 `ir_document_digest` 精确一致。

显式 profile 为 `axiom-p4-noninterference-replay-v0.1`（`NoninterferenceReplayProfile::PairV0_1`）。导出制品 `format` 为 `axiom-p4-noninterference-replay-observation`，`version` 为 `0.1`，`rule_digest` 绑定本文原始 UTF-8 字节，并同时记录 `left_world_raw_digest`、`right_world_raw_digest` 与 `source: {"kind":"provided-world-pair"}`。

支持集合精确限定为：

- 目标种类：仅接受 `expectation == "prove"` 的 `ObligationKind::Noninterference`（其他 `prove` 义务返回 `UnsupportedKind`，非 `prove` 义务返回 `NotProve`）。
- 节点与表达式：两侧程序求值完全复用 [v0.3](p4-concrete-target-replay-v0.3.md#规范来源与支持集合) 的支持集合（`input`、`filter`、`map`、`lookup_join`、`group` 与 `count_where`、`sum_where` 等表达式）；整图支持扫描在世界解析前执行，对 `exists_rows` 及未支持节点返回 `UnsupportedFeature`。
- 单世界隔离：单世界 `replay_target`（v0.1 / v0.2 / v0.3）继续拒绝 `ObligationKind::Noninterference`。

## 确定性核验与求值次序

给定一对原始字节 `(world_left, world_right)`、规范 IR、目标 `noninterference` 契约 `C`（含排序去重的 `C.inputs` 与 `C.outputs`）及显式 `ReplayLimits`，按以下不可重排次序执行：

1. **整图支持扫描与双世界解析**：
   - 先扫描整图支持集合（阶段 `Binding`）；
   - 再进入阶段 `World`，依次累计 `world_left.len()` 与 `world_right.len()` 到 `world_bytes`，依次严格解析 `world_left` 与 `world_right`（格式或顺序错误返回 `WorldFormat` / `NonCanonicalWorld`）。
2. **输入良构性检查 `WF(I1)` 与 `WF(I2)`**（阶段 `Input`）：
   - 先在左侧引擎执行 `read_inputs`，若被拒绝立即返回 `result.kind = "input-rejected"`，携带 `side: "left"` 及 `{interface, rows, path, reason}`；
   - 再在右侧引擎执行 `read_inputs`，若被拒绝立即返回 `result.kind = "input-rejected"`，携带 `side: "right"` 及 `{interface, rows, path, reason}`。
3. **前提检查 `Pre(I1)` 与 `Pre(I2)`**（阶段 `Pre`）：
   - 先按 IR 契约声明顺序在左侧求值全部 `role == "assume"` 公式契约，若首个失败/为假即返回 `result.kind = "pre-rejected"`，携带 `side: "left"` 及 `{contract, reason, location}`；
   - 再在右侧执行同一检查，若被拒绝即返回 `result.kind = "pre-rejected"`，携带 `side: "right"` 及 `{contract, reason, location}`。
4. **公开等价核验 `I1 ~=public I2`**（阶段 `Evaluation`）：
   - 按输入端口名字典序遍历程序全部输入接口 `port`：
     - **属于 `C.inputs` 的端口**：
       - 若两侧行数不等，立即返回 `pair-not-public-equivalent`（`reason: "row-count"`, `key: []`, `path: []`）；
       - 按行号 `i = 0..len` 逐行比对规范主键：首个键不等立即返回 `pair-not-public-equivalent`（`reason: "key-mismatch"`, `key: left_key`, `path: []`）；
       - 对同键行按记录字段声明序（规范字段名排序）递归深度优先比对：
         - 遇到 `label == "sensitive"` 字段时，深度比对两侧该字段值；若不相等，将 `{interface: port, key: left_key, path}` 追加到 `changed_sensitive_locations`（**不输出敏感字段原始值**），继续检查其余字段；
         - 遇到 `label == "public"` 字段时：若为 `Record` 则递归其字段；若为 `Option`，`None`/`None` 相等，`Some(a)`/`Some(b)` 保持 `path` 递归内部类型，`None`/`Some` 差异立即返回 `pair-not-public-equivalent`（`reason: "public-field-mismatch"`, `key: left_key`, `path`）；若为标量且值不等，立即返回 `pair-not-public-equivalent`（`reason: "public-field-mismatch"`, `key: left_key`, `path`）。
     - **不属于 `C.inputs` 的其余输入端口**：
       - 要求两侧行数、主键及全部字段（含 `public` 与 `sensitive`）完全一致；首个差异立即返回 `pair-not-public-equivalent`（`reason: "undeclared-input-mismatch"`，行数不等时 `key: []`, `path: []`，键不等时 `key: left_key`, `path: []`，字段不等时 `key: left_key`, `path` 为首个不等字段路径）。
5. **双侧 DAG 求值与输出比对**（阶段 `Evaluation`）：
   - 按拓扑序分别在左侧与右侧完整求值全部节点（与 v0.3 单世界求值规则完全一致）。
   - 取两侧拓扑序首个失败节点原因 `left_fault` 与 `right_fault`，记 `left_ok = left_fault.is_none()`、`right_ok = right_fault.is_none()`：
     - 若 `left_ok != right_ok`：返回 `target-violated`（`reason: "termination-mismatch"`，`cause` 为失败一侧首个失败原因）；
     - 若 `!left_ok && !right_ok`：返回 `target-not-violated`，`observation` 标明 `program_ok: false` 并携带 `left_cause`、`right_cause` 与 `changed_sensitive_locations`；
     - 若 `left_ok && right_ok`：按 `C.outputs` 名称排序逐表核对受保护输出：
       1. **行存在性**：按输出主键规范序归并比对两侧行键集合；首个仅在一侧出现的键返回 `target-violated`（`reason: "row-presence-mismatch"`，`output`, `key`, `left_present`, `right_present`）；
       2. **全字段值比对**：对共有主键，按输出记录字段名排序深度优先遍历（`Record` 压入字段名，`Option::Some/Some` 保持 `path` 深入，沿途传播 `effective_sensitive = inherited_sensitive || field.label == "sensitive"`）：
          - 当 `effective_sensitive == true` 时深度比对两侧值；首个不等返回 `target-violated`（`reason: "field-value-mismatch"`, `field_label: "sensitive"`, `values_redacted: true`，不输出 `left_value` / `right_value`）；
          - 当 `effective_sensitive == false` 时，若标量或 `Option` 标签不等，返回 `target-violated`（`reason: "field-value-mismatch"`, `field_label: "public"`）：若当前值类型递归包含任意 `sensitive` 子字段（例如 `Option<Record>` 内含 `sensitive` 字段），固定写入 `values_redacted: true` 且不输出 `left_value` / `right_value`；否则写入 `values_redacted: false` 与有类型 `left_value`、`right_value`；
       3. 全部 `C.outputs` 一致则返回 `target-not-violated`（`program_ok: true`, `outputs_checked`, `changed_sensitive_locations`）。

## 闭合输出形状

顶层制品按规范 JSON 键序包含：`binding`、`format`、`left_world_raw_digest`、`limits`、`profile`、`result`、`right_world_raw_digest`、`rule_digest`、`source`、`usage`、`version`。其中 `result` 严格为以下五类闭合对象之一：

1. `input-rejected`：`{interface, kind:"input-rejected", path, reason, rows, side}`
2. `pre-rejected`：`{contract, kind:"pre-rejected", location, reason, side}`
3. `pair-not-public-equivalent`：`{interface, key, kind:"pair-not-public-equivalent", path, reason}`
4. `target-violated`：`{kind:"target-violated", witness}`，其中 `witness` 仅限三类：
   - `{cause, contract, kind:"noninterference", left_ok, reason:"termination-mismatch", right_ok}`
   - `{contract, key, kind:"noninterference", left_present, output, reason:"row-presence-mismatch", right_present}`
   - `{contract, field_label, key, kind:"noninterference", output, path, reason:"field-value-mismatch", values_redacted:true}` 或 `{contract, field_label:"public", key, kind:"noninterference", left_value, output, path, reason:"field-value-mismatch", right_value, values_redacted:false}`
5. `target-not-violated`：`{kind:"target-not-violated", observation}`，其中 `observation` 仅限两类：
   - `{changed_sensitive_locations, contract, kind:"noninterference", outputs_checked, program_ok:true}`
   - `{changed_sensitive_locations, contract, kind:"noninterference", left_cause, program_ok:false, right_cause}`

`changed_sensitive_locations` 的每项闭合为 `{interface, key, path}`。所有值对象使用与单世界一致的有类型规范表示（`bool`、`int`、`fixed`、`text`、`enum`、`none`、`some`、`record`）。

## 预算、检查与验收要求

1. **共享预算**：整次双世界重放共享一份显式 `ReplayLimits`。`world_bytes` 累计左右两侧原始字节长度；两世界解析、输入构造、前提求值、公开等价比对、双侧 DAG 求值、输出比对、脱敏判断与两遍规范编码统一扣费并做溢出保护。任何阶段超限返回 `ReplayError::ResourceLimit`，绝不输出部分观察或降级为 `target-not-violated`。
2. **严格校验**：`check_noninterference_replay` 先检查待验字节长度不超过 `limits.output_bytes`，再对同一 `(document, obligations, obligation_id, generator, world_left, world_right, limits)` 完整重放并逐字节比对；任何单字节差异或左右互换差异返回 `NonCanonicalObservation { offset }`。
3. **独立验收与红线**：独立 Python 双世界解释器直接解释原 IR 与规范世界对，必须与 Rust 实现在 AX-B04 五组输入对 × 三候选及全部合成边界上逐字节一致。任何具体输入对上的 `target-not-violated` 仅表示该输入对未展示非干扰违例，绝不构成普遍非干扰证明。

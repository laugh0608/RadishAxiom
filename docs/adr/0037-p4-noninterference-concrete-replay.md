# ADR 0037：P4 具体输入与精确目标重放扩展双世界 `noninterference`（v0.1）

日期：2026-12-20。状态：Accepted，项目所有者于 2026-12-20 确认[审阅草案](../query/p4-noninterference-replay-review.md)中的 N1–N5 推荐方案并批准进入受控实现。

## 背景

[ADR 0026](0026-p4-concrete-target-replay.md) 的 P4-B v0.1、[ADR 0035](0035-p4-lookup-join-concrete-replay.md) 的 P4-B v0.2 与 [ADR 0036](0036-p4-group-concrete-replay.md) 的 P4-B v0.3 已覆盖 AX-B01、AX-B02、AX-B03 以及 AX-B04 的全部单世界动态义务。P1、P2、P3-E 与 P3-F 均已支持 `noninterference` 契约及 `public` / `sensitive` 字段标签，四题动态重放仅剩双世界 `noninterference` 关系性质待闭合。

由于 `noninterference` 必须同时消费一对具体输入世界 `(I1, I2)`、独立核验公开等价 `I1 ~=public I2` 并输出双世界观察/见证，若混入单世界 `ReplayWorldInput` 或 `TargetReplayObservation` 将破坏单世界 v0.1–v0.3 的类型隔离与冻结制品格式，因此通过独立双世界入口与显式 profile 演进。

## 决定

1. **严格冻结单世界 v0.1–v0.3**：`replay_target` / `check_target_replay`、`axiom-p4-map-filter-replay-v0.1`、`axiom-p4-map-filter-join-replay-v0.2`、`axiom-p4-map-filter-join-group-replay-v0.3` 的规则字节、`rule_digest` 及对 `ObligationKind::Noninterference` 的 `UnsupportedKind` 拒绝保持不变。
2. **N1（独立双世界入口与显式 Profile）**：新增 `replay_noninterference` 与 `check_noninterference_replay`，使用显式 `NoninterferenceReplayProfile::PairV0_1`（字符串身份 `axiom-p4-noninterference-replay-v0.1`），导出 `format: "axiom-p4-noninterference-replay-observation"`、`version: "0.1"` 的规范制品，绑定[规则 v0.1](../query/p4-noninterference-replay-v0.1.md) 的原始 UTF-8 `rule_digest`，并分别记录 `left_world_raw_digest` 与 `right_world_raw_digest`。两侧求值复用 v0.3 支持集合（`input`、`filter`、`map`、`lookup_join`、`group`、`count_where`、`sum_where`），继续拒绝 `exists_rows`（`UnsupportedFeature`）；目标仅接受 `prove` 期望的 `ObligationKind::Noninterference`（其余返回 `UnsupportedKind`）。
3. **N2（确定性核验次序与公开等价检查）**：按“IR/P2/支持扫描 → 双世界解析 → `WF(I1)` / `WF(I2)` → `Pre(I1)` / `Pre(I2)` → `I1 ~=public I2`”顺序执行。`WF` 与 `Pre` 拒绝携带 `side: "left" | "right"`。对 `contract.inputs` 中的输入端口要求行数、主键序与全部 `public` 路径完全相等，允许 `sensitive` 字段变化；对未列入 `contract.inputs` 的输入端口要求全部字段完全相等。任一不符返回独立结果 `pair-not-public-equivalent`（`row-count` / `key-mismatch` / `public-field-mismatch` / `undeclared-input-mismatch`），既不误报 `target-violated` 也不误报 `target-not-violated`。公开等价通过时仅记录 `changed_sensitive_locations: [{interface, key, path}]`，不输出敏感原文。
4. **N3（输出比较与双侧均故障边界）**：两侧 DAG 求值完成后：
   - 若 `ProgramOK(I1) != ProgramOK(I2)`，返回 `target-violated`（`reason: "termination-mismatch"`，携带失败一侧拓扑序首个失败原因 `cause`）；
   - 若两侧均失败（`!ProgramOK(I1) && !ProgramOK(I2)`），按方案 A 返回 `target-not-violated`，显式标明 `program_ok: false` 并保留 `left_cause`、`right_cause` 与 `changed_sensitive_locations`；
   - 若两侧均成功，按 `contract.outputs` 名称排序逐表核对：先归并比对规范输出主键集合（首个不符报 `row-presence-mismatch`），再对共有键按字段名排序深度优先比对全部字段（首个不符报 `field-value-mismatch`）；全部一致返回 `target-not-violated`（`program_ok: true`、`outputs_checked`、`changed_sensitive_locations`）。
5. **N4（输出全字段比较与敏感值脱敏）**：对 `contract.outputs` 比较全部字段以同时捕获敏感派生公开字段与直接投影敏感字段。当违例字段自身标注 `sensitive` 或其类型递归包含任意 `sensitive` 子字段时，见证固定写入 `values_redacted: true` 且不输出 `left_value` / `right_value`；纯公开字段写入 `field_label: "public"`、`values_redacted: false` 与有类型 `left_value` / `right_value`。
6. **N5（共享预算与隔离边界）**：整次双世界重放共享一份显式 `ReplayLimits`（`world_bytes` 累计双侧输入字节，所有解析、求值、比对与两遍编码统一扣费并防溢出），任何预算耗尽返回 `ReplayError::ResourceLimit` 且无部分观察。不改变 `verification::batch`、`plan_compact_verification` 或 P3 查询编码边界。

精确规则、闭合形状、预算与验收要求见 [P4-B 双世界 `noninterference` 具体目标重放 v0.1](../query/p4-noninterference-replay-v0.1.md)。

## 影响与接受范围

新增内部双世界重放入口、独立规范文档与独立 Python 验收脚本；不修改语义快照、IR v0.2、P2 v0.2、P3 查询 v0.1–v0.5、P4-A、P4-B 单世界 v0.1–v0.3、`verification::batch`、Evidence、registry 或冻结基准夹具。不新增外部依赖。

接受本决定只授权 P4-B 双世界 `noninterference` v0.1 的内部 Rust 实现、独立 Python 双世界解释器和本机合成验收。它不授权 P3 双世界 SMT 查询编码、`verification::batch` 对 AX-B04 开放占位清单、真实 solver 执行、Evidence v0.2 变更、独立 Go checker 改动、远程写入或正式 Agent 实验。

## 验收与停止线

必须展示 AX-B04 三候选在五组区分输入对（`base/boundary`、`base/note-only`、`base/public-priority-diff`、`base/drop-t2`、`invalid/base` 与 `base/invalid`）上的观察与独立 Python 双世界解释器逐字节一致，并覆盖 `pre-rejected` 左右侧区分、`termination-mismatch`、双侧均故障（`program_ok: false`）、`group` / `lookup_join` 敏感控制流泄漏、直接投影敏感字段脱敏（`values_redacted: true`）、多输入未声明端口拒绝、空表对照、左右互换与单字节篡改拒绝、单世界 v0.1–v0.3 继续拒绝 `noninterference`、双世界拒绝 `exists_rows` 及差一预算边界。有限输入对上的 `target-not-violated` 绝不构成普遍非干扰证明。

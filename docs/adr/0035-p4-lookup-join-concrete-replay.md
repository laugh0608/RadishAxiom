# ADR 0035：P4 具体输入与精确目标重放扩展 `lookup_join`（v0.2）

日期：2026-12-20。状态：Accepted，项目所有者于 2026-12-20 确认[审阅草案](../query/p4-lookup-join-replay-review.md)中的 D1–D4 并批准进入受控实现。

## 背景

[ADR 0026](0026-p4-concrete-target-replay.md) 接受的 `axiom-p4-map-filter-replay-v0.1` 仅覆盖 `input`、`filter`、`map`，在整图支持扫描中显式拒绝 `lookup_join`。经核对，P1、P2、P3-E（`effect-empty`）和 P3-F（`field-origin`）均已支持 `lookup_join`，AX-B02 三候选的 8 项 P2 义务中仅剩 `totality`、`key-cardinality`、`row-coverage` 与 `contract-guarantee` 4 项动态义务缺乏具体输入重放能力。

`lookup_join` 引入零匹配与多匹配（`|Matches(l)| != 1`）这一新的运行故障原因，以及双上游依赖与双行上下文。为保持 `v0.1` 规范字节、`rule_digest` 和既有 `cause` 闭合集合不被破坏，必须通过独立显式 profile 演进。

## 决定

1. **保留 v0.1 冻结边界**：`axiom-p4-map-filter-replay-v0.1`、[规则 v0.1](../query/p4-concrete-target-replay-v0.1.md) 及其对 `lookup_join` 的 `UnsupportedFeature` 拒绝行为保持原样不变。
2. **新增显式 v0.2 重放 Profile**：在既有 `radishaxiom-ir` 重放入口新增 `ReplayProfile::MapFilterJoinV0_2`（字符串身份 `axiom-p4-map-filter-join-replay-v0.2`），导出 `version: "0.2"` 的 `axiom-p4-target-replay-observation`，并绑定[规则 v0.2](../query/p4-concrete-target-replay-v0.2.md) 的原始 UTF-8 `rule_digest`。支持节点扩展为 `input`、`filter`、`map`、`lookup_join`；`group`、`exists_rows`、`count_where`、`sum_where` 继续拒绝，`noninterference` 契约保留身份且不作为单世界 Pre 或 guarantee。
3. **D1（采用方案 A，`join-match` 进入 `Ready`）**：对 `lookup_join(L, R, pairs)` 的每个左行 `l`，须扫描全部活动右行计算 `Matches(l)`。当 `|Matches(l)| != 1`（零匹配 `"0"` 或多匹配 `>= "2"`）时，新增闭合 `cause` 变体 `{kind:"join-match", left_key, matches, node, right_keys}`（`right_keys` 按右表规范主键序完整列出，受显式预算约束且不静默截断）。此时节点 `ready = false, ok = false`，`totality` 与 `contract-guarantee`（`program-fault`）判 `target-violated`，`key-cardinality` 与 `row-coverage` 保持 `ready: false`（`target-not-violated`），绝不构造未定义的 `O*` 占位行。
4. **D2（逐左行可达性与首见证次序）**：按左表规范主键序逐行处理。`|Matches(l)| != 1` 的行记录首个 `join-match`（若尚未记录）且不求值 `fields`；`|Matches(l)| == 1` 的行在 `[left_row, right_row]` 环境下严格求值全部 `fields`（不因首个兄弟范围故障跳过同左行其他字段），收集全部到达的 `numeric-range` 实例。同时存在 `join-match` 与 `range` 故障时，按左表规范主键序（同行先判匹配唯一性再求 `fields`）确定节点首个故障原因。
5. **D3（双上游依赖先序）**：当 `left` 与 `right` 两个上游均失败时，固定先报告 `left` 再报告 `right`，保持确定性 `dependency` 原因。
6. **D4（双行上下文与诊断隔离）**：`lookup_join.fields` 求值时的动态 `location.context` 固定为 `[{node: left_id, key: left_key}, {node: right_id, key: right_key}]`（左行在外、唯一匹配右行在内）。任何面向嵌套查找或枚举比较的本机行诊断扩展均留在 `DiagnosedReplay` 层，不修改规范 `TargetReplayObservation` 字节。
7. **独立有限验收**：同步扩展独立 Python 有限解释器并覆盖 AX-B02 五组手算区分输入（`base`、`only-o2`、`zero-match`、`wrong-unique-match`、`invalid`）与三候选、空表、复合/可选 `pairs`、左键重命名换序、连接内算术越界、双上游依赖失败及差一预算与严格重建拒绝。

精确规则、字节、求值、预算与验收要求见 [P4-B 具体输入与精确目标重放 v0.2](../query/p4-concrete-target-replay-v0.2.md)。

## 影响与接受范围

新增内部重放 profile 与独立验收材料；不修改语义快照、IR v0.2、P2 v0.2、P3 查询 v0.1–v0.5、P4-A、P4-B v0.1、`verification::batch`、Evidence、registry 或冻结基准夹具。不新增外部依赖。

接受本决定只授权 P4-B v0.2 的内部 Rust 实现、独立 Python 解释器扩展和本机合成验收。它不授权 P3 `lookup_join` SMT 查询编码、`verification::batch` 对 AX-B02 开放占位清单、真实 solver 执行、Evidence v0.2 变更、独立 Go checker 改动、远程写入或正式 Agent 实验。

## 验收与停止线

必须展示 AX-B02 三候选在五组区分输入上的逐目标观察与独立 Python 解释器一致，确认 `only-o2` 下 `wrong-constant-tier` 全部 `target-not-violated`、`wrong-unique-match` 下 `wrong-region-join` 仅 `contract-guarantee` 违例、`base` 与 `zero-match` 分别报告多匹配与零匹配 `join-match`、`invalid` 在 Pre 拒绝，且 `axiom-p4-map-filter-replay-v0.1` 对全部 `lookup_join` IR 仍返回 `UnsupportedFeature`。当前世界未违反不等于普遍证明，有限重放不替代 P3 查询或独立 checker。

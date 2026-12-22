# P4-B 具体输入与精确目标重放 v0.2

日期：2026-12-20。状态：Accepted，依据 [ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md)，在保持 [v0.1](p4-concrete-target-replay-v0.1.md) 冻结原样不变的前提下，以显式新 profile 扩展 `lookup_join` 节点的具体输入与精确目标重放。

用途：供 `radishaxiom-ir` 内部 v0.2 重放器与独立有限 Python 解释器共同遵守，并由 `rule_digest` 绑定其原始 UTF-8 字节。本文不定义 P3 `lookup_join` 查询编码、真实 solver 执行、完整 Evidence、独立 Go checker、产品运行时或 `group` / 聚合 / 双世界非干扰重放。

## 规范来源与支持集合

输入与绑定规则沿用 [v0.1](p4-concrete-target-replay-v0.1.md#规范来源与支持集合)：不可变 P1 IR v0.2 CanonicalDocument、完整匹配的 P2 `keyed-finite-table-verification/0.2` / `ir-derived` 集合与原目标 ID。

显式 profile 为 `axiom-p4-map-filter-join-replay-v0.2`。制品 `format` 仍为 `axiom-p4-target-replay-observation`，`version` 为 `0.2`，`rule_digest` 绑定本文原始 UTF-8 字节。既有 `axiom-p4-map-filter-replay-v0.1` 及其 `version: "0.1"` 和对 `lookup_join` 的 `UnsupportedFeature` 拒绝保持不变。

支持集合在 v0.1 基础上精确增加 `lookup_join` 节点：

- 节点集合：`input`、`filter`、`map`、`lookup_join`。
- 表达式集合：与 v0.1 相同（26 个操作，不含 `exists_rows`、`count_where`、`sum_where`）。
- 目标集合：prove expectation 的 `numeric-range`、`totality`、`key-cardinality`、`row-coverage`、`contract-guarantee`。

整图支持扫描仍在输入与目标求值前执行。`group`、`exists_rows`、`count_where`、`sum_where` 拒绝并返回 `UnsupportedFeature`（定位 anchor 与功能名）。`noninterference` 契约保留身份，不当作单世界 Pre 或 guarantee。

## 入口与来源

沿用 `replay_target` 与 `check_target_replay` 入口，显式传入 `ReplayProfile::MapFilterJoinV0_2`。`provided-world` 与 `model-candidate` 的绑定核验规则与 v0.1 相同：在 P3 `lookup_join` 查询编码尚未独立接受前，含 `lookup_join` 的 IR 不存在合法不可变 `SolverRequest`，因此只能通过 `provided-world` 重放，不得构造虚构请求、响应或来源声明。

拒绝次序与 v0.1 一致：profile / IR / 完整 P2 绑定、目标 expectation / kind / subject、整图支持扫描、来源绑定、world 格式 / 资源、WF、Pre、实际目标观察。

## `lookup_join` 求值与故障规则

依据[首域语义 v0.2](../semantics/keyed-finite-table-semantics-v0.2.md#恰好一次等值连接) 与 [IR v0.2](../ir/axiom-ir-v0.2.md#lookup_join)，对拓扑序（依赖深度优先、再按节点 ID）中遇到的每个 `lookup_join(left, right, pairs, fields, table_type)` 节点按以下确定性步骤求值：

1. **双上游依赖检查（先 `left` 后 `right`）**：
   - 若 `!left.ok`，节点记 `ready = false, ok = false`，`cause = dependency(node, source = left, left.cause)`，不执行扫描；
   - 否则若 `!right.ok`，节点记 `ready = false, ok = false`，`cause = dependency(node, source = right, right.cause)`，不执行扫描。
2. **逐左行匹配扫描（禁止首命中短路）**：
   - 令 `L = left.rows`、`R = right.rows`（均已按各自表主键规范排序）。
   - 按 `L` 的规范主键顺序逐行遍历每个左行 `l`：
     - 扫描全部活动右行 `r ∈ R`，用与 v0.1 `eq` 相同的通用相等（支持标量与嵌套 `Option`，不做 Text NFC 或隐式数值转换）检查 `pairs` 中每对 `(fl, fr)` 是否满足 `l[fl] == r[fr]`，收集所有匹配右行 `Matches(l)`（保持 `R` 的规范主键序）。
     - 若 `|Matches(l)| != 1`（零匹配 `"0"` 或多匹配 `>= "2"`）：
       - 若本节点尚未记录首个故障原因，记录 `cause = join-match(node, left_key(l), |Matches(l)|, [right_key(r) for r in Matches(l)])`；
       - 不对该左行求值 `fields`（不制造假右行或挑第一行），继续扫描其余左行以保持严格可达性观察。
     - 若 `|Matches(l)| == 1`，令唯一匹配右行为 `r`：
       - 将动态上下文压入两项：`[{node: left, key: left_key(l)}, {node: right, key: right_key(r)}]`（左行在外、唯一匹配右行在内）；
       - 在环境 `[left_row = l, right_row = r]`（`bound(0) = l`，`bound(1) = r`）下严格求值 `fields` 的每一项（不因首个字段范围故障跳过同左行的兄弟字段），记录所选 `numeric-range` 的可达实例与首个范围故障；
       - 弹出上述两项动态上下文；
       - 若本行所有 `fields` 均无故障，构造输出记录并追加到容量前候选 `O*`；否则若本节点尚未记录首个故障原因，记录本行首个 `range` 故障。
3. **就绪判定、排序与容量检查**：
   - 节点 `ready = true` 当且仅当两上游均 `ok`、所有左行均满足 `|Matches(l)| == 1` 且所有 `fields` 求值无故障；
   - 若 `!ready`，清空 `O*`（不保留半成品候选）且 `ok = false`；
   - 若 `ready`，按输出表主键规范排序 `O*` 并检查 `|O*| <= declared_capacity`；超限时记 `cause = capacity(node, actual_rows, declared_capacity)` 且 `ok = false`，否则 `ok = true`；
   - 节点的 `selected` 固定为 `left.rows`。

## 五类目标归因与闭合 `cause` 形状

v0.2 保留 v0.1 全部 `result.kind` 与五类目标结构，并将 `cause` 闭合集合从三类扩展为四类：`range`、`capacity`、`dependency` 与新增的 `join-match`。

`join-match` 闭合对象为：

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
- `matches` 为规范十进制字符串（`"0"` 或大于等于 `"2"`）；
- `right_keys` 按右表规范主键顺序编码每个匹配右行的有类型主键数组（零匹配时为 `[]`），受 `value_cells` 与 `output_bytes` 显式预算约束，不得静默截断。

五类目标在 `lookup_join` 上的归因规则：

| 目标 | 违反条件与必须保留的区别 |
| --- | --- |
| `numeric-range` | 仅对 `|Matches(l)| == 1` 的左行进入 `fields` 求值并统计到达实例与首个越界；未匹配或多匹配左行不制造 `fields` 实例；guarantee 内实例仍要求 `ProgramOK` |
| `totality` | 所选 `lookup_join` 节点 `!ok` 即违反，原因可为 `dependency`（先 `left` 后 `right`）、`join-match`（零匹配或多匹配）、`range` 或 `capacity` |
| `key-cardinality` | `ready == true` 时在 `O*` 上先查重复键、再查声明容量；`ready == false`（含 `join-match`）时返回 `target-not-violated` 且 `observation` 含 `ready: false` 与原 `cause` |
| `row-coverage` | `ready == true` 时将 `selected = left.rows` 按 `fields` 的左键直接投影映射为期望输出键，与 `O*` 输出键核对双向恰好一次覆盖；`ready == false`（含 `join-match`）时返回 `target-not-violated` 且 `observation` 含 `ready: false` 与原 `cause` |
| `contract-guarantee` | `¬(ProgramOK ∧ formulaOK ∧ formulaValue)`；任何节点的 `join-match` / `range` / `capacity` / `dependency` 失败使 `ProgramOK = false`，归因为 `program-fault` 并携带拓扑序首个失败节点原因；`ProgramOK = true` 时按 v0.1 规则求值保证公式并区分 `formula-fault` 与 `false` |

## 预算、诊断隔离与验收要求

1. **预算**：复用 v0.1 全部 `ReplayLimits` / `usage` 成员，不新增隐藏上限。每次 `(l, r)` 配对扫描前扣 `evaluation_steps`；每对字段相等比较按类型扣 `comparisons`、`digit_work` 与 `text_bytes`；记录匹配右行、编码 `left_key` / `right_keys` 与压入双行 `context` 前扣 `value_cells` 与 `path_bytes`；构造输出行扣 `rows`；两遍编码前扣 `output_bytes`。任何预算耗尽返回 `ReplayError::ResourceLimit`，绝不产生部分观察或降级为 `target-not-violated`。
2. **诊断隔离**：本机逐行诊断（`DiagnosedReplay` / `RowDiagnosis`）若后续扩展嵌套查找或枚举比较解释，不得修改 `TargetReplayObservation` 的任何规范字节或 `usage` 计数。
3. **独立验收**：独立 Python 解释器须直接解释原 IR 实现上述 `lookup_join` 规则并逐字节核对 AX-B02 五组手算区分输入（`base`、`only-o2`、`zero-match`、`wrong-unique-match`、`invalid`）与三候选、空表、复合/可选 `pairs`、左键重命名换序、连接内算术越界、双上游依赖失败及差一预算与严格重建拒绝，同时保持 `axiom-p4-map-filter-replay-v0.1` 拒绝全部 `lookup_join` IR。

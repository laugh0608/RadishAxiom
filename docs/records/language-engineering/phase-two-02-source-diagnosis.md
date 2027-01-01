---
maintenance: frozen
status: done
---

# 第二阶段第二项 · 从失败回查表程序源码

2027-01-01 · `dev` 起点 `32cc68b` · macOS arm64 · Rust 1.97.1 · [计划](../../language-engineering-phase-two.md#diagnosis) · [复跑](#run)

**同一个 `19:5` 可以指向两种完全不同的现场。** 正确的 [select.rax](../../../crates/axiom-ir/examples/rax/review/select.rax) 在 P3 编码时用尽输出预算。错绑副本在指定输入 B 上完成 P4-B 重放，观察到保证为假。只有后者提供了检查赋值的理由。行列只在本次原文内有效。

| 看到的结果 | 已确认的范围 | 接下来查什么 |
|---|---|---|
| `Rendering / OutputBytes` | 生成查询时被拒，未得到该目标的请求 | [输出块与原预算](phase-two-01-select-rendering.md#stop) |
| `TargetViolated` 且原因为 `false` | 指定输入违反本次保证，缺少可靠的逐行解释 | [原保证与赋值](#select)，按原输入手算 |
| `UnsupportedFeature` 或 `UnsupportedKind` | P3 缺少该特性或目标种类的编码 | [整份 IR 的分组节点和目标类型](#group) |
| `Evaluation / ValueCells` 或 `Output / ValueCells` | P4-B 未返回观察，目标计算到达的位置不同 | [重放计量](#cells)，分别查保证内的扫描和观察构造 |

## 怎样核对现场

[库测试](../../../crates/axiom-ir/src/surface/tests/review/diagnosis.rs)编译本次公开合成原文，核对源码摘要，严格读回 IR，再次派生并比对完整 P2。用集合内的完整目标 ID 分别调用 [locate](../../../crates/axiom-ir/src/surface/locations.rs) 和 [explain_obligation_context](../../../crates/axiom-ir/src/verification/explanation/location.rs)。前者给出原文区间，后者只读规范 IR。测试核对契约或节点身份，摘录区间首行。下文仅用摘要前 12 位帮助检索。

[查询对照](../../../crates/axiom-ir/src/surface/tests/review/diagnosis/queries.rs)沿用 `offline_review` 的合成工具声明、生成器和 [PLAN](../../../crates/axiom-ir/examples/offline_review/limits.rs)。指定输入重放使用 [rax 的生成器与 LIMITS](../../../crates/axiom-ir/src/surface/tests/review.rs)。两条路径独立，P3 不读取 A、B 或百条输入，P4-B 也没有使用求解器模型。报告列出完整身份与计数，不附输入行值、返回行或查询正文。

<a id="select"></a>

## select · 保证位置、观察与待核对的赋值

| 原件 | 源码 | IR 文档 | 完整 P2 | 保证目标 | 位置 |
|---|---|---|---|---|---|
| 正确版 | `6b86662e975c` | `eadbfb14073b` | `0f98913f7e54` | `94d6d00aa176` | `19:5` |
| 仅前置空行 | `faf19e488b2a` | `eadbfb14073b` | `0f98913f7e54` | `94d6d00aa176` | `20:5` |
| 错绑副本 | `c9cc99ee81d3` | `b16de28d8abf` | `58b2e477368f` | `e2c3d04ffb3d` | `19:5` |

**P3 逐项与整份计划。** 预期重现[首项拒绝](phase-two-01-select-rendering.md#stop)。正确版单独编码时，1,048,576 字节里已接受 1,048,528 字节，追加 `d12650` 整条 160 字节时停止。完整计划仍在同一保证以相同阶段和资源停止。没有完整保证查询、请求、求解响应或失败行。下一处查[累计输出检查](../../../crates/axiom-ir/src/query/compact_render.rs)，无法据此推算全文长度。

**P4-A 等长错配。** 逐项编出的两份范围查询各为 557,363 字节，规范请求各为 3,177 字节。按本次 P2 顺序，`25:46` 的 `g.calls - g.normal` 在首错前，请求为 `f1427099784c`。`24:34` 的 `g.normal - g.first` 在首错后，请求为 `88dd817663bb`。两份均未发送。按各自查询重建并核对原请求都成功，双向交换请求均得到 `NonCanonical`，对象为 `request`。[首项测试](../../../crates/axiom-ir/src/surface/tests/review/rendering.rs)另在交换查询时得到 `NonCanonicalQuery`。

**P4-B 指定输入。** 错绑和 A、B 取自[原修复题](../../../scripts/test-rax-repair.py)，只在内存替换唯一一处赋值。各观察均由 [check_target_replay](../../../crates/axiom-ir/src/replay.rs) 按同一原件重建核对，值单元上限为 1,000,000。

| 输入与预期 | 实际观察 | 值单元 | 观察摘要 |
|---|---|---:|---|
| 正确版 A、B 都应满足保证 | 两次 `TargetNotViolated` | 各 4,267 | `91f4ad23159c`、`0513fbff4c56` |
| 仅加空行，B 应保持结果 | `TargetNotViolated`，观察字节不变 | 4,267 | `0513fbff4c56` |
| 错绑副本 A 掩盖差异 | `TargetNotViolated` | 4,267 | `7d546a9bd06c` |
| 错绑副本 B 应违反 | `TargetViolated`，原因为 `false` | 4,414 | `db20fdbf43f5` |

B 上没有成功行，`RowDiagnosis::Unavailable`，只能自动确认保证位置。[人工复核](03-source-repair.md#process)可对照错绑副本的两处减法。要求 `24:34` 从 `g.normal` 扣除首次，赋值 `36:18` 从 `g.calls` 扣除首次。后者还有 `review.revisit` 的字段来源目标指向同一区间。这三项仅供回查，未在这次重放中逐项判定。

**拒绝复用的材料。** 加空行后，新旧原文交叉定位均失败。替换赋值后，保证契约相同，旧目标、目标前缀、错配 IR 及 IR / P2 混配仍被拒。两份实现在 A 上结果字节相同，正确版的观察仍不能给错绑副本使用。错绑副本也不能把 A 的观察当成 B 的观察。

<a id="group"></a>

## tally · 首错目标与分组节点

[tally.rax](../../../crates/axiom-ir/examples/rax/review/tally.rax) 源码 `d7d4c8d1dad1`，IR `03b8f51ce1ec`，P2 `35f55a70f315`。P3 预期保留分组拒绝。[规划器](../../../crates/axiom-ir/src/query/planning.rs)检查整份 IR 支持的特性，即使当前目标只关注一个计数表达式，也会遇到分组节点。

| 调用 | 目标和原文 | 实际首错 |
|---|---|---|
| 整份计划 | `1b569ad3a05f` · `20:28` 的 `events.count_where` 范围 | `UnsupportedFeature(group)`，停在此处 |
| 单独试编上述范围和保证 | 同一范围、`ae38adc2c2c9` · `16:5` 的 `forall e in events` | 两次均指向分组节点 `798fcb9765d7`，与计划首错相同 |
| 单独试编分组守恒 | `c4a3959e4243` · `27:29` 的分组键 `bucket` | `UnsupportedKind(GroupConservation)`，这条错误本身没有节点 ID |

用守恒目标的节点主体与特性拒绝中的完整节点 ID 交叉核对，才把范围目标与分组键关联起来。第 20 行的计数未因此被判错。[逐项基线](04-verification-alignment.md#targets)仍为 8 项特性拒绝、1 项种类拒绝。没有分组查询、请求或资源超限结论。

<a id="cells"></a>

## tally · 同一保证在百条输入上停在哪里

沿用[同组百条分布](../../../crates/axiom-ir/src/surface/tests/review/costs.rs)、原交接请求和每段 1,000,000 个值单元。每种分布仅调用一次第一段。下表的目标都是 `16:5` 的保证。[计数器](../../../crates/axiom-ir/src/replay/tests/metering.rs)分别登记目标计算结束和首次被拒的扣费。

| 分布 | 预期与实测一致 | 目标计算结束时累计 | 已扣与本次拒绝 | 查阅位置 |
|---|---|---:|---|---|
| `early` | `Evaluation / ValueCells` | 未完成 | 999,996，拒绝 5 | 保证内的求和扫描 |
| `all` | `Evaluation / ValueCells` | 未完成 | 999,989，拒绝 12 | 同上 |
| `mixed` | `Output / ValueCells` | 999,366 | 999,944，拒绝 71 | [规范观察构造](../../../crates/axiom-ir/src/replay.rs) |
| `late` | `TargetNotViolated`，成功取表 | 987,650 | 取表累计 990,025 | 观察 `07bf2282131a`，本次止于取表 |

前两种均完成 99 遍求和，第 100 遍[扫描](../../../crates/axiom-ir/src/replay/group.rs)中断。可对照同一保证内的 `21:33`、`events.sum_where`，对应范围目标 `664f5bfe7708`。扫描中断不能推出该范围目标违反，命中计数也不能标为失败输入行。交错分布已算完目标，仍无法交付观察。三次拒绝均无交接表，未进入第二段。成功对照绑定后的累计数见[原计量](02-minimal-core.md#budget)。

<a id="run"></a>

## 从仓根复跑

第一条输出本记录的四组对照。第二条复验分布和原有交接。另按[管线基线](../../language-engineering-phase-two.md#run)、[渲染基线](phase-two-01-select-rendering.md#run)的 Rust 命令与[原修复题](03-source-repair.md#run)中的两份 Python 对照复跑。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline surface::tests::review::diagnosis:: -- --show-output
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline surface::tests::review::costs::distributions -- --show-output
```

四组诊断通过。改动前后的 79 行管线记录与 5 行渲染数据分别逐行相同，含原有 10 份请求、19 项查询拒绝和 29 项指定输入观察。故障副本回归和原保证复核通过，35 份主报告逐字节保留。

按[本机验证入口](../../status/current.md#验证入口)执行格式检查、Clippy 和保留调试断言及溢出检查的工作区测试，1,026 项通过、0 项失败、3 项按原标记忽略。未更改生产诊断、CLI、查询规则、预算或观察格式。没有执行求解、独立 Checker 或新一轮独立接手，未产生五态结论。

[第三项](../../language-engineering-phase-two.md#decision)只评估一项查询表示改进。沿用同一保证和两个范围目标，保留超限与错配对照。

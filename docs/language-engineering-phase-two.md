---
maintenance: living
status: done
statusNote: 四项完成，限合成诊断和一次独立接手。同槽查找只在临时副本试算，现行查询仍超限
---

# RadishAxiom 第二阶段语言工程开发计划

2027-01-01 · [第一阶段总结](records/language-engineering/phase-one-retrospective.md) · [当前顺位与停止线](status/current.md#下一步) · [两个正式出口](development-plan.md#里程碑与完成标准)

**四项已完成，现行查询仍然超限。** [首项](records/language-engineering/phase-two-01-select-rendering.md#stop)定位了 `select.rax` 第 19 行保证的累计输出拒绝，[第二项](records/language-engineering/phase-two-02-source-diagnosis.md)核对了四类失败。[第三项试算](records/language-engineering/phase-two-03-lookup-slots.md)在原容量和预算下渲染出 329,093 字节的保证全文，值得另行评审。[第四项](records/language-engineering/phase-two-04-independent-handoff.md)按原版独立接手，四案最终判断与复验一致。本计划未批准切换编码或执行求解。

[第三阶段计划](language-engineering-phase-three.md)首先安排[同槽查找的新版本设计审查](language-engineering-phase-three.md#review)。

## 按什么顺序交付

| 顺序 | 交给下一位维护者的材料 | 验收条件 |
|---|---|---|
| 1 · [定位查询超限](#rendering) | [三项目标的实测开销](records/language-engineering/phase-two-01-select-rendering.md#sources)、[测试与复跑](records/language-engineering/phase-two-01-select-rendering.md#run) | 已验收。两项成功查询的分项之和等于各自正文长度，保证在累计输出检查被拒，整份计划保持同一首错 |
| 2 · [把失败定位到源码](#diagnosis) | [逐例诊断与复跑](records/language-engineering/phase-two-02-source-diagnosis.md#run)，核对原件、目标、阶段、资源和后续缺件 | 已验收。区分四类现场，错配时拒绝复用，逐行解释缺失时仅标保证和人工核对位置 |
| 3 · [评估一项改进](#decision) | [同槽查找的测算、反例与版本影响](records/language-engineering/phase-two-03-lookup-slots.md) | 已验收。288 次有限对照相符，建议另立版本评审，继续保留原版及拒绝 |
| 4 · [独立接手验收](#handoff) | [交接经过、逐案复验与阶段总结](records/language-engineering/phase-two-04-independent-handoff.md) | 已验收。一位维护者独立区分四案，保留原要求与拒绝，指出缺件和下一步。两次格式误判均自行修正 |

每项先复核上一项的可运行材料。若基线漂移或关键归因没有依据，记录最先无法确认的事实和恢复条件，在该处停止。每批同步[当前状态](status/current.md)、[进度图](architecture/architecture-map.html)与[验收记录](records/README.md)。下面的行列只描述基线，工具依完整身份定位。

<a id="rendering"></a>

## 首项研究 · 第 19 行的查询在哪里超过预算

以下保留首项研究的假设和验收条件。实测发现，保证要比较查找结果中的两列整数，保留了 20,000 个可达载荷选择项。两项范围查询都裁掉了这些项。详见[来源分解及其边界](records/language-engineering/phase-two-01-select-rendering.md#sources)。

### 复现同一份程序、三个不同的问题

从 [`bceab29` 的逐项记录](records/language-engineering/04-verification-alignment.md#targets)和[对齐测试](../crates/axiom-ir/src/surface/tests/review/pipeline.rs)开始。先用[下方命令](#run)复跑基线，确认 [`select_review`](../crates/axiom-ir/examples/rax/review/select.rax) 的规范 IR v0.2、完整 P2、生成器与 16 个目标。对照同一次编译的以下三项。表中摘要前缀只供查找，不能作为传参或匹配条件。

| 基线位置与目标 | 这项查询试图找到什么 | 第一阶段观察 |
|---|---|---|
| `19:5` · `contract-guarantee` · `94d6d00aa176` | 在良构且满足前提的输入上，程序失败、保证求值失败或保证不成立。含筛选条件、命中后的两个等式和未入选时必须查无此键 | P3 返回 `ResourceLimitAtStage`，资源为 `OutputBytes`，阶段为 `Rendering`。没有完整正文或请求 |
| `24:34` · `numeric-range` · `9e2547c0e102` | 保证中可达的 `g.normal - g.first` 在操作数成功时越界 | 557,363 B，请求摘要前缀 `88dd817663bb` |
| `25:46` · `numeric-range` · `8f2c5514a4b2` | 保证中可达的 `g.calls - g.normal` 在操作数成功时越界 | 557,363 B，请求摘要前缀 `f1427099784c` |

基线保证的完整目标为 `sha256:94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c`。先从本次 P2 取出并比对，再回查源码。故障副本即使沿用原保证契约，IR 和目标也会变。[只加一行空白](records/language-engineering/03-source-repair.md#requirements)则会移动源码位置。

沿用 [`PLAN`](../crates/axiom-ir/examples/offline_review/limits.rs) 的全部预算、容量 100、[v0.5 紧凑查询](query/map-filter-query-v0.5.md)和 [P4-A v0.2 配对](query/p4-request-response-model-v0.2.md)。P3 的输出上限与 P4-A 的 stdin 上限在这里同为 1,048,576 字节。失败发生在 P3。逐项目标沿用离线示例的合成身份，每次单独调用。整份计划另跑一次，保留遇错即停的顺序。

### 先定位拒绝，再解释字节来自哪里

[目标语义](query/map-filter-query-v0.1.md#求值可达性与目标)和[构造入口](../crates/axiom-ir/src/query/encode.rs)都使用 `WF ∧ Pre ∧ violation`。两个范围目标分别检查一处运算，保证目标还需判断查找结果的字段值和分支要求。**首个假设**是保证中的两个等式使更多[查找载荷](../crates/axiom-ir/src/query/expressions.rs)的选择表达式在规范化后仍可达，导致定义或引用占用更多字节。分别与两个对照比较这类可达项数和已接受字节数，列出差值。若只增加构造项、写出字节未增加，或共享使来源无法区分，就不能把超限归于载荷选择。两份范围查询等长也不能推算出保证的长度。

在确认基线后，用仅在 Rust 库测试内启用的有界计数复查原路径。参考[既有字节分解](records/2026-12-21-p3-capacity.md#计数口径)的计数方法，那批完整查询的测量值不能移用到本例。新计数仅观察原调用，不另造公式，不改变生产预算扣除或错误顺序。

1. **记录构造和裁剪。** 依次看原始项、[规范化 DAG](../crates/axiom-ir/src/query/compact.rs)、从目标根可达的项、实际引用次数、内联和具名定义。分开记录构造工作与最终字节。用原始项到规范项的映射追踪输入键约束、查找命中与载荷选择、其余表达式。共享项标明归属约定，无法唯一归属的单列。
2. **按实际写出计数。** 在[渲染器](../crates/axiom-ir/src/query/compact_render.rs)分别统计前导、全部自由声明、零参定义、断言与结尾，计入空格及换行。定义可再分为外壳和表达式。内联文本按最终输出中的实际出现次数计数，不能把临时缓冲再加一遍。构造来源和输出块是两个观察角度，分别对账。
3. **捕获第一次拒绝。** [错误映射](../crates/axiom-ir/src/query.rs)会把不同的输出字节错误归到同一阶段。若单个表达式在分配前被拒，记它的预检长度。若累计写出被拒，记加入前已接受的字节、该块类别与长度，核对加入前未超限而加入后超限。检查加法溢出和最终预算扣除也要保留各自原因。仅记数字与定位，不能继续渲染、交出半份查询或据此宣称完整长度和精确超额。
4. **对照原路径。** 隔离直接编码、请求内重建和整份计划中的多次调用，按目标比较启用计数前后的结果。失败后再跑成功对照，检查没有遗留计数。测试本身若缺计数或计数溢出，应让测量失败，保留原始错误。

### 首项交付怎么验收

| 必查项 | 可以交付的证据 |
|---|---|
| 两项成功对照 | 分块之和、`query.bytes().len()` 和 `request.stdin_bytes().len()` 各为 557,363，未向求解器发送。查询原字节、符号来源、绑定、原用量和请求摘要分别与未计数运行一致。两项身份不可互换 |
| 保证拒绝 | 一张表列出三项目标、各阶段用量、已接受字节、首个被拒检查及其操作数。失败行只报已观察部分，未抵达的步骤明确标注。相同输入重跑得到相同首错。保证目标不产生请求、响应或五态结论 |
| 其余目标与整份计划 | `select` 仍是 5 项结构、11 项动态。逐项 10 份成功的长度、摘要与 P2 顺序不变。整份计划仍在保证处停止。`tally`、`usage` 仍拒绝分组。保留三份程序的 29 项指定输入观察 |
| 反例与解释边界 | 用可手算的渲染小例核对共享、内联与换行，分别覆盖单表达式和累计检查。报告哪项解释得到支持、哪项被排除、还有哪些无法分开。禁止把触发拒绝的最后一块直接当作最大成本来源 |

交付可复跑的测试、输入来源、工具版本、实际计数和判断。分项之和不符、原字节漂移或首错改变时，先定位差异，保留原断言。即使定位成功，本项也只登记归因进度，保留超限基线。

<a id="diagnosis"></a>

## 第二项 · 让维护者从失败回查源码

已按下列要求完成[查询与重放对照](records/language-engineering/phase-two-02-source-diagnosis.md)。正确版与错绑副本都指向 `19:5`，后者在 B 上有保证违反观察，赋值仍需人工核对。两份范围请求等长，互换时都被拒绝。`tally` 的计划首错目标在第 20 行，分组节点回指第 27 行。原有查询拒绝和重放预算均保留。

复用第一项测试计量与[义务定位](../crates/axiom-ir/src/verification/explanation/location.rs)，在仓内库测试生成一份供人阅读的对照记录。依次核对本次原件、IR、P2、目标、源码片段、调用阶段、预算与实际结果。把逐项探查和整份计划分别列出。原件错配时拒绝复用，缺少唯一来源时只标已确认的范围。保持现有 CLI、规范诊断和观察字节。

- 用正确的 `select` 和[错绑副本](records/language-engineering/03-source-repair.md#process)区分 P3 查询超限与 B 输入上的 P4-B 保证违反。前者没有失败行，后者需要回查赋值。加空行后应随源码重新定位，换实现后旧目标须被拒绝。
- 用 `tally` 的[百条分布](records/language-engineering/02-minimal-core.md#budget)区分 P4-B 的 `Evaluation / ValueCells` 和 `Output / ValueCells`，再核对 P3 分组不支持。不得把分组缺件归为超限，也不得把未执行的步骤写成成功。
- 逐例保存预期、实际及下一处应查的原件，验证即使两个请求等长也能拒绝错配。只使用公开合成材料，记录中不附输入行值或半成品正文。

<a id="decision"></a>

## 第三项 · 决定是否值得改进查询表示

已按下列条件完成[保键查找隔离测算](records/language-engineering/phase-two-03-lookup-slots.md#cost)。保证的可达整数载荷选择由 20,000 项减至 200 项。两项范围查询试算后各为 306,624 字节。原查询、请求和重放行为不变。[版本及独立复核影响](records/language-engineering/phase-two-03-lookup-slots.md#decision)另审。

先复跑[第二项的四组诊断](records/language-engineering/phase-two-02-source-diagnosis.md#run)与[第一项的三目标计量](records/language-engineering/phase-two-01-select-rendering.md#run)。保持正确版与错绑副本、逐项探查与整份计划分开。待评估的是正确版的 P3 查询成本。

只围绕第一项有证据支持的主要开销，挑一处可复用的表示变化做隔离测算。先写下可被反例推翻的预期，再对照相同程序的三项目标。用手算小例覆盖命中、缺席、未活动槽、前提不成立和算术故障。保留全部自由符号来源、可达性、严格故障和原容量。不得假定其他义务已成立。

测算限测试或离线研究材料，不把估算字节交给 P4-A。配对比较需计入新增声明、定义、引用、临时成本及受影响的共享。只知道拒绝前缀时，不能由局部节省宣称全文可容纳。若没有可区分的改善、出现语义反例或无法独立核对，就写明理由、保留现状并结束该方向。

交付一份明确建议，列出已有证据、残余成本和重开条件。若值得进一步开发，按 [ADR 0027](adr/0027-compact-query-and-p4-binding.md)列出规则摘要、版本、模型符号、旧请求拒绝、兼容性及独立复核的影响，另行确认后才能实施。现有 v0.5 与请求配对保持原字节，不自动切换编码。

<a id="handoff"></a>

## 第四项 · 独立接手与阶段收口

[无前文接手记录](records/language-engineering/phase-two-04-independent-handoff.md#process) · [验收复跑](records/language-engineering/phase-two-04-independent-handoff.md#run) · [四项总结与后续评审范围](records/language-engineering/phase-two-04-independent-handoff.md#retrospective)。以下保留原验收条件。

验收者先[复跑第三项](records/language-engineering/phase-two-03-lookup-slots.md#run)，确认隔离试算没有进入现行管线。出题仍用原程序、合成副本及原限额。试算文本不能当作已取得的请求，验收答案与研究记录留在验收侧。

给一位没有前文的维护者提供可重建的合成源码、输入、离线复跑入口和第二项诊断，验收者另留预期与首错。交接材料不标答案。请维护者独立区分保证违反、查询超限、分组缺件与重放资源不足，逐案指出对应原件、可复现的命令、缺失材料和下一步。记录读过的材料、收到的提示、误判和修正次数。验收者按原目标与独立手算复验。

四项分别对照交付表。误判或需要补提示时，保留失败记录和未达条件。阶段结束必须说清哪些受阻可由维护者独立定位、哪些改善仍需另审。一次接手不能代替[正式模型实验](experiments/agent-representation-preregistration-v0.md)。

<a id="run"></a>

## 从仓根复跑已有基线

macOS arm64，使用已锁定的 Rust 与离线依赖。第一条复跑两项管线测试，完整目标、位置和请求摘要见测试输出。第二条复查现有紧凑查询与请求的 15 项测试，含资源边界、绑定拒绝和 AX-B01 原容量回归。渲染分项另按[首项复跑入口](records/language-engineering/phase-two-01-select-rendering.md#run)核对。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline surface::tests::review::pipeline -- --show-output
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- \
  query::compact::tests:: solver::tests::compact::
```

后续动代码时按[验证入口](status/current.md#验证入口)复核格式、Clippy、工作区测试及仓库门禁。新测试随该批登记准确命令和预期，保留原断言。

本阶段不改语义、信任、公共格式、依赖、容量或限额。不新增公共命令，不恢复[暂停的索引试验](status/current.md#b04-index-pause)，不采集真实数据，不构建或启动求解器，不部署。应用迁移与[真实来源审查](agent-review-real-source-feasibility.md)分别后置。[正式管线缺件](records/language-engineering/04-verification-alignment.md#pipeline)、P6 门控与独立证明数另行验收。

---
maintenance: living
status: done
---

# RadishAxiom 第三阶段语言工程开发计划

2027-01-01 · [第二阶段总结](records/language-engineering/phase-two-04-independent-handoff.md#retrospective) · [第四阶段计划](language-engineering-phase-four.md) · [当前顺位与停止线](status/current.md#下一步) · [两个正式出口](development-plan.md#里程碑与完成标准)

**四项均已完成，限仓内离线组件。** [同槽查找方案](adr/0039-same-slot-lookup.md)获确认后，[P3 编码](records/language-engineering/phase-three-02-same-slot.md)通过原容量对照。[独立的 P4-A 0.3 计划](records/language-engineering/phase-three-03-slot-plan.md)一次覆盖 16 项义务，5 项结构材料和 11 份请求合计 5,717,276 字节。[P4-B 合成重放](#replay)核对 288 次直接观察和 240 次模型候选观察。见[阶段总结与适用边界](records/language-engineering/phase-three-04-slot-replay.md#retrospective)。

阶段目标是在容量 100 和原预算下，从同一份 [select.rax](../crates/axiom-ir/examples/rax/review/select.rax) 生成一份完整、可重建的验证计划，再用合成材料复核请求来源和具体重放。v0.5 必须仍能复现原来的拒绝。验收止于仓内离线组件，不执行真实求解。

## 交付顺序与决策点

| 顺序 | 交付物 | 何时可以进入下一项 |
|---|---|---|
| 1 · [新版本设计审查](#review) | 已确认守卫、反例、计费、版本和实施边界 | [决策与取舍](adr/0039-same-slot-lookup.md)已归档 |
| 2 · [P3 编码与独立对照](#query) | [已完成](records/language-engineering/phase-three-02-same-slot.md)。原容量下 288 次对照及两槽反例 9 次相符 | 三项全文可重建，计费与旧版回归通过 |
| 3 · [P4-A 配对与完整计划](#requests) | [已完成](records/language-engineering/phase-three-03-slot-plan.md)。独立核对每份请求、符号、布局及累计用量 | 同次规划覆盖 16 项，原件交换与预算负例按预期拒绝 |
| 4 · [P4-B 重放与阶段验收](#replay) | [已完成](records/language-engineering/phase-three-04-slot-replay.md)。八版各 12 组赋值与三个精确目标，另有两版独立抽查 | 旧版行为不变。暂不扩大适用范围，真实求解与独立证明另审 |

每项先复跑上项交付物。出现守卫反例、字节漂移或意外超限时，保留原件与首次差异，回到引入差异的步骤。

<a id="baseline"></a>

## 起点与计数口径

以 `5be0e5c` 为计划起点。从本次源码重建 IR、完整 P2 和生成器绑定，核对[第一阶段逐项表](records/language-engineering/04-verification-alignment.md#targets)。下表行列与摘要前缀仅供检索，调用和核对用完整身份。

| P2 顺位与目标 | v0.5 逐项实测 | 第二阶段隔离试算 |
|---|---|---|
| 9 · `25:46` 范围 `8f2c5514a4b2` | 557,363 字节，请求 `f1427099784c` | 306,624 字节 |
| 10 · `19:5` 保证 `94d6d00aa176` | `Rendering / OutputBytes`，已收 1,048,528 字节，未取得请求 | 329,093 字节 |
| 11 · `24:34` 范围 `9e2547c0e102` | 557,363 字节，请求 `88dd817663bb` | 306,624 字节 |

- **整份与逐项。** 16 项中有 5 项结构义务、11 项动态义务。原版整份计划在第 10 项停止。10 份可生成的请求来自逐项调用，其中包括第 11 项。保证被拒时只余 48 字节，下一条定义需 160 字节，不能推算[原版全文长度](records/language-engineering/phase-two-01-select-rendering.md#stop)。
- **试算与接入。** [试算](records/language-engineering/phase-two-03-lookup-slots.md#cost)把保证中可达的整数载荷选择从 20,000 项降到 200 项。8 个程序版本复用 12 组赋值，按三个目标共 288 次有限对照。试算没有 P4-A 请求。表中试算长度只供比较，后续按实际版本重新计量。

<a id="review"></a>

## 第一项 · 同槽查找的新版本设计审查

首项[复跑与独立复核要求](query/same-slot-lookup-review.md#audit)记录了 25 项定向测试、288 次隔离对照与原诊断复验。[两槽反例](query/same-slot-lookup-review.md#cases)说明按非键列查输出时，强行限制到同一槽位会改变保证。见[完整目标论证](query/same-slot-lookup-review.md#guard)、[16 项分流](query/same-slot-lookup-review.md#targets)、[计费](query/same-slot-lookup-review.md#cost)、[版本配对](query/same-slot-lookup-review.md#versions)与[入口清单](query/same-slot-lookup-review.md#impact)。下列审查要求保留供后续复验。

### 为什么可能只查一个槽位

首轮只审查[试算覆盖的转换结构](records/language-engineering/phase-two-03-lookup-slots.md#guard)。输入只有一张表，主键为单列 Text。筛选保持槽位，随后映射原样投影主键。保证对输入行全称量化，在同一层用该行的直接主键查这条链的输出。审查应从类型化 IR 逐步恢复表的来源、绑定层、主键投影与实际活动条件，不能靠程序名、字段名、目标摘要或行号识别样例。

设活动输入槽为 i，命中它的输出槽为 j。输出 j 活动意味着输入 j 也活动，且投影保留了键。由输入良构条件 WF 中活动键的唯一性，才有 i = j。须说明该推导在完整目标的哪些位置成立，尤其要核对以下三点。

1. **保证。** 对照 `WF ∧ Pre ∧ violation`，分别说明量化活动位怎样保护行值和求值成功标记。保留真实筛选条件、查找键求值、表的成功标记、缺席默认值、`match` 两支、`must_miss` 和严格合取。程序失败或保证求值失败仍按原规则处理。
2. **范围。** 分别复核两处减法的 `reach`，包括程序成功、活动位、分支选择、匹配及操作数求值。不能假设其他义务成立，不能把保证中的期望值代入实现。
3. **反例。** 未活动输入可以与活动输入同键。此时全表查找和同槽查找的局部结果可能不同，禁止无条件改写共享项。若查询键来自另一列，活动行也可能命中别的槽。用两槽手算指出失效位置，再核对改键、错层绑定、不同来源、复合键和嵌套量化等不准入样例。区分合法 IR 反例与仅供测试筛选器的结构扰动。

### 审查稿必须回答的五个问题

| 问题 | 核对材料与应交回的判断 |
|---|---|
| 哪些目标用哪套规则？ | 列出 16 项的处理表。建议评审一条显式选择的新路径，在同一版本内按结构决定是否采用同槽改写。写清结构不适用时怎样确定性地构造查询、无法确认来源时如何排除改写，以及应直接拒绝的错误。保留整图支持检查与首错顺序。禁止先试旧版、超限再换版 |
| 哪些身份必须分开？ | 按 [ADR 0003](adr/0003-version-identities-and-compatibility-layers.md) 与 [ADR 0027](adr/0027-compact-query-and-p4-binding.md) 区分语义、查询规则、查询制品、工具与请求协议。已有目标字节会变，需要独立的查询 profile、制品身份和规则原文摘要。列出 solver profile 的精确配对、协议摘要、请求闭合成员及预算结构。逐件说明请求、符号、布局、响应、候选和观察的版本依据 |
| 怎样计量新增工作？ | [试算计量](records/language-engineering/phase-two-03-lookup-slots.md#cost)保留原构造与比较费，每目标另计 160,000 工作步，未计 Python 准入。列出 Rust 版追踪来源、检查绑定、临时存储、失败路径和重建的工作量与计费时点。核对原基础限额和七项紧凑预算能否覆盖，说明溢出与超限的拒绝位置 |
| 哪些入口会受影响？ | [整份计划](../crates/axiom-ir/src/verification.rs)和[带计划的预览](../crates/axiom-ir/src/verification/preview.rs)均检查既有配对。[后端 Evidence 复核](../crates/axiom-ir/src/evidence_review/backend/solve.rs)也绑定现有查询身份。逐处标明本阶段拟接入、维持原版或继续拒绝的范围。不得扩大旧入口的接受集合 |
| 怎样独立检查？ | 指定复核者需要的原件、可重建步骤和预期失败。分别从 IR 和 P2 核对准入、守卫与自由符号来源，用手算和独立解释对照实际断言。指出哪些还需要独立 Checker 支持。生产编码器自己重跑只能检验重建一致性 |

[原版查询规则](query/map-filter-query-v0.5.md)原文摘要前缀为 `9a766e5b3e29`，[P4-A 协议](query/p4-request-response-model-v0.2.md)为 `f34d5a57434d`。用下方命令复核完整摘要，并与起点的规则原文逐字节比对。下表区分当前开放的入口。旧协议的授权范围不延伸到新配对。

| 查询与制品 | 允许的现行配对 | 后续对照 |
|---|---|---|
| v0.1–v0.4 / query0.2 | 原 query0.2 solver profile，请求 v0.1 | 保留既有字节、计量及拒绝 |
| v0.5 / query0.3 | 原 query0.3 solver profile，请求 v0.2 | 保留原版首错、旧请求重建与旧模型回归 |
| [v0.6](query/map-filter-query-v0.6.md) / query0.4 | 独占 query0.4 solver profile，[请求 v0.3](query/p4-request-response-model-v0.3.md) | 离线计划、合成响应、模型候选与 map/filter v0.1 重放已验 |

守卫论证、计费或旧入口隔离失效时，按[停止条件](query/same-slot-lookup-review.md#decision)回审。

<a id="query"></a>

## 第二项 · P3 编码与独立对照

已按下列条件验收。见[完整绑定](records/language-engineering/phase-three-02-same-slot.md#identity)、[逐项目标用量](records/language-engineering/phase-three-02-same-slot.md#cost)、[反例与独立解释](records/language-engineering/phase-three-02-same-slot.md#cases)及[复跑命令](records/language-engineering/phase-three-02-same-slot.md#run)。

从规范 IR、完整 P2、精确目标和生成器身份构造查询。按获准规则实现确定性准入、构造、计量和严格重建。保留原始构造开销，不按最终文本大小倒推资源用量。研究脚本只作对照。

- **语义对照。** 复用[八个版本的手算与反例](records/language-engineering/phase-two-03-lookup-slots.md#cases)，对实际新文本重跑 288 次有限对照。用[按行扫描的 IR 解释器](../scripts/p3_query_semantics.py)和[独立的 SMT 解释器](../scripts/check-p3-query-semantics.py)对照完整断言，分别报告良构、前提、程序故障、保证故障、严格求值与范围可达性。补查未活动同键、末槽、满容量与不适用形状。若新规则的准入范围与试算有差异，逐例解释并回到审查，不能删除不符样例。
- **字节与来源。** 对三项分别记录完整绑定、字节数、摘要、名称、类型、排序及来源。核对本例 601 个自由项，保留未被断言引用的输入。比较实际保留的定义、引用和载荷选择，说明与隔离试算的差异。另验未触发改写的目标和 [AX-B01 原容量回归](query/verification-coverage.md#四题矩阵)。
- **边界。** 沿用 [PLAN](../crates/axiom-ir/examples/offline_review/limits.rs)。三个目标均须在原预算内完成，P3 输出每项不超过 1,048,576 字节。记录每类资源实耗 U，核对限额 U、U−1（U 为正时）、零和算术溢出。对同一目标，充足预算下重复生成的查询字节须一致。超限即停，不改变表示重试。

<a id="requests"></a>

## 第三项 · P4-A 配对与完整计划

已复跑 [P3 验收](records/language-engineering/phase-three-02-same-slot.md#run)，并按 [ADR 0039](adr/0039-same-slot-lookup.md)冻结[请求 0.3 协议](query/p4-request-response-model-v0.3.md)。下列条件已验，见[逐件账目](records/language-engineering/phase-three-03-slot-plan.md#cost)、[首差与拒绝](records/language-engineering/phase-three-03-slot-plan.md#negative)和[复跑](records/language-engineering/phase-three-03-slot-plan.md#run)。

1. **逐件重建。** 核对查询规则、IR 原字节与文档身份、完整 P2、目标、语义、生成器、工具、协议和预算。由真实 IR 重建布局，保留原容量与所有接口。核对全量自由符号的类型和来源，包括未活动槽及适用的 `None` 叶。派生清单只收实际输出的定义。单独检查 P4-A 的 stdin 上限 1,048,576 字节。
2. **交换与篡改。** 以两项等长范围查询为对照，逐项交换目标、查询、请求、符号与布局，再对新旧配对做双向错配。另改规则摘要、来源、预算或工具身份，记录首个拒绝。旧版保证没有完整查询或请求，不能为该项虚构旧件。裸字节相同的情况按实际绑定和来源判断。
3. **同次规划。** 按完整 P2 顺序，在同一次规划中处理 5 项结构义务、生成 11 份请求。按[规划器计量](../crates/axiom-ir/src/verification.rs)核算 IR、完整 P2、空效果与三份字段来源记录，以及每项查询、请求、符号和布局，总额不超过 16 MiB。IR 结构项复用原 IR，stdin 复用查询，两处均不重复收费。核对漏项、重排、重复、单项与总额不足。遇错返回对应拒绝，不能拼接单项结果冒充整份成功计划。

保留原版 `plan_compact_verification` 及[诊断复验](records/language-engineering/phase-two-04-independent-handoff.md#audit)。明确新计划可以交给哪些消费者，未纳入的消费者须维持原有边界。完成计划仍没有求解响应。

<a id="replay"></a>

## 第四项 · P4-B 重放与阶段验收

已按[上项复跑命令](records/language-engineering/phase-three-03-slot-plan.md#run)确认原件。使用独立入口和公开合成材料完成以下验收。旧解析、解码和重放入口保持原有类型边界。见[逐版结果](records/language-engineering/phase-three-04-slot-replay.md#cases)、[独立抽查](records/language-engineering/phase-three-04-slot-replay.md#audit)、[边界与拒绝](records/language-engineering/phase-three-04-slot-replay.md#negative)及[复跑命令](records/language-engineering/phase-three-04-slot-replay.md#run)。

- 为正确版及错绑、算术故障、漏选、误选等变体构造能区分结果的赋值，先写预期。用本次请求解析合成响应，符合条件的 `sat` 模型才进入世界解码。对照[原 IR 的具体重放](query/p4-concrete-target-replay-v0.1.md)，逐项核对 WF、全部前提和精确目标。直接提供的世界与模型候选分列。同一赋值可对应相同世界字节，候选和观察仍需核对各自来源。
- 将已绑定的响应、模型、候选或观察换到另一请求或目标，检查重建拒绝。单独覆盖遗漏符号、错类型、交换来源、截断、非零退出和合成超时。`unknown` 即使附模型也不解码，`unsat` 不提供反例世界。纯解析不能认证裸 stdout 来自哪一次执行。
- 由独立复核者从原件重建适用条件和目标，抽查命中、缺席、未活动同键及错绑解释，保留分歧和无法复核项。阶段总结对照四项交付表，分别列明旧版行为、新版实际覆盖、预算、拒绝与未执行步骤。不得把合成重放或严格重建记作独立证明。

<a id="run"></a>

## 第一项开始时怎样复跑

从仓根使用 macOS arm64、Rust 1.97.1、Python 3.14.5 与已有离线依赖。先核对规则原文，再跑现行路径、隔离试算和[接手题的验收侧复验](records/language-engineering/phase-two-04-independent-handoff.md#run)。自动复验不会新增一次独立接手。

```sh
git diff --exit-code 5be0e5c -- docs/query/map-filter-query-v0.5.md docs/query/p4-request-response-model-v0.2.md
shasum -a 256 docs/query/map-filter-query-v0.5.md docs/query/p4-request-response-model-v0.2.md
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- \
  query::compact::tests:: solver::tests::compact:: query::render_trace:: \
  surface::tests::review::pipeline:: surface::tests::review::rendering:: \
  surface::tests::review::diagnosis:: surface::tests::review::costs::distributions --show-output
python3 -B scripts/review-select-slots.py
python3 -B scripts/test-rax-diagnosis.py
```

起点预期为 25 项 Rust 测试通过、288 次试算对照相符。诊断脚本复验两份计划的首错、两份请求及双向错配、10 次指定输入重放和旧目标拒绝。先核对[三个目标的计数](#baseline)与各自身份。漂移时记录最早不一致的原件和复现步骤，查清前不沿用历史数字。后续实现另按[工作区验证入口](status/current.md#验证入口)运行格式、Clippy、工作区测试及仓库门禁。每批同步专题、当前状态和[架构与进度图](architecture/architecture-map.html)。

## 阶段边界

保持原语义、IR、P2、旧规则与绑定字节、容量和预算。保留 128 MiB / 6 s 执行限制，未校准实际时间或内存。不改默认版本、公共格式或 CLI，不重绑旧 Evidence，不写入 Checker 分仓。没有真实求解、证明或五态升级。

分组编码、重放值单元不足、应用取表方式和[真实来源审查](agent-review-real-source-feasibility.md)另行处理。不恢复[暂停的索引试验](status/current.md#b04-index-pause)或正式模型实验。P6、独立证明数与两个正式出口仍按[当前停止线](status/current.md#当前停止线与待决策)分别验收。

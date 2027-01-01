---
maintenance: frozen
status: done
---

# 第三阶段第四项 · 同槽请求的合成响应、模型候选与具体重放

2027-01-01 · 起点 `65f51ce` · [开发计划](../../language-engineering-phase-three.md#replay) · [ADR 0039](../../adr/0039-same-slot-lookup.md) · [调用指南](../../../crates/axiom-ir/guides/verification.md#slot-replay)

**第三阶段四项均完成，限仓内离线组件。** 容量 100，沿用原 [PLAN 与 PREVIEW.replay](../../../crates/axiom-ir/examples/offline_review/limits.rs)。八版程序各用 12 组赋值核对一个保证和两个范围目标。288 次直接世界重放中，48 次拒绝输入。相应模型在解码时拒绝。其余 240 对的完整结果字节一致，来源可区分。没有执行求解器、产生真实反例、变更 Evidence 或新增独立证明。

[入口和来源](#sources) · [逐版结果](#cases) · [独立抽查](#audit) · [拒绝和预算](#negative) · [复跑](#run) · [阶段总结](#retrospective)

<a id="sources"></a>

## 请求到观察

从 [select.rax](../../../crates/axiom-ir/examples/rax/review/select.rax) 和[七个变体定义](../../../scripts/review-select-slots.py)分别编译规范 IR 和完整 P2。[Rust 验收入口](../../../crates/axiom-ir/src/replay/tests/slot_export.rs)对每版重新规划，按契约主体和目标种类取三份请求。复用[上项](phase-three-03-slot-plan.md#identity)的工具声明和查询生成器。重放生成器另用 `sha256:` 后接 64 个 `a` 的合成声明。两者均不认证构建。

| 原件 | 入口和核对 |
|---|---|
| [请求 0.3](../../query/p4-request-response-model-v0.3.md) | 只配 v0.6 / query0.4。[独立脚本](../../../scripts/check-select-requests.py)的核对函数重建每件的绑定、布局、601 个自由项及全部实际定义。正确版另核原计划的请求摘要 |
| 响应观察 0.1 | [解析](../../../crates/axiom-ir/src/solver/protocol.rs)只读请求、合成 stdout、空 stderr、两流完整、退出码 0、无外部终止。每次用原输入重建观察并核对字节。状态行 `sat` 是测试输入，不能证明实际断言为真 |
| 模型与候选 0.1 | 只有完整合规的 `sat` 才有 `SlotSatModel`。[解码](../../../crates/axiom-ir/src/solver/world.rs)按原符号与布局恢复 Text 等价类、活动值和规范行序。未活动行仍参与自由名和等价类检查。候选保留请求、响应、实际使用的文本类与世界 |
| [目标观察 0.1](../../query/p4-concrete-target-replay-v0.1.md) | [新入口](../../../crates/axiom-ir/src/replay.rs)固定 map/filter v0.1，按原顺序核对 IR、完整 P2、精确目标、整图支持、查询 profile 和预期查询生成器，按同一请求及模型重建候选。随后才检查世界、WF、所有前提并求值所选目标 |
| 直接世界 | 用原始赋值独立构造，走 `ReplayWorldInput::Provided`。只声明 `provided-world`。模型路径另记请求、响应、候选、查询、查询 profile 和查询生成器。两路均保留世界摘要和重放生成器 |

[合成与核对脚本](../../../scripts/check-select-replay.py)先用[手列样例](../../../scripts/select_slot_semantics.py)和[逐行解释器](../../../scripts/p3_query_semantics.py)确定预期。按输入模式分别生成直接世界和 601 条零参数定义，未给出的槽取未活动和类型默认值。空串锚定 `@Text_0`，新类按组内最小自由名分配具体字符串。模型只提供输入，未塞入目标答案。脚本还将同一份 stdout 的值代回本次请求的完整 SMT 断言，288 次均与预期违反向量相符。WF 或前提不成立时断言为假，具体重放仍分别报告输入拒绝或前提拒绝。

<a id="cases"></a>

## 八版的三个目标

每版有 36 次直接观察和 30 次候选观察。前两列对应同样的 6 个非法输入组合，分别在 WF 检查和解码时被拒。其余 30 对在两路的分类相同，按候选一侧列出，避免重复计数。

| 版本与区别 | 直接世界输入拒绝 | 解码拒绝 | 候选前提拒绝 | 候选目标违反 | 候选目标未违反 |
|---|---:|---:|---:|---:|---:|
| correct · 原版 | 6 | 6 | 3 | 0 | 27 |
| misbound · 映射用 calls 代替 normal | 6 | 6 | 3 | 4 | 23 |
| map_fault · 映射减法反向 | 6 | 6 | 3 | 4 | 23 |
| contract_fault · 保证内 revisit 减法反向 | 6 | 6 | 3 | 8 | 19 |
| protected_fault · 保证内 protected_count 减法反向 | 6 | 6 | 3 | 8 | 19 |
| extra · 漏掉 minimum 条件导致误选 | 6 | 6 | 3 | 3 | 24 |
| missing · 多加 calls 条件导致漏选 | 6 | 6 | 3 | 4 | 23 |
| strict · 首个等式为假也须继续求值 | 6 | 6 | 3 | 10 | 17 |
| 合计 | 48 | 48 | 24 | 41 | 175 |

- **命中与缺席。** 对 `(calls, normal, first, minimum) = (3, 2, 1, 2)`，正确输出的 revisit 和 protected_count 均为 1。错绑版前者为 2，只有保证为假。若改为 `(3, 3, 1, 2)`，错绑被遮蔽。将 minimum 改为 3 且 normal 为 2，正确版走 `must_miss`。误选会在该分支找到行。漏选时走要求命中的分支却得到 None，两个减法都不可达。
- **故障与可达性。** 映射减法越界时，保证报告 `program-fault`，保证内部的两个范围目标均为零实例。保证里的减法越界时，保证报告 `formula-fault`，相应范围保留动态键、路径、操作数与数学结果。严格合取中首个等式为假仍检查后一个减法。脚本逐项核对完整 result，包括首个见证和未违反时的实际实例数。
- **活动与输入。** 未活动同键槽不能增加实例。稀疏末槽用未活动的越界载荷填充中间空洞，满容量用百个不同的键。重复活动键和活动 calls 为 101 时解码分别拒绝 `duplicate-key` 和 `numeric-range`，直接世界分别报告重复键和字段越界。calls 为 1、normal 为 2 虽可解码，却未通过前提。

<a id="audit"></a>

## 独立复核者的交叉检查

另一位复核代理先从 `65f51ce` 的源码、规范 IR、完整 P2、六份查询、符号与布局恢复目标和预期，再独立合成响应与直接世界。未使用本轮对照脚本生成预期。两版各 11 份请求、查询、符号和布局与新库重建字节相同。

复核者确认输入经保槽筛选、原样投影单列主键。查找取同层输入键，进入 Some 后输出行绑定为 0，输入行为 1。只有活动键唯一性允许排除异槽命中。未活动槽 0 与活动槽 1 同键，前者 minimum 为 3，后者取 `(2, 2, 2, 2)`，只剩活动行，结果为两个 0。两处范围均有一次实例。缺席时均为零实例。

按 protected_count 范围、保证、revisit 范围排序，正确版为第 9、10、11 项，错绑版为第 1、13、14 项。各核对命中、缺席、未活动同键、前提不成立、重复活动键和越界六组。36 份响应与 24 份候选符合独立编码，36 次直接观察和 24 次模型观察中，配对的 24 次有 17 次未违反、1 次错绑保证为假、6 次前提拒绝。其余 12 次只有直接输入拒绝。独立抽查与八版对照重叠，不能累加。

下表为同一 `hit-B` 赋值在两版保证上的 SHA-256 前缀。复跑命令打印完整摘要。相同的 17,441 字节 stdout 可分别解析，世界也相同。已绑定的响应、候选与观察均不同。

| 版本 | stdout | 响应 | 世界 | 候选 | 直接观察 | 模型观察 |
|---|---|---|---|---|---|---|
| correct | `3fdd78382eb2` | `221328b4e073` | `5f16f5d9318d` | `bf883bf25b08` | `814595a18ff4` | `6eff9d33fe52` |
| misbound | `3fdd78382eb2` | `fbe0f4539ae5` | `5f16f5d9318d` | `9e313e7b2e6f` | `8bf1f46f890f` | `fc716a430c29` |

复核初稿误把 P3 空串标签 `text` 当作 P4 符号标签。核对原件后按 `text-literal` 重跑。未发现原件或结果分歧。本次独立抽查范围未包含另六版、传输故障或逐步预算。复核仍调用同一个 Rust 组件生成实际输出，未形成独立 Checker 证明。

<a id="negative"></a>

## 来源拒绝与预算

- [响应与解码](../../../crates/axiom-ir/src/solver/tests/slot_response.rs)先查请求身份，再按外部终止、退出、stdout、stderr、流不完整的顺序归因，然后检查文法。截断、非零退出、合成超时、漏掉未活动或 None 叶、错误类型与非法派生名均拒绝。`unknown` 附模型也只检查文法与引用，不提供 SatModel。`unsat` 无模型，附加模型会被拒绝。
- [交换测试](../../../crates/axiom-ir/src/solver/tests/slot_binding.rs)双向交换第 9、11 项，以及改用另一查询生成器。错请求的响应输入或模型先报 `BindingMismatch`。把绑定过的观察或候选交给另一组完整输入，重建后报 `NonCanonical` 或 `NonCanonicalObservation`。即使只改变 stderr、重放生成器或直接世界来源，完整观察也不可替换。原第 1 项新旧查询、符号、布局相同，旧版请求、模型、候选和重放的类型边界仍保留。
- 外来响应、候选或目标观察先检查对应字节上限，再重建和逐字节比对。重放先验来源再计世界字节。响应与解码用 `identity` 复核 13 类组件限制的恰等、少一、零与共享资源首错。stdout 4 MiB、stderr 64 KiB 均另验恰等和再多一个字节。限额没有上调。

八版三目标各项峰值独立取最大值，不代表一组输入同时达到。stdout、响应、候选、世界、重放观察分别为 17,724、480、45,045、40,101、2,588 字节。重放最多使用 159,846 个值单元、28,156 步、10,891 次比较。脚本核对原限额、世界与观察长度及各项用量是否在界内，未独立复算 Rust 内部每一步收费。没有校准 128 MiB / 6 s 的真实进程预算。

<a id="run"></a>

## 复跑

在 macOS arm64、Rust 1.97.1、Python 3.14.5 下从仓库根运行。先复验 [P4-A 原件](phase-three-03-slot-plan.md#run)，再运行下列命令。最后一条会导出本次组件原件到管道，在内存中逐件复核。无需 solver、外部样本或导出目录。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --locked --offline --lib -- \
  solver::tests::slot_binding:: solver::tests::slot_response:: \
  solver::tests::compact_replay:: replay::tests::model::
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --locked --offline --doc
python3 -B scripts/check-select-replay.py
```

上面两条 Rust 命令覆盖 11 项定向测试和 5 项编译拒绝测试。全工作区测试通过 1,060 项，失败 0 项。原有的旧件导出、库存文件和库存首读 3 项按原设置跳过。

另按[起点复跑](../../language-engineering-phase-three.md#run)核对 25 项测试、288 次隔离试算和原诊断。诊断覆盖 13 份原件、两份计划首错、两份请求的双向错配、10 次指定输入重放与旧目标拒绝。[P3 原容量对照](phase-three-02-same-slot.md#run)的 288 次和两槽非键反例 9 次均相符。[工作区验证](../../status/current.md#验证入口)另验格式、Clippy、全部目标、文档和仓库门禁。

<a id="retrospective"></a>

## 阶段总结与建议

| 交付 | 已通过 | 保留的边界 |
|---|---|---|
| [设计](../../query/same-slot-lookup-review.md) | 保键、同层、活动守卫与反例，明确版本、计费和拒绝顺序 | 非键、错层、换来源等不得套用同槽推理 |
| [P3](phase-three-02-same-slot.md) | v0.6 保证 329,093 字节，两范围各 306,624 字节。三项均在原限额内 | v0.5 第 10 项仍在已收 1,048,528 字节、下条定义需 160 字节时拒绝。没有该项旧全文或旧请求 |
| [P4-A](phase-three-03-slot-plan.md) | 原容量同次规划含 5 项结构材料与 11 份请求，共 5,717,276 字节，余 11,059,940 字节 | 规划不执行请求。旧预览、批次、宿主与 Evidence 不接收新计划 |
| [P4-B](#cases) | 三个重点目标的合成响应、候选、直接世界、完整观察及跨来源拒绝均已核对 | 没有为全部 11 项取得真实结果。有限输入未见违反不能推出普遍正确 |

**建议保留当前适用范围。** 已知阻塞目标已在原预算内生成。非键查找有可复现的异槽反例，现有材料也未显示需要扩大准入。出现新的合法受阻程序时，先保留其完整 IR、P2、首次失败及能区分新旧解释的赋值，再单独审查。分组查询、百行重放值单元不足和应用取表仍是独立问题。

未更改语义、IR、P2、默认版本、CLI、旧规则或制品身份。未引入依赖，未接入真实来源、真实工具或 Checker 分仓。合成结果不计入四题实际后端结果，独立证明数仍为 0，[两个正式出口](../../development-plan.md#里程碑与完成标准)仍受阻。

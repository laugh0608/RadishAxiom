---
maintenance: living
status: done
statusNote: 四项工程任务完成，限仓内组件与合成验收。应用迁移在第四阶段另验，真实试用与两个正式出口未完成
---

# RadishAxiom 第一阶段语言工程开发计划

2027-01-01 · [当前顺位与停止线](status/current.md#下一步) · [首个应用阶段总结](records/2027-01-01-agent-review-retrospective.md) · [开发目标与两个出口](development-plan.md#里程碑与完成标准)

[第一阶段总结](records/language-engineering/phase-one-retrospective.md) · [第二阶段计划](language-engineering-phase-two.md)

**第一阶段四项任务已完成。** 目标是让维护者能编写和连接两个表程序，改动后能定位错误并复验原要求。Rust 库测试已验收从 `tally.rax` 到 `select.rax` 的[类型化交接](records/language-engineering/01-typed-handoff.md)，并用账户用量汇总[核对共用能力](records/language-engineering/02-minimal-core.md)。一位无前文维护者在副本中[独立修复了错绑](records/language-engineering/03-source-repair.md)。第四批已把[44 项义务与实际观察](records/language-engineering/04-verification-alignment.md#targets)对到正式管线。[第四阶段](records/language-engineering/phase-four-03-application.md)已完成普通构建交接和复盘单迁移。第一轮语言设计到[第四十章](records/language-design/40-demo.md)结束。

## 从已有组件开始

沿用 Rust 2024、[首域语义](semantics/keyed-finite-table-semantics-v0.2.md)、[IR v0.2](ir/axiom-ir-v0.2.md) 与 [P2 义务](evidence/ir-derived-obligations-v0.2.md)。仓内 A 类源码经前端生成规范 IR，工具从 IR 派生义务，再对指定输入和目标做 P4-B 具体重放。首版生产入口仍按 Axiom IR 验收。先在 macOS arm64、已有依赖和公开合成材料上工作。

| 顺序 | 这批交给下一位维护者什么 | 何时可以结束这批 |
|---|---|---|
| 1 · 可靠的类型化结果交接 | 两段程序在同一 Rust 进程内传值的受限实现、正反例与差异报告 | 已按[验收表](#cases)完成[合成对照](records/language-engineering/01-typed-handoff.md#run)。仍须另审如何交付末端结果和保留宿主限制 |
| 2 · 核对最小语言核心 | 用两段应用源码与[账户用量汇总](../crates/axiom-ir/examples/rax/usage.rax)整理已实现的类型、键、转换、前提、保证及资源限制，逐项连到源码、IR、义务和失败样例 | [三份程序与 44 项义务](records/language-engineering/02-minimal-core.md#core)已核对。同一入口通过手算、改名与改范围对照，拒绝不支持的形状。已保存[百条两类失败的计量与复跑](records/language-engineering/02-minimal-core.md#budget) |
| 3 · 让工具支持一次源码维护 | [独立接手指南](../crates/axiom-ir/guides/rax-repair.md)、[出题与复验](../crates/axiom-ir/guides/rax.md#repair)、[无前文维护记录](records/language-engineering/03-source-repair.md#process) | 已在合成副本修改一行 `.rax`，用同值和区分输入核对[原保证](records/language-engineering/03-source-repair.md#requirements)与[未改调用方的两段结果](records/language-engineering/03-source-repair.md#handoff)。仍需手算定位具体赋值 |
| 4 · 对齐正式验证管线 | [四题归属](records/language-engineering/04-verification-alignment.md#benchmarks)、[P0–P9 组件与缺件](records/language-engineering/04-verification-alignment.md#pipeline)、[接手清单](records/language-engineering/04-verification-alignment.md#handoff) | [复跑](records/language-engineering/04-verification-alignment.md#run)已分开核对 15 项结构和 29 项具体观察，已定位逐项查询及完整计划的首个阻塞。[正式出口](#exits)仍受阻 |

批次按能否复验收口。复盘单提供需求与反例，[真实来源审查](agent-review-real-source-feasibility.md)可独立停止。它不阻塞公开样例上的语言工程。遇到新语法、机器表达或优化提议，先留下受阻程序、现有办法的失败和能区分改善的测试，再决定是否另立任务。

<a id="handoff"></a>

## 第一项任务 · 可靠的类型化结果交接

### 先复现一次脆弱的交接

[当时的驱动](../scripts/agent_review_text_baseline.py)两次启动 `rax run --rows -`，核对退出码、中文诊断与保证目标，再按正则读行。[W01 读回试验](records/2027-01-01-agent-review-retrospective.md#readback)中，B 行仅减少一个空格，旧读回就会拒绝。这个严格拒绝要保留作旧路径对照。[终端展示](../crates/axiom-ir/src/replay/preview.rs)对符合条件的单行两列文本表甚至只显示非键值。通用的行交接不能从显示字符串恢复。

已用 W02 复现 J、K 的完整输入输出，另用仅改变展示的样本复现旧读回拒绝。先固定原规范观察、目标与用量，再在库测试内接通以下路径。两段程序、来源核对、视图与现有命令均保持原样。

### 交接时谁负责什么

1. **调用方固定本次请求。** 从[核对过的事件](../scripts/agent-review.py)取可比子集，按文本主键投影 `eid / bucket / ordinary`。保留窗口与原序身份在调用方。分别用本次编译的原件、规范 IR、完整义务集合、指定保证、输入世界和生成器核对执行身份。用本次调用上下文约束交接，不把窗口号加入语言类型。跨窗即使表值相同也不复用。
2. **重放器只交付本次计算。** 参考[重放中的观察与预览](../crates/axiom-ir/src/replay.rs)。先固定原有规范观察及其用量。仅当指定保证得到 `TargetNotViolated`，且唯一指定输出就绪、有效并通过原公开性检查，才从同一引擎读取表类型、键、记录字段和实际值。每段只求值一次，不从成功诊断、观察文本或再次执行取表。
3. **在引擎释放前得到受限的独立值。** 连同端口、字段名、类型及范围、标签、主键和容量一起检查。首批仅接受本例所需的公开 `Text` 与有界 `Int`，不得把引擎下标或源程序的类型编号带入下一程序。行数、复制、遍历和输出均计量，额外工作使用剩余预算。失败丢弃整份交接，保留阶段和原因，不附原始值。规范观察、原有解释与原保证复核的行为不变。
4. **调用方显式映射，接收方重新校验。** 对照下表，先查两个端口和完整表形状，再逐行绑定。利用[目标程序的行输入检查](../crates/axiom-ir/src/surface/rows.rs)与重放检查目标类型、范围、容量和键序。若在进程内复用已有行输入，整数只在这个入口按规范十进制字符串编码。缺失、多余或不支持的字段都拒绝，空表也要检查映射。
5. **应用独立核算。** 以清单和实收事件直接计数，对照完整键集、逐组明细与总数守恒，再对照完整候选。只传第一段实际返回的值。对照结果只用于拒绝差异。已知必做和原序回查始终从全窗来源取得。

| 出处 | 目标及约束 |
|---|---|
| [tally](../crates/axiom-ir/examples/rax/review/tally.rax) 的输出 `summary` | [select_review](../crates/axiom-ir/examples/rax/review/select.rax) 的输入 `summary`。两表虽都叫 `Summary`，一张三列，一张五列。均为 `key(bucket)`、容量 100 |
| `bucket`、`calls`、`normal` | 按名分别绑定同名字段。键为公开文本，两个计数均为公开 `Int<0..=100>`。逐组总数 N、普通数 O 满足 1 ≤ N ≤ 100、0 ≤ O ≤ N |
| 明示的应用政策 | 每行补入同范围的 `first=1`、`minimum=2`。检查实际绑定。仅靠第二段前提无法固定这两个值 |
| 第二段输出 `review` | 同键、同容量，仅 O ≥ 2 的组应在表中。`revisit` 为 O − 1，`protected_count` 为 N − O。按名读取两列公开计数。默认页的 `revisit ≥ 2` 只作用于展示 |

例如 W02 的 K 组从第一段取得 `bucket=K, calls=4, normal=2`。调用方补入 `first=1, minimum=2` 后，第二段应给出 `revisit=1, protected_count=2`。默认页隐藏该组，完整页仍列出它。两页都须从原序找回 E05、E08。

重放器和前端不需要知道复盘单的组名、政策或窗口。具体映射和独立手算留在调用方与测试。两段保证都按各自输入逐项检查，不能据此排除无对应输入的额外输出键，更无法查出投影前的身份替换。

<a id="cases"></a>

### 首项验收表

| 输入或故障 | 必须观察到的结果 |
|---|---|
| W01 → W02 → W01，另取[仅 K 的 W03](records/2027-01-01-agent-review-handoff.md#observations) | 对照[两窗手算表](records/2027-01-01-agent-review-tables.md)。完整候选依次 A/B、J/K、A/B、K。W02 的 J、K 均为 4 次，普通分别 3、2，复核分别 1、2 |
| 同一输入修改展示间距、列次序或诊断用词 | 新路径不读取展示，第二段收到的行和值、规范观察与判定不变。旧命令在原样输入下逐字节回归 |
| 把 `calls` 与 `normal` 交换，A 的 3/3 恰好相等，B 为 3/2 | 映射本身必须可查出错绑，另用 B 验证值差。等值时只看结果无法发现换列 |
| 错程序、输入、目标、窗口或端口，缺列、增列、非公开声明、越界、重复键、乱序、漏组、多组、换策略 | 首个可判断处阻断。第一段或绑定失败时第二段调用次数为零。第二段差异不得形成成功页 |
| 空输入、全必做、单次普通、未就绪、前提拒绝、违反保证、资源耗尽 | 只在成功且独立预期为空时交付空表。失败不交付部分行，区分失败阶段，诊断不含合成敏感标记 |
| [同组百条](records/language-design/39-application.md#counts)、交接复制超限、进程超时 | 分别核对混合组输出、全普通求值与新增交接的耗用。保留现有限额、拒绝和无残留结果，不分批绕过。进程超时由原宿主路径测 |

**组件验收和[第四阶段应用迁移](language-engineering-phase-four.md#application)分别记账。** 第一阶段限 `cfg(test)`。后续按 [ADR 0040](adr/0040-typed-application-handoff.md)完成了[普通构建的进程内交接](records/language-engineering/phase-four-02-ordinary-build.md)。Python 后续已通过[实际进程与宿主保护验收](records/language-engineering/phase-four-03-application.md)。

切换应用时核对默认页、`--all`、`--tables`、`--source-only` 和 [R1–R9](records/language-design/39-application.md#gates)。旧宿主每段 10 秒、各流 64 KiB 的保护不得静默取消。只有实际运行不再解析展示和中文诊断，且事件、分母、复核、失败行为均一致，才可登记迁移完成。新路径失败时禁止静默退回文本解析。

<a id="baseline"></a>

### 复跑与交付

从仓根使用已锁定的本机 Rust 和 Python 3.14.5。以下是现有基线。[交接记录](records/language-engineering/01-typed-handoff.md#run)列出定向入口、故障注入点、用量和未覆盖项。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --example agent_review_handoff --locked --offline
rax="${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B scripts/test-agent-review-programs.py "$rax"
python3 -B scripts/test-agent-review-tables.py
python3 -B scripts/test-agent-review.py
python3 -B scripts/test-rax-example.py "$rax"
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline
```

同时按[验证入口](status/current.md#验证入口)复核受影响代码、文档与架构图。比对原有 IR、完整 P2 和给定输入的规范观察。任何漂移都先保留区分输入、核对过期方，不改冻结原件迁就结果。

<a id="exits"></a>

## 阶段收口与长期出口

第二批[按原限额复跑](records/language-engineering/02-minimal-core.md#run)发现，同组百条可能在逐事件保证检查或构造规范观察时超限，两处均早于取表。保留现行计量与拒绝。如需覆盖更多输入，先单独审查重复扫描与错误顺序、观察兼容性。

第三批[合成复验](records/language-engineering/03-source-repair.md#run)区分了修改实现、修改要求和只改展示。错绑时普通数恰好等于总数的 A 仍通过，B 和 W02 能暴露差异。只改保证能通过自身检查，仍违反原保证。一次接手的读写范围、定位和修复轮数仅适用于本题。正式模型实验仍按[预注册](experiments/agent-representation-preregistration-v0.md)另验。

第四批按[四题矩阵](query/verification-coverage.md#四题矩阵)复查。当时三份程序都没有形成完整紧凑验证计划。分组缺查询配对，`select` 在 v0.5 下能逐项规划 10 份离线请求，保证目标在渲染时超限。后续 [v0.6 完整计划](records/language-engineering/phase-three-03-slot-plan.md)另验。Python 应用待迁移，真实来源试用另审，独立证明数仍为 0。下面两个出口沿用[长期标准](development-plan.md#里程碑与完成标准)。

- **第一出口**要求 AX-B01 `correct` 的 9 项实际后端结果与 4 项结构支持形成完整 Evidence v0.2，按同一摘要独立复核。E0 仍限本地诊断，G0 后置，工具、宿主、预算与实际执行沿用[恢复条件](status/current.md#实际验证恢复条件)。
- **第二出口**要求实际 P0–P9 覆盖正确、两个错误候选、非法输入、超时及篡改。随后沿同一生产路径覆盖四题。P4-B 具体输入未违反保证不增加独立证明数，不改变五态、P6 门控或运行资格。
- 本阶段不新增公共 `raxc`、机器 CLI、核心 IO、依赖或公共协议，不定稿语法，不启动真实采集、求解或部署。涉及规范或信任边界的提议另审。

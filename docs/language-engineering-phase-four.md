---
maintenance: living
status: done
---

# 第四阶段语言工程开发计划——类型化程序组合与应用级交付

2027-01-01 · 起点 `2572811` · [当前顺位与停止线](status/current.md#下一步) · [第三阶段总结](records/language-engineering/phase-three-04-slot-replay.md#retrospective) · [后续建议路线](development-plan.md#language-next)

**阶段目标。** 让[离线 Agent 查阅复盘单](../crates/axiom-ir/examples/rax/review/README.md)在普通构建中使用两段 `.rax` 的实际结果。只改终端排版时，应用仍能生成同一份复盘单。换错字段、目标或窗口时，即使数值碰巧相同，应用也能在交付前指出错误。最后由一位没有旧对话的维护者完成一次涉及上下游的源码修改。

**四项均已完成。** [三项决策](adr/0040-typed-application-handoff.md)已确认。[普通构建](records/language-engineering/phase-four-02-ordinary-build.md)通过单段、双段和独立用量对照。[复盘单已迁移](records/language-engineering/phase-four-03-application.md)，Python 通过[私有通信 0.1](../contracts/agent-review-handoff/v0.1/README.md)分两次放行。[独立维护与阶段总结](records/language-engineering/phase-four-04-independent-maintenance.md#retrospective)记录了无前文改名、同值错绑和六窗对照。限 macOS arm64、既有离线依赖和公开合成窗口。[真实来源](agent-review-real-source-feasibility.md)独立待审。

## 为什么回到应用

[第四十章](records/language-design/40-demo.md#boundary)让宿主调用两段表程序，独立核算后展示候选。W01 的汇总行只少一个空格，或成功诊断只换一个词，[旧驱动就会停止](records/2027-01-01-agent-review-retrospective.md#readback)。这条拒绝防止了误读，也说明维护者改展示时会影响程序组合。

[第一阶段](records/language-engineering/01-typed-handoff.md)在 Rust 库测试内验证了从同一次重放取表、按名称与类型绑定、用剩余预算交接。[前端](../crates/axiom-ir/src/surface.rs)和[重放器](../crates/axiom-ir/src/replay.rs)的交接模块现已进入普通构建。[原驱动](../scripts/agent_review_text_baseline.py)分别调用两次 `rax run --rows -`，无法直接保留进程内的请求实例身份。[现行驱动](../scripts/agent_review_tables.py)改为每窗启动一个专用进程。

[第三阶段](language-engineering-phase-three.md)已在原预算内为 `select.rax` 规划 16 项义务。当前应用对给定输入重放保证，不依赖生成求解请求。本阶段保留同槽查找的适用范围、显式配对与 v0.5 原拒绝。分组查询缺件和百条输入的重放超限另行处理。

<a id="steps"></a>

## 交付顺序

| 顺序 | 本项交付物 | 进入下一项的条件 |
|---|---|---|
| 1 · [应用级类型化交接设计审查](#review) | 已交付[设计审查](agent-review-typed-handoff-review.md)与[基线反例](records/language-engineering/phase-four-01-application-handoff.md) | 已记录 [ADR 0040](adr/0040-typed-application-handoff.md) 和[进程内约定](typed-table-composition.md) |
| 2 · [普通构建中的类型化交接](#build) | [普通构建调用与差异报告](records/language-engineering/phase-four-02-ordinary-build.md)已交付 | 进程内合成验收通过。应用切换单列在第三项 |
| 3 · [复盘单应用迁移](#application) | [原入口切换、实测与回退](records/language-engineering/phase-four-03-application.md)已交付 | 原窗口与异常矩阵通过。展示扰动不再影响取值，无静默回退，独立核算和宿主保护可复现 |
| 4 · [独立维护与阶段验收](#maintenance) | [题包、接手记录与复跑](records/language-engineering/phase-four-04-independent-maintenance.md#run)已交付 | 一轮修正，六窗改名前后行为一致，错接同值政策列仍拒绝。按[阶段总结](records/language-engineering/phase-four-04-independent-maintenance.md#retrospective)保留现行边界 |

每项先复跑前一项交付物。出现原件漂移、错误放行、保护减弱或预算超限时，保留最小区分输入、预期、实测与首个差异，回到引入差异的环节。不得跳过失败继续验收下游。

<a id="review"></a>

## 第一项 · 应用级类型化交接设计审查

[现有路径复跑](records/language-engineering/phase-four-01-application-handoff.md#cases)确认两项区别。相同投影无法识别跨窗旧返回。改实现后，同值 A 组被旧宿主按目标不符拒绝，B 组则违反改版保证。见[调用顺序](agent-review-typed-handoff-review.md#flow)、[失败处理](agent-review-typed-handoff-review.md#failure)和[逐段计费](agent-review-typed-handoff-review.md#budget)。以下保留原审查要求。

先按[复跑入口](#baseline)固定正确路径及失败对照。以同一 Rust 调用方完成两段计算为首选审查方向，逐步与现有两个子进程对照。审查稿须说明以下五件事，并给出一套有依据的推荐方案。

1. **来源由谁掌握。** 画出从[来源清单与实收事件](../scripts/agent-review.py)到可比投影、汇总、绑定、完整候选和[最终展示](../scripts/agent_review_page.py)的顺序。标明每一步持有哪些原件、谁能写入、谁独立核对、失败后谁负责丢弃。窗口和原序留在调用方。不能从投影表推回已经丢失的事件身份或用途。
2. **第二段何时可以启动。** 当前宿主从两份来源原件独立计数。说明在新的进程边界下，怎样在执行第一段前核对投影，在第二段前核对实收汇总和实际待送输入。仅在末尾返回候选无法复验这些检查的时点。核算值只作对照，不能补行、替换程序值或决定程序应返回哪张表。
3. **交付哪些结果。** 默认页和 `--all` 需要完整候选，`--tables` 还要展示汇总，`--source-only` 不得依赖 Rust 构建。说明如何把同次结果、对应目标及必要的失败信息交给原调用方。区分进程内实例检查和跨边界的来源核对。覆盖错窗、旧件重放、截断、尾随数据、无结果与成功空表。
4. **保护如何延续。** 来源两文件各限 64 KiB，每窗至多 100 条。旧宿主每段单独限 10 秒，发送、两路接收及等待共用该段截止时间。行输入、stdout、stderr 各限 64 KiB。列出新旧逐段对应关系、额外复制与传输的计费时点、超时终止和回收办法。须能识别单段超时，不能用一个合计时限掩盖它。说明内部资源拒绝、外部中断和写出失败分别如何报告。
5. **什么会影响兼容或信任。** 列出普通构建需要开放的最小范围、原有调用者、旧命令与诊断、生成器身份和原件复验办法。若需要新增机器接口、格式、依赖、信任假设或修改限制，明确受影响方、替代办法和回退步骤，集中提请确认。当前停止线继续生效。无法维持必要检查时保留原应用并记录阻塞。

第一项到审查结论和待确认事项为止。方案获确认后按影响补相应决策和契约，再进入实现。计划本身不批准新接口或改变旧规范。

<a id="build"></a>

## 第二项 · 普通构建中的类型化交接

[普通示例与库测试](records/language-engineering/phase-four-02-ordinary-build.md#run)均已通过。6 次双段成功与一次单段成功共核对 13 份观察，另有 4 次拒绝。W02 两段交接后分别用了 2,049 和 1,931 个输出字节，尚未计入进程通信。下列条件保留作回归。

以[请求与绑定](../crates/axiom-ir/src/surface/handoff.rs)、[同次取表](../crates/axiom-ir/src/replay/handoff.rs)及[测试内调用方](../crates/axiom-ir/src/surface/tests/review.rs)为起点。将通用检查和应用政策分开，保持业务字段名、窗口短号和阈值在应用侧。用普通构建制品实际运行获准的调用路径，另跑库测试作对照。仅去掉条件编译标记或仅构建成功均不足以验收。

| 检查点 | 必须保留的行为 |
|---|---|
| 请求与观察 | 从本次源码、编译实例、规范 IR、完整 P2、精确保证、输入世界、生成器、端口和限额核对绑定。相同输入与身份下，原规范观察字节及用量保持一致。身份确有变化时分别重建并说明差异，不给旧件换签 |
| 同次取表 | 仅在指定保证得到 `TargetNotViolated` 且唯一输出就绪、有效、全体声明通过公开性检查后，从同一引擎取得表值。不能再次执行取表、解析展示、导出内部下标或从诊断拼值 |
| 表形状与值 | 限公开 Text 与有界 Int。按名称核对端口、字段、范围、标签、主键、容量及映射。空表也检查形状，非空另验行序、唯一性与实际值。按[接收程序入口](../crates/axiom-ir/src/surface/rows.rs)重新校验 |
| 资源与失败 | 取表、复制、遍历和绑定从每段剩余额度计费，分列规范观察用量和追加开销。复验恰等、少一、零以及多项同时不足的首错。限额位数影响观察长度时重新测量。失败后下一次正常调用无残留 |

除复盘单外，用[账户用量汇总](records/language-engineering/02-minimal-core.md#core)复验同一能力。保留改名、改范围、未用非公开声明、不支持的列类型、特殊文本和空输出对照。不得依赖样例文件名或固定目标短名来判断类型兼容。

<a id="application"></a>

## 第三项 · 复盘单应用迁移

[迁移回归](records/language-engineering/phase-four-03-application.md#run)已通过。W01 → W02 → W01 → W03 四次各核对四种视图。六处终端扰动下实收表和页面保持一致。以下为应用回归矩阵。

使用 [Rust 调用入口](../crates/axiom-ir/src/surface/composition.rs)和[版本化管道契约](../contracts/agent-review-handoff/v0.1/README.md)。另建进程入口和独立生成器身份，严格核对登记模式、汇总及实际绑定。普通构建示例只用于合成验收。沿用[原应用要求](agent-review-demo-plan.md#accept)。先锁定两份来源与实际传入的事件投影，再按下表检查。相同合成资料、相同视图下对照迁移前后的完整页面、两张表、退出码和输出通道。单独扰动面向人的展示时，核对交接值和判断不变。

| 步骤 | 来自本次计算的值 | 独立检查与停止位置 |
|---|---|---|
| 可比输入 | 按键传入 `eid / bucket / ordinary` | 从清单与实收事件核对窗口、用途、版本、身份和可比子集，保留全窗原序及已知必做。来源冲突或投影错配时两段都不启动 |
| [tally](../crates/axiom-ir/examples/rax/review/tally.rax) | 输出 `summary` 的 `bucket / calls / normal` | 按原事件核对完整键集、各组总数 N、普通数 O 与总数守恒。漏组、多组、错组、重复、乱序或超限时第二段调用次数为零 |
| 两段绑定 | 将实收三列按名传递，每行补 `first=1`、`minimum=2` | 两张 Summary 同名但分别有三列和五列。核对 `key(bucket)`、容量 100、计数范围 0–100、实际列来源与参数值。原前提不足以固定策略，错绑须在第二段前拒绝 |
| [select_review](../crates/axiom-ir/examples/rax/review/select.rax) | 输出 `review` 的完整候选 | 应恰含 O ≥ 2 的组，`revisit = O − 1`、`protected_count = N − O`。从原事件独立核对，差异不得生成成功页 |
| 展示与回查 | 默认只展开 `revisit ≥ 2`，`--all` 展开完整候选，`--tables` 查看两表 | 不得提前删除隐藏组。保留分母、必做清单、缺口、换版重查与逐事件回查。`--source-only` 只核来源，三个选项互斥 |

<a id="cases"></a>

### 迁移验收矩阵

沿用 [R1–R8](records/2027-01-01-agent-review-page.md) 与 [R9](records/2027-01-01-agent-review-handoff.md#observations)，补齐真实调用路径上的下列对照。分别记录两段执行次数、实际输入与输出、最早拒绝点和外层结果。

| 试验 | 通过条件 |
|---|---|
| W01 → W02 → W01 → 只含 K 的 W03 | 完整候选依次为 A/B、J/K、A/B、K。默认依次只列 A、J、A、提示隐藏。W02 的 K 仍为总数 4、普通 2、重复 1、必做 2，可回查 E05、E08 |
| 两段分别改变列间空格、显示列序、中文诊断措辞 | 旧读回仍按原回归拒绝。新路径交接值、两段实际结果与判断保持不变。另改真实字段、目标或值时必须拒绝，不能放宽旧解析器过关 |
| 同值错绑和跨窗串用 | A 的 3/3 不能掩盖互换 calls 与 normal，另用 B 的 3/2 区分数值。即使两窗值相同也不能沿用另一请求。交换事件用途或身份时，由来源核对先拦截 |
| 空与不完整 | 分开核对缺资料、确认空窗口、全不可比、完整无候选、仅隐藏及部分覆盖。只在成功且独立预期为空时接受空表 |
| 来源冲突与单项缺口 | 声明冲突阻断整窗。查阅失败、截断、缺版本或用途不明只排除相应事件。即使事件不可比，清单或实收任一侧标明的必做项仍须列出并可回查 |
| 错误与中断 | 注入前提拒绝、保证违反、错程序、半表、异常退出、超时、断管和各流超限。未完成不得宣告成功。保留阶段和原因，禁止回显原文、路径或未核对的字段。接收方丢弃中断输出 |
| 百条与边界 | 同组百条后 66 条普通成功。交错 66 条在观察构造时、前 66 条与全普通在求值时耗尽值单元。保留[原阶段与首错](records/language-engineering/phase-two-04-independent-handoff.md#audit)，单列新交接耗费。不得拆窗、改限或略过保证 |

完整或确认空退出 0，写标准输出。保证违反退出 1，其他阻断退出 2，部分覆盖退出 3。非零结果仅写错误流。失败不得静默回退到终端解析。回退只按确认过的变更方案成套恢复原路径与对应回归。

<a id="maintenance"></a>

## 第四项 · 独立维护与阶段验收

[无前文接手](records/language-engineering/phase-four-04-independent-maintenance.md#process)已完成。维护者在隔离副本改名并更新绑定，原接收方不动。验收侧按[原始窗口与反例](records/language-engineering/phase-four-04-independent-maintenance.md#cases)分别核对实收表、实际映射、程序身份和页面。下列要求留作回归依据。

按[有限上下文下的维护目标](architecture/language-design.md#course-check)验收一次跨程序修改。在独立合成副本准备任务。[显式改名规则](typed-table-composition.md)已通过合成对照。另选未公开答案的题目，让上游改一个非键计数列名，同步修改该段源码和调用方绑定，下游输入约定、业务要求、政策与展示保持不变。改名前后分别从实际源码重建 IR、完整 P2 和目标，保留旧绑定失败及接收方未改的依据。题目与答案分开，公开 W01–W03 只作回归。

- 接手者只拿任务、项目文件、原要求、调用约定和复跑入口。记录读写范围、定位依据、第一处失败、自行修正、修复轮数与人工提示，不靠历史对话补全规则。
- 验收者独立从原事件手算，至少用一组同值和一组区分输入。核对上游改动、实际绑定与未改下游的可观察行为，区分正确适配、同型错绑、只改保证和只改显示。名称变化时按原业务要求核对新旧字段对应关系，不能把新目标成功直接记为旧保证成立。
- 交回改动与复现命令、原件差异、各阶段计量、失败记录和未覆盖项。阶段总结逐项列出普通构建、应用运行和接手的证据。一次接手不能外推日常收益或跨模型稳定性。

<a id="baseline"></a>

## 现有基线与复跑入口

在仓库根用 Rust 1.97.1、Python 3.14.5 和现有离线依赖运行。以下命令分别跑旧文本回归、当前应用与组件。[普通构建复跑](records/language-engineering/phase-four-02-ordinary-build.md#run)和[完整迁移回归](records/language-engineering/phase-four-03-application.md#run)另列。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --example agent_review_handoff --locked --offline
rax="${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B scripts/test-agent-review-programs.py "$rax"
python3 -B scripts/test-agent-review-tables.py
python3 -B scripts/test-agent-review.py
python3 -B scripts/test-rax-example.py "$rax"
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- surface::tests::review replay::handoff::
```

第一项基线复跑中，tally 的 14 项和 select 的 16 项义务连同各自规范 IR、完整 P2 与既有对照逐字节一致。第二段和视图核对 5,150 对计数，完整候选 4,950 对、默认展示 4,851 对。另有 9 项宿主交接、29 项应用进程、`rax` 示例回归以及上述过滤条件下的 27 项 Rust 测试通过。计数组合不代表运行了 5,150 个来源窗口。

各项按[工作区验证入口](status/current.md#验证入口)复核受影响范围并同步验收记录、专题和架构图。保留原语义、IR、P2、查询规则、Evidence 和五态。不开通公共机器格式、机器 CLI 或核心 IO，不引入依赖，不采集真实资料，不启动求解、正式模型实验或部署。[两个正式出口](development-plan.md#里程碑与完成标准)仍单独验收。

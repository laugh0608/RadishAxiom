---
maintenance: frozen
status: done
---

# 第四阶段第四项 · 独立维护与阶段验收

2027-01-01 · 起点 `35c853b` · macOS arm64 · Rust 1.97.1 · Python 3.14.5 · [计划](../../language-engineering-phase-four.md#maintenance) · [ADR 0040](../../adr/0040-typed-application-handoff.md) · [复跑](#run) · [阶段总结](#retrospective)

**第四阶段四项完成，限仓内离线组件和公开合成窗口。** 一次无前文接手改了上游和调用方共五行。六窗前后各跑一次进程内交接，下游源码、五列输入、完整候选与展示保持一致。把普通次数错接到政策列时，即使所有值都相同，调用方仍能在执行下游前拒绝。现行复盘单继续只认登记的两段程序。

<a id="process"></a>

## 接手过程

[题面](../../../scripts/agent-review-maintenance/README.md)要求把普通次数列 `normal` 改成 `ordinary_seen`。此前公开示例改的是总数列。出题时未给出修复差异、新目标、验收窗口或旧对话。接手者是单独启动、未继承会话的 Agent。仅分发独立临时目录，按约定限制阅读范围，未设置操作系统级阅读隔离。另一名验收者按原事件手算并单独提供[原序清单与字面预期](../../../scripts/agent_review_maintenance_cases.py)。

| 步骤 | 接手者回报与验收复核 |
|---|---|
| 阅读 | 题面、[练习入口](../../../scripts/agent-review-maintenance/trial.py)、[调用与放行](../../../scripts/agent-review-maintenance/main.rs)、[映射](../../../scripts/agent-review-maintenance/binding.rs)、[tally](../../../crates/axiom-ir/examples/rax/review/tally.rax) 与 [select](../../../crates/axiom-ir/examples/rax/review/select.rax)。使用随附 `rax` 和两个普通构建库，临时目录编译。原版三行练习退出 0 |
| 定位 | 各跑 `check`、`ir` 和 `obligations`，两段各有一个 `contract-guarantee`。上游 16:5 核对按组计数和按标志求和，下游 19:5 仍读取 `normal`。练习 A 两条普通、B 一条必做，只有 A 入选 |
| 第一处失败 | 按题面先改声明、保证引用和聚合输出名，再改目标，刻意保留旧映射。`trial.py --renamed` 退出 1，汇总已核对，`Bind Binding`。上游已无同名来源。此失败是规定步骤，不统计为自发遗漏 |
| 修正 | 自行修正映射 1 轮，题面外人工提示 0 次。原命令退出 0，实际来源与五列同时通过，A 必做 0、重复 1。接手者只跑练习，另由验收侧核对其余窗口、显示与反例 |
| 交回 | 逐字节检查九件材料，仅下列两份有变化。接收方、练习、检查器与工具字节未动。用验收侧自己的原件、工具及精确差异重建，未执行交回的工具或任意候选代码 |

### 交回的全部编辑

下表中的位置相对于题包原件。[验收脚本](../../../scripts/test-agent-review-maintenance.py)保留可重建的差异。严格限定编辑适用于这道指定改名题，不能作为一般等价性判据。

| 文件 | 原件 | 交回 |
|---|---|---|
| `tally.rax` 第 10、21、28 行 | `normal: public Count`、`g.normal`、`normal: sum(ordinary)` | 只把三处 `normal` 换为 `ordinary_seen` |
| `binding.rs` 第 4 行 | `TALLY_ID` 取下表的原保证 | 改取下表的新保证 |
| 同文件第 10 行 | `("normal", FromField::Same("normal"))` | `("normal", FromField::Rename("ordinary_seen"))` |

两版分别从源码生成规范 IR 和完整 P2，逐项核对种类、ID 及保证定位。以下各列是完整 SHA-256 十六进制值。下游与[原登记](../../../contracts/agent-review-handoff/v0.1/profile.json)一致，另逐字节比较了两次生成的下游 IR、P2。两版上游仍各 14 项，下游仍为 16 项。

| 身份 | 上游原件 | 上游改名后 | 下游两版 |
|---|---|---|---|
| 源码 | `d7d4c8d1dad13e0ae4bc10be65c5c8103797edad0a612e3d237285b7382093bd` | `c931e6ad0d6efee8c9703cccdf4211f17d61e6d0d4675d3bb8d9735c535d530c` | `6b86662e975c1e2c652cc6744944e3a77f0d63fb237313a52ac5eac6c40b95bc` |
| IR 文档 | `03b8f51ce1ec81b2a9b039642c4b9d5b98ab697d4ab501ca4daa0b2c7f88f49f` | `b14b0d29f3ddf9af8321c80ad65698bec742eeb833f962b8ba928b81b2f66870` | `eadbfb14073b796cd9ee1a88fb1c33a423e94551c81215278aa8cd07ccc6f72e` |
| IR 字节 | `f965468c818500b43c0ded973997aebfa41fc0e8bd5faf03c6f8cebbb85df176` | `15cb493e2aae4dcdb1b48e250c3d4c5257b3379bfd68146a5a9024ed118dedbe` | `2c064b8498e330ddacef84cd57c79c594b19318e89d409a9f0acea5415342bfe` |
| 完整 P2 | `35f55a70f315a36dea20d9dd0a3b4e0acee4d2969fa058515e9bcac1e294063f` | `967903592bac22d57baff110572e938661cc27fe8482444fa91ee8836b217fbb` | `0f98913f7e547dcb80fcbe1af55518091e8507ccc37dddd799f8b2f5bb1281bd` |
| 保证 | `ae38adc2c2c9c73535f6f75e970bdd6dfcfbd3313d2ebbaf65cb71df083d7283` | `2a0c3114039afc35f5cd354990ba14025bc305608b018afa7c28c007f58dfd22` | `94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c` |

旧目标在新源码上定位退出 2。新保证只核对本次候选，不能给旧保证补记结论。原要求来自[复盘单](../../../crates/axiom-ir/examples/rax/review/README.md)。总数 N 包含所有可比事件，普通数 O 只计普通用途。新列仍取逐行 0/1 标志的和，未改上游输入、键、标签、范围、容量或效果。原保证要求每条输入的组都有对应计数，应用另验完整键集及守恒。

<a id="cases"></a>

## 从原事件到复盘单

手算按清单原序保留事件号，独立核对实收用途和顺序。汇总写作 (N, O)。补入 `first=1` 和 `minimum=2`，候选恰取 O ≥ 2 的组，写作 (必做 N − O, 普通重复 O − 1)。默认只展开重复至少两次的组。

| 验收窗 | 汇总 | 完整候选 | 默认展开 |
|---|---|---|---|
| W71 全普通 | H (3,3)、L (2,2) | H (0,2)、L (0,1) | H |
| W72 普通 20、必做 8 | C (2,0)、D (4,2)、F (5,3)、P (2,1)、R (11,11)、V (4,3) | D (2,1)、F (2,2)、R (0,10)、V (1,2) | F、R、V |
| W73 确认空 | 空 | 空 | 无 |

W72 的 D 组含 E01、E15 两次必做和 E08、E23 两次普通。默认隐藏仍需保留在完整候选和原序回查。C 只有必做，P 只有一次普通，汇总都不能漏。W01、W02、仅 K 的 W03 另作公开回归。

每窗按两份原件核对投影。两版各自用普通构建的 `pair` 取实收三列，核对后检查实际映射和五列行，再与下游实收候选核对。预期只能否决。[独立世界构造](../../../scripts/p4b_replay_semantics.py)按两段输入复算世界摘要。将新旧实收两表分别交给原展示函数，对照现行应用的默认、`--all`、`--tables`，另核对只读来源的 `--source-only`。六窗的四种文本均相同。两版复用展示逻辑，另从各窗清单原序和用途独立核对默认与展开页的可见组、重复数、全窗必做清单及逐条回查顺序。

| 对照 | 最早可见差异 |
|---|---|
| 新源码配旧目标 | 进程内 `First Binding`。现行应用另在六窗分别拒绝改名程序，均为 `tally.rax · 程序身份不符`、退出 2。私有 0.1 不接受新列 |
| 更新目标，遗漏映射 | W71、W72、W73 均在 `Bind Binding` 停止。零行也检查列。W71 互换总数和普通数的映射也在此停止 |
| 把普通数送往 minimum，让 normal 固定为 2 | 只取 W71 的 L 时五列与正确输入逐字相同。实际来源不符，`Approve Rejected`。W72 五列也不同，同样未放行 |
| 只改展示 | W72 展示副本可写出 D 的新列名和数值 2，旧三列表与要求不符，`Prepare Rejected` |
| 误把普通数也写成总数 | W71 同值通过，W72 在首段出现 `TargetViolated`。在错误实现上只改保证，让它也要求总数，W71 仍通过，W72 的新目标未违反，但手算汇总否决，`Prepare Rejected` |

上述进程内拒绝共十次，均无终段结果或交付文件。调用方按失败步骤与回调顺序核对。真实进程的引擎进入次数见[第三项探针](phase-four-03-application.md)，本题未对改名副本插桩。

<a id="budget"></a>

## 分段计量

生成器按 `review-maintenance`、零字节、`main.rs`、零字节、`binding.rs` 的顺序拼接字节后求 SHA-256。原版为 `4b325a4dc55729d60ffe685f265fedd312aea7f681348aa8fdd468190fd18403`，改名版为 `f3b9dc33329ecda8597cbccc241f892355f683caf41dbeb7b120ec54207504fa`。两段观察摘要均改变。不能因下游世界和目标相同复用旧观察。

W72 的累计用量如下。取表含导出，送入含绑定，上游取表和绑定均扣首段剩余额度。下游独立按原限额计量。脚本逐窗检查两版在五个计量点的 13 项差异，完整值用 `--verbose` 查看。

| W72 | 类型项 | 行 | 值单元 | 求值步 | 比较 | 数字工作量 | 文本字节 | 输出字节 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 上游规范，两版 | 18 | 34 | 80,994 | 14,778 | 1,925 | 2,036 | 3,958 | 1,775 |
| 原取表 | 52 | 46 | 81,169 | 14,845 | 1,948 | 2,131 | 4,205 | 2,152 |
| 新取表 | 52 | 46 | 81,211 | 14,845 | 1,948 | 2,131 | 4,289 | 2,236 |
| 原送入 | 84 | 52 | 81,176 | 14,911 | 1,988 | 2,133 | 4,418 | 2,563 |
| 新送入 | 84 | 52 | 81,218 | 14,911 | 1,998 | 2,133 | 4,502 | 2,647 |
| 下游规范，两版 | 22 | 14 | 10,563 | 2,004 | 79 | 566 | 76 | 1,758 |
| 下游取表，两版 | 48 | 22 | 10,723 | 2,049 | 94 | 630 | 329 | 2,100 |

新列名多 7 字节。每组取表多 7 个值单元，连同导出共多 14 个文本字节和 14 个输出字节。映射比较从 40 增到 50 次，与行数无关。W71 首段最终输出计量从 2,046 到 2,074 字节，W73 均为 1,788 字节，空表也增加 10 次比较。计量不含离线编译、测试副本写盘或应用的[跨进程收发](phase-four-03-application.md#budget)。

<a id="run"></a>

## 复跑

仓库根使用已安装工具链。题面与验收分开。默认重建上面交回的版本，`--returned` 另核对同次构建下的交回目录。临时题包含本机构建产物，不进版本控制。只在可信的本机合成副本执行练习。

```sh
export RUSTUP_TOOLCHAIN=1.97.1-aarch64-apple-darwin
cargo build -p radishaxiom-ir -p radishaxiom-digest --lib --locked --offline
cargo build -p radishaxiom-ir --example rax --example agent_review_handoff --locked --offline
rustfmt --edition 2024 --check scripts/agent-review-maintenance/main.rs
python3 -B scripts/test-agent-review-maintenance.py --verbose
```

重做练习时另运行下列命令。接手者只拿新建的 `task`，依其 README 先跑原版，再用 `--renamed` 核对两次修改。交回后在仓根执行最后一行。公开这份记录以后，同题复跑仅算回归。

```sh
work=$(mktemp -d)
python3 -B scripts/test-agent-review-maintenance.py --prepare "$work/task"
# 接手者在题包内完成练习并交回后
python3 -B scripts/test-agent-review-maintenance.py --returned "$work/task"
```

本轮还验证了再次准备同一目录会失败，单独改动接收方、绑定、练习入口或上游任一字节的四个副本均未通过交回检查。先复跑[第三项](phase-four-03-application.md#run)的六套 Python 测试共 72 项、程序对照、旧题、原命令和普通构建示例，以及 5 项辅助进程测试。按[工作区入口](../../status/current.md#验证入口)复跑格式、全目标全特性 Clippy 与全目标测试。优化级 1 且保留调试断言及溢出检查，1,082 项通过，3 项沿用原忽略标记，已含上述 5 项。

<a id="retrospective"></a>

## 四项验收与后续取舍

| 交付 | 已验证 | 仍受限 |
|---|---|---|
| [设计审查](phase-four-01-application-handoff.md) | 展示微变、跨窗误用和错保证均有可复现的区分输入。按 ADR 0040 固定两次放行和失败处理 | 仍信任本机程序、来源和管道，不鉴别来源真伪 |
| [普通构建](phase-four-02-ordinary-build.md) | 13 份成功观察对照、4 次拒绝、余量与边界测试。可在同次重放取表和绑定 | 限未发布的 Rust 组件和规定的公开表形状 |
| [应用迁移](phase-four-03-application.md) | 单窗一个 Rust 子进程，原版四次各四种视图、六种展示扰动、跨窗与错版、阻塞回收和百条首错均有合成记录 | 私有 0.1 固定两段。完整发出 Go 后不能承诺撤回。真实窗口未接入 |
| [独立维护](#process) | 一次限定阅读的改名，映射修正一轮。验收侧独立手算，区分同值、混合、空表和新保证掩盖的错误 | 仅一次指定修改。未测自主发现问题、多轮维护、跨模型稳定性、日常成本或收益 |

按[方向复审五问](../../architecture/language-design.md#course-check)回看本轮。

1. **困难。** 编译器可以拒绝已消失的同名来源。合法的整数改名仍可能把普通数送给政策列。单看结果时，L 的错绑无法察觉。
2. **跨对话保留什么。** 每个计数的业务来源、政策常量和展示门槛由原要求固定。维护者读题和源码，验收方分别检查实际来源与独立预期。换掉保证仍须解释原要求。
3. **简单对照。** 源码差异已能确认三处标识符变化。逐字比较五列仍会漏掉同值错绑，额外检查实际映射能排除这个错误。现有入口足以支持此次修改。
4. **下一次的成本。** 本轮两文件五行改动仍需重建两段、核对新目标和替换来源。检查器、原件和手算材料都有维护成本，未与其他方案做受控耗时或 token 对照。
5. **停止与排序。** 到此保留单列改名边界，不扩大应用协议。[百条对照](phase-four-02-ordinary-build.md#budget)中，同组 66 条普通后置可交付，交错在观察构造、前置在求值耗尽值单元。该问题直接阻断应用，建议先拟第五阶段分组重放资源治理计划，固定原限额与首错。随后再审分组查询和守恒义务、多轮演化与机器原生表达，见[建议路线](../../development-plan.md#language-next)。

以上只支持指定输入与构建上的合成结论。未改语义、公共格式、私有登记、计费规则或版本，未执行真实求解、独立证明或正式模型实验。[两个正式出口](../../development-plan.md#里程碑与完成标准)仍单独验收。

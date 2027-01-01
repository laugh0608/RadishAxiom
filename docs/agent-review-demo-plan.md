---
maintenance: living
status: done
---

# 最小开发计划 · 离线 Agent 查阅复盘单

[开发目标与验收计划](development-plan.md#language-roadmap) · [当前顺位](status/current.md#下一步) · [已有合成重放](records/language-design/40-demo.md#runs)

四步完成后的[阶段总结](records/2027-01-01-agent-review-retrospective.md)将后续工作分为[语言工程中的类型化结果交接](language-engineering-phase-one.md#handoff)和[应用的真实来源可行性审查](agent-review-real-source-feasibility.md)。两项分别验收。[普通构建的类型化交接](records/language-engineering/phase-four-02-ordinary-build.md)已在 Rust 进程内通过合成验收，按 [ADR 0040](adr/0040-typed-application-handoff.md)分两次放行。[应用迁移](records/language-engineering/phase-four-03-application.md)保留现有 Python 命令。

从[第一轮总结](records/language-design/01-39-review.md)和[第四十章的反例](records/language-design/40-demo.md#counterexample)得到下面的最小开发计划。交付物限定在仓内、macOS arm64、公开合成材料。**一条本地命令选一个窗口，生成一页可回查的复盘。换一份资料无需改程序。** 先交付完整候选，再由另一位维护者改一次默认展示。本计划不授予实现、真实采集或正式实验权限。

## 文件与边界

[样例目录](../crates/axiom-ir/examples/rax/review/README.md)已有两份合成窗口、两段应用源码和运行指南。四步已在仓内完成[合成交接验收](records/2027-01-01-agent-review-handoff.md)。默认只列普通重复至少两次的组，`--all` 恢复[原完整复盘单](records/2027-01-01-agent-review-page.md)。清单独立于待查记录与程序输出，约定只在仓内样例使用。

| 文件 | 责任 |
|---|---|
| [tally.rax](../crates/axiom-ir/examples/rax/review/tally.rax)、[select.rax](../crates/axiom-ir/examples/rax/review/select.rax) | 从[第 39 章](records/language-design/39-replay.md#programs)取出汇总和 V1 筛选两份完整源码，保留各自保证。运行时不读讨论文档、不替换源码 |
| `first/`、`second/` 下各有 `source.json` 与 `events.json` | 前者为手写任务依据，保留窗口、预期事件、顺序、版本、查询条件、用途与分组依据。后者为实际收到的合成记录，带窗口、结束、覆盖与逐项结果。只用受限短号 |
| `README.md` | 一页交接。给出原要求、运行与换资料办法、两例手算、回查方法、已知限制和失败解释 |

[仓内驱动](../scripts/agent-review.py)用 Python 标准库核对来源，再由[表转换模块](../scripts/agent_review_tables.py)启动[复盘单专用进程](../crates/axiom-ir/examples/agent_review_handoff/main.rs)，经[版本化管道](../contracts/agent-review-handoff/v0.1/README.md)核对同次实收结果。运行入口不读[手写预期](../scripts/test-agent-review.py)、[历史对照](../scripts/test-agent-review-programs.py)或[交接故障回归](../scripts/test-agent-review-tables.py)。无新增依赖、公共机器格式、核心 IO、常驻服务、索引或自动复用。保留原有语义、预算、四题及两个正式出口。

### 两份记录怎么准备

| 窗口 | 手写依据 | 完整视图（`--all`） |
|---|---|---|
| `first` | 按[第 39 章事件表](records/language-design/39-application.md#rehearsal)记录 12 次原请求。E09 后换版。只保留公开短号及可核对的条件，不取复用后剩下的 9 次执行 | A 重复 2、B 重复 1。保留 E05、E07、E12，标明 E10、E11 是换版后的搜索 |
| `second` | 新建独立的 8 次读取。固定同一文件与版本，J 读前 64 字节，K 读紧邻的后 64 字节。E01–E04 属于 J，E05–E08 属于 K，E02、E05、E08 必做。均成功、无截断 | J 重复 2、必做 1，K 重复 1、必做 2。没有换版提示 |

窗口内每条记录只出现一次，跨窗口允许重用短号。两例都恰好重复 3 次、必做 3 次。将两个目录改名仍应得到相应结果。把一份清单和另一份记录拼起来必须拒绝。

<a id="steps"></a>

## 按以下顺序开发，逐步验收

每步附相应回归，通过后再使用上一步输出。阶段区分沿用[具体输入的重放边界](../crates/axiom-ir/guides/rax.md#查看表义务和规范原件)。仅对同一组原件重算，禁止跨窗口沿用旧结果。

1. **先核对来源。** [两份合成任务](records/language-design/40-demo.md#handoff)已通过[本机来源核对](records/2027-01-01-agent-review-source.md)。限定文件、大小、字段和短号，拒绝重复键。只接收单一主体和权限范围内的固定搜索与片段读取。核对窗口、结束、身份集合、逐项用途与版本。按操作、范围、参数、返回约定和快照验证分组。每项只能归入可比或一个明确缺口。交换 E04 与 E05 用途、把 E01 换成 E99、把新版 E10 归入旧组均应在汇总前阻断。
2. **跑通两份源码。** 已用 [`check`、`ir`、`obligations` 和 `run --rows -`](../crates/axiom-ir/guides/rax.md) 与同工具链重建的第 39 章程序[对照规范 IR、完整义务与具体结果](records/2027-01-01-agent-review-tables.md)。输入只投影可比行，按键升序传递。[原驱动](../scripts/agent_review_text_baseline.py)在旧版回归中严格读回展示行。现行应用用类型化结果，按[转接要求](records/language-design/40-demo.md#boundary)核对完整键集、计数、守恒及 `first=1`、`minimum=2` 后转交。第二段对普通次数至少为 2 的组输出普通次数减一与总数减普通次数。按原件直接计数交叉核对，差异即停。测试漏组、重复行、错列、修改参数及违反保证，不能以参考答案代替输出。
3. **交付第一张完整页。** [展示模块](../scripts/agent_review_page.py)结合全体原记录与程序结果生成[完整视图](records/language-design/40-demo.md#question)。已按第一、第二、第一窗口[核对整页与 R1–R8](records/2027-01-01-agent-review-page.md)，逐项检查 A/B、J/K、A/B、全部已知复核和换版搜索。区分无资料、确认空、完整无候选、部分覆盖与阻断。错误输出不得泄露原文。所有成功条件齐备后才写标准输出。
4. **交接并验收一次维护。** 已由没有前文的维护者在干净副本中依据项目文件、指南和[展示变更要求](records/language-design/40-demo.md#handoff)完成修改。默认分别只列 A、J，只有 K 时提示隐藏，`--all` 可找回 K。按 R9 核对两段源码、策略、汇总、完整候选、分母和必做清单不变。见[接手过程、失败与验收](records/2027-01-01-agent-review-handoff.md#process)。

<a id="accept"></a>

## 验收入口与停止条件

从仓根执行以下命令，默认核对来源、重放两段表程序并生成复盘单。在窗口目录前加 `--all` 查看完整候选，`--source-only` 只验来源，`--tables` 查看来源和两张表。三者互斥。完整与确认空退出 0。违反保证退出 1，其他阻断退出 2，部分覆盖退出 3。非零时仅向错误流报告。

```sh
python3 --version
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --example agent_review_handoff --locked --offline
demo=crates/axiom-ir/examples/rax/review
python3 -B scripts/agent-review.py "$demo/first"
python3 -B scripts/agent-review.py "$demo/second"
python3 -B scripts/agent-review.py --all "$demo/second"
python3 -B scripts/test-agent-review.py
python3 -B scripts/test-agent-review-programs.py "${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B scripts/test-agent-review-tables.py
python3 -B scripts/test-agent-review-migration.py
python3 -B scripts/test-agent-review-handoff.py
```

本机用 Python 3.14.5 复跑。默认页隐藏的是候选行，分组汇总、逐事件回查和保留复核仍覆盖原范围。仅 K 的窗口与无候选、确认空窗口分别验收。

- 运行和读回均需有界。缺来源、窗口不完整、内容矛盾、超时、资源或交接失败时非零退出，标准输出为空，错误流标明阶段和原因。保留[100 条同组的两类超限](records/language-design/39-application.md#counts)，不截断、不改限、不静默分批。
- 若完整窗口内个别事件缺版本、用途不明或失败，只报告可比子集、分母和逐项缺口，显著标出部分覆盖。已知的必做项即使失败也要列出，注明未完成。来源冲突或整批截断不能降为部分覆盖。
- 两窗口、负例和独立接手均已完成，[实际输出与未覆盖项](records/2027-01-01-agent-review-handoff.md#observations)已留档，本次最小开发到此结束。若现有入口无法可靠传递必需区别，保留最小失败输入，仅复审受阻环节。
- 合成 Demo 不能验收真实可用性。另获授权后先核对[实际资料能否取得](records/language-design/39-application.md#accept)，再决定试用、缩小范围或换题。设备收益、正式 Agent 实验和独立证明各自另验。

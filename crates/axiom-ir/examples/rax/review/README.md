# 离线 Agent 查阅复盘单

**找出值得合并的普通查阅，逐次保留必做复核。** 在仓库根运行，一次只读一个公开合成窗口。不执行原查阅，不自动跳过调用。以下命令在 macOS arm64 上使用 Python 3.14.5 标准库和仓内 `agent_review_handoff` 辅助进程。先用 `python3 --version` 确认解释器，系统自带的 Python 3.9 无法加载脚本。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example agent_review_handoff --locked --offline
demo=crates/axiom-ir/examples/rax/review
python3 -B scripts/agent-review.py "$demo/first"
python3 -B scripts/agent-review.py "$demo/second"
python3 -B scripts/agent-review.py --all "$demo/second"
```

默认只展开**普通重复至少 2 次**的候选组，即同组至少 3 次可比的普通查阅。W01 只展开 A，W02 只展开 J。用 `--all` 查看原完整页，包括 [W01 的 B](../../../../../docs/records/2027-01-01-agent-review-page.md#first) 和 [W02 的 K](../../../../../docs/records/2027-01-01-agent-review-page.md#second)。筛选只影响候选行与核对建议。分母、各项次数、必做清单、分组汇总和原序回查均不变。

只含 K 的完整窗口会提示 1 组候选已隐藏，仍有 1 次普通重复，E05 和 E08 仍须复核。仅在确实没有候选时才报告“可比范围内无候选”。

排查来源时在目录前加 `--source-only`，无需构建。加 `--tables` 可以查看来源和两段表程序的完整结果。三个选项每次至多使用一个。

### 从候选回到原请求

| 资料 | 来源核对的预期 | 手算对照 |
|---|---|---|
| [W01 清单](first/source.json) · [记录](first/events.json) | 12 条可比。必做 E05、E07、E12。E09 旧版无匹配，E11 新版命中 | A 三次普通，重复 2。B 两次普通加一次必做，重复 1 |
| [W02 清单](second/source.json) · [记录](second/events.json) | 8 条可比。必做 E02、E05、E08。同一文件前后两个 64 字节片段分别是 J、K | J 三次普通加一次必做，重复 2。K 两次普通加两次必做，重复 1 |

1. **先看覆盖。** 收到的是原始逻辑请求。普通次数、重复次数和可比必做次数只计可比事件。两窗手算均得 3 次重复、3 次必做，普通次数分别为 9 和 5。无法从这些数字推算实际磁盘访问次数。
2. **分开看普通与必做。** W01 的 B 包含普通 E02、E04 和必做 E05。[tally.rax](tally.rax) 给出总数 3、普通 2，汇总写作 `B 3/2`。[select.rax](select.rax) 在普通至少两次时列出该组，扣去首次得到重复 1，总数减普通数得到必做 1。C 和 G 不入选，E07 和 E12 仍在全窗保留清单中。
3. **查原序。** 在页尾按窗口和事件号找回原序号、组、实收版本、用途、操作和结果或缺口。用 `eid` 对照 `source.json` 的 `requests` 和 `events.json` 的 `events`，按组号查 `groups`。例如 W01 的 E05 是第 5 条，B 组在 V01 读 F07 的前 64 字节。区间含起点、不含终点。跨窗口不能混用短号。
4. **查换版。** `搜索 Q01 于 D01/M01` 指词号、目录和可见成员集合。对除版本外所有条件相同的可比搜索，按原序取每次换版前后各自的首条，标明实收命中状态。E01 到 E10 都命中也不能判断内容相同。E09 到 E11 从无匹配变为命中，不能沿用旧答案。

全窗保留清单来自所有事件。任一侧确认必做就要保留。失败或单次截断标为未完成，缺版本或用途依据不足标为待核实。两侧已知用途相互冲突时整批阻断。

### 怎样读结果

| 退出码 | 含义 | 终端 |
|---|---|---|
| 0 | 完整或确认空，所选步骤通过 | 默认向标准输出交付复盘单。完整无候选仍列分母与逐项回查 |
| 1 | 给定输入违反保证 | 只向标准错误指出失败的程序与已核对范围 |
| 2 | 来源冲突或缺失、翻译失败、输入或前提拒绝、超限、交接不符或写出失败 | 标准错误给出阶段与原因。写出中断时弃用已收到的内容 |
| 3 | 窗口齐全，有不可比事件 | 只向标准错误报告部分覆盖和逐项缺口，默认仅对可比子集运行两段程序。已知必做但失败或截断的项标为未完成 |

每个表窗口启动一个 Rust 子进程。Python 先核对实际汇总，再核对绑定的五列、字段来源和两个参数，分别放行。每段最多等 10 秒，行对象和每段各方向的累计通信各限 64 KiB，错误流须为空。只在完整候选、退出状态和两路结束都通过后显示结果。来源可接受 100 条，但同组百条可能在[逐条检查保证或构造规范观察时超限](../../../../../docs/records/language-engineering/02-minimal-core.md#budget)。不得删行后当成完整结果。

遇到缺制品先运行页首构建命令。遇到身份不符，核对[辅助进程源码和登记](../../../../../docs/records/language-engineering/phase-four-03-application.md#identity)是否同版，再按[迁移复跑入口](../../../../../docs/records/language-engineering/phase-four-03-application.md#run)检查。禁止用本次失败的目标覆盖登记。改 `rax` 的列序或诊断不会改变交接。拒绝后不重试取表，不退回读终端。

### 换一份合成资料

复制一个样例目录到临时位置，用同一命令传入新目录。先独立写好 `source.json`，再准备 `events.json`。两份文件都只用公开合成短号，禁止填入真实路径、查询词、命令或用户资料。这里只说明仓内样例。

- 两份文件的 `task / window / actor / scope` 固定任务、窗口、主体和授权范围，`count` 声明本窗口原请求总数，最多 100。用示例中的字母前缀和两位 ASCII 数字标识各对象。
- 清单用 `requests` 数组顺序确定原序号，用 `groups` 给出每组全部条件。事件号为 `E01` 至 `E100`，组号为一个大写字母及可选的一至两位数字。相同条件只能属于一组。普通和必做可以同组。
- 导出须明确开始、正常结束且整批未截断。按 `eid` 找回每个事件，`seq` 从 1 开始。逐项核对组号、用途与实收 `query`。搜索限固定匹配、无忽略、按行返回，区分目录、可见成员集合、查询词和版本。片段按原始字节读取，起点非负，长度为正，结束偏移不超过 1 MiB。
- 搜索结果为 `hit / miss`，读取为 `read`。单次 `failed / truncated` 只计缺口。清单给出完整版本，实收版本未知显式写 `null`。用途为 `ordinary / required`，任一侧未知写 `null`。缺字段或已知事实矛盾会阻断。多个原因只占一条缺口。
- 每份材料限 64 KiB 的 UTF-8 JSON 普通文件，容器至多四层。拒绝文件符号链接、重复键和未声明字段。输出仅供人阅读。

### 离线回归

在仓库根完成上面的构建后，按[最小计划](../../../../../docs/agent-review-demo-plan.md#accept)核对两种视图、负例和新旧筛选规则。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --locked --offline
python3 -B scripts/test-agent-review.py -v
python3 -B scripts/test-agent-review-migration.py -v
python3 -B scripts/test-agent-review-handoff.py -v
python3 -B scripts/test-agent-review-tables.py -v
python3 -B scripts/test-agent-review-programs.py "${CARGO_TARGET_DIR:-target}/debug/examples/rax"
```

历史对照见[来源核对](../../../../../docs/records/2027-01-01-agent-review-source.md)、[表程序验收](../../../../../docs/records/2027-01-01-agent-review-tables.md)和[原完整页回归](../../../../../docs/records/2027-01-01-agent-review-page.md#复现与对照)。清单是本次合成任务的对照依据。工具无法从短号证明真实来源，不能判定两份材料一起被改错，也不验证搜索结果原文。具体输入的重放没有求解义务。

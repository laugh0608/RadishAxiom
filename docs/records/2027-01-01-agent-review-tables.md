---
maintenance: frozen
status: done
---

# 查阅复盘单第二步 · 两段表程序与交接核对

2027-01-01 · [最小开发计划](../agent-review-demo-plan.md#steps) · [第一步来源核对](2027-01-01-agent-review-source.md) · [运行与换资料](../../crates/axiom-ir/examples/rax/review/README.md)

起点 `d952639`，macOS arm64，Rust 1.97.1，Python 3.14.5。沿用第一步的四份合成文件。两个窗口各自完成汇总、筛选与逐组对照。以下观察限于本机给定输入。

## 从原请求到候选

[驱动](../../scripts/agent-review.py)先核对原件。[两段交接](../../scripts/agent_review_tables.py)只把可比事件的 `eid / bucket / ordinary` 传给 [tally.rax](../../crates/axiom-ir/examples/rax/review/tally.rax)，普通记 1，必做记 0。行按文本主键升序，所以 E100 排在 E10 与 E11 之间。原次序仍按清单和实收序号核对。

第一段返回所有组的总数和普通数。驱动从清单和实收事件另算普通与必做次数，检查完整键集、两个总数守恒和每组明细。再给**实际返回的每一行**加上 `first=1`、`minimum=2`，核对将发送的完整行输入。整数按现有入口写成十进制字符串。

[select.rax](../../crates/axiom-ir/examples/rax/review/select.rax) 用 V1 条件选出普通至少两次的组，重复数为普通数减一，必做数为总数减普通数。驱动逐组核对候选与两个数，发现差异即停。没有用直接计数代替表结果，也没有在窗口间传递文件。

| 窗口 | 第一段实际输出（总数 / 普通） | 第二段实际输出（重复 / 必做） | 全窗已知必做 |
|---|---|---|---|
| W01，12 条可比 | A 3/3、B 3/2、C 2/1、D 1/1、E 1/1、F 1/1、G 1/0 | A 2/0、B 1/1 | E05、E07、E12 |
| W02，8 条可比 | J 4/3、K 4/2 | J 2/1、K 1/2 | E02、E05、E08 |

两窗均退出 0，错误流为空。W01 的 C 和 G 未入选，E07 和 E12 仍要从原事件找回。两窗各有 3 次普通重复和 3 次必做，单比总数发现不了串窗。

## 复跑与对照

在仓根离线执行。仅核对第一步时用 `python3 -B scripts/agent-review.py --source-only "$demo/first"`。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --locked --offline
demo=crates/axiom-ir/examples/rax/review
rax="${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B scripts/agent-review.py "$demo/first"
python3 -B scripts/agent-review.py "$demo/second"
python3 -B scripts/test-agent-review-programs.py "$rax"
python3 -B scripts/test-agent-review.py -v
python3 -B scripts/test-agent-review-tables.py -v
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --example rax --locked --offline
python3 -B scripts/test-rax-example.py "$rax"
```

[历史对照](../../scripts/test-agent-review-programs.py)只从[第 39 章](language-design/39-replay.md#programs)读取两个字符串常量，在测试中重建 V1，不执行文档代码。用同一个 `rax` 分别运行 `check`、`ir`、`obligations` 和 `run --rows -`。两份应用的规范 IR 和完整 P2 均与对应重建件逐字节相同，全部目标逐项回查到本次源码。两窗、空表与手写预期一致。

| 程序 | 规范 IR 字节 | 完整 P2 字节 | 生成义务数 | 应用保证位置 |
|---|---:|---:|---:|---|
| tally | 3455 | 5274 | 14 | 16:5 |
| select | 5836 | 5987 | 16 | 19:5 |

[进程回归](../../scripts/test-agent-review.py)通过 19 项，含原 15 项来源核对。按 W01、W02、W01 往返，另在同一改名目录换资料并倒排实收行，逐字核对输出。[交接回归](../../scripts/test-agent-review-tables.py)通过 6 项，含真实错误程序和单独注入的读回故障。现有 `rax` 示例 13 项单测与原进程回归通过。

## 失败怎样停止

- W01 的 E01 缺版本、E05 失败、E12 清单用途未知时，9 条可比、3 条缺口。只在错误流报告部分覆盖，退出 3。A、B 各重复 1 次，E05 未完成，E12 待核实。
- 真实重放中，互换新旧保证与实现、把必做写成零、按总数减一，四种错误均退出 1。普通数大于总数触发前提拒绝，退出 2。驱动另验第二段错误实现和翻译失败，均不交付第一段结果。
- 交接注入漏组、额外组、重复或乱序、错列、非规范数值、换行或编码异常、错目标、计数互换与策略改写，均被拒绝。初验只凭退出 1 和诊断前缀会误报违反保证，已补齐首行、保证位置、目标格式与原因检查。截断前缀现按诊断异常退出 2。
- 每段输入、标准输出、错误流各限 64 KiB，共用该段 10 秒期限。回归用缩小的限额和零等待检查停止路径。按实际预算，同组百条全普通触发 `Evaluation / ValueCells`，每第三条必做触发 `Output / ValueCells`。两次均在第一段退出 2，标准输出为空，未提限或拆批。

驱动依赖[仓内展示行与诊断](language-design/40-demo.md#boundary)，格式变化需复核。没有求解义务、生成 Evidence、运行独立 Checker 或测量真实设备收益。完整复盘页与独立接手分别留给第三、四步。

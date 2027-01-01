---
maintenance: frozen
status: done
---

# 第四阶段第三项 · 复盘单应用迁移

2027-01-01 · 起点 `1f80897` · macOS arm64 · Rust 1.97.1 · Python 3.14.5 · [验收矩阵](../../language-engineering-phase-four.md#cases) · [ADR 0040](../../adr/0040-typed-application-handoff.md) · [运行与回查指南](../../../crates/axiom-ir/examples/rax/review/README.md)

**复盘单已切换到单窗单 Rust 子进程。** 本记录供维护者核对交付差异、首个拒绝点和回退范围。全部试验使用公开合成资料。Python 命令、两个表程序、页面和退出约定保留。表路径改为构建 `agent_review_handoff`。只核来源无需 Rust。没有接入真实来源、求解器或公共机器入口。第四项独立维护尚未开始。

## 一次调用怎样完成

1. [Python 入口](../../../scripts/agent-review.py)各读一次来源清单与实收记录，保留原字节、核对过的顺序、已知必做和缺口。[表驱动](../../../scripts/agent_review_tables.py)从原件直接统计每组总数 N 和普通数 O，另从可比事件生成投影。两者按 `eid` 逐字核对后才启动进程。
2. [Rust 入口](../../../crates/axiom-ir/examples/agent_review_handoff/main.rs)无参数，以固定的程序目录为工作目录。只在收到 Open 后读取 `tally.rax`。从同次重放取出三列实收汇总，Python 核键集、行序、逐组次数和守恒。通过才发 Prepare。两份程序由父子分别各读一次，逐段核对摘要。
3. Rust 此时才读 `select.rax`，用实收行与固定策略绑定。Python 对照[实际映射与形状](../../../crates/axiom-ir/examples/agent_review_handoff/binding.rs)、绑定五列和第二段世界，核准后只发 Go 并关闭输入。Rust 同时核对确认和 EOF，消费同一接收实例与世界。Python 不提供待执行的第二段行。
4. 终帧须重现 Bound 的身份。Python 要求候选恰含 O ≥ 2 的组，重复 O−1、必做 N−O。只有完整候选、正常双路 EOF、空 stderr、退出 0 均通过才交给[原展示模块](../../../scripts/agent_review_page.py)。部分覆盖退出 3，仅写 stderr。中断或失败丢弃暂存结果，输出中途断开时接收者须丢弃已收到的前缀。

<a id="identity"></a>

## 登记与独立复查

[协议 0.1](../../../contracts/agent-review-handoff/v0.1/README.md)及 [profile.json](../../../contracts/agent-review-handoff/v0.1/profile.json)的字段、登记与预算不变。[宿主](../../../scripts/agent_review_protocol.py)固定登记文件的原字节摘要和本次生成器摘要。每次新取 128 位调用标识，把两份文件原字节摘要、四项短号与投影摘要绑定到本次调用。每帧复算上一完整帧含头的摘要。

- `radishaxiom-ir 0.0.0` 未发布。IR 库及依赖沿用 `1f80897`。锁文件 SHA-256 为 `da13b685586917299e301ba0e01fad393514c5d909d685822eb6b774ff215275`。
- 新生成器按仓根相对路径依序计入 `crates/axiom-ir/examples/agent_review_handoff/` 下的 `binding.rs`、`main.rs`、`protocol.rs`、`wire.rs`，排除纯测试 `tests.rs`。独立重算为 `sha256:24f4d8b7e45fbd85ecec287f308e53d75cc4aad3a6c416e5844d922b9a60ba23`。联调时旧登记遇到重建后的新制品，在首段身份核对处阻断。复核源码清单、重建并对齐登记后重跑。不能从对端抄录身份或自动接受新程序。
- Python 依登记的输入表及行类型 ID，从行值和形状独立构造预期世界并核对摘要。[Rust 测试](../../../crates/axiom-ir/examples/agent_review_handoff/tests.rs)在交接以外重建 W02，核对同生成器预览与交接的规范观察字节及全部用量，并对照旧生成器的结果字节与用量。[第二项](phase-four-02-ordinary-build.md#budget)原件不换签。本次生成器变化使观察摘要变化。
- 仍信任本机构建、程序、时钟和管道。来源两侧同时一致地出错，或被替换的辅助程序伪造全部响应，均超出本次检查能力。Python 核对观察摘要格式、用量关系与交接可见的行数和字节增量，不能凭摘要独立证明 Rust 如何执行。

## 页面和两表对照

[迁移回归](../../../scripts/test-agent-review-migration.py)在独立进程中比较旧读回与现行入口的退出码、stdout、stderr。下表按运行顺序记录成功输出字节数。各窗口依次跑默认、`--all`、`--tables`、`--source-only`，16 份原版 stdout 逐份加四字节大端长度后拼接，迁移前后 SHA-256 均为 `2d51be3e713b3f4a0860cb1e45a2a0652b7bc0f36da181e463a0a6e563facc0f`。

| 窗口 | 汇总 N/O | 全部候选（重复/必做） | 默认 | 四份输出字节数 |
|---|---|---|---|---|
| W01 | A 3/3、B 3/2、C 2/1、D 至 F 各 1/1、G 1/0 | A 2/0、B 1/1 | A | 1667、1662、894、573 |
| W02 | J 4/3、K 4/2 | J 2/1、K 1/2 | J | 1251、1251、651、440 |
| 再次 W01 | 同首次 | 同首次 | A | 1667、1662、894、573 |
| W03 | K 4/2 | K 1/2 | 提示隐藏一组 | 780、859、431、270 |

W03 取 W02 的 K，保留 E05–E08 并重排窗内序号。E05、E08 仍可回查。另对照缺资料、冲突、全必做无候选、部分缺口、全不可比与确认空。原 [R1–R8](../2027-01-01-agent-review-page.md) 与 [R9](../2027-01-01-agent-review-handoff.md#observations) 的[独立页面回归](../../../scripts/test-agent-review.py)保留。任何一侧声明必做都进全窗清单，缺口只排除相应事件。部分覆盖不能掩盖交接失败。

<a id="cases"></a>

## 放行和真实进入次数

[探针](../../../scripts/test-agent-review-probe.py)在临时副本的 `run_bound` 入口只记进程号和完整目标，父进程另记发送步骤。表中次数来自探针，正式制品没有日志。正常窗口三种表视图逐次比较两份输入、实收两表、绑定、记录与用量，去掉每次必变的调用标识、上下文和前帧摘要。只核来源不启动子进程。

| 输入或改动 | 首个停止位置或最高放行 | tally / select | 外层结果 |
|---|---|---:|---|
| 三种表视图，各跑 W01 → W02 → W01 → W03 | Go，完整终帧 | 每次 1 / 1 | 0，同一进程两目标 |
| 用途冲突、投影不符 | Open 前 | 0 / 0 | 2 |
| 汇总次数错，或 W99 收到投影相同的 W02 汇总 | 不发 Prepare | 1 / 0 | 2 |
| 错前帧、同值错映射、跨窗 Bound | 准备或绑定受阻，不发 Go | 1 / 0 | 2 |
| Go 缺失、截断、错用途、追加尾字节 | Rust 未收到有效确认和 EOF | 1 / 0 | 2 |
| 删去终帧中默认隐藏的 K | 已发 Go，完整候选复核拒绝 | 1 / 1 | 2 |
| 改 tally 实现，第二段文件也缺失 | 只诊断第一段，保留首错 | 1 / 0 | 本次违反为 1 |
| 改 select 的普通计数来源 | 只准诊断改版目标 `e2c3d04ffb3d…` | 1 / 1 | 同值 A 未违反仍为 2，B 违反为 1 |
| 改 select 的前提使其拒绝 | 本次观察 PreRejected | 1 / 1 | 2，未执行该段转换 |

[原文本驱动](../../../scripts/agent_review_text_baseline.py)只由测试加载。探针副本在 `rax` 已完成重放后分别改两段的空格、列序和成功措辞。验证六次实际输出确有变化，旧读回逐次拒绝。新入口六次的两表、判断和页面不变。另在[真实收发测试](../../../scripts/test-agent-review-handoff.py)中注入字段改名、错误目标、错组但守恒、漏组、多组、乱序、重复键、策略替换、帧关联和用量漂移。A 的 3/3 即使数值相同，仍能由字段来源发现互换。只改注释重建后可以交付。

<a id="budget"></a>

## 分段计量与故障收尾

下表为实际进程收发字节，四字节帧头已计入。各方向每段上限均为 65,536 字节。第二段累计 Prepare 与 Go，Bound 与 Result。两份源码各自验 65,536 通过、多一拒绝。合成编码向量中的虚构身份和用量不作为本表实测。

| 窗口 | Open / Summary | Prepare / Bound | Go / Result | 第二段合计入 / 出 | 两段观察摘要前 12 位 |
|---|---:|---:|---:|---:|---|
| W01，两次 | 1044 / 2498 | 332 / 2495 | 264 / 2376 | 596 / 4871 | `cbbf037803f4` / `cf7fcc9b1568` |
| W02 | 876 / 2297 | 332 / 2164 | 264 / 2371 | 596 / 4535 | `7e0bb22a48ae` / `36c9c9669faa` |
| W03 | 708 / 2251 | 332 / 2095 | 264 / 2314 | 596 / 4409 | `995a20d99dd3` / `8469da3f3db3` |
| J 组百条，后 66 条普通 | 4741 / 2284 | 332 / 2113 | 264 / 2316 | 596 / 4429 | `5eaa0a03282d` / `9f9a7c8ebb69` |

- W02 两段世界摘要仍为 `07f9790e52d3…`、`cc61db96ae4f…`。首段规范观察、取表导出后、含绑定最终的 OutputBytes 为 1,771 → 1,904 → 2,049。第二段为 1,755 → 1,931。最终 ValueCells 分别为 13,799 和 5,696。两段规范及最终用量各 13 项与进程内路径一致。绑定由首段余量支付，宿主等待绑定则归第二段。
- 补测时只检查累计量不下降，W02 将首段最终用量改成中间值 1,904 仍会发 Go，去掉终段导出用量也可能交付。宿主现按已核过的字段名、值与行对象复算取表和导出的输出字节，另验两次遍历行数。绑定必须增加五列行对象的全部 145 字节和两行，空表仍计编码。三处漏报各有行数与字节回归，分别在 Prepare 前、Go 前和交付前阻断。
- 百条按文本键序赋用途，E100 在 E10 与 E11 之间。后置 66 条普通得到重复 65、必做 34，首段最终用去 989,738 个值单元。交错 66 条在 Output、前置 66 条与全普通在 Evaluation 耗尽 ValueCells。三次都止于 1 / 0，错误帧分别为 1,561、1,565、1,565 字节。只有绑定，没有可报告的完整观察。未拆窗、改限或跳过保证。
- [宿主管道](../../../scripts/agent_review_transport.py)两段各用独立的 10 秒单调时钟截止，从读取对应程序之前开始。首段含启动和汇总核对，第二段含准备、等待、终帧核对、双路 EOF 和退出。[短命子进程试验](../../../scripts/test-agent-review-transport.py)在启动后、汇总后、绑定后、双路 EOF 后各阻塞一次。各次等满 10 秒而总耗时低于 20 秒，拒绝后均回收。清理另给直接子进程最多 1 秒等待，无法确认回收即阻断。操作系统调度及进程创建系统调用不具硬实时保证。
- 两端分别测累计恰满、超额、分片和提前结束。另测断管、意外 stderr 首字节、异常退出和错误终帧。只有真实违反、完整身份和观察、正常收尾及退出 1 一致才报告 1。Go 最后一个字节两侧分别取消，均不交付。发完整帧后不能从取消推断第二段零次。正常窗口重跑不沿用上次结果。

<a id="run"></a>

## 复跑与回退

仓根执行。探针仅在临时目录复制构建输入和使用原锁文件，退出清理。旧文本回归与新应用分别执行。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --example agent_review_handoff --example offline_review --example typed_handoff --locked --offline
rax="${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B contracts/agent-review-handoff/v0.1/vectors.py
python3 -B scripts/test-agent-review-programs.py "$rax"
python3 -B scripts/test-agent-review-tables.py
python3 -B scripts/test-agent-review.py
python3 -B scripts/test-agent-review-migration.py
python3 -B scripts/test-agent-review-handoff.py
python3 -B scripts/test-agent-review-transport.py
python3 -B scripts/test-agent-review-probe.py
python3 -B scripts/test-rax-repair.py "$rax"
python3 -B scripts/test-rax-example.py "$rax"
"${CARGO_TARGET_DIR:-target}/debug/examples/typed_handoff"
```

本轮六套 Python 单测按上列顺序分别通过 9、29、5、15、8、6 项。另通过程序对照、源码修复旧题回归、原命令与进程内示例。IR 与完整 P2 仍逐字一致。按[工作区验证入口](../../status/current.md#验证入口)复跑格式、全目标全特性 Clippy 和全目标测试，测试配置优化级 1，保留调试断言与溢出检查。1,082 项通过，3 项沿用原忽略标记。包含 5 项新辅助进程测试。以上均为具体运行与合成对照。

若发现错放、原件漂移、资源漏计或无法回收，停止当前交付并保留最小失败输入、步骤和账目。先复查程序、清单、登记、构建版本及当前配对。需回退时按确认方案成套恢复 `1f80897` 的宿主、构建命令、文档和旧回归，重建对应制品并核对原版窗口与负例。禁止在失败调用中改走终端解析，禁止复用暂存的部分结果。

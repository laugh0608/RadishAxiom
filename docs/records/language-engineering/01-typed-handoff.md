---
maintenance: frozen
status: done
---

# 语言工程第一项 · 两段表程序的类型化结果交接

2027-01-01 · 起点 `c8f42fa` · macOS arm64 · Rust 1.97.1 · Python 3.14.5 · [计划与验收表](../../language-engineering-phase-one.md#cases) · [原读回反例](../2027-01-01-agent-review-retrospective.md#readback)

**Rust 库测试内的私有组件已通过合成验收。** W01、W02、W01、W03 依次运行，每窗两次目标重放，分别得到完整候选 A/B、J/K、A/B、K。没有解析终端输出或中文诊断。[原应用](../../../crates/axiom-ir/examples/rax/review/README.md)仍启动两个进程，应用迁移未完成。

## 两条路径怎样对照

先在改动重放器前固定 W02 的两份保证目标、两张表、规范观察摘要和用量。另由[宿主回归](../../../scripts/test-agent-review-tables.py)逐字核对 W02 两段实际输入输出。只改列间空格、列次序或成功措辞，在两段分别注入，共六次均触发旧路径拒绝。原先的严格读回与超时保护保留。

[两份输入投影](../../../crates/axiom-ir/tests/fixtures/agent-review/)来自公开合成样例。生成时按窗口调用 [read_window](../../../scripts/agent-review.py) 和 [project](../../../scripts/agent_review_tables.py)，末尾加一个 LF。进程测试用实际送入第一段的字节核对这两份文件。Rust 再用手写的原序及用途逐条对照投影，按原事件直接计数。来源可信度仍依赖[合成清单和实收记录](../2027-01-01-agent-review-source.md)，Rust 组件不负责读取窗口目录或重建来源。

1. [请求与绑定](../../../crates/axiom-ir/src/surface/handoff.rs)借用本次编译结果、源码、指定保证、输入世界、生成器、端口和限额。重放器核对规范 IR 与 P2 身份。结果只能用原请求实例读取及绑定，即便另一窗口的值相同也不能替换。行输入按绑定的接收实例展开。实例身份只在本进程内有意义。
2. [重放](../../../crates/axiom-ir/src/replay.rs)先固定原规范观察。只在指定保证得到 `TargetNotViolated` 时，从同一引擎[取表](../../../crates/axiom-ir/src/replay/handoff.rs)。与[终端路径](../../../crates/axiom-ir/src/replay/preview.rs)共用全体字段公开、唯一有效就绪输出检查。复制公开文本和有界整数，检查类型、主键次序、容量及范围。引擎下标不会传给下一段。
3. [复盘调用方](../../../crates/axiom-ir/src/surface/tests/review.rs)先核对逐组总数、普通数和守恒。绑定按字段名核对同型列和两项明示常量，空表也要通过。以实收输出组装行输入，只在[接收方已有入口](../../../crates/axiom-ir/src/surface/rows.rs)使用规范十进制字符串。按独立计数复查实际发送字节和完整候选。发生差异即停，不能用预期行补缺。

| 窗口 | 汇总（总数 / 普通） | 完整候选（重复 / 必做） | 全窗已知必做 |
|---|---|---|---|
| W01，两次 | A 3/3、B 3/2、C 2/1、D 1/1、E 1/1、F 1/1、G 1/0 | A 2/0、B 1/1 | E05、E07、E12 |
| W02 | J 4/3、K 4/2 | J 2/1、K 1/2 | E02、E05、E08 |
| W03，从 W02 取 E05–E08 | K 4/2 | K 1/2 | E05、E08 |

每组仍补入 `first=1`、`minimum=2`。K 在默认页隐藏，不能在交接时删除。全窗必做与原序保留在调用方。类型化表没有能力恢复投影前被替换的身份。

<a id="budget"></a>

## W02 前后差异

[基线用例](../../../crates/axiom-ir/src/surface/tests/review.rs)用原示例 `main.rs` 的字节摘要作为同一生成器声明，沿用该示例的限额。两段交接与各自原预览的规范观察字节和全部观察用量一致。以下列出部分计数，含交接一列累计到第一段绑定结束或第二段取表结束。未计入测试调用方独立核算、编译和宿主进程开销。

| 程序 | 规范观察摘要（前 12 位） | 资源 | 原规范观察 | 含交接 |
|---|---|---|---:|---:|
| tally | `9734c8028ac8` | ValueCells / EvaluationSteps | 13,735 / 2,515 | 13,793 / 2,549 |
| tally | 同上 | Rows / TypeItems / OutputBytes | 10 / 18 / 1,771 | 14 / 55 / 1,956 |
| select | `c2c71dbf8867` | ValueCells / EvaluationSteps | 5,617 / 1,372 | 5,690 / 1,380 |
| select | 同上 | Rows / TypeItems / OutputBytes | 6 / 22 / 1,755 | 8 / 48 / 1,817 |

额外取表和绑定从同一段剩余额度扣除，耗尽时保留 `Diagnosis` 资源错误与调用方阶段。限额数字也出现在规范观察中。首次测量直接拿默认用量减一，改变了限额的十进制位数，观察随之缩短。改为先按相同位数测量，恰好足够时成功，最后少一个输出字节时绑定失败，第二段没有启动。这里没有重设生产限额。

## 负例与停止位置

[故障用例](../../../crates/axiom-ir/src/surface/tests/review/cases.rs)与引擎、旧驱动的回归各自核对不同边界。

| 测试入口 | 注入点和实际结果 |
|---|---|
| `original_w02_observations`、`windows_and_required_events` | 目标和原观察固定。往返无残留，原始事件与每窗两次重放分别核对 |
| `scope_identity_includes_this_call_even_when_values_match` | 换原件、程序、目标、端口、世界、生成器或请求实例均无法冒用旧结果。同形异实现不能展开已绑定的行 |
| `protects_policy_and_projection_before_second_call`、`check_shapes_and_mapping_before_visiting_rows` | 对调用途在第一段前拒绝。策略或映射错误在第二段前拒绝。即使 A 为 3/3 或表空，换列也拒绝。缺列、增列、改键、改范围、容量不等、非公开声明及越界常量同样受检 |
| `rejects_missing_extra_reordered_and_same_total_groups` | 对独立逐组核对函数直接注入少组、多组、重复、倒序或守恒但错组的数据，全部拒绝 |
| `only_one_ready_valid_output`、`empty_output_requires_a_successful_guarantee` | 输出缺失、多端口、未就绪、无效或含未使用的非公开声明均拒绝。乱序为非规范世界，重复键和越界为输入拒绝。前提拒绝和保证违反分别保留，均无表。成功空表、全必做及单次普通独立核对 |
| `copy_and_binding_use_only_remaining_budget`、`original_hundred_row_limits` | 取表或绑定超限不交付半表，随后正常输入成功。百条同组混合用途仍在输出阶段、全普通仍在求值阶段耗尽 ValueCells |
| `terminal_omits_keys_but_typed_delivery_keeps_them`、`text_round_trip_uses_field_names_and_the_actual_values` | 两个不同键显示同一句问候，类型化结果仍能区分。倒转映射次序，含引号、反斜杠、换行和中文的文本仍逐字传递。应用短号限制不变 |
| 宿主 `test_limits_and_missing_binary` | 将原驱动的期限置零，第一段超时，没有第二次调用。Rust 内部路径不启动子进程 |

<a id="run"></a>

## 复跑与未覆盖项

从仓根运行以下 12 项定向测试，并按[计划基线](../../language-engineering-phase-one.md#baseline)核对旧入口。Rust 测试读取编译时嵌入的合成材料，不需要启动 Python 服务。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- surface::tests::review replay::handoff:: --nocapture
```

两段源程序未改，规范 IR 和完整 P2 与第 39 章对照逐字节一致。5,150 种计数组合、9 项宿主交接与 29 项应用进程回归、`rax` 示例对照通过。按[本机验证入口](../../status/current.md#验证入口)运行 Rust 格式检查、Clippy 与保留调试断言和溢出检查的工作区测试，1,009 项通过，3 项按原标记忽略。其中 `radishaxiom-ir` 库测试 590 项通过，已含本批 12 项。具体输入重放未调用 solver 或独立 Checker，不改变 Evidence 等级。

交接入口和复盘调用方限 `cfg(test)`。普通构建未开放新 API 或命令，Python 的两个子进程不能直接共享这些 Rust 值。实际接入仍需解决末端结果如何交回、独立来源核对与进程预算如何保留。组件失败时不会回退到终端解析。未试用真实来源或测量日常收益。下一批用账户用量汇总对照最小核心，并分阶段核对两类百条超限。

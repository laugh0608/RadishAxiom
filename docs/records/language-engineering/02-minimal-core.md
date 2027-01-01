---
maintenance: frozen
status: done
---

# 语言工程第二项 · 三份表程序的最小核心与百条资源边界

2027-01-01 · 起点 `a42fbfe` · macOS arm64 · Rust 1.97.1 · Python 3.14.5 · [第一阶段计划](../../language-engineering-phase-one.md) · [第一项交接](01-typed-handoff.md)

**三份程序共 44 项义务都能定位到源码。同组 100 条中有 66 条普通请求，按事件键分配这 66 个标记的方式不同，能分别得到成功、输出超限和求值超限。** 百条符合表容量。能否完成还取决于每段重放的工作预算。两个失败都发生在第一段取表之前。[计量明细](#budget)和[复跑入口](#run)保留原限额。

<a id="core"></a>

## 三份源码共用哪些能力

范围限仓内表程序原型和 Rust 库测试中的[类型化交接](../../../crates/axiom-ir/src/surface/handoff.rs)。按[首域语义](../../semantics/keyed-finite-table-semantics-v0.2.md)理解下表。箭头表示 [IR v0.2](../../ir/axiom-ir-v0.2.md) 的拓扑依赖。摘要只列前 12 位便于查找，测试使用完整身份。

| 源码与行号 | 输入 → 转换 → 输出，括号内为主键 | IR 文档 / 完整 P2 摘要前缀 | 义务数 |
|---|---|---|---:|
| [tally.rax](../../../crates/axiom-ir/examples/rax/review/tally.rax) 第 2–30 行 | `events(eid)` → `group` → `summary(bucket)` | `03b8f51ce1ec` / `35f55a70f315` | 14 |
| [select.rax](../../../crates/axiom-ir/examples/rax/review/select.rax) 第 2–39 行 | `summary(bucket)` → `filter` → `map` → `review(bucket)` | `eadbfb14073b` / `0f98913f7e54` | 16 |
| [usage.rax](../../../crates/axiom-ir/examples/rax/usage.rax) 第 2–40 行 | `usage_events(event_id)` → `group` → `account_usage(account_id)` | `1ef9446471f8` / `d8da55ae20b2` | 14 |

[核心回归](../../../crates/axiom-ir/src/surface/tests/review/core.rs)核对声明、拓扑、前提与保证数量，逐项用义务 ID 和 IR 身份取回源码片段。两段复盘程序由[进程回归](../../../scripts/test-agent-review-programs.py)对照第 39 章原件。账户程序的正确版及两个错误版分别与 [AX-B03 迁移基线](../../../crates/axiom-ir/tests/fixtures/v0.2/migrated/)和[完整 P2](../../../contracts/ir-derived-obligations/v0.2/sets/)逐字节对照。

| 实际用到的声明或表达式 | IR 与 [P2 义务](../../evidence/ir-derived-obligations-v0.2.md) | 手算和能区分错误的输入 |
|---|---|---|
| 三份程序均用 `public Text`、有界 `Int`，单列文本键，容量 100，`effects []` | 每份各 1 项 `ir-structure` 和 `effect-empty`，每个输出字段各 1 项 `field-origin`。输入的键、容量与值域另在重放时检查 | `ordinary` 只取 0、1。给 2、重复事件键或 101 个不同事件键均为 `InputRejected`。逆序键为 `NonCanonicalWorld` |
| `group`、`filter`、`map` | 每个转换节点各 1 项 `totality`、`key-cardinality`、`row-coverage`。两个分组节点各有 1 项 `group-conservation`，定位到分组键 | W02 的 J、K 都有 4 条，普通数分别 3、2。只核对总数会漏掉组间调换。[交接负例](../../../crates/axiom-ir/src/surface/tests/review/cases.rs)拒绝漏组、增组及同总数换值 |
| 两份分组程序没有显式前提。实现按键 `count()` 和 `sum`，保证逐事件 `lookup`，缺组即失败，命中后检查 `count_where` 和 `sum_where` | 每份各 4 项 `numeric-range`，实现与保证各 2 项。各 1 项 `contract-guarantee` 定位到 `forall` | [账户输入](../../../crates/axiom-ir/examples/rax/usage.json)的 A1 两笔共 4 + 6 = 10，A2 一笔共 3。[把用量改成 1](../../../crates/axiom-ir/examples/rax/usage-wrong-unit-sum.rax)和[把账户改成 ALL](../../../crates/axiom-ir/examples/rax/usage-wrong-single-group.rax)均为 `TargetViolated` |
| `select_review` 的 `requires` 约束 `first`、`normal` 各自不超过 `calls`。达到 `minimum` 和 `first` 的组才保留，其他组须 `must_miss` | 前提进入 IR 的 `assume`。两处减法在实现和保证各有 2 项 `numeric-range`，另有 1 项 `contract-guarantee` | 总数 1、普通 2 得 `PreRejected`。按应用绑定 1 和 2 后，K 应得重复 1、必做 2。改为总数减首次会得到重复 3，违反原保证 |

[两窗手算](01-typed-handoff.md)与账户程序都从同一 `Request::run` 取值。应用独立核对完整键集、两列计数与固定政策。每份保证只遍历自己的输入，不能据此排除多出的输出键或断定来源可靠。

- 账户用量的上界为 1,000，总和上界为 100,000，计数范围与复盘单一样为 0 到 100。单账户输入 0、1,000、1,000 得 3 笔共 2,000。将字段改为 `client / samples / total_samples` 并把上界改为 2 和 200，输入 0、2、2 得 3 笔共 4。两版分别拒绝 1,001 和 3，取表时核对实际键名、字段类型及上下界。
- [含枚举的表](../../../crates/axiom-ir/examples/rax/tiers.rax)在给定输入及空表上均可预览并得到 `TargetNotViolated`。交接只支持公开文本与有界整数，两次均在取表时返回 `BindingMismatch`。列变化、非公开声明和同名不同范围的映射另由交接负例拒绝。

<a id="budget"></a>

## 同组百条为什么有三种结果

用[原限额](../../../crates/axiom-ir/examples/rax/main.rs)做一次给定保证的 P4-B 重放。[计量器](../../../crates/axiom-ir/src/replay/tests/metering.rs)只在库测试内按线程记录一次请求的数字。每段有 1,000,000 个 `ValueCells`，累计扣除中间值、复制和十进制工作区等成本。表容量、行数预算、求值步数、数字工作量和输出字节另算。下面没有测墙钟时间、内存峰值或磁盘占用。

[分布回归](../../../crates/axiom-ir/src/surface/tests/review/costs.rs)直接生成公开合成行，事件键为 `E000` 起的四字节文本，按键升序。固定键序，只变每个键上的标记或组号。下表各阶段为增量，准备含绑定、世界解析、引擎和读入。第一段没有显式前提。星号表示出错前已扣的部分，末列为累计成功扣除量，拒绝的申请不入账。

| tally 输入 | 准备 | 分组 | 保证检查 | 规范观察 | 取表 + 绑定 | 累计 |
|---|---:|---:|---:|---:|---:|---:|
| 50 条同组全普通 | 32,638 | 780 | 234,916 | 2,347 | 27 + 7 | 270,715 |
| 99 条同组全普通 | 64,243 | 1,564 | 916,261 | 2,347 | 27 + 7 | 984,449 |
| 100 条全普通，A/B 交替各 50 | 64,889 | 1,557 | 809,916 | 2,347 | 55 + 7 | 878,771 |
| 100 条全普通，A00 到 A99 各 1 | 65,489 | 2,705 | 700,616 | 2,347 | 2,801 + 7 | 773,965 |
| 100 条同组全必做 | 64,889 | 1,220 | 898,816 | 2,347 | 27 + 7 | 967,306 |
| 同组，后 66 条普通 | 64,889 | 1,445 | 921,316 | 2,347 | 28 + 7 | 990,032 |
| 同组，交错 66 条普通 | 64,889 | 1,561 | 932,916 | 578* | — | 999,944 |
| 同组，前 66 条普通 | 64,889 | 1,581 | 933,526* | — | — | 999,996 |
| 100 条同组全普通 | 64,889 | 1,582 | 933,518* | — | — | 999,989 |

**求值阶段。** [引擎](../../../crates/axiom-ir/src/replay/engine.rs)先求分组结果，再逐条检查保证。对这些能完整通过保证的输入，N 行会触发 N 次计数和 N 次求和，[两类聚合](../../../crates/axiom-ir/src/replay/group.rs)各检查 N² 行谓词。每类命中次数为各组大小的平方和。百条同组、两组均分、各自一组分别应命中 10,000、5,000、100 次。分组多时仍扫描全表，求和读值与加法会减少。百组还多用了两个字节的组名，读入和取表更贵。

**同一组内的差额。** 对本例的 0/1 值，设 `d` 为十进制位数，零占一位。[每次加法](../../../crates/axiom-ir/src/replay/arithmetic.rs)扣 `3 × (d(加前) + 2) + d(加后)`。加零也要付费。只看完整一遍百条的加法，令这笔总数为 S。后 66 条、交错、前 66 条、全普通的 S 分别为 1,225、1,341、1,361、1,362。交错取从 0 开始的 `i % 3 != 0`。

- 同组百条每遍计数耗 3,410。每遍求和耗 `34 × 100 + 7 + 11 × 100 + S`，包括逐行谓词与上下文、固定开销、命中后读值和加法。分组本身耗 `220 + S`。测试只把完整返回的聚合计入遍数。
- 后 66 条与交错两组都完成了 100 遍计数和 100 遍求和。交错多耗 `(1,341 − 1,225) × (1 + 100) = 11,716`，恰好解释保证结束时累计 999,366 与 987,650 的差额。
- 前 66 条和全普通均在第 100 遍求和中断，谓词分别已命中 77 和 75 行，最后一次命中未必已加完。[预算检查](../../../crates/axiom-ir/src/replay/budget.rs)分别拒绝再扣 5 和 12，返回 `Evaluation / ValueCells`。
- 交错组完成保证后只剩 634。[构造规范观察](../../../crates/axiom-ir/src/replay.rs)又扣了 578，剩 56，下一笔 71 被拒绝，返回 `Output / ValueCells`。此时还没取表、绑定或写终端。三个失败都没有启动第二段。

**成功时的交接。** 后 66 条的汇总为 A 组 100/66，绑定另扣 7 个值单元和 82 个输出字节。第二段依次耗准备 1,444、前提 72、筛选与投影 210、保证 236、规范观察 2,336、取表 38，共 4,336，得到重复 65、必做 34。百组输入在第二段共耗 114,126，完整候选为空。账户样例单独重放依次耗 2,361、0、70、1,005、2,347、84，共 5,867。成功样例另跑原预览核对规范观察字节和全部观察用量，预览结果不参与传值。

**本批保留原限额和失败行为。** 两个合成窗口可用，尚无实际负载要求覆盖所有百条输入。若要扩大覆盖，优先研究逐事件重复的保证扫描。任何减少扫描的提议都应先核对错误顺序、目标定位、计量和观察兼容性，单独审查。不得靠更换事件身份、拆窗、略过保证或改预算取得成功。

<a id="run"></a>

## 从仓根复跑

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- \
  surface::tests::review::core surface::tests::review::costs --show-output
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --locked --offline
rax="${CARGO_TARGET_DIR:-target}/debug/examples/rax"
for name in review/tally review/select usage; do
  "$rax" check "crates/axiom-ir/examples/rax/$name.rax"
done
python3 -B scripts/test-agent-review-programs.py "$rax"
```

8 项定向测试通过。成功行的 `target` 为本次保证用量，失败行的 `target_end` 为保证完成时的累计用量，未完成则为 `None`。`spent` 和 `denied` 分列已扣量和被拒的申请。普通构建没有这些探针。示例进程在相同的三组 100/66 输入上分别核对完整输出或退出码 2、阶段、资源与空标准输出。

[应用基线](../../language-engineering-phase-one.md#baseline)的 5,150 种计数、9 项交接、29 项进程回归和原型示例通过。按[本机验证入口](../../status/current.md#验证入口)运行 Rust 格式检查、Clippy 与保留调试断言和溢出检查的工作区测试，1,017 项通过，3 项按原标记忽略。其中 `radishaxiom-ir` 库测试 598 项通过，含本批 8 项。

这里验的是公开合成输入上的具体执行。未迁移 Python，未接入真实来源，未求解或增加独立证明。下一项用单独的合成副本验收一次源码维护。

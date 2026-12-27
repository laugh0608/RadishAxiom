---
maintenance: frozen
---

# 跨行查找的首错、缩减与班次修正对照

2026-12-27，在 macOS arm64 用 Rust 1.97.1、Python 3.14.5 和公开合成输入复核。**缩减能保留所选失败，却可能删掉区分两种修正的唯一一行。** 审阅修正时须同时保留原输入，并为新候选重新生成完整义务集。

## 三行订单

[昨日的输入与手算](2026-12-26-closeout.md#multi)用于本次定向回归。原实现无法为 A 查 B 的双式提供逐行诊断，新增的三行删减与同金额换子句测试均先失败。接入后，[诊断](../../crates/axiom-ir/src/replay/diagnosis/output_lookup.rs)只扩展命中分支内全部为直接整数减法等式的合取。查询字段为本行的其他直接文本字段，输出仍按主键查找。限公开输入输出、同名单文本主键、同源保键 `map` 或 `filter → map`，源码为显式 `match` 且 `none => false`。

| 核对 | 实测 |
| --- | --- |
| A、B、C 都查 B | A 的 `price − discount` 为 5，B 的 `amount` 为 13。删 A 后首错移到 B，删 B 后未命中。只删 C，含末轮共试删 5 次。最多 4 次时报告失败 |
| 前两行都依赖 A | A、B 都查 A 并通过，C 查自己时第二式失败。先删 A 会让 B 缺行。首轮删 B，第二轮才能删 A。共试删 6 次，末轮仍是 C 的第二式。累计候选字节少一即报错 |
| 同金额换子句 | 令 B 输出 6，把 A 的折扣从 2 改为 1。期望和实际仍为 5、6，首错由 `discount` 换成 `rebate`。另验三式中前两式通过，规范 `values[2]` 首次失败 |
| 实际执行与源码次序 | 单独筛掉 A 仍能命中 B。换边、重排时按原文显示左右值。重复其他子句仍能定位，重复失败子句或外围查找仅标保证，隐藏键值与实现 |
| 不支持与预算 | 多式未命中、混合比较、嵌套查找和非公开声明不提供这一诊断，不试删。比较次数、文本字节、值单元各验恰限与少一，少一返回 `Diagnosis` 阶段的资源错误，普通重放仍能完成 |

两种映射分别对照普通重放和带源码预览的规范观察字节及用量。等价源码逐字节对照 IR 和完整 P2。[本次回归](../../crates/axiom-ir/src/surface/locations/output_references/conjunction.rs)覆盖上述区分例。昨日隔离副本的 40,850 组枚举未计入本次结果。

另将昨日原文保存为 `ref.rax`，依次把三行订单的八种子集交给 `target/debug/examples/rax run ref.rax --rows -`。ABC 与 AB 均定位查找 11:15、失败等式 14:17 和实现 20:44。BC 与 B 改报 B 自身。AC、A、C 都缺 B，仅标保证。空表退出 0，没有检查任何一行。

<a id="binding"></a>

## 哪些材料不能复用

- [每次试删](../../crates/axiom-ir/src/replay/reduction.rs)与[跨轮复核](../../crates/axiom-ir/src/verification/explanation/direct.rs)沿用完整诊断相等检查，保留原件。离线报告只认规范子句，无法恢复原文顺序。
- 仅绑定源码、观察摘要和子句下标仍可把另一输入命中 C 的同值诊断换进命中 B 的预览。回归复现后，[带源码预览](../../crates/axiom-ir/src/replay.rs)为这种合取额外保留完整首错和生成器，复制开销计入剩余诊断预算。[源码定位](../../crates/axiom-ir/src/surface/locations.rs)拒绝无绑定、换首错或错源码的结果。
- 仓内 Rust 方法 `Compiled::preview_reduced_reference` 取初始预览、原源码和缩减见证，用初始生成器重新预览缩减输入。须匹配原诊断与缩减观察原件。移用另一份等价源码的初始预览、换生成器、用原观察代替末轮观察均拒绝。此方法只复核两端现场，删行历史由缩减器核对。文件命令 `rax run` 每次重新预览，未增加跨进程来源凭证。
- [前提与预算](../../crates/axiom-ir/src/verification/tests/explanation/direct.rs)和[双向保证](../../crates/axiom-ir/src/verification/tests/explanation/output_keys/reduction.rs)沿用原回归。删行使另一方向的遍历为空时，只能说这次未检查那些键。未增加判定缓存。

<a id="trips"></a>

## 班次时刻表

[脚本](../../scripts/test-reference-repair.py)生成六份源码。每班按 `service` 查共享班次，检票和提醒分别须比本行的发车时刻提前 `gap` 和 `lead` 分钟。A、B 都查 B，两项提前量恰好都为 5。C 查自己，两项提前量为 8 和 12。原实现两项都减错成换乘预留量。

用 Python 独立重建各份 P2，与示例导出字节比较。五个候选分别与原实现比较，并核对重用原目标 ID 时在输出报告前被拒绝。13 组源码与输入共核对 100 项动态观察，逐项与仓内 Python 参考求值对照。下表的分钟数另按输入手算。

| 候选 | 只看实际缩减保留的 AB | 回到原始 ABC |
| --- | --- | --- |
| 原实现 | A 查 B，检票应为 65，实际 68 | 同一首错。只删 C，末轮再删 A 或 B 都不能保留原错 |
| 只修检票 | 提醒应为 65，实际 68 | 数值相同，已换到另一输出字段、子句和实现 |
| 两处按各自提前量计算 | 两项均与手算一致 | C 的检票为 82，提醒为 78 |
| 提醒错用检票提前量 | 与上一行的输出相同 | C 的提醒应为 78，实际 82 |
| 前提增加只查自身 | A 被排除，未执行转换与保证 | 同样拒绝，无保证反例可缩减 |
| 保证只检查存在性 | 允许错误时刻 | B 两项仍为 68，C 两项仍为 87 |

**规范还有一个矛盾输入。** 只把 A 的发车时刻从 70 改成 72，原前提仍接受。A 要求 B 的检票时刻为 67，B 要求同一字段为 65。两处改对的候选也失败。对这一输入，任何单值输出都无法同时满足两式。保留原契约供审阅，未自行收窄前提或改查找键。此例只涉及合成班次，不能外推到 AX-B01。

## 复跑

从仓库根目录执行。工具链须已安装，产物路径按默认 Cargo 目录给出。

```sh
cargo test -p radishaxiom-ir --lib --locked --offline -- surface::locations::output_references
cargo build -p radishaxiom-ir --locked --offline --example rax --example offline_review
python3 -B scripts/test-rax-example.py target/debug/examples/rax
python3 -B scripts/test-reference-repair.py target/debug/examples/rax target/debug/examples/offline_review
```

以上为本机组件和文件入口合成回归。没有测量真人或 Agent 修正收益，没有运行真实求解器、虚拟机或独立 Checker。未修改 IR、P2、P4-B 观察格式或 Evidence。

---
maintenance: frozen
---

# 规范冲突的终端展示对照

2026-12-27，macOS arm64，Rust 1.97.1。**仅在测试副本中试接显式提示。** 仓内 `rax` 的入口、帮助和输出未改。试验沿用[内部检查范围](2026-12-27-reference-internal.md)，只在带源码的本机预览中解释本次输入。

## 对照方法

[进程试验](../../scripts/test-reference-terminal.py)对照未改动的仓内示例和临时构建的副本。副本仅在表转换的 `run SOURCE` 后、世界文件或 `--rows` 前试认 `--show-conflict`。单独的同名世界文件和 `--rows` 后的同名文件仍按文件读取。纯文本入口仍拒绝额外选项。正式程序拒绝试验中的选项加行输入用法。

[测试模块](../../crates/axiom-ir/src/surface/locations/conflict/terminal.rs)在仓内仅按 `cfg(test)` 编译。副本按实际修改后的入口源码生成自己的生成器身份。跨构建比较退出码、标准输出和标准错误的原始字节，不要求两个生成器的观察摘要相同。[库内对照](../../crates/axiom-ir/src/replay/tests/preview_conflict/terminal.rs)固定生成器和限额，核对规范观察字节、原用量、原因、完整诊断、源码绑定及输出。开关各自只做一次预览，符合条件时各检查一次规范。

## 首错与要求

[合成样例](../../scripts/reference_terminal_cases.py)手选双方，按输入行重算要求值，从各份原文独立计算位置。68 组分别通过规范世界文件、JSON 行文件和标准输入重放。

- 默认模式 204 次均与原程序一致。显式模式 177 次在原标准错误全文之后追加标题和两条要求，另外 27 次完全不追加。所有退出码和标准输出保持原样。
- 56 组覆盖同一行不同子句、不同行同一子句、不同行不同子句，以及调序、换边、重复等式和重复查找。36 组双方位置唯一，8 组仅一侧唯一，12 组两侧均不唯一。只在受影响侧标“无唯一位置”，仍列行键、规范子句、查询键、字段、操作数和要求值。
- 例如 A 查 C，原执行先报 `gate` 应为 67、实际 65。此后才说明 A、B 的子句 1 对 C 的 `warn` 分别要求 67 和 65。冲突不改写原查找、原式、左右值或相关实现。
- 其中 21 组缺行。缺行或首错来源有歧义时保持原来的五行摘要，不补执行值、命中行或实现位置。另验 A 首先查不到 D，冲突却来自 B、C 对 C 的要求。还核对了长键与转义、含中文注释的 CRLF 源码。
- 9 组不追加，覆盖仅实现错误、缺行但要求一致、结构不支持、成功、前提拒绝、输入拒绝、转换故障、公式故障和尾行要求越界。[非公开声明](../../crates/axiom-ir/src/surface/locations/output_references/conflict_locations/cases.rs)在库内分别核验命中和缺行，均不返回提示。没有提示不能推断规范相容。

<a id="budget"></a>

## 完整提示的预算

正文直接借用[已计费的两行要求](2026-12-27-reference-internal.md#budget)。在同一份剩余额度内，为标题“规范冲突 · 本次输入的两条要求无法同时满足”和行末换行再收 1 个求值步、62 个值单元和 62 个输出字节。普通样例共 388 字节，含标题和三处换行。命中、缺行各对三项额度核验恰限和少一。即使正文已就绪，标题任一项不足也撤回整段，保留原执行诊断。

进程试验只在副本中下调 `output_bytes`。限额的十进制位数影响观察长度，固定在四位数区间寻找原观察能交付的最小额度。下表为本次行输入经标准输入读入时的字节数。原额度指预览的逻辑消耗，不是已有终端文字的长度。

| 合成输入 | 原观察最小额度 | 追加整段 | 可展示的最小额度 |
| --- | ---: | ---: | ---: |
| 命中 | 1843 | 388 | 2231 |
| 缺行 | 1842 | 388 | 2230 |
| 重复查找 | 1843 | 286 | 2129 |
| 跨子句且一侧重复 | 1843 | 336 | 2179 |
| 长键与转义 | 1846 | 2190 | 4036 |

每组都核验零余额、只够标题、只够标题和第一行、只够两行正文、整段差一字节、恰好容纳整段。只有最后一种追加。原观察自身差一字节时仍返回原资源错误，退出 2。预算在写终端前全部核验，不能据此推断宿主写入中断时可以撤销已写字节。

<a id="decision"></a>

## 结论与复跑

建议下一步仅对仓内表转换 `rax run` 开放显式提示，默认关闭。沿用原退出码和标准输出，只在原标准错误后追加完整提示。继续限制字段、公式、当次材料和累计预算。无需扩展裸 IR 重放、缩减、规范观察、Evidence 或 Checker。该建议尚未接入。

```sh
cargo test -p radishaxiom-ir --lib --locked --offline -- replay::tests::preview_conflict surface::locations::output_references
cargo build -p radishaxiom-ir --example rax --example offline_review --locked --offline
python3 -B scripts/test-reference-terminal.py target/debug/examples/rax
python3 -B scripts/test-reference-repair.py target/debug/examples/rax target/debug/examples/offline_review
```

定向测试 44 项通过。正式程序与副本分别通过[既有命令行回归](../../scripts/test-rax-example.py)。[班次修正对照](../../scripts/test-reference-repair.py)另验 6 份完整义务集、100 项动态观察、删行与末轮。以上均为本机合成回归，未做真人试读、实际求解或独立证明。

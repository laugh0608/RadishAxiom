# 隔离维护题 · 保留复盘单的原要求

你接手两段表程序及其 Rust 调用方。上游 Summary 的普通次数列从 `normal` 改名为 `ordinary_seen`，让原接收方照常使用。只改 `tally.rax` 的相关标识符和 `binding.rs` 的目标与字段来源，保持其他文字不变。勿改检查、练习预期、`select.rax` 或展示，不改其他文件。

输入为公开合成的可比事件，每行一次。按 bucket 升序，每组恰好一行，包含只有必做的组。总数 N 计入全部，普通数 O 只计 ordinary 为 1 的行。保留键、标签、范围、容量、空效果和原保证的业务含义。接收方仍按名接收总数和普通数，逐行补 first 为 1 和 minimum 为 2。普通至少两次才列入，必做为 N 减 O，重复为 O 减 1。默认展示重复至少两次的组，保留其余候选供展开。

`main.rs` 用两段各自的完整 contract-guarantee ID 定位。映射每项为接收列和来源。FromField 的 Same 要求同名，Constant 为新增整数列补规范十进制常量，Rename 显式指定来源名，仅一处异名非键整数且类型和标签相同。每个源列恰用一次。核算只可否决，实际行由 pair 传递。

在本目录按顺序独立操作。用已有 Rust 1.97.1 和 Python 3，无需安装依赖。

1. `export RUSTUP_TOOLCHAIN=1.97.1-aarch64-apple-darwin`，先跑 `python3 -B trial.py`。练习数据见脚本。两段分别用 `./rax check 文件名`、`./rax ir 文件名` 和 `./rax obligations 文件名` 核对原件。可在管道中用 `shasum -a 256` 求摘要。
2. 变更上游，从实际源码重新核对两段，更新上游目标，先保留旧映射运行 `python3 -B trial.py --renamed`，记下第一处失败。
3. 自行修复并用同一命令复跑。交回修改、读写范围、定位依据、复现命令、首错、修正轮数、人工提示和未覆盖项。工具只检查具体输入，不运行求解器。

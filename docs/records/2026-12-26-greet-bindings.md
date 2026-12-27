---
maintenance: frozen
---

# `greet` 的调用目标、独立保证与可读投影

2026-12-26，在 `2ce0ae9` 的实现上补充测试。macOS 27.3 arm64，Rust 1.97.1，Python 3.14.5。使用[公开问候示例](../../crates/axiom-ir/examples/rax/greet.rax)、手写期望和临时生成的合成变体。本次只走现有 `.rax` 入口。[结构化输入方案](../research/agent-program-representation.md#entry-plan)仍待审阅。

## 同一句问候可以来自两个不同函数

[进程回归](../../scripts/test-rax-functions.py)在 `greet` 之前插入同签名的 `fixed`。它忽略参数，固定返回 `"Hello World"`。每组中的两个候选都保留这两个函数，只改 `main` 中的一处调用。这样能排除新增函数本身造成的结构差异。

| 入口局部 `who` | 组内共同保证 | 调用 `greet(who)` | 调用 `fixed(who)` | 组内 `compare` |
| --- | --- | --- | --- | --- |
| `"World"` | `"Hello World"` | 退出 0，输出 `Hello World` | 退出 0，输出相同 | 实现变化，保证不变，两者都满足 |
| `"Ada"` | `"Hello Ada"` | 退出 0，输出 `Hello Ada` | 退出 1，标准输出为空 | 实现变化，保证不变，新实现违反原保证和新保证 |

两组分别写出入口的局部值和保证。`main` 无参，没有给同一个可执行程序传入两组外部参数。每份源码与其投影都要把调用指回各自实际使用的函数，保留另一个未调用的函数，复投影字节一致，原文与投影比较时实现和保证都不变。这里的“调用目标不同”可由两份 `check` 报告中的定义位置复查，`compare` 区分实现和保证变化，但不直接列出改调的函数。

<a id="matrix"></a>

## 现有源码路径的验收矩阵

| 输入与变动 | 核对结果 | 复跑入口 |
| --- | --- | --- |
| 原始 `greet` 与去掉注释的投影 | 两者分别匹配手写的两个函数、位置引用、调用实参和独立保证。11 项目标逐个核对原文片段和定义。源码摘要不同，两方向复用旧目标均拒绝，两处空效果分别紧跟各自签名 | [纯文本单测](../../crates/axiom-ir/src/surface/pure_text/tests.rs) |
| 将 `prefix + name` 颠倒 | 读位置从 1、0 变为 0、1。颠倒后的源码与其投影求值均得 `"WorldHello "`，末尾保留空格，违反 `"Hello World"`。定位到保证与入口返回语句，未自动归因到某个局部表达式 | 同上 |
| 直接把 `World` 组的投影从 `greet` 改调 `fixed` | 两份合法程序的调用编号分别为 1 和 0，返回值都满足同一保证。把改写投影交给原候选复核时，收到“可读源码与原候选不一致” | [投影单测](../../crates/axiom-ir/src/surface/pure_text/view.rs) |
| 仅改名，交换同值实参或调换同值拼接项 | 改名保留实现。后两项输出不变但实现变化。直接篡改投影中的同值引用也被回译核对拒绝 | [函数回归](../../scripts/test-rax-functions.py)与[投影单测](../../crates/axiom-ir/src/surface/pure_text/view.rs) |
| 改实现、只改保证、两者都改 | 分别检查原实现对原保证、新实现对原保证和新实现对新保证。只改要求不会被记成实现修复 | [源码对照](../../scripts/test-rax-compare.py) |
| 未绑定变量、前向调用、递归、实参数量错误、缺保证、非空效果或隐式 IO | `check`、`run`、`view` 均退出 2，标准输出为空，保留诊断。错误的未调用函数同样拒绝 | [函数回归](../../scripts/test-rax-functions.py) |
| 静态结构过大、未用局部在求值时超限、转义使投影超限 | 分开观察静态检查、运行与投影。合法源码仍可能在后两阶段停止，失败不写成功前缀 | 同上与纯文本单测 |

<a id="rerun"></a>

## 复跑

从主仓根目录执行。原始示例的 `check` 显示 11 项目标，调用位于第 14 行第 12 列，定义位于第 3 行第 1 列。`run` 输出 `Hello World`。`hello-main` 与 `greet` 保证相同、实现不同，均满足原保证。

```sh
set -eu
rust=+1.97.1-aarch64-apple-darwin
s=crates/axiom-ir/examples/rax
./scripts/rax check "$s/greet.rax"
./scripts/rax view "$s/greet.rax"
./scripts/rax run "$s/greet.rax"
./scripts/rax compare "$s/hello-main.rax" "$s/greet.rax"
cargo "$rust" test -p radishaxiom-ir --lib --locked --offline -- surface::pure_text::
cargo "$rust" build -p radishaxiom-ir --example rax --locked --offline
exe="${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B scripts/test-rax-functions.py "$exe"
python3 -B scripts/test-rax-compare.py "$exe"
python3 -B scripts/test-pure-text-design.py "$exe"
python3 -B scripts/test-rax-example.py "$exe"
```

纯文本专项从 10 项增至 13 项，全部通过。进程回归通过，保留原 20 组源码对照、13 组无参入口与表程序对照，以及三题 9 份规范 IR、完整 P2 和 111 项定位。按[本机门禁](../status/current.md#验证入口)执行格式检查、全特性 Clippy 和工作区全目标测试（优化等级 1，保留调试断言与溢出检查），837 项通过、0 项失败，沿用 2 项显式导出忽略。另跑 `cargo "$rust" test --doc --workspace --locked --offline`，3 项通过。专项包含在全目标计数内。

纯文本检查目标不计入表 P2。上述回归没有执行机器输入、模型实验、真实求解器或独立 Checker。源码投影与回译仍共享组件，合成测试不能证明一般翻译等价性。

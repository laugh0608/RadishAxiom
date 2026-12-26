---
maintenance: frozen
---

# 第四批 · 测试内机器入口的位置引用基线

2026-12-26，macOS 27.3 arm64，Rust 1.97.1，Python 3.14.5。基于主仓 `2ce0ae9` 和[同日问候回归](2026-12-26-greet-bindings.md)的本地变更。仅用公开合成纯文本程序。按[三项决定](../research/agent-program-representation.md#route)完成路线 A 的验证基线。局部符号、机器输入命令、持久文件与公共版本均未接入。

## 一份程序，三份原件

[手写机器输入](../../crates/axiom-ir/src/surface/pure_text/machine/tests.rs)和[带注释的源码](../../crates/axiom-ir/examples/rax/greet.rax)分别与[手算候选](../../crates/axiom-ir/src/surface/pure_text/tests.rs)核对。[读取器](../../crates/axiom-ir/src/surface/pure_text/machine/decode.rs)直接按声明绑定，不借助源码中转。[投影器](../../crates/axiom-ir/src/surface/pure_text/view.rs)另生成可读源码，回译后再核对完整候选。三份原件各自计算摘要和位置。机器输入中 `/functions/1/return/0/call` 对应的定义是 `/functions/0`，生成的调用是 `f0(v0)`。11 项检查目标逐项核对，不计入表 P2。

| 区分例 | 实际观察 |
| --- | --- |
| 在 `greet` 前加入同签名的固定返回函数 | 旧编号 0 合法但指向新函数。调用 0 和 1 在 `World` 组都返回 `Hello World`，比较能看见实现变化，改调或遗漏未调用定义的投影均被原候选拒绝。相同函数的两处调用分别保留使用路径 |
| 另用 `Ada` 组区分结果 | 固定返回版本违反 `Hello Ada`。原保证和返回分别定位至 `/functions/2/ensures` 和 `/functions/2/return`，可读投影仍保留该违反 |
| 仅改保证与改正实现 | 旧源码实际返回 `Hello Ada`，要求 `Hello World`。机器候选把保证改为 `Hello Ada`，新对新满足、新对旧仍违反。保留原要求并恢复入口局部值后，新对旧才满足 |
| 改空白、对象键序或等价转义 | 保持候选和投影，原件摘要改变。跨原件使用旧目标、将错误的字节交给求值、投影或对照均拒绝 |
| 零参辅助函数、未调用的错误定义、嵌套实参 | 零参辅助函数和无参入口可共存。仍检查未用函数。局部初始化中经调用读取尚未绑定的位置被拒，路径精确到实参中的 `slot` |
| 非法 JSON、混入状态或身份、未知项、缺保证 | 解码后重键、非法 Unicode、数字、空值与尾随材料按原始字节报错。结构拒绝按原件节点定位，缺失项落在所属对象 |

<a id="capacity"></a>

## 资源边界

[容量用例](../../crates/axiom-ir/src/surface/pure_text/machine/bounds.rs)固定每份原件，分别求出仓内 JSON 读取器成功所需的最小值数与最小容器深度。值数包括成员名。字节数含样例自身的空白，投影按生成的 UTF-8 计量。这里只比较特定编码，不能换算模型 token 或推断一般容量。

| 样例 | 原件字节 | JSON 值数 | 容器深度 | 投影字节 |
| --- | ---: | ---: | ---: | ---: |
| 仅入口返回空串 | 134 | 21 | 5 | 68 |
| `greet` | 322 | 55 | 8 | 185 |
| 16 形参 | 354 | 53 | 5 | 278 |
| 64 局部 | 1,029 | 277 | 6 | 1,146 |
| 20 层表达式 | 705 | 152 | 62 | 198 |
| 32 个函数 | 3,482 | 517 | 5 | 1,515 |
| 8,192 个源码标记 | 30,653 | 8,289 | 6 | 34,236 |

恰限与再加一个单位分阶段核对。

- **读取。** 65,536 字节可读，再加空白即超限。16,384 个值及 128 层容器的恰限样例只通过 JSON 读取，随后因结构不合要求被拒。再加一个值或容器时先在读取阶段停止。
- **结构与求值。** 函数、形参、局部与表达式层数分别到达上表上限。另验 65,536 步、64 层求值、单表达式 65,536 字节及累计追加 1 MiB。空串调用消耗步数，未读局部仍求值。超限没有保证判定。
- **投影。** 双向控制字符转义后恰好 65,536 字节可交付，超一字节在生成时停止。32 个函数与 1,943 个局部投影后恰达 8,192 个标记。少一个局部、增加一个形参和一个拼接项后多一个标记，读取和求值仍通过，回译拒绝。单项限额不能保证所有组合都能交付。

<a id="rerun"></a>

## 复跑

主仓根目录执行。单测编译[私有入口](../../crates/axiom-ir/src/surface/pure_text/machine.rs)，无需提供文件或启动服务。

```sh
set -eu
rust=+1.97.1-aarch64-apple-darwin
cargo "$rust" test -p radishaxiom-ir --lib --locked --offline -- surface::pure_text::
cargo "$rust" test -p radishaxiom-ir --lib --locked --offline -- measure_private_encoding_and_projection --nocapture
```

纯文本专项 28 项通过，含 15 项测试内机器入口用例。另按[本机门禁](../status/current.md#验证入口)复跑格式、全特性 Clippy 和工作区全目标测试，852 项通过、0 项失败、2 项原有显式导出或库存审阅忽略，专项已计入。另跑 `cargo "$rust" test --doc --workspace --locked --offline`，3 项通过。[四组源码进程回归](2026-12-26-greet-bindings.md#rerun)通过，保留 20 组对照、13 组无参入口与表程序对照，以及 9 份基准 IR、完整 P2 与 111 项定位。

位置引用到此保留为回归对照。只给一个合法文件时无法断言调用方的原意。两条路径共享静态规则、求值器和投影回译，仍需要独立翻译复核。没有运行真实模型、真人试读、求解器或独立 Checker，也没有生成 Evidence。

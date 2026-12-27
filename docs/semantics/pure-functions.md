---
maintenance: living
status: done
---

# 仓内纯函数、源码对照与可读投影

**一份有类型的程序同时用于求值、比较和显示。** 立项首日的 `98f72af` 已在 [README](../../README.md#设计方向) 区分 Agent 使用的规范表示与人类审阅的投影。[产品定义](../product-definition.md#核心原则)要求同一语义尽量只有一种规范表示。这里将[无参入口](pure-text-entry-design.md)扩展到纯文本辅助函数。只供仓内原型使用，不给表语言或公共格式新增节点。

## 人机分层做到哪里

| 路径 | 本批实现 | 未覆盖范围 |
| --- | --- | --- |
| 表转换 | 维持 `.rax` 到表 IR v0.2、完整 P2 和源码位置的路径。原 [IR 人类投影](../ir/axiom-ir-v0.2.md#规范机器字节与人类投影) 是格式化 JSON | 没有通用表 IR 到传统源码的反向翻译 |
| 纯文本 | 从源码解析出唯一内部结构。`run` 求值，`compare` 对照要求与实现，`view` 从内部结构生成可读 `.rax` 并回译核对 | 没有公共机器序列化、命令行机器输入通道或 Evidence |
| Agent 研究 | 以绑定、变更范围和反例作为反馈依据 | [C 类结构化表示](../research/surface-syntax.md)仍在研究，和[预注册实验](../experiments/agent-representation-preregistration-v0.md)分开。尚不能声称对模型更省 token、首答或修复成功率更高 |

语言的内部结构可以优先考虑绑定明确、易于局部修改和检查。人类阅读所需的名字、空白与排版不决定结果。[测试内的机器入口](../records/2026-12-26-machine-entry.md)接受位置或局部符号，直接构造相同的有类型候选。三种写法共用静态规则、求值、比较和回译检查。只有原件通过各自的来源核对后，才能比较新实现对新旧保证的结果。真实 Agent 和真人审阅效果仍待对照。

## 最小语义

```text
// 每个形参都有明确类型。辅助函数只能使用参数和自己的局部变量。
fn greet(name: Text) -> Text effects [] {
    // let 给求出的值命名。+ 依次拼接文本，不添加空格。
    let prefix = "Hello "
    return prefix + name
}

// main 是唯一入口。保证中的字面量独立于调用和实现。
fn main() -> Text effects []
ensures result == "Hello World"
{
    let who = "World"
    return greet(who)
}
```

- 一份程序由零个或多个具名辅助函数和末尾唯一的 `main` 组成。`main` 无参且有一条 `ensures result == 文本字面量`。所有函数都有显式 `-> Text effects []`。仅处理公开合成文本。每个辅助函数接受零或多个 `名字: Text` 形参，暂不为辅助函数引入单独的前后置条件。
- 函数体是零或多条 `let 名字 = 表达式` 和末尾唯一的 `return 表达式`。表达式是一项或由 `+` 依次连接的多项。每项是字面量、已绑定变量或函数调用。只允许调用先前定义的辅助函数，实参与形参按位置对应。禁止递归、前向调用、隐式类型转换、赋值、外部调用和核心打印。
- 在函数内先绑定全部参数，再依次求局部值。右侧只能读取本函数已有绑定。禁止重复声明、遮蔽可见绑定、借用调用方局部或读取 `result`。实参从左至右各求一次，进入新作用域，函数内每条 `let` 也只求一次。即使变量未被读取，仍要计算其值。文本按 Unicode 标量序列精确拼接和判等，保留空串、空白、换行与组合字符。
- 签名和函数体都须通过静态检查，包括没有调用的定义。每个函数有签名绑定、空效果、唯一返回与来源三个目标。`main` 另有独立后置条件。每个 `let` 检查绑定，每处调用检查参数与目标并关联定义位置，每个拼接表达式检查文本构造。位置都来自本次源码。`check` 列出目标，不求值。`run` 仅求一次入口并比较最终返回值，不能由此声称辅助函数对所有参数满足某项业务性质。

## 同一份表示如何服务三种操作

由声明顺序和位置确定函数编号。形参与局部值共用各自函数内的位置编号。字面量保存解码后的原值，调用保存被调函数和有序实参。标识符拼写、位置与语义结构分开。不能用最终字符串替代调用关系。非递归的有限计算在抽象语义上有唯一结果。工具可能因资源上限提前停止，这时结论为运行错误。

1. **比较**先完整处理两份程序，不输出半份结果。保证看解码值，实现在相同绑定规则下比较全部函数体、形参数量、声明与求值顺序。注释、等价转义和保留绑定的改名不算实现变化。改变引用目标、交换参数、重排或加入未调用函数都可能改变结构。结构差异无法直接说明行为有差异。分别列出旧实现对旧保证、新实现对旧保证、新实现对新保证的满足情况。两份程序各求值一次，无需把旧源码片段移植到新程序。
2. **投影**由内部结构和名字生成程序。去掉注释、统一空白并安全转义文本。不得直接回显原源码、用计算结果替代函数或从保证生成实现。投影必须在同一限制内重新通过检查，核对保证、所有函数及绑定一致后才允许写出。投影无法保留注释与原始位置，后续查询须用投影自己的来源。该命令会输出公开字面量，只能用于公开合成材料。
3. **运行**保留[驱动与失败规则](pure-text-entry-design.md#驱动与失败)。不接收输入世界或行数据。无返回、超限、诊断或交付失败均不得伪装成保证不满足。禁止通过重新运行或从宿主获取内容补足返回值。

## 有界执行与拒绝

源码仍限 64 KiB、8192 个标记。每个程序最多 32 个函数，单个函数最多 16 个参数、64 个局部变量，表达式嵌套上限 20 层。超过限制直接拒绝，禁止截断。[求值](../../crates/axiom-ir/src/surface/pure_text/eval.rs)同时最多嵌套 64 层表达式，进入实参表达式和被调函数时各相对外层增加一层。每处理一个字面量、变量引用或调用扣一步，单次入口最多 65,536 步。所有表达式追加的文本累计至多 1 MiB，原样传递和拼接都计入。一条表达式的结果至多 64 KiB。重复调用可成倍放大工作量，即使返回空串也必须按步骤收费。比较两份源码时分别计量。生成的可读源码一旦超过源码上限即拒绝，原文件保持不变。

本批保持表首域、原有表语义、公开 IR 与 P2、Checker 和实验注册不变。终端输出只由驱动执行。后续若需要持久化机器表示，先审阅独立的身份、资源、版本与迁移约定。

## 复跑与证据边界

2026-12-25 在 macOS arm64、Rust 1.97.1 上基于 `8703cc5` 检查。使用仓库根目录和公开合成材料。

```sh
samples=crates/axiom-ir/examples/rax
./scripts/rax demo greet
./scripts/rax check "$samples/greet.rax"
./scripts/rax compare "$samples/hello-main.rax" "$samples/greet.rax"
./scripts/rax view "$samples/greet.rax"
exe="${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B scripts/test-rax-compare.py "$exe"
python3 -B scripts/test-rax-functions.py "$exe"
python3 -B scripts/test-pure-text-design.py "$exe"
python3 -B scripts/test-rax-example.py "$exe"
rustup run 1.97.1 cargo test --locked --offline -p radishaxiom-ir --lib surface::pure_text
```

| 观察 | 核对依据 |
| --- | --- |
| [直接返回](../../crates/axiom-ir/examples/rax/hello-main.rax)和[调用问候函数](../../crates/axiom-ir/examples/rax/greet.rax)都写出 `Hello World`，实现变化、保证不变。后者有 11 项目标，调用定位到定义 | [解析与绑定](../../crates/axiom-ir/src/surface/parser/text.rs)、[入口与目标](../../crates/axiom-ir/src/surface/pure_text.rs)、[示例驱动](../../crates/axiom-ir/examples/rax/scalar.rs) |
| 20 组有效对照与 18 组拒绝。仅修改保证不能消除原任务的反例。改动实现但保持返回值也能识别 | [比较回归](../../scripts/test-rax-compare.py)、[函数对照](../../scripts/test-rax-functions.py) |
| 改名不改变位置绑定。两个实参值相同，调换引用仍被识别。回译核对后重复投影字节一致。控制字符和方向控制符转义，超限不写前缀 | [投影与错绑回归](../../crates/axiom-ir/src/surface/pure_text/view.rs)、[定位与预算回归](../../crates/axiom-ir/src/surface/pure_text/tests.rs) |
| 旧入口 13 组对照、原表九份基准和 111 项定位继续通过 | [无参与表对照](../../scripts/test-pure-text-design.py)、[原表回归](../../scripts/test-rax-example.py) |

内部回译仍使用同一个解析器。手写预期和错绑用例可以发现部分错误，不能独立证明翻译正确。未运行正式模型实验、真人试读、求解器或独立 Checker。[问候对照](../records/2026-12-26-greet-bindings.md)另验相同输出下的调用换绑和错误投影拒绝。[三组编辑对照](../records/2026-12-26-reference-edits.md)区分保留原意的附带改写和主动改调错误目标。

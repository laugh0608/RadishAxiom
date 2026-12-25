---
maintenance: living
---

# 用 .rax 写出第一个 Hello World

从仓库根目录运行。这个 Rust 示例支持 [A 类草案](../../../docs/research/surface-syntax-examples.md#ax-b01)的一小部分，供本机审阅公开的合成程序和输入。只用仓内组件，不需要求解器或虚拟机。公开编译器和源码兼容性尚未定稿。

## 先看见结果

打开 [hello.rax](../examples/rax/hello.rax)。输入表有一条键为 `one` 的[合成行](../examples/rax/hello.world.jcs)。`ensures` 要求每个输入键在输出表里都能找到问候，`map` 保留原键并写入消息。程序中的 `effects []` 表示核心转换没有输出副作用。终端显示由[示例驱动](../examples/rax/main.rs)负责。

```sh
src=crates/axiom-ir/examples/rax
cargo +1.97.1-aarch64-apple-darwin run -q --locked --offline -p radishaxiom-ir --example rax -- \
  run "$src/hello.rax" "$src/hello.world.jcs"
```

以上选用 macOS arm64 的锁定工具链。标准输出是一行 `Hello World`。标准错误显示本次保证的源码位置、完整义务 ID 和重放结果。可复制源码后做两次修改，仍传同一份输入。

1. 只把 `map` 中的问候改成 `你好，世界`。原保证仍要求英文，重放应报告违反，退出码为 1，标准输出为空。
2. 把保证也改成相同的中文。现在输出 `你好，世界`。这一步改了规范，不能把它当成修复了原英文程序。

问候的键和消息都有明确来源。将两处字符串都换成 `s.id` 会得到 `one`。空输入不会凭空生成问候。每份世界文件都显式声明表和记录的内容 ID，换了输入定义要重查绑定。单行输出恰有一个非键列且值为普通文本时只显示文本。其他结果按行列出字段，控制字符转义。程序把完整展示内容放入预算内再交给标准输出。

## 用订单找回错误行

继续使用上一步编译出的示例。所有子命令接受显式文件，文件名不决定翻译结果。

```sh
rax="${CARGO_TARGET_DIR:-target}/debug/examples/rax"
orders=crates/axiom-ir/examples/offline_review/orders.world.jcs
"$rax" check "$src/orders.rax"
"$rax" run "$src/orders.rax" "$orders"
```

[正确程序](../examples/rax/orders.rax)输出订单 a 的 0 分与 b 的 15 分，未结算的 c 没有入表。下面两次运行预期各返回 1，可分别执行。

```sh
"$rax" run "$src/orders-wrong-add.rax" "$orders"
"$rax" run "$src/orders-wrong-drop-zero.rax" "$orders"
```

[错加](../examples/rax/orders-wrong-add.rax)时对照 a 应为 0、实际为 20 的差异和相关映射。[漏零](../examples/rax/orders-wrong-drop-zero.rax)时对照 a 缺行和筛选条件。保证的位置和相关实现分别列出。缺少可靠行级解释时只报告已有观察。前提不成立时定位前提，输入拒绝和前提拒绝均不判断保证。

```sh
"$rax" check "$src/orders.rax" --target sha256:b4ad73cf180f6a36803686d8b04f1449131f8650314d0d8fb23f0362cb94c759
"$rax" ir "$src/orders.rax" | cmp - crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b01-correct.jcs
"$rax" obligations "$src/orders.rax" | cmp - contracts/ir-derived-obligations-v0.2/sets/ax-b01-correct.jcs
python3 -B scripts/test-rax-example.py "$rax"
```

`check` 展示源码摘要、IR 文档 ID、完整 P2 原件摘要和义务清单。按行、列从 1 起计，列按 Unicode 标量计，字节区间从 0 起、右端不含。只认本候选完整义务 ID。源码位置随本次翻译保留在内存中，源码或 IR 身份不匹配时拒用。位置不写入 IR，仍可用 [offline_review](offline-review.md) 独立查阅原件。

`ir`、`obligations` 各自只输出一份原有规范字节，不添加换行。`run` 重放一个保证，退出 0 仅表示该输入未违反此目标，1 表示违反，2 表示输入或前提拒绝、用法、读取、翻译或资源等错误。空表上的全称命题可以成立。未逐项执行其余义务，未生成 Evidence，无全域结论。

## 原型接受范围

- 源码为 UTF-8，LF 或 CRLF，支持 `//` 注释与 ASCII 标识符。至多 64 KiB、8192 个标记、20 层表达式（含括号和运算链）。文本采用 JSON 双引号转义。数界和容量使用至多 32 位规范非负整数，容量须为正。
- 一个 `transform`，各一个输入、输出，显式单键、等容量、`public` 字段和空效果。类型限 `Text`、`Bool`、具名整数闭区间及枚举。主键必须直接投影，允许一一改名。只支持可选的一次 `filter` 后接一次 `map`。每个输出字段必须且只能赋值一次。
- 可选一条 `requires`，必需一条 `ensures`。最外层 `forall` 遍历输入。保证可以查找命名输出，先写 `none` 再写 `some`，命中行只在对应分支可用。`if` 必须有 `else`，条件与分支返回布尔值。
- 运算按优先级从高到低为 `not`、`+ -`、`== != <=`、`and` 或 `&&`。拒绝链式比较和名字遮蔽。加减法结果范围须来自直接映射的目标字段或保证中直接比较的命中行字段，操作数范围须一致。不浮动扩大范围，不重写错误算法。
- 输入世界至多 1 MiB，具体重放沿用 [P4-B map/filter](../../../docs/query/p4-concrete-target-replay-v0.1.md)，观察和展示共用 2 MiB 输出预算。仅使用公开合成输入，不能靠这个示例识别错误标为公开的真实敏感数据。

[翻译与重放记录](../../../docs/records/2026-12-25-rax-prototype.md) · [前端源代码](../src/surface.rs) · [跨进程回归](../../../scripts/test-rax-example.py)

---
maintenance: frozen
---

# .rax 注释示例、行输入与三题源码核对

2026-12-25，macOS arm64，Rust 1.97.1。从本地提交 `197df6b` 的[首批原型](2026-12-25-rax-prototype.md)继续。开发顺序为试写、使用体验、连接和分组。下文的 P2 集合指从 IR 派生的完整义务集合。

## 试写和排错

[问候](../../crates/axiom-ir/examples/rax/hello.rax)和三份订单加了逐段中文注释。去掉新增注释后源码与基线相同。源码摘要和行号随注释改变，规范 IR、P2 字节不变。订单保证现在从第 26 行开始，错加赋值在第 48 行，漏零条件在第 45 行。定位回归从当前源码片段核对行列，保留改名、CRLF、旧摘要、短 ID 和跨候选拒绝。

新写的[回显](../../crates/axiom-ir/examples/rax/echo.rax)从输入键取消息，默认输出 `one`。改行输入能得到 `你好，世界`。[待结算订单](../../crates/axiom-ir/examples/rax/pending.rax)把订单号改名为 `id`，只保留 c，布尔标记为假。试写中，字段拼错只报告行列，切换行数据需要手填类型身份。现在[示例入口](../../scripts/rax)按名选择源文件和输入，驱动用指针标出出错位置。仅做开发者试写和自动回归，带答案的注释不用于无提示试读。

[行输入适配](../../crates/axiom-ir/src/surface/rows.rs)使用本次规范 IR 的端口、表和记录。问候和订单重新编码的世界分别与原件逐字节一致。未知、缺失、重复字段和类型错配须拒绝。整数使用规范十进制字符串。重放保留越界、枚举、容量、主键重复和非规范行序的拒绝。行输入与展开后的世界分别受 1 MiB 限制，恰好到限与多一字节都有测试。仍能直接传入原始规范世界。

## 九份基准候选

[三题 A 类草案](../research/surface-syntax-examples.md)沿用现有算子。每题有一份正确程序和两份保持原契约的错误实现。逐件对照[迁移 IR](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/)与[完整 P2](../../contracts/ir-derived-obligations-v0.2/sets/)，逐个完整 ID 核对源码原文、行、列。共九份 IR、九套义务，111 项源码定位。

| 源码与输入 | 各候选义务数 | 给定输入的观察 |
| --- | --- | --- |
| [订单](../../crates/axiom-ir/examples/rax/orders.rax) · [三行输入](../../crates/axiom-ir/examples/rax/orders.json) | 13、13、13 | a 为 0 分，b 为 15 分。错加把 a 变成 20 分，漏零使 a 缺席 |
| [客户等级](../../crates/axiom-ir/examples/rax/tiers.rax) · [B02 原输入](../../benchmarks/keyed-finite-table-v0.1/ax-b02/fixtures/base.input.json) | 8、8、8 | O1 为 gold，O2 为 silver。按地区匹配到两行，转换故障。固定 silver 时 O1 等级错误 |
| [用量汇总](../../crates/axiom-ir/examples/rax/usage.rax) · [B03 原输入](../../benchmarks/keyed-finite-table-v0.1/ax-b03/fixtures/base.input.json) | 14、17、17 | A1 两笔共 10，A2 一笔共 3。合并账户后缺 A1，逐笔改成 1 后 A1 合计为 2 |

连接条件只接受一对同类型的左右字段。投影的绑定顺序与两层查找不同。分组前可有一次同表类型映射，聚合保证仍从原输入读取。交换聚合顺序或分别改局部行名时，规范身份不变，原始位置随源码移动。所有表仍限单键和公开字段。

[示例重放](../../crates/axiom-ir/examples/rax/main.rs)按程序形状分别选择既有 P4-B v0.1、v0.2、v0.3。只运行本次保证。失败时即使能显示错误键和数值，也不输出结果表。对照按事件号误查账户汇总的保证，报告违反并退出 1，不把查找字段误认作实际分组键。多匹配数来自该次求值，分组前赋值只作相关位置提示。

## 复核范围

按[原型指南](../../crates/axiom-ir/guides/rax.md)逐个运行十二个示例，六个正常返回，六个违反保证且标准输出为空。[跨进程检查](../../scripts/test-rax-example.py)从空工作目录复跑。[原 IR 入口](../../scripts/test-offline-review.py)仍覆盖四题十二个候选与 144 项义务定位。

保留公开合成输入限制。工单非干扰仍从 IR 入口审阅。没有切换生产入口、改写规范原件或新增依赖，也未执行求解器、真实验收或独立证明。缺少一般翻译等价性证明、真人首次试读和正式语法决策。

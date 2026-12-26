---
maintenance: frozen
---

# 首批 .rax 源码翻译、订单重放与 Hello World

2026-12-25，macOS arm64，Rust 1.97.1，从主仓 `308aa6f` 接续。按项目所有者批准的仓内原型范围，依次验证 A 类前端、订单三候选和文本展示。这里的开发优先级 P0、P1、P2 与生产管线阶段分别计。本批没有改动语义、IR、P2、Evidence 契约、独立 Checker 或工具链依赖。

## 从源码到结果

[前端](../../crates/axiom-ir/src/surface.rs)先检查声明、局部行绑定、分支和结果范围，再按既有身份域重建类型、节点、契约和文档。字段投影按字段名排序，表达式使用既有规范化规则。拒绝主键常量、漏字段、无范围依据的算术及跨分支变量。类型正确的错误实现照原操作翻译。

[位置表](../../crates/axiom-ir/src/surface/locations.rs)保留源码摘要与 IR 文档 ID，按本候选完整义务 ID 反查。表达式区间随规范化重排，字段位置回到对应赋值。程序级目标指向转换名。改行、改局部变量名可保持 IR 和义务不变，旧位置须拒用。只保留进程内位置，不提供通用来源文件或产品调试协议。

[示例进程](../../crates/axiom-ir/examples/rax/main.rs)只把规范 IR 与完整 P2 送到现有的具体输入重放。对照组使用仓内的[三行订单](../../crates/axiom-ir/examples/offline_review/orders.world.jcs)。每份源码均以独立保存的[迁移 IR](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/)和[义务集合](../../contracts/ir-derived-obligations-v0.2/sets/)为比较对象，文件名不参与翻译。

| 源码 | 字节核对与定位 | 本次输入的观察 |
| --- | --- | --- |
| [正确订单](../../crates/axiom-ir/examples/rax/orders.rax) | IR 与 13 项 P2 全部一致 | a 为 0 分，b 为 15 分，c 未输出 |
| [错加](../../crates/axiom-ir/examples/rax/orders-wrong-add.rax) | IR 与 13 项 P2 全部一致 | 保证起于 17 行，a 实际为 20 分，应为 0 分。映射在 32 行 |
| [漏零](../../crates/axiom-ir/examples/rax/orders-wrong-drop-zero.rax) | IR 与 13 项 P2 全部一致 | 保证起于 17 行，a 缺行。排除该行的谓词在 30 行 |

[黑盒脚本](../../scripts/test-rax-example.py)从空工作目录逐项选取 39 个完整 ID，检查实际片段及行列。短 ID 和跨候选复用被拒绝。将前提改成相等关系后，同一输入被拒绝，诊断指向前提，未将保证报告为违反。

## 问候与区分用例

[hello.rax](../../crates/axiom-ir/examples/rax/hello.rax)接收一行显式输入，输出同键的公开文本。输入文件由 `world_bytes` 按单一公开文本键 `id`、容量 1、值 `one` 编码。黑盒脚本从手写声明另算两项内容 ID，并逐字节检查输入。前端生成 8 项义务，只重放保证。程序内部无打印操作，[驱动展示](../../crates/axiom-ir/src/replay/preview.rs)从本次求值的结果表取值。

- 原文输出 `Hello World`。只改映射则报告违反，退出 1，无标准输出。保证和映射都改为中文时输出相应中文。
- 映射与保证同时改为读取输入键，分别得到 `one` 和 `第二行`。空表无问候。世界不匹配和敏感字段在展示前拒绝。
- 与同限额、不展示文本的目标重放比较，规范观察逐字节一致。观察中包含限额本身，先按新限额的十进制长度复算用量。观察与展示合计恰好到限可返回，少一字节则报展示超限。

复跑见[原型指南](../../crates/axiom-ir/guides/rax.md)和[前端单测](../../crates/axiom-ir/src/surface/tests.rs)。本机 Rust 全目标 801 项通过、2 项沿用忽略，文档测试 3 项通过。格式和全特性 Clippy 通过。

本批仅覆盖公开合成输入与所列语法。缺少一般翻译等价性证明、真人试读、真实后端结果与同摘要复核。不授予求解、目标生成或生产执行资格。

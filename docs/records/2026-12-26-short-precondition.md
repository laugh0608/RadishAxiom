---
maintenance: frozen
---

# 查找前提简写与显式分支的本机诊断

2026-12-26，基线 `1b73f08`，macOS arm64，Rust 1.97.1。用公开合成的订单和客户复核[单次查找前提](2026-12-26-lookup-precondition.md)。检查范围限本次输入。

## 对照原始调用

在[等级示例](../../crates/axiom-ir/examples/rax/tiers.rax)的副本中，依次用下表各行替换 `requires` 内的整条 `match`。用[原输入](../../crates/axiom-ir/examples/rax/tiers.json)运行 `./scripts/rax run 副本.rax --rows crates/axiom-ir/examples/rax/tiers.json`。O1 引用金级客户 C1，O2 引用银级客户 C2。

| 前提中的断言 | 首次拒绝 | 实际失败的比较 |
| --- | --- | --- |
| `customers.must_find(o.customer_id).tier == CustomerTier.gold` | O2 查 C2，命中后条件不成立 | `25:9` 整条简写，左值 `silver`，右值 `gold` |
| `match customers.lookup(o.customer_id) { none => false, some(c) => CustomerTier.gold == c.tier }` | O2 查 C2，同一原因 | `25:75` 的 `CustomerTier.gold == c.tier`，左值 `gold`，右值 `silver` |
| `customers.must_miss(o.customer_id)` | O1 查 C1，不应命中却命中 | 无 |
| `match customers.lookup(o.customer_id) { none => true, some(c) => false }` | O1 查 C1，同一原因 | 无 |

从输入中去掉 C2 后，前两种写法均报告 O2 查 C2 时关联记录缺失。源码仍有等式，本行没有执行它，报告中没有 `失败条件` 或左右值。六次运行均退出 2，标准输出为空。`前提 23:5` 标明输入被排除。`前提查找` 指向表名至调用右括号，简写从 `25:9` 开始，显式调用从 `25:15` 开始。

## 适用条件

- 限公开表、单层 `forall`、用外层行的直接字段查找右输入表一次。要求存在时，缺行分支为假，命中分支为真或直接等式及其正向合取。每式至少一侧读取命中行字段。只有缺行分支为 `true`、命中分支为 `false` 时才判为要求缺席。两支恒假不能解释为要求缺席。
- [解析器](../../crates/axiom-ir/src/surface/parser.rs)按词法位置记录完整调用，保留显式、`must_find`、`must_miss` 三种来源。[翻译](../../crates/axiom-ir/src/surface/lower.rs)沿用去重前的重复标记。[位置解析](../../crates/axiom-ir/src/surface/locations/precondition.rs)检查所选分支及其外层来源。多义时只标前提，隐藏调用、行键、查询键、等式和值，不顺延到下一处失败。多次查找、否定、条件分支和含受遮盖文本的比较也只标前提。
- [本机预览](../../crates/axiom-ir/src/replay/preview/precondition.rs)按实际请求记录查找键，按规范顺序保留首个拒绝行，继续严格求值。只对最终选中的前提 `false` 生成详情，`fault` 保留原根因。来源唯一且允许展示时才按剩余诊断预算复制值。拒绝不执行连接、不检查保证、不做反例缩减。
- 规范 P4-B 的 `false` 位置仍为公式根。IR、完整 P2 和 Evidence 格式不变。示例驱动从自身源码计算生成器声明，对照规范观察时固定同一生成器。

## 仓内复核

[Rust 测试](../../crates/axiom-ir/src/surface/locations/lookup_preconditions.rs)覆盖三行交错失败、换边、去重、带伪右括号的注释、多行调用、源码或观察错配、敏感声明及预算恰好够和差一个字节。[进程测试](../../scripts/test-rax-example.py)核对标记区间与值序，行键和查找键各取文本、枚举、布尔、整数四种类型，16 种搭配各运行六个案例。另用 O1 查 `north`、实现按 C1 连接的订单，区分前提拒绝与前提通过后的连接零匹配。

```sh
cargo test -p radishaxiom-ir --lib --locked --offline -- lookup_preconditions
cargo build -p radishaxiom-ir --locked --offline --example rax --example offline_review
bin="${CARGO_TARGET_DIR:-target}/debug/examples"
python3 -B scripts/test-rax-example.py "$bin/rax"
python3 -B scripts/test-lighting-review.py "$bin/rax" "$bin/offline_review"
```

本轮另在隔离副本中对照地区、等级和缺席条件各 1,075 对写法。1,172 对缺行、664 对命中后比较失败、752 对意外命中、637 对通过前提。2,588 对拒绝在零预算和充足预算下均无删行尝试。另与基线对照 704 次 CLI 运行和 176 次离线重放，离线输出逐字节相同。这些是额外合成对照，以上仓内命令只复跑常设回归。未运行真实求解器、独立 Checker 或真人试读，未生成证明。

---
maintenance: frozen
---

# 查找前提的缺行与命中后拒绝

2026-12-26，基线 `50234a7`，macOS arm64，Rust 1.97.1，公开合成订单和客户。接续[直接前提比较](2026-12-26-precondition-location.md)。

**先看输入是否通过前提。** 在前提里找不到客户时，若所选分支拒绝输入，转换就没有执行。此时没有连接匹配次数，也无法判断实现是否满足保证。

## 同一笔订单，两种拒绝

在仓根用[客户等级示例](../../crates/axiom-ir/examples/rax/tiers.rax)运行一笔订单。

```sh
src=crates/axiom-ir/examples/rax
printf '%s\n' '{"orders":[{"order_id":"O1","customer_id":"C1","region":"north"}],"customers":[]}' |
  ./scripts/rax run "$src/tiers.rax" --rows -
```

退出 2，标准输出为空。`前提 23:5` 标出整条公式，`前提查找 25:15` 标出 `customers.lookup(o.customer_id)`。报告 `关联记录缺失 · 行键 "O1" · 查找键 "C1"`。没有执行 `some`，因而没有失败等式和两侧值。

[进程回归](../../scripts/test-rax-example.py)还把 `some(c) => true` 换成下面的条件。

```rax
some(c) => c.region == o.region and c.tier == CustomerTier.gold
```

| 查找现场 | 本机报告 |
| --- | --- |
| C1 为 `south`、`gold` | 命中后条件不成立。`c.region == o.region`，左值 `"south"`，右值 `"north"` |
| C1 为 `south`、`silver` | 两式都为假。规范次序先比较等级，标出 `c.tier == CustomerTier.gold`，左值 `silver`，右值 `gold` |
| 等级等式换边，写成 `CustomerTier.gold == c.tier` | 仍标同一失败条件，左值 `gold`，右值 `silver` |
| 等级等式重复且为首错 | 只标前提，隐藏查找位置、行键、查找键和两侧值，不改选地区等式 |
| 等级等式重复，但客户缺失 | `none` 仍有唯一来源，照常显示缺行 |
| 等价的整个 `match` 重复 | 查找和两个分支都失去唯一来源，缺行和命中失败均只标前提 |

另一个对照将查询改为 `customers.lookup(o.region)`。订单键是 `O1`，查找键是 `north`，实现按 `C1` 连接。只有 C1 时前提拒绝。只有主键为 `north` 的金级客户时前提通过，转换才报告连接零匹配。仅凭前提拒绝不能把位置指向 `lookup_join`。

行键和查找键分别取文本、枚举、布尔、整数四种类型。每对类型各核对缺行和命中后地区不符，共 32 组。两种键都按实际类型显示，文本带引号，控制字符转义。

## 接入范围

- [源码位置](../../crates/axiom-ir/src/surface/locations/precondition.rs)只接入单层 `forall` 中的一次显式 `match`。按当前行的直接字段查找右输入表，要求 `none => false`，`some` 为 `true` 或直接等式及其正向合取。每式至少一侧读取命中行字段，另一侧限直接字段、枚举成员或布尔值。简写、否定、条件分支、多次查找、字符串字面量和其他形状只标前提。原有直接比较规则不变。
- [解析器](../../crates/axiom-ir/src/surface/parser.rs)记录表名起点至查找右括号的完整区间。沿用[去重前标记](../../crates/axiom-ir/src/surface/lower.rs)，[收集位置](../../crates/axiom-ir/src/surface/locations.rs)时把外层歧义传给子树。按实际分支核对唯一性，等式按原始操作数区间恢复值序。
- [求值器](../../crates/axiom-ir/src/replay/engine.rs)在当前行内保留查询值、命中情况和首个失败比较的索引，行结果为假后固定首个拒绝行，继续严格求值。[本机预览](../../crates/axiom-ir/src/replay/preview/precondition.rs)等规范观察固定后才读取选中契约的 `false`。前提 `fault` 保留规范根因。来源不唯一或存在非公开声明时不复制展示值。显示前核对源码与观察摘要，用量另计入剩余诊断预算。
- P4-B 的 `false` 位置仍是公式根。无源码的离线审阅不猜测具体分支。前提拒绝不生成保证违例诊断，反例缩减不适用。IR、完整 P2 和 Evidence 格式不变。示例驱动以自身源码计算生成器声明，比较规范观察时固定相同生成器。

## 复核

[Rust 回归](../../crates/axiom-ir/src/surface/locations/lookup_preconditions.rs)枚举 C1、C2 各 5 种状态与空表、单行、双行共 43 种订单组合。1,075 组输入中 73 组通过，首个拒绝行缺客户 538 组，命中但条件不成立 464 组。逐组核对手算原因和键值，并对照预览与直接重放的规范观察字节。另验换边、去重、跨行交错、来源错配、敏感声明、诊断预算恰好够及少一个字节。缺行和命中失败的零预算缩减对照均为零次尝试、零候选字节。

```sh
cargo test -p radishaxiom-ir --lib --locked --offline -- lookup_preconditions
cargo build -p radishaxiom-ir --locked --offline --example rax --example offline_review
bin="${CARGO_TARGET_DIR:-target}/debug/examples"
python3 -B scripts/test-rax-example.py "$bin/rax"
python3 -B scripts/test-lighting-review.py "$bin/rax" "$bin/offline_review"
```

以上为本机合成重放及进程检查。没有运行真实求解器、独立 Checker 或真人试读，没有生成证明。

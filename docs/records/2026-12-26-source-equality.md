---
maintenance: frozen
---

# 从规范首错回指原始失败等式

2026-12-26，主仓基线 `fea2e4b`，macOS arm64，Rust 1.97.1。使用公开合成输入，接续[同一失败子句的删行复核](2026-12-26-reduction-equality.md)。

**本机 `rax run` 在逐行诊断已识别等式、且该式只有一个源码来源时标出整条原始比较。** 如果等式或其外层表达式由多处合并，只标保证位置，保留可靠的行值，不再标实现或分组前映射。缺行、连接故障、前提拒绝沿用各自的解释。

## 同一份 IR 的三个位置

在仓根重放[灯光排练单](../../crates/axiom-ir/tests/fixtures/lighting/original.rax)。

```sh
lit=crates/axiom-ir/tests/fixtures/lighting
./scripts/rax run "$lit/original.rax" --rows "$lit/mixed.json"
```

命令退出 1，标准输出为空。标准错误先报保证 `12:5`，再报 L2 的 fall 应为 3、实际为 4。失败等式 `16:21` 是 `f.fall == c.last - c.peak`，相关实现 `24:15` 是 `c.last - c.first`。静态 `check` 的范围义务 `16:31` 只覆盖减法。换边后减法与等式起点可能相同，故回归同时核对区间终点。

| 改写合取或查找 | fall 首错的原始来源 | 除保证以外的位置 |
| --- | --- | --- |
| fall 换边并放到 rise 前 | 一处 | 按原文标 `c.last - c.peak == f.fall` 和相关实现 |
| 只重复 rise | 一处 | 标 fall 原式和相关实现 |
| 重复 fall，第二次换边 | 两处 | 无 |
| 外层查找重复，换绑定名并重排内部等式 | 两处 | 无 |

## 来源信息留在本机

[规范化](../../crates/axiom-ir/src/expressions/normalization.rs)沿用原来的展平、排序和去重规则。在删除规范字节相同的子式之前，[源码翻译](../../crates/axiom-ir/src/surface/lower.rs)标记保留项的来源有重复。标记按此次出现的位置保存，合取折成单式时也能保留。

[位置收集](../../crates/axiom-ir/src/surface/locations.rs)把外层歧义传给后代，各兄弟子句独立。定位先核对当前源码、完整保证义务和契约。合取取同一保证的 `expression/body/some/values/{i}`，单式取 `expression/body/some`。下标按规范次序解释。路径缺失时不猜测位置，身份不匹配时报错。订单分支、嵌套枚举查找及 `must_find` 简写另验，简写区间从输出表名开始。

[命令行](../../crates/axiom-ir/examples/rax/main.rs)统一读取三个可选位置，按原规则限制片段长度、遮盖字面量和隐藏尾注释。静态义务仍由完整 P2 查回。IR、P2 和 Evidence 格式未改。示例从 `main.rs` 计算生成器身份，变更驱动后该身份随之变化。相同生成器下另核对等价改写的排练单观察字节。

## 覆盖和边界

| [仓内位置回归](../../crates/axiom-ir/src/surface/locations/tests.rs) | 重放次数 | 唯一回指 | 仅保证 |
| --- | ---: | ---: | ---: |
| 排练单原件、只错 rise、两行各错两式 | 204 | 120 | 84 |
| 同字段、同值、不同减数 | 24 | 16 | 8 |
| 直接单条减法或合取完全折叠 | 6 | 0 | 6 |
| 分组计数和求和 | 236 | 132 | 104 |
| 合计 | 470 | 268 | 202 |

202 次中有 200 次来源重复，另外 2 次为来源唯一但当前不提供逐行解释的单条减法等式。分组中有 112 对六行和四行输入，原命令的标准错误逐字相同。新版能分别选择 A2 和 A3 的实际失败子句，某一子句重复时只对它退回保证。

另以旧版独立导出的命令和审阅样本核对新进程。上述 470 次输出与预期位置一致。另验两份分组前映射样本，唯一时标出求和比较、实现和映射，重复时只标保证。合计 360 份源码的新旧 IR、完整 P2 和 `check` 输出逐字相同。

[进程回归](../../scripts/test-lighting-review.py)保留九份定位改写对照及双错检查，核对退出码、保证身份、键值、位置、片段和遮盖。以下命令可复跑仓内用例。

```sh
cargo test -p radishaxiom-ir --lib --locked --offline -- surface::locations::tests::
cargo build -p radishaxiom-ir --locked --offline --example rax --example offline_review
bin="${CARGO_TARGET_DIR:-target}/debug/examples"
python3 -B scripts/test-lighting-review.py "$bin/rax" "$bin/offline_review"
python3 -B scripts/test-rax-example.py "$bin/rax"
```

只验仓内源码原型和合成重放。未扩大可解释的保证种类，未调用真实求解器或独立 Checker。源码位置只说明哪条比较失败，不判断应修改实现还是契约。

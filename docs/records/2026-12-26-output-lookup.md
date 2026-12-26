---
maintenance: frozen
---

# 保证最外层的输出查找与反例缩减

2026-12-26，基线 `847841f`，macOS arm64，Rust 1.97.1。本次只用公开合成数据。`rax run` 在原保证位置以外标出来源唯一的调用和失败行键。`offline_review replay --reduce` 按同一目标的完整逐行诊断试删。两种展示共用本次求值记录。

## 用排练单核对三类失败

复制[原排练单](../../crates/axiom-ir/tests/fixtures/lighting/original.rax)，把第 13 至 17 行的整个 `match` 换成下列一行，保留行首八个空格。输入用 [mixed.json](../../crates/axiom-ir/tests/fixtures/lighting/mixed.json)。所有示例均退出 1，标准输出为空，保证从 `12:5` 开始。

| 保证主体 | 实现 | 键 L2 的诊断 |
| --- | --- | --- |
| `fades.must_find(c.cue_id).fall == c.last - c.peak` | 原映射 | 调用和等式均从 `13:9` 开始。左值 4，右值 3 |
| `match fades.lookup(c.cue_id) { none => false, some(f) => c.last - c.peak == f.fall }` | 原映射 | 调用 `13:15`，等式 `13:66`。左值 3，右值 4 |
| 第一行的简写 | 先筛选 `c.first == c.peak` | 缺行，调用 `13:9`。本次排除该行的条件在 `17:33` |
| `fades.must_miss(c.cue_id)` | 先筛选 `c.first != c.peak` | 不应命中却命中，调用 `13:9` |

带筛选的两份副本将 `return cues.map` 换成以下两行，最后一份把 `==` 换成 `!=`。

```rax
    let kept = cues.filter(c => c.first == c.peak)
    return kept.map
```

前两份副本的操作数都是 `last=5` 和 `peak=2`，保证要求 `fall` 为 3。实际映射 `20:15` 用 `c.last - c.first` 得到 4。后两份没有失败的比较，不列操作数、等式或左右值。把第二行的显式查找原样重复一次，用 `and` 连接，规范程序不变，源码只标保证。

## 诊断与缩减的边界

- [重放](../../crates/axiom-ir/src/replay/diagnosis/output_lookup.rs)要求公开声明、两表的主键是同名的单个文本字段、外层 `forall` 当前行按该主键查输出。新定位只接受直接来自该输入的 `map` 或 `filter → map`。[类型检查](../../crates/axiom-ir/src/nodes/typing.rs)已验证键投影。旧 IR 直接返回 `filter` 时保留已有的同键缺行解释和缩减资格。
- `none => false` 且命中分支不为字面量 `false` 时，实际缺行走 `none/value`。只有 `none => true` 且 `some => false` 的命中才走 `some/value`。两支恒假不解释为缺行或要求缺席。单条减法失败走 `some/eq`，要求缺行分支为假、命中后直接比较输出字段与同一外层行两个整数字段之差。原有[减法合取](2026-12-26-reduction-equality.md)和分组诊断分别处理。
- [源码定位](../../crates/axiom-ir/src/surface/locations.rs)核对源码、预览观察、完整义务与契约。查找从表名标至调用右括号。只查执行分支和它的外层来源。外层重复或实际失败的等式重复时，隐藏键、调用、值和相关实现。仅未执行的命中分支有重复，不妨碍定位缺行。前提拒绝、程序或公式故障不借用较早的失败。
- [逐次试删](../../crates/axiom-ir/src/replay/reduction.rs)和[跨轮复核](../../crates/axiom-ir/src/verification/explanation/direct.rs)沿用完整 `RowViolation`。比较义务、契约、路径、子句下标、输入输出端口、主键字段、键值及失败种类。比较失败还要保持输出字段、两个操作数的名称、顺序和值，以及期望和实际值。末轮确认没有可删行，再复核缩减观察。源码歧义不抹掉规范失败身份。不声明全局最小。
- 若 A 用非主键字段查 B，删除 B 可能让同一行从比较失败变成缺行。两次 `false` 的结果字节可以完全相同。普通映射不把这种缺行解释为缺少汇总行，不给出上述逐行诊断或自动缩减。建议先审阅怎样保留实际查询键和被引用行。

## 仓内复跑

[Rust 回归](../../crates/axiom-ir/src/surface/locations/tests.rs)用四行输入验证删至 B 后仍是同一个失败。B 和 C 除主键外完全相同。另验源码与观察错配、敏感声明、精确预算与少一个值单元。[库存回归](../../crates/axiom-ir/src/replay/tests_reduction.rs)单独检查原有直接筛选。[命令行回归](../../scripts/test-rax-example.py)核对标记、值序及不支持的键。[离线复跑](../../scripts/test-lighting-review.py)将三类失败各从 A、B、C 缩到 B，包含末轮共试删四次，再用保存的输入重放，对照 Python 求值结果与观察摘要。

```sh
cargo test -p radishaxiom-ir --lib --locked --offline -- surface::locations filter_only_ir_keeps
cargo build -p radishaxiom-ir --locked --offline --example rax --example offline_review
python3 -B scripts/test-rax-example.py target/debug/examples/rax
python3 -B scripts/test-lighting-review.py target/debug/examples/rax target/debug/examples/offline_review
```

## 另做的隔离对照

以下为本轮临时探针的结果，未把探针加入生产求值路径。对 0 到 5 的起始、峰值、结束时刻取 56 个有序三元组，双行独立取值。每组分别跑简写和等价显式查找，按输入对计一次。手算每行是否通过筛选、是否命中及应有差值，对照实际查询和第一次失败。

| 输出实现与保证 | 通过 | 缺行 | 意外命中 | 减法失败 | 两行均失败 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 起始等于峰值时保留，正确映射，要求存在及差值正确 | 441 | 2,695 | 0 | 0 | 1,225 |
| 同一筛选，要求缺席 | 1,225 | 0 | 1,911 | 0 | 441 |
| 直接使用原错误映射，要求存在及差值正确 | 441 | 0 | 0 | 2,695 | 1,225 |
| 峰值等于结束时保留，原错误映射，要求存在及差值正确 | 36 | 2,170 | 0 | 930 | 2,500 |
| 合计 | 2,143 | 4,865 | 1,911 | 3,625 | 5,391 |

共 12,544 组。10,401 组违反保证，均缩至原失败行并通过末轮复核。末列是违例的子集。删除原失败行会换键，5,391 组的规范 `result` 字节仍相同，均未接受换键。

另对照基线的 59 份源码，规范 IR 与完整 P2 摘要逐份一致。300 次命令行运行中，118 次标出唯一调用，31 次因多义只标保证，14 次因非主键或两支恒假只标保证，其余 137 次输出与基线一致。60 份原始输入及其规范观察结果、完整观察摘要均与基线一致，另复核 10 份缩减输入。P4-B、IR、P2 与 Evidence 格式不变。未运行真实求解器、虚拟机或独立 Checker，未生成证明。

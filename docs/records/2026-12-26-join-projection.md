---
maintenance: frozen
---

# 有键有限表诊断第二批 · 唯一匹配与等级来源

2026-12-26，主仓基线 `5c36069`，macOS arm64，Rust 1.97.1。承接[首批试读](2026-12-26-replay-feedback.md)与[三批计划](../research/table-diagnostic-feedback.md#unique)。仅用仓内公开合成输入。

**本次可以区分契约查到的客户和直接提供输出等级的客户。成功观察没有保存通用的行配对记录。** 若输出是常量，现有保证比较能看到等级，却无法给出连接实际命中的客户。保持这项未知。两位客户等级相同，即使取自另一位客户，当前保证也可以成立。

## 固定一笔订单

订单 O1 引用 C1，地区始终为 north。两名客户主键固定，C1 等级始终为 gold。每组用同一份输入分别运行[按编号](../../crates/axiom-ir/examples/rax/tiers.rax)、[按地区](../../crates/axiom-ir/examples/rax/tiers-wrong-region-join.rax)和[固定银级](../../crates/axiom-ir/examples/rax/tiers-wrong-constant-tier.rax)。五组共 15 次候选对照。下表列出按地区连接的结果。

| C1 地区 | C2 地区与等级 | 连接结果 | 保证实际比较 | 本次判定 |
| --- | --- | --- | --- | --- |
| south | south，silver | 零匹配 | 未执行 | 程序求值失败 |
| north | north，silver | C1、C2 多匹配 | 未执行 | 程序求值失败 |
| north | south，silver | 唯一 C1 | C1 的 gold 与来自 C1 的 gold | 未违反 |
| south | north，silver | 唯一 C2 | C1 的 gold 与来自 C2 的 silver | 保证为假 |
| south | north，gold | 唯一 C2 | C1 的 gold 与来自 C2 的 gold | 未违反 |

前两组有直接故障记录。后三组的右键由输入、连接条件和独立解释器的求值上下文核对。Rust 测试另核对投影来源。保证检查仅比较等级，没有要求记录中的客户键相同。

- **同一失败，两种原因。** 第四组，按地区和固定银级都得到“C1 应为 gold，实际为 silver”。保证结果正文与逐行问题相同。前者取 C2 的字段，后者按编号命中 C1 却写入常量。仅凭 silver 无法确定来源。
- **同一成功，两种来源。** 第五组，按编号和按地区的保证结果正文相同，分别取 C1 和 C2 的等级。两组对照的完整观察均随候选变化，不能互换。
- **再换一个同值输入。** 两位客户均为 silver 时，三份实现都满足保证，输出分别来自 C1、C2、常量。单改 C2 为 gold，只改变按地区的输出。维护者可据此设计区分输入，不能仅凭来源差异改判保证或自动改写契约。

## 哪一层知道什么

1. [连接求值](../../crates/axiom-ir/src/replay/join.rs)扫描全部右行，零或多匹配时记录首个直接故障。唯一匹配时左右键只在投影求值期间入栈，结束后弹出。`selected` 只留左行。[例外回归](../../crates/axiom-ir/src/replay/tests_join.rs)中，L1 多匹配，L2 唯一命中 R3 后发生算术越界。只有该运算的位置保存 L2、R3 这对键，不能借给 L1。
2. [现有逐行诊断](../../crates/axiom-ir/src/replay/diagnosis.rs)的 `reference_key` 来自保证的关联查找。普通诊断只保留首个失败现场，成功时没有这份逐行解释。行覆盖、键唯一与容量各自只回答对应的关系问题。
3. [测试内重放](../../crates/axiom-ir/src/replay/diagnosis/join_projection.rs)先逐字节重建原观察，再用同一 IR、目标和世界另跑现有逐行比较，核对结果正文。只在这次求值器释放前，按实际相等比较的表达式和变量绑定分清期望与输出。通过[字段访问](../../crates/axiom-ir/src/replay/engine.rs)保留的值索引，在本次输入表内查找唯一持有该字段的客户。只认三份固定程序的直接投影和常量，索引不跨运行，不比较等级猜客户。
4. [离线脚本](../../scripts/test-offline-review.py)在[独立 Python 解释器](../../scripts/p4b_replay_semantics.py)计算两个投影字段时分别核对上下文。对常量候选也能在这一刻确认右行。五组、三份实现、四个动态目标共 60 份结果与 Rust 文件重放一致。这是独立的有限对照，不能为 Rust 的普通成功观察补写右键。

<a id="cost"></a>

## 读取成本与停止条件

两表分别放入相同行数，主键有序，按地区命中的客户顺序与契约引用相反，所有等级都为 gold。表中计数来自本机 Rust 测试。普通诊断与额外读取分开计量，后者只统计从已有逐行比较读取字段的工作，不含另一次求值、重建和展示。计数不能换算成实际耗时或峰值内存。

| 订单 × 客户 | 普通诊断比较数 | 额外索引比较 | 额外求值步数 | 额外值单元 | 额外文本字节 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 × 1 | 5 | 2 | 11 | 22 | 20 |
| 10 × 10 | 437 | 200 | 218 | 220 | 200 |
| 100 × 100 | 40397 | 20000 | 20108 | 2200 | 2000 |

当前简单读法为每笔订单扫描两遍客户表，比较数为 `2 × 订单数 × 客户数`。10 × 10 时四种读取预算恰限通过，逐项少一均拒绝，不返回部分归属。另验空表、前提拒绝、有一行成功但另一行连接失败、非公开声明、值索引无人持有或被多行共享。后续若实现复用相等值、复制字段或改为间接投影，须重新确认索引是否仍能支持归属。

**停在测试内。** 直接取字段时有局部线索，常量等投影仍缺配对记录。普通差异能看见连接条件和常量改动。需要通用成功配对、改变观察或承诺稳定身份前另行审阅。暂不增加连接事件、生产诊断、机器语法或机器 CLI。[下一批](../research/table-diagnostic-feedback.md#group)审阅分组来源与守恒范围。

## 复跑

仓库根目录使用锁定工具链。前两条分别运行四项投影测试和八项原连接测试。后两条构建并运行现有离线回归。

```sh
cargo test -p radishaxiom-ir --lib --locked --offline -- replay::diagnosis::join_projection:: --nocapture
cargo test -p radishaxiom-ir --lib --locked --offline -- replay::tests::join::
cargo build -p radishaxiom-ir --example offline_review --locked --offline
python3 -B scripts/test-offline-review.py target/debug/examples/offline_review
```

本批未试读正式基准答案，未开展真人验收或正式模型试验，未执行真实求解器和独立 Checker。未改变语义、IR、P2、规范观察或 Evidence。

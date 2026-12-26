---
maintenance: frozen
---

# 有键有限表诊断第三批 · 分组来源与守恒范围

2026-12-26，主仓基线 `90f05a1`，macOS arm64，Rust 1.97.1。承接[三批计划](../research/table-diagnostic-feedback.md#group)。仅用仓内公开合成输入。

**分组守恒核对传入分组的行。AX-B03 的业务保证核对原事件表中的各账户。** 在 24 次合法输入运行中，逐组和全局守恒都成立，业务保证有 11 次为假。另有 3 次重复键输入在求值前被拒绝。

## 逐个对照三份程序

同一行的三份程序使用相同输入和相同保证。[直接汇总](../../crates/axiom-ir/examples/rax/usage.rax)按原账户汇总事件数与用量。[合并账户](../../crates/axiom-ir/examples/rax/usage-wrong-single-group.rax)在分组前把账户写成 `"ALL"`。[改写用量](../../crates/axiom-ir/examples/rax/usage-wrong-unit-sum.rax)把每笔用量写成 `1`。表内判定只针对当次业务保证。

| 输入 | 原事件的账户与用量 | 直接汇总 | 合并账户 | 改写用量 |
| --- | --- | --- | --- | --- |
| `base` | A1 有 4、6，A2 有 3 | 未违反 | 缺 A1 | A1 应为 10，得到 2 |
| `unit-one-only` | A1 有 1、1 | 未违反 | 缺 A1 | 未违反 |
| `zero-unit-event` | A1 有 0 | 未违反 | 缺 A1 | A1 应为 0，得到 1 |
| `balanced` | A1 有 0、2 | 未违反 | 缺 A1 | 未违反 |
| `split-balanced` | A1 有 0，A2 有 2 | 未违反 | 缺 A1 | A1 应为 0，得到 1 |
| `second-only` | A1 有 1、4 | 未违反 | 缺 A1 | A1 应为 5，得到 2 |
| `already-all` | ALL 有 4、6 | 未违反 | 未违反 | ALL 应为 10，得到 2 |
| `boundary` | 空表 | 无事件 | 无事件 | 无事件 |
| `invalid` | 两笔事件同键 EX | 输入拒绝 | 输入拒绝 | 输入拒绝 |

[来源对照测试](../../crates/axiom-ir/src/replay/tests_group_sources.rs)检查了保证的外层遍历、`count_where` 和 `sum_where`，三处均引用原始 `usage_events`。再按守恒义务定位输出节点，核对 `selected` 与直接上游行一致。三份样例都保留唯一的 `event_id`，可以逐事件比较原值和映射值，再按 `account_id` 对两张表分别累加，将各自的汇总与输出对照。普通观察没有逐事件变更清单。

- **同和能隐藏改写。** 0、2 变成 1、1 时，同账户的笔数和总量都是 2。分到两个账户后，总量仍为 2，两个账户的用量都与原表不符。两次输出都正确汇总了直接来源。
- **首个失败行不能直接归因。** `second-only` 检查 E1 时发现 A1 的总量不符。E1 始终为 1，实际改值的是 E2，从 4 变成 1。E1 提供查找账户的键。只有核对两次取值后才能说哪笔变了。
- **相同结果可以有不同原因。** `already-all` 和 `unit-one-only` 中相应常量恰与原值相同。`balanced` 有两笔变化相互抵消。空表没有可检验的事件或组，计数与总和均为零。这几种未违反都不能说明任意输入已修复。

## 守恒什么时候适用

按[重放规则](../query/p4-concrete-target-replay-v0.3.md)和[现有局部注入测试](../../crates/axiom-ir/src/replay/tests_group.rs)，先检查已有输出组，首个聚合不符即返回 `group-aggregate`，不能由此声称执行了全局检查。逐组通过后才核对全局。注入遗漏零用量组的输出时，总用量不变，总笔数从 2 变成 1，触发 `global-aggregate`。缺少哪个键由行覆盖另查。这是人为构造的输出。

| 补充输入 | 守恒观察 | 还须核对 |
| --- | --- | --- |
| 上游映射越界、分组自身聚合越界 | 均为 `target-not-violated`，但 `ready=false`，原因分别为 `dependency`、`range`，没有逐组和全局结果 | 保证报告 `program-fault` |
| 复合键产生两组，容量为 1 | 就绪且逐组、全局均成立 | 同一节点的总定义性与键基数目标违反，保证报告程序故障 |
| 有组但聚合列表为空 | 就绪，两个标志均为真 | 空合取成立，未核对数值 |

## 修复键比较超限误报

[分组守恒查找](../../crates/axiom-ir/src/replay/group.rs)原先用 `.ok()?` 把键比较错误转成未匹配。正确输入也会得到“应有 0 笔，实际 1 笔”，同一实现的 `check_target_replay` 可再次接受该误报。现按 v0.3 传播求值阶段的 `ReplayError::ResourceLimit`，不输出部分观察。只有顺利查完仍无匹配键时才按空组处理。

用 `usage.rax` 的分组守恒目标、[示例预算](../../crates/axiom-ir/examples/rax/main.rs)和提供的输入重放。每次仅将一项预算减到实际用量以下一单位。

| 输入 | 比较次数 | 文本字节 | 旧误报对应账户 |
| --- | ---: | ---: | --- |
| [原样例](../../crates/axiom-ir/examples/rax/usage.json) | 11 → 10 | 56 → 55 | A2 |
| 只保留 E1 | 1 → 0 | 8 → 7 | A1 |

修复前保存这四份误报，修复后在相同短缺预算下分别重放和复核旧字节，均按对应资源报错。另四份默认预算或两项预算恰好够用的规范观察逐字节不变。跨版本字节对照在本机临时完成。常驻回归覆盖原样例、空聚合与复合键超容量，分别核对恰限和差一时的重放与复核。未修改语义、IR、P2、观察格式或 Evidence。

## 复跑与停止条件

[生成脚本](../../scripts/generate-p4b-group-vectors.py)保留原 21 组，增加 4 种输入各 3 份程序。[独立 Python 解释器](../../scripts/p4b_replay_semantics.py)与 Rust 在 33 组、338 项动态目标的结果正文上一致。其中特定于 AX-B03 的 9 × (9 + 12 + 12) = 297 项另经[文件入口](../../scripts/test-offline-review.py)对照。另核三份源码的 IR 和完整 P2，并逐份运行九组输入，退出码 0、1、2 各为 13、11、3 次。

```sh
cargo test -p radishaxiom-ir --lib --locked --offline -- replay::tests::group:: --nocapture
cargo build -p radishaxiom-ir --example offline_review --example rax --locked --offline
python3 -B scripts/test-offline-review.py target/debug/examples/offline_review
dir=$(mktemp -d)
python3 -B scripts/generate-p4b-group-vectors.py "$dir"
world="$dir/ax-b03-wrong-unit-sum-second-only.world.jcs"
target/debug/examples/offline_review replay \
  crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b03-wrong-unit-sum.jcs "$world" \
  --profile axiom-p4-map-filter-join-group-replay-v0.3 \
  --target sha256:68eaf44c6b424d13a7bb53d5c8597eb268602e96e6087e3acff22f3f35960e7c
target/debug/examples/rax run crates/axiom-ir/examples/rax/usage-wrong-unit-sum.rax "$world"
```

`offline_review` 的逐行诊断显示 E1 和 A1。末条 `rax run` 预期退出 1，显示 A1 应为 5、实际为 2，定位到第 43 行的 `sum(units)` 和第 38 行的 `1`。两种报告都未声称哪笔改值。第一条测试的 `second-only` 输出可以核对 E2 的变化。

对这两处常量改写，普通源码差异配合现有诊断足以定位待查表达式。Agent 可用跨账户输入区分候选，维护者可沿保证核对汇总范围。逐行来源只留在测试内，暂不增加通用追踪、机器语法或机器 CLI。未开展真人验收、正式模型试验、真实求解器执行或独立 Checker 复核。

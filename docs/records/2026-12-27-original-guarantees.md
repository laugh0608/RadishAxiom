---
maintenance: frozen
---

# 在同次预览的候选输出上复核原保证

2026-12-27，macOS arm64，Rust 1.97.1，Python 3.14.5。**仅限 Rust 测试与公开合成输入。** 复用候选已经算出的表，能在候选删除等式后查出原要求仍被违反。原命令、P4-B 观察、执行诊断和 Evidence 均未增加字段。

## 一个漏报和一个容易误读的通过

在[班次](../../crates/axiom-ir/src/replay/tests/original_guarantees/trips.rs)的 ABC 输入上，C 的发车时刻是 90，检票提前量是 8，提醒提前量是 12。误用检票提前量会把提醒算成 82。保留错误实现，只删提醒等式，候选就能通过自身保证。复核原保证仍定位 C 行、命中 C、规范子句 1、字段 `warn`，期望 78、实际 82。只用 AB 会丢失这条区别。

另一组保留完整候选表，让候选自身保证在尾行发生算术故障。该表仍满足原来的存在性保证。必须同时保留这两项事实，不能据后者宣称程序已修复。

## 对照结果

[Rust 矩阵](../../crates/axiom-ir/src/replay/tests/original_guarantees/cases.rs)沿用[七份程序和五组输入](2026-12-27-reference-changes.md)。与[独立 Python 解释和手算](../../scripts/test-reference-changes.py)对照，35 组一致。上面的删式漏报单独验证，不计入矩阵。

| 候选自身的结果 | 满足原保证 | 原保证为假 | 未执行 |
| --- | ---: | ---: | ---: |
| 通过 | 5 | 4 | 0 |
| 保证为假 | 0 | 21 | 0 |
| 前提排除 | 0 | 0 | 5 |

每组另做一次关闭试验的对照预览。两组的 265 项候选动态观察逐字节相同，观察用量、含诊断用量、执行首错和原有展示一致。按目标统计 `eval_nodes` 次数，试验组与对照组相等，前提排除时不执行转换。原预览仍为每个动态目标分别重放，复核未另跑一次候选。

## 取表和身份

[测试入口](../../crates/axiom-ir/src/replay/tests/original_guarantees.rs)针对提供世界的 MapFilterV0_1。在[重放](../../crates/axiom-ir/src/replay.rs)固定首个候选保证的观察和诊断后，消费这次引擎。输入、候选节点、端口、表和值池保持在一起。改用原 IR 的契约和原目标的契约标识，逐项建立新的行跟踪并调用保证求值。不得把原目标 ID 当成候选 P2 目标。

- [身份核对](../../crates/axiom-ir/src/replay/tests/original_guarantees/binding.rs)分别从两侧 P2 的契约目标、规范观察及 IR 核对完整保证集合。要求世界原字节、生成器、重放规则、接口、类型和标签一致，且全部字段公开。实现不同可以改变输出节点 ID。
- 每次调用独立解析 IR。只在本次调用内用引用身份排除另一引擎，即使输入和程序相同也拒绝。线程内暂存试验任务和附加结论，表和值索引不离开引擎。整份候选预览成功后再核对绑定，交换两条原保证结论会被拒绝。
- [拒绝与故障](../../crates/axiom-ir/src/replay/tests/original_guarantees/failures.rs)覆盖错换 IR、P2、目标、观察、输入、生成器及输出接口。重复键、空输入、任一侧前提排除、前提求值故障、候选程序故障、无保证目标及非公开声明均不交付复核结论。缺少候选保证目标时，本试验没有取表入口。
- 早先行的比较为假，尾行命中后执行越界减法，原保证结果为公式故障。改查不存在的键时按原式走缺行分支，不会执行该减法，也不补造命中值。

## 预算与接入判断

[预算对照](../../crates/axiom-ir/src/replay/tests/original_guarantees/isolation.rs)用两项原保证和一项候选保证。原式共享一份独立预算。两侧各有两项保证时另验仅从一次候选重放取表。

| ABC 双保证样例 | 本次用量 |
| --- | --- |
| 两侧 IR、P2、保证观察及一份输入 | 25,357 字节 |
| 类型项、表行、值单元 | 26、6、788 |
| 求值步、比较、整数最大位数、数字工作量 | 145、25、3、163 |
| 文本、位置、测试展示 | 41、119、158 字节 |

上表各额度恰限可交付，少一则整批撤回。复核 JSON 单件字节限额另验恰限与少一，值数和深度另验小限额拒绝。原预览和既有修改报告自己的额度不足仍按原规则报错。原件字节不等于所有中间分配或进程峰值，158 字节只含两行目标 ID 和结果。

**暂不接入正式 `offline_review compare`。** 建议下一步在测试内显式传递复核任务，替代线程内试验装置。核对完整报告的附加文字、原文保留、失败优先级和限额降级。结论仅限该次输入，不能据此判定全域等价、保证强弱或业务意图。

## 复跑

```sh
export RUSTUP_TOOLCHAIN=1.97.1-aarch64-apple-darwin
export CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true
cargo test --locked --offline -p radishaxiom-ir --lib replay::tests::original_guarantees -- --nocapture
cargo build --locked --offline -p radishaxiom-ir --example rax --example offline_review
bin=target/debug/examples
python3 -B scripts/test-reference-changes.py "$bin/rax" "$bin/offline_review"
python3 -B scripts/test-offline-review.py "$bin/offline_review"
```

---
maintenance: frozen
---

# 在完整修改对照报告后附加原保证复核

2026-12-27，macOS arm64，Rust 1.97.1，Python 3.14.5。沿用[同次预览试验](2026-12-27-original-guarantees.md)的公开合成班次。**建议下一步以默认关闭的选项接入仓内 `offline_review compare`，本次仅完成 Rust 测试。** 原命令、退出码、生成器声明、P4-B 观察和 Evidence 均未改变。

## 报告能说明什么

候选保留提醒计算错误，却删掉检查提醒的等式。它通过自身保证。追加段从原保证的目标和契约指回规范子句 `values[1]`，给出输入 C、用 `service` 查 C、命中输出 C、操作数 90 和 12、`warn` 应为 78 而实际为 82。用 AB 重试时原保证成立。两次结论分别只对当次输入有效。

[对照测试](../../crates/axiom-ir/src/replay/tests/original_guarantees/comparison.rs)保留范围说明、字段警告、两侧待求解项数和 [`explain_change` 全文](../../crates/axiom-ir/src/verification/explanation/change.rs)，包括已有的归因限制。附加段标明从哪个候选目标及观察取得表，按原 P2 顺序列出每项原保证。存在候选公式故障时另列对应候选目标。查不到可靠逐行解释时只报告原保证为假，不虚构命中行。

- [独立班次对照](../../scripts/test-reference-changes.py)沿用 30 次跨版本比较，另取原程序与自身的 5 份报告。35 份主报告均与实际命令标准输出逐字节相同。5 份复核成立，25 份为假，另 5 份候选前提拒绝，仅保留原文。
- 首轮对照在第一份报告的观察摘要处出现差异。[观察原件](../../crates/axiom-ir/src/replay/observe.rs)包含重放额度。试验改用[示例预算](../../crates/axiom-ir/examples/offline_review/limits.rs)与[入口源码](../../crates/axiom-ir/examples/offline_review/main.rs)的真实摘要，不改命令额度。按班次矩阵顺序在每份报告前写 8 字节大端长度，合并摘要为 `sha256:0d1de42ba12118eb9b1ddd692033b615c93d928bc442df80814cadd434d6bd57`。

## 任务与故障优先级

[单次预览](../../crates/axiom-ir/src/verification/preview.rs)显式传入逐目标诊断函数。[测试任务](../../crates/axiom-ir/src/replay/tests/original_guarantees.rs)独占原件与本次结果，线程内只计转换次数。只有首个候选保证的引擎提供表。后续保证同样逐项计费，在完整预览成功后及附加展示前核对两侧有序身份。

[优先级回归](../../crates/axiom-ir/src/replay/tests/original_guarantees/comparison/precedence.rs)复现了只核对首项会漏过的错绑。保持首项与两项目标 ID 不变，只改第二项重放行数上限，原先仍可附上旧结论。补齐全体观察核对后拒绝附加，保留新主报告。同一线程在 ABC 复核开始后插入普通预览及 AB 复核，两次结论互不干扰。

1. 原预览或原报告失败时只返回原错误。世界和生成器不一致、预览材料及主报告超限均不能被复核错误覆盖。
2. 候选程序故障时不使用部分表。重复键、空表、前提拒绝或求值失败、无保证目标、接口不兼容及非公开声明都不附加结论。
3. 原保证先在 A 为假，后在 C 发生减法故障，最终只报公式故障。两侧对调，候选公式故障与原保证成立并存。附加段撤回后仍保留主报告的候选故障。

## 双保证的输出预算

ABC、两项原保证、一项候选保证。原报告先用完整上限，附加段在独立缓冲区按 UTF-8 字节计费，受复核输出上限和报告剩余空间共同限制。

| 总上限 | 结果 |
| --- | --- |
| 14,868 字节 | 主报告超限，返回原错误 |
| 14,869 或 16,022 字节 | 仅返回 14,869 字节主报告 |
| 16,023 字节 | 完整保留主报告，追加 1,154 字节 |

复核输出限额单独降至 1,153 字节时也整段撤回。独立材料、解析、计算和展示预算的边界见[隔离测试](../../crates/axiom-ir/src/replay/tests/original_guarantees/isolation.rs)。取代上轮两行简表的完整附加段包括全部原保证和行诊断，材料仍为 25,357 字节。以上限额不代表进程内存峰值。

## 接入边界与复跑

测试仅模拟未传外部字段要求的单世界比较。正式接入前应确认选项与生成器身份变化，保留原有标签检查早于世界读取，核对显式要求、非公开字段、默认输出和退出码。改动入口会改变生成器摘要，届时须按新身份重建两侧观察。单次复核不改变归因，不判定契约强弱、全域等价或业务意图。

```sh
export RUSTUP_TOOLCHAIN=1.97.1-aarch64-apple-darwin
export CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true
cargo test --locked --offline -p radishaxiom-ir --lib replay::tests::original_guarantees -- --nocapture
cargo build --locked --offline -p radishaxiom-ir --example rax --example offline_review
bin=target/debug/examples
python3 -B scripts/test-reference-changes.py "$bin/rax" "$bin/offline_review" --check-rust-reports
```

最后一条命令在临时目录中收集实际输出，通过 `RADISHAXIOM_COMPARE_BASELINES` 传给指定 Rust 测试。普通单测不依赖外部进程输出。

---
maintenance: frozen
---

# 用原保证复核同次候选输出

2026-12-28，macOS arm64，Rust 1.97.1，Python 3.14.5。按[接入前审阅项](2026-12-27-closeout.md#compare)先核对生成器，再开放[仓内选项](../../crates/axiom-ir/guides/offline-review.md#original-guarantees)。`offline_review compare` 默认关闭这项复核。开启后，主报告先回答两侧各自发生了什么，附加段只回答这次候选输出是否满足原保证。

## A 生成器与兼容性

在 `0ca19c0df7cb7efdb96f0881e5b8366bd3bc2d80` 的独立副本保存旧入口和二进制，仅给 [main.rs](../../crates/axiom-ir/examples/offline_review/main.rs) 加一行注释再构建。`--help` 中的生成器声明随入口原字节变化。它不覆盖其他模块、依赖或编译器。保留这条既有身份规则，正式接入后以旧二进制再次对照。

| SHA-256 对象 | 接入前 | 接入后 |
| --- | --- | --- |
| 入口文件 | `6baca0c79e777583d7de3be165f508a57772d1f13f0f8a93966cb67724faca11` | `962feb65b1d0f8907b7ed95ef2c5feb4854c0febbc152cab132135c3ff1dcbb6` |
| 35 份默认主报告 | `0d1de42ba12118eb9b1ddd692033b615c93d928bc442df80814cadd434d6bd57` | `919e2fae108a62aff967f7355d4dd4fec8d638d6f17db7767ca8548f7be00645` |
| AX-B01 `correct` 单候选清单 | `cfec1ed19cf49cfe049b889d82d1bd204b2014d6762fbac7add612bd0bd5f31c` | `6203ae87ba7c413d3a1c1325d49ae273c32877ffd818a4a1347ce5d21b228492` |

班次按[候选与输入矩阵](../../crates/axiom-ir/src/replay/tests/original_guarantees/comparison.rs)顺序，每份标准输出前加 8 字节大端长度再连接。仅改注释和正式接入两轮，逐行差异均限生成器声明 35 处、观察摘要 545 处、字段来源推导摘要 210 处和空效果推导摘要 70 处。这里统计报告中出现的次数，包含重复展示的原侧。`inspect correct`、原 IR 缺失、世界缺失、要求敏感字段但漏标且世界缺失的输出和退出码均一致。`wrong-add` 的 `replay --reduce` 只改变生成器声明、原始及缩减观察摘要。

同一份 `orders.world.jcs` 下，13 项清单保留 IR、世界、P2、9 份查询摘要和 IR 结构项。变化包括生成器、9 项请求与相应本地观察、2 项字段来源及 1 项空效果材料。汇总只改变候选的生成器和清单摘要。新入口用旧清单时报清单不匹配，换成新清单配旧汇总时报汇总不匹配。成套重建后逐字节复核通过。历史记录按原版本解释，不重标旧观察。

## B 复核如何取得候选表

- [入口](../../crates/axiom-ir/examples/offline_review/main.rs)仅在 `compare` 接受一次 `--check-original-guarantees`。先核对两侧外部字段要求，再读世界。未开启时走普通预览。主报告的错误和退出码优先。
- [单次预览](../../crates/axiom-ir/src/verification/preview.rs)固定同一世界与生成器。[复核任务](../../crates/axiom-ir/src/replay/original_guarantees.rs)在首个候选保证的观察和诊断确定后复用该引擎的完整表，依原 P2 顺序求各项保证。开启与关闭的候选转换次数相同。
- [绑定核对](../../crates/axiom-ir/src/replay/original_guarantees/binding.rs)覆盖两侧全部保证，逐项核对 IR、P2、目标、契约、世界、规则、语义与观察。缺少保证目标、材料不全、接口或类型不同、非公开字段、无输入行、前提未通过或候选程序求值失败均不附加。两侧公式故障分别说明。
- [复核材料](../../crates/axiom-ir/examples/offline_review/limits.rs)合计限 1 MiB，计双方 IR、P2、保证观察和同一份世界。原保证共用一份独立重放预算。[附加段](../../crates/axiom-ir/src/replay/original_guarantees/section.rs)使用 1 MiB 报告的剩余空间。无附加段不代表通过。

## C 合成回归能说明什么

[班次进程对照](../../scripts/test-reference-changes.py)保留 265 项动态观察的独立期望。在新生成器下，35 份默认主报告都是开启选项后输出的逐字节前缀。5 份满足、25 份违反、5 份候选前提排除并保留原文。四组仅检查存在性就通过的输出仍违反原保证。

另从错绑候选删掉提醒等式。ABC 和 AB 均满足候选自身保证。ABC 上按 `service` 查 C，原子句 `values[1]` 要求 `warn` 为 90 − 12 = 78，实际为 82。AB 满足原保证。只看 AB 会漏掉区分输入，主报告仍保留原有归因限制。

[库存与保护回归](../../scripts/offline_review_original.py)中，`fixed` 恢复 A，`weak` 未满足原保证并指向缺失的 A，`narrow` 与前提故障不附加。两侧分别漏标时均在读入世界前拒绝，非公开字段仍仅列结构差异。重复、错位及其他命令使用开关均拒绝。

[双保证样例](../../crates/axiom-ir/src/replay/tests/original_guarantees/comparison.rs)主报告 14,869 字节，附加段 1,154 字节。16,023 字节可完整交付，少 1 字节仅保留主报告。主报告限额再低于 14,869 字节时返回原错误。[交叉核对](../../crates/axiom-ir/src/replay/tests/original_guarantees/binding.rs)只换生成器，两项目标不变，每份观察都变化，旧结果不能复用。

## D 复跑与停止线

在仓根使用已锁定的工具链。本轮测试配置为 `opt-level=1`，保留调试断言和溢出检查。

```sh
export CARGO_PROFILE_TEST_OPT_LEVEL=1
export CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true
export CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true
cargo build -p radishaxiom-ir --locked --offline --example offline_review --example rax
bin="${CARGO_TARGET_DIR:-target}/debug/examples"
python3 -B scripts/test-reference-changes.py "$bin/rax" "$bin/offline_review" --check-rust-reports
python3 -B scripts/test-offline-review.py "$bin/offline_review"
cargo test -p radishaxiom-ir --lib --locked --offline replay::tests::original_guarantees -- --nocapture
```

跨版本验证在旧副本和本次工作树分别运行首条构建命令。将 `previous` 指向旧副本的 `offline_review` 绝对路径，以下命令的前两次 `--check` 应分别以退出码 1 拒绝，最后一次为 0。

```sh
files=$(mktemp -d)
world=crates/axiom-ir/examples/offline_review/orders.world.jcs
ir=crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b01-correct.jcs
review="$bin/offline_review"
for mode in manifest summary
do
  "$previous" batch "$world" "$ir" "--$mode" > "$files/old-$mode"
  "$review" batch "$world" "$ir" "--$mode" > "$files/new-$mode"
done
"$review" batch "$world" "$ir" --check "$files/old-summary" "$files/old-manifest"
"$review" batch "$world" "$ir" --check "$files/old-summary" "$files/new-manifest"
"$review" batch "$world" "$ir" --check "$files/new-summary" "$files/new-manifest"
```

本机格式检查、全工作区 Clippy、994 项工作区测试及 3 项文档测试通过。21 项原保证专项包含在工作区总数内。两项显式导出测试按默认设置忽略。完整离线进程回归覆盖十二个候选、144 项义务定位、27 份离线请求、35 组双世界输入和库存 37 项观察等。

本轮只核对本机合成材料。未新增自动归因，未改变语义、P2、P4-B 观察格式、缩减、Evidence 或五态。未验证真人定位效果，未调用真实求解器或获得独立证明。AX-B01 的两级出口保持不变。

<a id="checker"></a>

## 独立仓库的交接基线

同期 RadishAxiomChecker `dev` 在 `c9883298be208b68813a87b78bd3cf83216319fd`，`source-identity/checker-source-v0.1.jcs` 含 765 项，文件 SHA-256 为 `cdff03e040c41dc7e2b65df20e545da0b877d4e549ff9306b8ea9ac50a416f14`。这是 Checker 的源码清单，与本仓示例入口的生成器声明各自独立。[既有跨仓对照](2026-12-25-ax-b01-launch.md)仍按当时的身份解释。本轮未用新清单重新绑定旧制品或重跑真实独立验收。

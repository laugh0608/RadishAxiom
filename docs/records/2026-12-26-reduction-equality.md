---
maintenance: frozen
---

# 删行后保留同一个失败等式

2026-12-26，主仓基线 `ba1fc03`，macOS arm64，Rust 1.97.1。仅用公开合成输入。接续[失败等式与手工拆行](2026-12-26-lighting-equality.md)。

**分组反例修正后会保留支撑原失败的事件。排练单的直接整数减法合取已接入本机诊断和缩减。** 同一输入下，诊断与无诊断重放的规范观察字节相同。换输入必须重建观察，另核对原始逐行诊断。没有全局最小性或全域正确性结论。

## 同一键和数值也可能换了等式

[计数、求和回归](../../crates/axiom-ir/src/replay/tests_group_reduction.rs)沿用[用量汇总](../../crates/axiom-ir/examples/rax/usage.rax)的实现，把保证替换为同一字段的两个等式。当前账户的输出分别与 A2、A3 的聚合值比较。源码刻意先写 A3，规范合取先比较 A2。E1 到 E6 的账户依次为 A1、A2、A2、A3、A3、A4，每笔用量为 1。

| 输入 | A1 实际 | A2 期望 | A3 期望 | E1 的首个失败子句 |
| --- | ---: | ---: | ---: | --- |
| 全六行 | 1 | 2 | 2 | `values[0]`，A2 |
| 旧缩减保留 E1、E3、E4、E5 | 1 | 1 | 2 | `values[1]`，A3 |
| 修正后保留 E1、E2、E3 | 1 | 2 | 0 | `values[0]`，A2 |

全表 E1 和 E6 各错两式。旧路径误删 E2 后，E1 上的 A2 比较通过，A3 比较仍失败。输入键、输出字段、聚合种类、期望 2、实际 1，连规范 `result_bytes()` 都相同。原有诊断路径只写到了 `and`。

修正后，两版各验全部 64 个子集（含空表和原表），仅包含 E1、E2、E3 的 8 个子集与原诊断相同。自动扫描首轮 6 次，末轮 3 次。用修正后的 `offline_review` 另重放上轮六行输入与旧四行缩减件，分别显示下标 0 和 1，各自的原始观察摘要仍与旧记录一致。

## 首个失败子句与最后一次比较

[求值器](../../crates/axiom-ir/src/replay/engine.rs)在顶层输入行查找命中分支的合取首次变为假时，单独记录当前直接子句。后续行和子句仍照常求值，程序或公式故障优先。[行记录](../../crates/axiom-ir/src/replay/diagnosis.rs)将它与表对照的末次事件分开。首错是非等式时保留未知，非等式通过后仍可定位后面的分组聚合失败。

[输出查找诊断](../../crates/axiom-ir/src/replay/diagnosis/output_lookup.rs)只在同一次求值中按引用找回子句。跨重放用相同义务、契约、路径及规范 `values[i]` 下标识别该比较。仓内 `RowViolation` 增加 `conjunct_index`，非合取为 `None`。该字段随完整诊断比较，覆盖[每次试删](../../crates/axiom-ir/src/replay/reduction.rs)、[跨轮和末轮复核](../../crates/axiom-ir/src/verification/explanation/direct.rs)。规范位置无法直接代替源码行列。

排练单要求公开声明、直接输入映射、同名单文本主键、按键查输出、缺行分支为假。命中分支的每条合取子句都须直接比较输出整数字段与外层输入行两个字段之差。另验两种嵌套查找。其一在两个时长等式之间插入通过的查找，旧试读会改报后面的 `rise`。其二删掉 B 前后 A 的首错从 `fall` 换成 `active`，旧试读却始终报告 `fall`。现在均在测试中核对内部首错，普通诊断不给出不受支持的详情，试删 0 次。

## 排练单双行核对

[删行回归](../../crates/axiom-ir/src/replay/diagnosis/lighting/reduction.rs)对有序键 A、B 各枚举 56 种合法刻度，按输入独立计算两段差值，逐次核对首个失败键、字段、规范子句下标、期望与实际。缩减后检查输入原行字节、完整逐行诊断和同目标观察重建。

| 实现 | 未违反 | 违例并缩到原失败行 | 其中两行均失败 | 其中两行各错两式 |
| --- | ---: | ---: | ---: | ---: |
| 原件的 fall 用 last − first | 441 | 2,695 | 1,225 | 0 |
| E 的 fall 直接取 peak | 36 | 3,100 | 2,500 | 0 |
| 双错版沿用原件，rise 直接取 peak | 36 | 3,100 | 2,500 | 400 |
| 合计 | 513 | 8,895 | 6,225 | 400 |

另验前后插入通过行、两行除键外同值、同一字段上两条减法连操作数值都相同。[定位测试](../../crates/axiom-ir/src/replay/diagnosis/lighting.rs)保留拆行、换边、子句顺序、非公开声明、拒绝、故障和预算对照。步数、值单元、文本字节恰限通过，逐项少一时无诊断重放仍可完成，普通诊断和预览均返回诊断阶段的资源错误。

## 复跑

在仓库根目录运行。进程回归核对完整 P2、原六版的 192 项动态观察、E 的 7 项及双错和嵌套的 28 项。原件与 E 的混合输入均只留下 L2，分别报告 `fall` 应为 3，实际为 4 或 2。失败时没有成功输出。

```sh
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- replay::diagnosis::lighting:: replay::tests::group::reduction::
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --locked --offline --example rax --example offline_review
bin="${CARGO_TARGET_DIR:-target}/debug/examples"
python3 -B scripts/test-lighting-review.py "$bin/rax" "$bin/offline_review"
python3 -B scripts/test-offline-review.py "$bin/offline_review"
```

本次只涉及仓内解释、用法和自动回归。未改语义、IR、P2、规范观察或 Evidence 格式，未启动求解器、独立 Checker、真人验收或正式模型实验。

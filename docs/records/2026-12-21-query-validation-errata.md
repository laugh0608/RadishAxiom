---
maintenance: frozen
---

# P3 连接查询与原容量尺寸勘误

复核基线为 `35ec6da`，环境为 macOS arm64、Rust `1.97.1`、离线锁定依赖、测试优化等级 1，调试断言和溢出检查均开启。以下结论补充原记录，保留原规则、判定、查询字节及旧拒绝向量。

<a id="join"></a>

## 连接查询的比较分母

[12 月 20 日验收记录](2026-12-20-p3-lookup-join-query-validation.md)列出 24 份，与基线复跑不符。以下更正适用于当前可复现的导出，不能倒推历史进程的输出。按[逐目标清单](2026-12-21-join-sample.tsv)复核，30 个目标导出 30 份查询，其中 27 种查询原字节。按目标计数，不能把相同正文的不同义务合并。

| 合成输入组 | 查询数 | 每份预选输入数 | 实际比较 |
| --- | ---: | ---: | ---: |
| AX-B02 三候选，容量 2 | 12 | 8 | 96 |
| D2 匹配及算术可达性 | 4 | 5 | 20 |
| 双上游 map 故障 | 11 | 3 | 33 |
| 复合键与 Option | 3 | 4 | 12 |
| 合计 | 30 | — | 161 |

独立 IR 解释与导出的 SMT 公式在这 161 次比较中一致，公式真 21 次、假 140 次。真值表示公式求值结果。此次使用预选世界，未覆盖[冻结规则](../query/map-filter-join-query-v0.1.md#严格检查与独立验收)和[审阅 J5](../query/p3-lookup-join-query-review.md)要求的全小域赋值。不得将这一批计为穷举通过、实际求解、独立证明或 P4-A 接入。[ADR 0038](../adr/0038-p3-lookup-join-query-encoding.md)的编码选择保持。

<a id="capacity"></a>

## 1 MiB 边界和归因

[原容量逐项核对](2026-12-21-query-sizes.tsv)以义务 ID 区分同候选同类多目标。27 项与 [AX-B02 原表](2026-12-20-p3-lookup-join-query-validation.md)及 [AX-B04 原表](2026-12-20-ax-b04-dual-world-preview-and-query-size.md)的字节数一致。以下换算取 1 KiB = 1,024 B，1 MiB = 1,048,576 B。

| 原容量单世界查询 | 份数 | 字节范围 | 仅按 stdin 尺寸判断 |
| --- | ---: | ---: | --- |
| AX-B02 join v0.1 | 12 | 1,218,152–2,805,206 | 全部超限，另有 profile 不匹配 |
| AX-B04 v0.5 其余目标 | 12 | 258,664–724,056 | 限内，约 252.6–707.1 KiB |
| AX-B04 v0.5 `contract-guarantee` | 3 | 1,485,408–1,492,145 | 约 1.42 MiB，超出 426.6–433.2 KiB |

[连接审阅 J3](../query/p3-lookup-join-query-review.md)中的 1.49 MiB 误用了十进制换算。AX-B04 表后说明的尺寸区间和容量归因也应以此处为准。[AX-B01 尺寸审阅](../query/ax-b01-query-size-review.md)与[迁移后输入](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/)均可复核声明容量。B01、B04 各有一个输入接口，输入和输出表类型的声明容量均为 100，不能用“B01 为 50 × 50，所以 B04 扩大四倍”解释差异。需分解具体编码项才能量化成因。尺寸达标也不授予执行资格，本表不含双世界查询。

## 复查方法

在空的临时 `TMPDIR` 中运行以下命令，第二行指向本次测试导出目录。

```sh
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- query::tests::join:: ax_b04_original_capacity_local_dual_preview_and_stdin_size_audit
python3 -B scripts/check-p3-join-semantics.py verify "$TMPDIR"/radishaxiom-p3-join-semantics-*
```

[导出与 B02 尺寸测试](../../crates/axiom-ir/src/query/tests/join.rs)和 [B04 尺寸测试](../../crates/axiom-ir/src/verification/tests/dual_world.rs)的原断言核对预算和数量。逐项目录来自同提交隔离副本，在两处尺寸审计循环仅追加候选、义务 ID、种类及查询字节长度日志，保持断言不变。比对原表时同名多目标按长度多重集核对。合成材料之外没有执行 solver 或 Checker。

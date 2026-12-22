---
maintenance: frozen
---

# P3 连接查询的容量 3、筛选容量与拒绝边界

基于 `57cc7b6` 的 Rust 实现与既有 [Python 解释器](../../scripts/check-p3-join-semantics.py)，在 macOS arm64 补验一张合成图。[连接规则](../query/map-filter-join-query-v0.1.md)保持原样。下列计数与[容量 2 对照](2026-12-21-p3-join-cap2.md)分开。

## 先核对哪些容量合法

[IR v0.2](../ir/axiom-ir-v0.2.md#lookup_join)规定连接输出容量等于左容量。[节点检查](../../crates/axiom-ir/src/nodes/typing.rs)允许筛选缩小容量。两个输入均为 3，分别构造连接输出为 2 和 4 的负例，重新计算类型及节点身份。两份文档均在严格读取时以 `CapacityMismatch` 拒绝，路径精确指向该连接的 `/nodes/{index}/definition/table_type`。未为这两份输入生成查询。

合法图用容量 3 的 `lookup_join` 按文本字段 `k` 匹配，保留左主键，计算 `z = x + y`，三个整数字段范围均为 0 至 5。唯一输出是后接的恒真 `filter`，容量 2。用同一份输入区分连接失败、逐行算术越界和下游容量失败。图中没有前提与保证。

## 比较范围与归因

两表各含三个有序槽，主键为槽位编号的文本。左右活动掩码各取 8 种。左连接键序列固定为 AAB，右侧取 AAA、AAB、ABB、BBB。每侧所有槽共用一个操作数，左右独立从 0、5 中选择。共 `8 × 8 × 4 × 2 × 2 = 1,024` 份配置，包含稀疏槽和空表。另将左、右主键分别改成重复，或令左值为 −1、右值为 6，形成 4 份 WF 负例。

| 配置 | 份数 | 违反的目标 |
| --- | ---: | --- |
| 转换成功 | 284 | 无 |
| 只有零匹配或多匹配故障 | 630 | 连接和筛选的 totality |
| 只有唯一匹配行算术越界 | 56 | 两个 totality 及连接的 numeric-range |
| 唯一匹配行越界，另有其他行匹配失败 | 42 | 两个 totality 及连接的 numeric-range |
| 连接成功，筛选保留三行超过容量 | 12 | 筛选的 totality 与 key-cardinality |
| WF 不满足 | 4 | 所有最终查询均为假 |

- 1,536 个活动左槽中，匹配 0、1、2、3 行的次数分别为 720、528、240、48。D2 仅在唯一匹配行检查算术范围。42 份混合故障中，其他行失败没有遮蔽该行越界。
- 连接失败时，筛选的来源失败，`Ready` 为假。筛选自身超限时，`Ready` 仍为真，按[容量前候选](../query/map-filter-query-v0.3.md)核对实际三行。[双向行覆盖](../query/map-filter-query-v0.4.md)仍成立。脚本直接核对具体解释器的 `Ready`，对 Rust 编码只核对导出 SMT 的最终断言，未读取其内部中间项。
- 七份查询逐目标核对共 `1,028 × 7 = 7,196` 次，直接 IR 解释、独立条件判断与 SMT 求值一致。连接和筛选的 totality 分别为真 728、740 次，连接 numeric-range 为真 98 次，筛选 key-cardinality 为真 12 次。连接 key-cardinality 和双方 row-coverage 均为假。总计 1,578 真、5,618 假。

## 复跑与限制

在仓库根目录使用已安装的 Rust `1.97.1-aarch64-apple-darwin` 与启用断言的 Python 运行。

```sh
python3 -B scripts/review-p3-join-boundaries.py
```

[脚本](../../scripts/review-p3-join-boundaries.py)在独立临时副本加载[测试导出模块](../../scripts/review-p3-join-boundaries.rs)，以 `cargo test --locked --offline` 精确运行单项测试。按 P2 义务 ID 核对真实 `encode_query` 导出、`check_query` 重建、符号清单和 Python 独立生成的目标集合。复跑通过，未使用 solver。

本组只枚举上述配置。未遍历容量 3 的全部原始符号赋值、逐行独立取值、其他键排列、复合键、Option 或全部上游故障。没有给非法连接构造超限反例，未关闭 [J5 全小域验收](../query/verification-coverage.md#j5)，不产生 Evidence 或普遍等价证明。

---
maintenance: frozen
---

# P4-A 原容量标量输入与合成世界恢复

2026-12-21 在 macOS arm64、主仓 `8302e6c` 的实现上复验。**同一候选的每份查询都保留整套自由标量，含未活动槽和未读列。** 可规划请求的 12 个 B04 目标都从相同标量赋值恢复了预期世界和 Text 类。其余 15 个目标在规划阶段拒绝，仅核对 P3 导出及 Python 离线恢复。

## 查询、声明与请求

[Rust 探针](../../scripts/review-p4-scalar-worlds.rs)从原容量 100 的六个[迁移输入](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/)重建 P2。按[原容量清单](2026-12-21-p3-capacity.tsv)的义务 ID 重跑 27 份 `encode_query`，逐项匹配查询原始摘要、字节数和自由符号数。下表的“未引用”指同一候选的全部查询在自由声明以外都没有引用的符号，包含适用的字面量。字节数是合成 `sparse.stdout` 的大小。

| 候选 | 查询数 | 自由符号 | 未引用 | 稀疏帧字节 | 可规划请求 |
| --- | ---: | ---: | ---: | ---: | ---: |
| B02 correct | 4 | 801 | 201 | 26,726 | 0 |
| B02 wrong-constant-tier | 4 | 801 | 201 | 26,726 | 0 |
| B02 wrong-region-join | 4 | 801 | 1 | 26,726 | 0 |
| B04 correct | 4 | 601 | 200 | 19,330 | 3 |
| B04 wrong-sensitive-filter | 7 | 602 | 100 | 19,364 | 6 |
| B04 wrong-sensitive-priority | 4 | 602 | 100 | 19,364 | 3 |

- B02 两个输入接口，每槽一个活动位、三个字段，另有空串字面量。12 份 join v0.1 交给现有紧凑 [P4-A 请求入口](../../crates/axiom-ir/src/solver/request.rs)，均先报 `ProfileMismatch`。
- B04 一个输入接口，每槽一个活动位、五个字段。三个候选均有空串，两个错误候选还各有一个非空 Text 字面量。15 份 map / filter v0.5 单世界查询中三个保证目标超出 1 MiB，均报请求阶段 `StdinBytes`。未生成双世界查询。
- [Python 探针](../../scripts/review-p4-scalar-worlds.py)核对实际 SMT 声明顺序、名称和 sort，再按导出的 origin 还原字面量和 IR 输入槽顺序，交给[既有独立读取器](../../scripts/check-p4a-model-world.py)重建布局。此步骤依赖真实名称与 origin 的映射，没有独立复算紧凑命名算法。12 份可规划请求另逐字节核对完整符号清单、零参派生名与 sort、布局及其 IR 与查询摘要。

## 合成标量对照

稀疏帧只激活每个接口从零起算的 2、97 号槽。第 2 槽的主键属于新 Text 类，第 97 槽的键锚定空串。恢复后空串键排在前面。未活动槽的枚举索引取 99，Text 共用一个专属原子。这个原子在完整符号序中占用第 0 个无字面量类，输出只含活动字段引用的第 1、2 类。两个 B04 错误候选的活动字段还核对非空字面量的原值。全部内容来自合成输入。

每个候选对照五份正例。稀疏帧、定义逆序帧和 Text 原子统一重命名帧恢复的世界与类表逐字节相同。全未活动帧保留空接口，类表为空。第五帧只改活动槽中的 B02 `orders.region` 或 B04 `tickets.internal_note`，世界应改变。除按区域连接的 B02 错误候选外，另外五案的该字段未被任何目标读取。对每个可用请求，五份合成响应的候选摘要各不相同。

| 拒绝组 | Python 按候选计 | Rust 按可用请求计 |
| --- | ---: | ---: |
| 每案八项，包括遗漏空串、活动位、未活动叶、主键，未活动叶错 sort、重复定义、活动枚举越界、重复主键 | 48 | 96 |
| 遗漏未引用的活动列 | 5 | 12 |
| 遗漏非空字面量，或将它与空串合到同一类 | 4 | 18 |
| 合计 | 57 | 126 |

Python 共核对 30 个正例、57 个拒绝。Rust 对 12 个请求调用现有 [parse_solver_response](../../crates/axiom-ir/src/solver/protocol.rs) 与 [decode_model_world](../../crates/axiom-ir/src/solver/world.rs)，60 个正例的世界和类表与 Python 一致，126 个负例按预期原因拒绝。两组复用相同合成标量，分母不可相加。

## 复跑与适用范围

在主仓根目录运行，使用已安装的 `1.97.1-aarch64-apple-darwin`。脚本在[独立临时副本](../../scripts/p3_review_workspace.py)离线锁定构建，优化等级 1，调试断言与溢出检查开启。Rust 探针仅调用公开 API，脚本结束后临时副本自动清理。

```sh
python3 -B scripts/review-p4-scalar-worlds.py
```

如需复用合成帧，可追加 `--export` 并指定尚不存在的子目录。每个候选导出 `ir.jcs`、`manifest.json`、`symbols.json`、`layout.json`、`sparse.stdout`、`world.json`、`text-classes.json`。其中清单仅记录各目标及规划结果，布局和符号文件仅含输入数组与自由项。对照函数 `check_export(candidate_dir, stdout)` 只消费本组已知合成标量帧，核对世界和类表原字节。

本轮没有读取真实 solver 响应。工具身份、退出码、完整流和 `sat` 标记均为合成条件，未检验赋值是否满足目标、前置条件或 P4-B 重放要求。未涉及 Option、零容量、复合主键、带参数函数的生产解析或真实资源校准。[模型接入条件](../query/high-capacity-model-review.md)仍需单独审阅。本记录不授予 P4-A 新配对、执行许可或 Evidence 状态。

---
maintenance: frozen
---

# 架构与能力缺口审阅

2026-12-22，主仓 `329bbba`，独立 Checker `288eb49`。本次按[产品工作流](../product-definition.md#维护者如何审阅一次修正)审阅从编写候选、检查与修正，到真实验证、执行、独立复核和反馈的全过程。下文记录当日依据。后续交付标准见[横向开发路线](../development-plan.md#horizontal)，顺位和暂停条件见[当前状态](../status/current.md#下一步)。

**最值得先补的是开发者从文件进入现有组件的路径。** 四题十二个候选都能派生义务。订单修正能解释具体输入上的差异，但复现要调用内部测试，换一份候选或输入还要了解测试助手。维护者需要能直接查看原条件、改动和剩余缺口。这个需求可以在实际求解受阻时独立推进。

## 从使用者问题查到实现

| 要回答的问题 | 已有依据 | 缺口及其影响 |
| --- | --- | --- |
| 程序怎样表达 | [有键有限表语义](../semantics/keyed-finite-table-semantics-v0.2.md)、[IR v0.2](../ir/axiom-ir-v0.2.md)和[四题三种写法](../research/surface-syntax-examples.md)已能对照前提、保证、实现与标签 | `.rax` 仍为纸面候选。缺从声明构造有身份的 IR、回读原条件和定位误译的端到端样例。不能靠通过类型检查判断译对了 |
| 输入是否可信、程序是否可读 | [P0](../adr/0007-first-verification-first-compilation-pipeline.md#决策)有调用契约。[P1](../../crates/axiom-ir/src/document.rs)区分规范化与严格读取，检查结构、类型、图和身份。[迁移](../ir/ir-v0.1-to-v0.2-migration.md)有独立路径 | 还没有完整生产 invocation。`normalize_document` 不补内容 ID。面向已有规范文件的工具宜走严格入口，保留非规范字节、结构拒绝与资源不足的区别 |
| 工具检查了哪些条件 | [P2](../../crates/axiom-ir/src/obligations.rs)生成完整义务集，含精确 ID 和定义。[四题回归](../../crates/axiom-ir/tests/obligations.rs)覆盖义务族 | 尚缺从任一候选文件直接查看检查对象、来源与未覆盖范围的共同入口。存在义务不代表有对应查询或结论 |
| 哪些目标可以求解 | [P3 与 P4-A](../query/verification-coverage.md#四题矩阵)已有分版本编码、拒绝、请求及模型解析。[结构材料](../../crates/axiom-ir/guides/obligations-and-queries.md)单独生成 | 连接缺请求配对，分组和双世界各缺相应查询。实际后端结果仍缺。用户需要看到停止阶段和原因，不能把没有请求解释成没有问题 |
| 哪一行错了，修改是否有效 | [P4-B](../../crates/axiom-ir/src/replay.rs)支持直接输入下的分版本重放与缩减。[修正对照](../../crates/axiom-ir/src/verification/explanation/change.rs)可区分前提、保证、类型、接口和实现变化 | 订单逐行表和手算辅助代码在[测试](../../crates/axiom-ir/src/verification/tests/explanation/orders.rs)中。缺可换输入的操作路径与无提示试读。业务意图仍由任务所有者判断 |
| 能否执行目标并核对输出 | [P5](2026-11-07-ax-b01-p5-darwin-release-review.md)有限定夹具、封套及回执验收。[P6–P8](../axiom-pipeline-first-slice-dependency-review.md)明确门控、执行与黄金比较 | P6 关闭，P7 宿主硬限待验，P8 缺真实目标输出。直接输入重放不能代替 Node 运行或黄金比较 |
| 谁复核结果 | [Evidence 候选与迁移](../evidence/README.md)、[独立交换](../adr/0008-independent-checker-isolation-and-artifact-exchange.md)及[合成首题](2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)提供有限检查 | 第一出口缺同一份实际 Evidence 和独立回执。P9 全链还缺真实 attempts、失败及恢复历史。主仓严格重建、依赖后端声明、独立证明分别计量 |
| 能否交付与评价 | [运行时](../runtime/README.md)已有内部安装、存储和结果消费组件。[实验](2026-12-20-agent-experiment-offline-assembly.md)已有 48 组离线装配 | Darwin policy 0.3 仍未产品化，激活数为 0。72 个正式 trial 缺执行锁。[库存试读](2026-12-19-stock-review.md#维护者体验)仅支持提示下的局部识别，不能外推到独立使用或 Agent 收益 |

## 实现依赖与可复用路径

`cargo metadata` 核到[七个 workspace 成员](../../Cargo.toml)。以下按调用方向划分。Cargo 声明含条件依赖，未据此推断跨平台运行资格。

| 责任 | 现有模块和边界 | 对下一步的约束 |
| --- | --- | --- |
| 语言核心与本机检查 | [axiom-ir](../../crates/axiom-ir/src/lib.rs) 仅依赖 [digest](../../crates/digest/README.md)。已有 IR、义务、重放、预览、解释、夹具和限定 Evidence 读回 | 先在该 crate 的 example 内组合现有接口。入参、预算和展示留在边缘，不让核心依赖命令行或宿主 |
| 求解诊断与监督 | [solver-diagnostic-host](../../crates/solver-diagnostic-host/Cargo.toml) 消费 IR、摘要和 [solver-supervision-core](../../crates/solver-supervision-core/README.md)。[solver-bootstrap-linux](../../crates/solver-bootstrap-linux/Cargo.toml) 提供专用启动能力 | 唯一声明的 bin 是 `axiom-linux-channel-init`。本机审阅无须接入这个启动器，不能新增隐式求解或 PATH 回退 |
| Checker 产品运行 | [checker-runtime](../../crates/checker-runtime/Cargo.toml) 与 [Darwin store](../../crates/checker-runtime-darwin-store/Cargo.toml) 承担制品、持久化和运行边界。独立语义复核位于 [Go 分仓](https://github.com/laugh0608/RadishAxiomChecker/blob/dev/docs/status/current.md) | 不把 Checker 实现嵌进编译器。交接按同摘要离线包，安装、资格复核与激活另验 |

现有 [IR 示例](../../crates/axiom-ir/examples/)分别做查询压缩输入导出、尺寸检查和 P5 夹具记录。检查与对照可以共用文档身份和完整 P2，具体输入重放、请求准备及独立复核各有自己的入口条件。

下图按材料流向分开现有内部能力和未通的环节。两条分支都从同一份规范 IR 和完整义务集出发。直接输入由调用方给定，不能改标成求解器发现的反例。

```text
候选 IR → 严格读取与身份核对 → 完整 P2
    ├─ 直接输入 → 按版本重放指定目标 → 定位、缩减、比较修正
    └─ 验证计划 → 结构材料 + 待求解请求 ── 首题离线交接到此
                             ↓ 缺合格宿主与实际结果
                 结果归类、模型重放与来源核对
                             ↓ 缺完整 Evidence
                 同摘要独立复核 → 首题第一出口
```

生产路径另有 P0 调用预检。涉及目标执行时，P4 与 P5 共同约束 P6，后续还有 P7–P9。操作界面可以共用，材料身份和验收出口不能合并。

| 候选组 | 三份候选的 P2 项数 | 可直接利用的路径 | 需向用户说明的限制 |
| --- | --- | --- | --- |
| B01 结算订单 | 13 / 13 / 13 | [单世界预览](../../crates/axiom-ir/src/verification/preview.rs)可不带计划。另有[整批交接](2026-12-20-offline-verification-batch.md) | 每份 4 项结构支持与 9 项动态目标。具体观察、计划中的请求、实际结果三者分开，`backend_result` 仍为 `missing` |
| B02 客户连接 | 8 / 8 / 8 | [join 重放](2026-12-20-p4b-lookup-join-validation.md)能区分未命中、多匹配和错值 | 原 12 份查询全超限，现有 P4-A 先拒绝版本。不可塞进 B01 批次 |
| B03 分组汇总 | 14 / 17 / 17 | [group 重放](2026-12-20-p4b-group-validation.md)区分直接来源守恒与原输入上的保证 | group 覆盖和守恒分别追溯。没有对应的生产求解请求 |
| B04 工单导出 | 10 / 13 / 10 | [双世界预览](../../crates/axiom-ir/src/verification/dual_world.rs)分开核对左右单世界与非干扰 | 单世界 15 项中 3 项保证超限。双世界只做具体重放，不能用逐行保证代替非干扰 |

逐一核对[迁移 IR](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/)的原始字节摘要和 [P2 原件](../../contracts/ir-derived-obligations-v0.2/sets/)的 `ir_artifact`。十二份集合合计 144 项，按候选计数。`preview_verification` 内部指定 `MapFilterV0_1`，其支持范围小于四题 P2 和所有重放入口的并集。

## 为什么暂停八个索引目标

从 `2962ca2` 到 `329bbba` 的四次提交集中于离线查询试验，`crates/*/src` 没有改动。试验厘清了尺寸和故障传播，但[新模型配对](../query/uf-pairing-review.md)仍缺函数文法、来源、资源及真实工具校准。再压缩已在限内的八份正文，不能解锁首题真实结果。

按候选和完整义务 ID 将[六批试验](../query/high-capacity-index-review.md#完整查询试验)的容量 100 行与[原查询表](2026-12-21-p3-capacity.tsv)逐项连接，核对原字节数、摘要和各自 P2。已有 19 / 27 项，B02 为 12 / 12，B04 为 7 / 15。下列是差集，单元格为**旧查询字节数**，均在 1 MiB 内，且[旧配对可规划](2026-12-21-p4-scalar-worlds.md)。这些数字不表示新索引已试验或求解已完成。

| AX-B04 候选 | 节点 | `key-cardinality` | `row-coverage` |
| --- | --- | ---: | ---: |
| `correct` | map | 448,514 | 724,010 |
| `wrong-sensitive-filter` | filter | 485,448 | 718,360 |
| `wrong-sensitive-filter` | map | 485,468 | 720,609 |
| `wrong-sensitive-priority` | map | 448,560 | 724,056 |

暂停仅覆盖表内八项的新增索引试验，已有回归、生产拒绝和四题长期范围保留。该分母与 B01 三候选的 27 份请求独立。

## 本轮复核边界

macOS arm64，Rust 1.97.1。下列命令核对 workspace 声明与 `axiom-ir` 的库及集成测试。库测试 361 通过、2 项显式导出忽略，集成测试 93 通过，均无失败。覆盖四题义务族、直接重放、同输入修正、标签限制、离线交接和未支持路径拒绝。未运行拟议中的开发者工具。

```bash
cargo +1.97.1-aarch64-apple-darwin metadata --format-version 1 --locked --offline --no-deps
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --test integration --locked --offline
```

独立 Checker 仅静态比对 `288eb49` 的源码清单与 Git 路径。746 条记录对 741 个文件，清单仍多 5 个 IDE 路径，见[上次干净副本复验](2026-12-21-closeout.md#checker-source)。未改分仓或复跑其门禁。运行资格、安装、实际后端、目标执行、真人试读及正式实验沿用既有记录，未作新验收。

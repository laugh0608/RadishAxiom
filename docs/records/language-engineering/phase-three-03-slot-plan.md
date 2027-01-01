---
maintenance: frozen
status: done
---

# 第三阶段第三项 · 同槽查询的 P4-A 配对与完整计划

2027-01-01 · 起点 `47d8f3c` · [开发计划](../../language-engineering-phase-three.md#requests) · [ADR 0039](../../adr/0039-same-slot-lookup.md) · [请求协议 0.3](../../query/p4-request-response-model-v0.3.md)

**在容量 100 和原 [PLAN](../../../crates/axiom-ir/examples/offline_review/limits.rs) 下，一次规划覆盖 [select.rax](../../../crates/axiom-ir/examples/rax/review/select.rax) 的全部 16 项义务。** 5 项结构义务与 11 份待求解请求共计 5,717,276 字节，余 11,059,940 字节。最大 stdin 是第 15 项行覆盖的 762,247 字节。未执行求解器，没有模型、反例或证明结论。

[入口与绑定](#identity) · [逐件账目](#cost) · [互换与拒绝](#negative) · [复跑与交接](#run)

<a id="identity"></a>

## 入口与绑定

[新计划](../../../crates/axiom-ir/src/verification.rs)由 `plan_slot_verification` 显式选择。输入仅为规范 IR、生成器与工具身份、预算。从本次 IR 严格读取并生成完整 P2，按 ID 顺序处理。每个动态项先由 P3 生成查询，再交给 [P4-A](../../../crates/axiom-ir/src/solver/request.rs) 独立检查 stdin 上限并在同一预算下重新编码。任何一项失败，调用者只取得首错。

| 选择或原件 | 锁定值 |
|---|---|
| P3 与制品 | `axiom-p3-map-filter-query-v0.6` / `axiom-smtlib2-qf-uflia-query0.4` |
| P4-A 与请求 | `axiom-p4-cvc5-1.3.4-query0.4-model-v0.1` / `axiom-p4-solver-request` 0.3 |
| [查询规则](../../query/map-filter-query-v0.6.md) | `sha256:cd5b0c915f345e903879382c2a1ab52179a28a5fccf8723544f0b46826eedf7c` |
| [协议规则](../../query/p4-request-response-model-v0.3.md) | `sha256:a18295d3e2b09dd3e65ab3ae64170fcca1dd1ad8bb9644643f349a4d2050dad8` |
| [执行参数原件](../../../contracts/execution-profiles/v0.1/fixtures/positive/cvc5-1.3.4-qf-uflia-v0.1.jcs) | `sha256:68f3b1fdbc987583b0b82b6b7cddb6eb235bb78aed5f537811851af5459742fe` |
| 工具声明 | `cvc5-cli` 1.3.4，`macos-arm64`，载荷和接受记录沿用[离线合成身份](../../../crates/axiom-ir/src/surface/tests/review/pipeline.rs)，分别为 `sha256:` 加 64 个 b、64 个 c |

IR 原字节与文档域、完整 P2、语义、生成器及三项查询身份见[上项原件](phase-three-02-same-slot.md#identity)。逐件核对所有绑定、十二个参数和全部限额。适配器仍为 `planned-not-calibrated`。进程上限与内部时限不变，未测试真实内存或执行时间。

[请求类型](../../../crates/axiom-ir/src/solver.rs)与计划类型按 profile 在编译期区分。旧 `SolverProfile` 仍只认 query0.2 和 query0.3。新的 `SlotSolverProfile` 只认 query0.4。两个入口共享规范构造与计费，省略紧凑预算会拒绝。旧响应解析需要 `SolverRequest`，带计划预览需要 `VerificationPlan`。编译拒绝用例分别传入 `SlotSolverRequest` 和 `SlotVerificationPlan`，两者均不能通过。不提供转换或旧模型来源入口。

<a id="cost"></a>

## 一份计划怎样计费

[Rust 导出测试](../../../crates/axiom-ir/src/verification/tests/slot_export.rs)只调用一次新规划器。[Python 复核](../../../scripts/check-select-requests.py)从本次 IR 复算完整 P2，按目标顺序读取导出的实际材料。逐件核对规范字节及绑定，再按实际长度求和。下表中的摘要前缀仅供检索。脚本固定 11 个完整请求摘要，复跑逐行输出目标、查询、请求、符号与布局的完整摘要和用量。

| P2 顺位 | 目标前缀 | 义务 | 查询字节 | 派生定义 | 符号字节 | 请求摘要前缀 |
|---|---|---|---:|---:|---:|---|
| 1 | `06b2bba720d3` | numeric-range | 288,587 | 218 | 70,298 | `0b6c42a775f4` |
| 2 | `0b6b637b5124` | totality | 293,968 | 217 | 70,268 | `3d818c899bdd` |
| 3 | `17d30fb38e46` | row-coverage | 746,649 | 2,703 | 144,065 | `e5026fc81b47` |
| 4 | `23e89fddd903` | ir-structure | — | — | — | — |
| 5 | `390f4ad30a42` | key-cardinality | 513,429 | 217 | 70,268 | `6c93733976b3` |
| 6 | `4794aa1e5149` | effect-empty | — | — | — | — |
| 7 | `5b34bd56d4d9` | numeric-range | 288,587 | 218 | 70,298 | `6789c14b4807` |
| 8 | `697f91844867` | field-origin | — | — | — | — |
| 9 | `8f2c5514a4b2` | numeric-range | 306,624 | 325 | 73,502 | `acc22c2560dc` |
| 10 | `94d6d00aa176` | contract-guarantee | 329,093 | 619 | 82,328 | `4055e076da34` |
| 11 | `9e2547c0e102` | numeric-range | 306,624 | 325 | 73,502 | `f7039eccba8d` |
| 12 | `9fb6484e5be2` | totality | 278,201 | 135 | 67,789 | `edc30b26790b` |
| 13 | `ba092ec0bbd7` | field-origin | — | — | — | — |
| 14 | `dc154a065cc6` | field-origin | — | — | — | — |
| 15 | `e325f5ea796b` | row-coverage | 762,247 | 2,718 | 144,516 | `8c6d46b09e18` |
| 16 | `ea0ca8e1b366` | key-cardinality | 526,705 | 218 | 70,298 | `62ff2eb71937` |

每份请求正文 3,177 字节，每份布局 1,124 字节。11 份请求摘要均不同。最大 stdin 距 1,048,576 字节上限还余 286,329 字节。各件从头计量，P3 的输出费与 P4-A 的 stdin 限制分别核对。

| 计费项 | 字节 | 复核方式 |
|---|---:|---|
| IR、完整 P2 | 5,836 + 5,987 | 第 4 项复用 IR，不重复计入 |
| 空效果 | 17,903 | 第 6 项的实际推导记录 |
| 三份字段来源 | 20,809 + 20,791 + 20,793 | 第 8、13、14 项，分别为必做数、键、重复数 |
| 11 份查询 | 4,640,714 | stdin 引用同一正文，只计一次 |
| 请求正文 | 34,947 | 逐件重建规范 JSON |
| 符号 | 937,132 | 逐件比对全部自由声明和保留定义 |
| 布局 | 12,364 | 按本次输入端口、主键、容量和字段类型重建 |
| **累计** | **5,717,276** | 上限 16,777,216 |

每件含 601 个自由名称，覆盖空串、100 个活动位和全部 500 个字段分量。按原始来源与排序复算，包含未被根引用的声明。独立解析 SMT 取得实际零参数定义及类型，按名称排序核对派生清单。符号和布局分别绑定查询摘要，布局另绑 IR。逐项复算输入槽、布局项、值单元、文本字节及整数位数。[另两份输入](../../../crates/axiom-ir/src/solver/tests/slot_request.rs)覆盖嵌套记录与 Option，分别核对容量 2 和 0。零容量仍保留接口和组件描述，存在槽位时 None 的未用载荷仍有符号。

<a id="negative"></a>

## 首差与拒绝

[整份计划测试](../../../crates/axiom-ir/src/verification/tests/slot_plan.rs)使用真实顺序和精确身份。第 9、11 项在动态请求列表中的下标为 5、7。两份查询各 306,624 字节，符号各 73,502 字节，请求和布局也分别等长。四类原件逐类不同，双向换入一件就可检出。

| 输入变化 | 首个观察 |
|---|---|
| 少一件、空批次或多一件 | `RequestCount`，期望 11。另验仅含 17 项结构义务的原件，零请求合法 |
| 重复一件、重排或单换请求正文 | `RequestMismatch`，定位首个错位下标和应有目标 |
| 只换目标或 stdin | 分别为 `TargetMismatch` 和 `QueryMismatch`。单件规划时错用另一范围的查询，P3 严格重建返回 `NonCanonicalQuery` |
| 只换符号或布局、删减尾部、改变槽来源或容量 | `NonCanonical` 指出 `symbols` 或 `layout` 及首差偏移。整批同时有错时先验所有正文，再验各项目标和 stdin，最后验符号与布局 |
| 错配 profile、未知版本、另用 join | 未知身份为 `UnsupportedProfile`，已知但不成对为 `ProfileMismatch`。旧入口与新入口双向核对 |
| IR 与完整 P2 不配套、传入其他生成器 | 前者在 P3 返回 `BindingMismatch`，后者在 P4-A 核对重建绑定时拒绝 |
| 单改规则摘要、绑定、版本或派生摘要 | 请求规范字节不符，`NonCanonical` 报告首差。合法更换工具、生成器或充足预算会产生新请求，原件不能沿用 |
| 外来正文超限且配对也错 | 检查入口先拒 `RequestBytes`。无外来正文的规划入口先拒配对。隔离负例单独放宽测试用 P3 预算取得超大非键查询，配对正确时 P4-A 先拒 `StdinBytes`，未改变原 PLAN |
| 组件预算过小 | 单件逐项核对实耗、少一与零。整份查询输出限 288,587 时第 1 项通过、第 2 项渲染拒绝。再将请求正文限额置零则第 1 项先拒。空效果和字段来源步数分别置零，首错定位第 6、8 项 |
| 总预算减至实耗及再少一字节 | 恰等时全部成功，再少一字节时第 16 项 `ArtifactLimit`。IR 或 P2 未收齐时尚无目标 ID |

**旧路径复验。** [原计划和逐项基线](../../../crates/axiom-ir/src/surface/tests/review/pipeline.rs)仍在第 10 项 `Rendering / OutputBytes` 停止。已收 1,048,528 字节，下一条定义需 160 字节。该项没有旧查询全文或旧请求。其余 10 项可分别取得旧请求。8 项常规查询的正文、符号和布局新旧逐字节相同，2 项范围三件均改变。10 对新旧请求全部不同，交换请求后严格重建均拒绝。

<a id="run"></a>

## 复跑与后续交接

使用 macOS arm64、Rust 1.97.1、Python 3.14.5，先复跑 [P3 验收](phase-three-02-same-slot.md#run)和[原诊断](../../language-engineering-phase-three.md#run)。旧隔离试算通过 `git ls-files` 复制输入。本轮用临时索引纳入未提交的新增原件，未改工作区索引。下列命令从仓库根直接读取工作树，12 项定向测试和 2 项编译拒绝测试通过。最后一条单独重跑导出测试并打印完整清单。

```sh
shasum -a 256 docs/query/p4-request-response-model-v0.3.md
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- solver::tests::slot_request verification::tests::slot_
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --doc --locked --offline
python3 -B scripts/check-select-requests.py
```

新计划仅供仓内离线审阅，使用 `SlotRequestArtifacts` 核对请求、目标、stdin、符号和布局。旧解析、解码、具体重放、预览、批次、诊断宿主与 Evidence 仍沿用原配对。CLI、registry、语义、IR、P2 和独立 Checker 均未改变。[下一项](../../language-engineering-phase-three.md#replay)单独验收合成响应、模型候选与原 IR 上的具体重放。本次计数不计入四题实际结果或独立证明。

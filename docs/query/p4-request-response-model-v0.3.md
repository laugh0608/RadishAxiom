---
maintenance: frozen
---

# P4-A v0.3 · 同槽查询的请求与模型绑定

2027-01-01 · Accepted · [ADR 0039](../adr/0039-same-slot-lookup.md)

本规则是 [P4-A v0.2](p4-request-response-model-v0.2.md) 的显式分支。除下列差异，沿用 v0.2 及其引用的 [v0.1](p4-request-response-model-v0.1.md) 的规范字节、资源限制、错误顺序、符号、布局及模型值解释。仅限仓内离线组件。请求声明工具与预算，不能证明工具合格或已经执行。

## 唯一配对

| 字段 | 精确值 |
|---|---|
| 请求 format / version | `axiom-p4-solver-request` / `0.3` |
| profile | `axiom-p4-cvc5-1.3.4-query0.4-model-v0.1` |
| query.encoding_profile | `axiom-p3-map-filter-query-v0.6` |
| query.artifact_type | `axiom-smtlib2-qf-uflia-query0.4` |
| query.dialect | `SMT-LIB-2.6/QF_UFLIA` |
| query.query_rules | [v0.6](map-filter-query-v0.6.md) 的完整原文摘要 `sha256:cd5b0c915f345e903879382c2a1ab52179a28a5fccf8723544f0b46826eedf7c` |
| protocol_rules | 本文件完整 UTF-8 原字节的 SHA-256，前缀 `sha256:` 加 64 位小写十六进制 |

只按完整身份接受。即使 v0.6 按常规路径生成的正文与 v0.5 相同，仍须使用本配对。现有请求 0.1、0.2 与各自的 solver profile 不接收本版本。lookup_join 和未知版本均无本配对。禁止自动升级、重试或替换标签。

## 规范请求

顶层仅含 `format, version, profile, protocol_rules, query, binding, symbols, layout, tool, adapter, limits`。按原规范 JSON 编码，所有派生原件取完整 raw SHA-256。以下各对象闭合，未改变的子成员、枚举与限值表示精确沿用 v0.2。无额外、缺省或 null 成员。

- `query` 包含 `artifact_type, dialect, encoding_profile, raw_digest, byte_length, query_rules`。摘要与长度按完整查询正文计算。stdin 为该正文后接 EOF。
- `binding` 包含 `ir_artifact, ir_document_digest, obligation_set_artifact, obligation, semantics_digest, generator_source`。分别核对规范 IR v0.2 原件及文档域、完整 P2、精确目标、语义与本次生成器。不能只比较目标短名。
- `symbols` 和 `layout` 为本次重建的两个制品的摘要。两件保留版本 0.1。符号绑定查询 raw，布局绑定 IR raw 与查询 raw。
- `tool` 固定 `cvc5-cli` 1.3.4，绑定平台、载荷与接受记录摘要。`adapter` 沿用原执行 profile、原文摘要、参数顺序与 stdin 约定。状态仍为 `planned-not-calibrated`。
- `limits` 含 `component, tool_internal, process_outer`。组件逐项绑定全部限制。`component.query` 只含 `base, compact`，分别为 JSON 与六项基础限制、七项紧凑限制。均须显式提供，数值用规范非负十进制字符串，零不表示无限。内部 1,000,000 步、5,000 ms，外层 6,000 ms、134,217,728 字节，stdin、stdout、stderr 分别限 1,048,576、4,194,304、65,536 字节。

## 规划与核对顺序

1. 使用独立的不可变请求类型和显式入口。外来请求正文先限请求字节。规划先核对配对，再独立计算 stdin 实耗并检查进程限额。放宽 P3 输出预算不能越过 stdin 上限。
2. 在请求绑定的原预算下重新运行 P3 严格检查。核对完整查询字节、摘要、绑定及每个自由符号的名称、类型和来源。原件错误、超限与不支持直接停止。
3. 从本次 IR 重建全部输入接口及其容量、记录与 Option 叶。保留零容量接口、未活动行和 None 载荷的布局。按名称分别排序所有自由符号和实际输出的零参数定义。不得把内联或已裁剪的项加入派生清单。
4. 生成布局、符号及请求的规范字节并计费。检查外来请求时逐字节比较重建结果，报告首差。身份或预算合法变化须重建请求。相同的裸字节自身不认证来源。
5. 整份计划使用独立类型，从同一规范 IR 和完整 P2 依次推导结构义务或生成查询与请求。累计计入 IR、P2、空效果和字段来源推导，以及每项查询、请求、符号和布局。结构项复用 IR，stdin 复用查询。总额按调用方上限检查，每次计费允许恰等。首错停止，不提供部分计划。
6. 按 P2 顺序交接全部动态项。先检查份数和所有请求正文，再依次逐项核对目标和 stdin，最后依次逐项核对符号及布局原字节。不得只核对外来摘要、拼接旧计划或跳过失败目标。

## 消费边界

旧解析、世界解码、重放、预览、批次、宿主和 Evidence 入口均不扩张。新计划只交给同版本的离线审阅与原件核对。后续合成响应须另设显式入口，保留同一请求的预算、模型文法、值解释、错误优先级和来源约束。响应观察与模型候选通过本次请求摘要区分来源，不能给旧模型或候选换签。只有完整合规的 sat 模型才可解码。unknown 和 unsat 均不生成世界。本规则不授予执行资格、独立证明或 Evidence 状态。

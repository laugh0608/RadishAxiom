# 查询、重放与诊断

[四题覆盖与验证缺口](verification-coverage.md) · [首题 P0–P9 依赖](../axiom-pipeline-first-slice-dependency-review.md) · [P2 与 Evidence](../evidence/README.md) · [实施入口](../../crates/axiom-ir/README.md)

## P3 查询版本与审阅依据

[第三阶段计划](../language-engineering-phase-three.md#review) · [同槽查找审查稿](same-slot-lookup-review.md) · [计费](same-slot-lookup-review.md#cost) · [已确认范围](same-slot-lookup-review.md#decision) · [现行基线与隔离试算](../language-engineering-phase-three.md#baseline)

| 规则 | 设计与验收材料 |
| --- | --- |
| [map / filter v0.1 · 范围与保证](map-filter-query-v0.1.md) | [编码审阅](p3-query-encoding-review.md) · [独立样本](p3-query-review/README.md) |
| [v0.2 · 节点总性](map-filter-query-v0.2.md) | [可达性与故障](p3-node-totality-review.md) |
| [v0.3 · 键与容量](map-filter-query-v0.3.md) | [唯一性与容量](p3-key-cardinality-review.md) |
| [v0.4 · 逐行覆盖](map-filter-query-v0.4.md) | [双向关系](p3-row-coverage-review.md) |
| [v0.5 · 紧凑编码](map-filter-query-v0.5.md) | [复盘单保证查询渲染实测](../records/language-engineering/phase-two-01-select-rendering.md) · [同槽查找试算](../records/language-engineering/phase-two-03-lookup-slots.md) · [四类失败复验](../records/language-engineering/phase-two-04-independent-handoff.md#audit) · [原容量](ax-b01-query-size-review.md) · [压缩](ax-b01-query-compaction-review.md) · [冻结尺寸](compact-query-production-validation/ax-measurements.tsv) |
| [v0.6 · 同槽查找](map-filter-query-v0.6.md) | [ADR 0039](../adr/0039-same-slot-lookup.md) · [逐项实耗与独立对照](../records/language-engineering/phase-three-02-same-slot.md) · [P4-A 同次规划](../records/language-engineering/phase-three-03-slot-plan.md) |
| [lookup_join v0.1 · 独立 profile](map-filter-join-query-v0.1.md) | [恰好一次等值连接](../semantics/keyed-finite-table-semantics-v0.2.md#恰好一次等值连接) · [设计审阅](p3-lookup-join-query-review.md) · [原验收](../records/2026-12-20-p3-lookup-join-query-validation.md) · [计数与尺寸勘误](../records/2026-12-21-query-validation-errata.md) |

[连接查询 J5 分组复核](verification-coverage.md#j5) · [原容量字节分解](../records/2026-12-21-p3-capacity.md) · [双端点索引设计审阅](high-capacity-index-review.md) · [B02 双向行覆盖试验](../records/2026-12-22-b02-coverage.md) · [B02 键与容量试验](../records/2026-12-22-b02-cardinality.md) · [B02 连接总性试验](../records/2026-12-22-b02-totality.md) · [B02 连接保证试验](../records/2026-12-21-b02-index.md) · [B04 单世界总性试验](../records/2026-12-22-b04-totality.md) · [B04 单世界保证试验](../records/2026-12-21-b04-index.md)

## P3 结构推导

- [空效果](core-empty-effects-v0.1.md) · [字段来源与标签](core-field-origin-v0.1.md)
- [结构目标分流](p3-structural-obligations-and-p4-review.md) · [来源与 P4 接口](field-origin-and-p4-interface-review.md)

## P4 请求与具体目标重放

[复盘单的 P3 拒绝、P4-A 请求错配与 P4-B 源码诊断](../records/language-engineering/phase-two-02-source-diagnosis.md)

- P4-A · [请求、响应与模型 v0.1](p4-request-response-model-v0.1.md) · [紧凑配对 v0.2](p4-request-response-model-v0.2.md) · [同槽请求 v0.3](p4-request-response-model-v0.3.md) · [现有 UF 拒绝路径](high-capacity-model-review.md) · [新配对审阅](uf-pairing-review.md) · [离线试验](../records/2026-12-21-p4-uf-pairing.md)
- P4-B · [map / filter v0.1](p4-concrete-target-replay-v0.1.md) · [同槽请求的合成来源与原 IR 重放](../records/language-engineering/phase-three-04-slot-replay.md) · [join v0.2](p4-concrete-target-replay-v0.2.md)及[审阅](p4-lookup-join-replay-review.md) · [group v0.3](p4-concrete-target-replay-v0.3.md)及[审阅](p4-group-replay-review.md)
- P4-B 双世界 · [非干扰 v0.1](p4-noninterference-replay-v0.1.md)及[审阅](p4-noninterference-replay-review.md)
- [本机诊断、订单修正与反例缩减验收](ax-b01-diagnostic-acceptance.md) · [四题回归与重放记录](../records/README.md#validation)

## 运行交接

- [离线批次与单目标声明](solver-execution-implementation-plan.md#验证计划与单目标启动声明) · [E0 制品身份与用途](solver-tool-acceptance-plan.md) · [E0–E6 实施与限制](solver-execution-implementation-plan.md) · [执行资格与宿主](../runtime/README.md)

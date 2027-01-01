# 义务、Evidence 与独立复核

[专题归属](../topics.md#independent-checker) · [验证管线](../query/README.md) · [Checker 运行与消费](../runtime/README.md)

## P2 义务

- [IR 派生义务 v0.2](ir-derived-obligations-v0.2.md) · [P2 审阅](p2-obligation-profile-review.md) · [第二切片决策](../adr/0016-core-semantic-slice-entry.md#第二切片p2-义务生成组件)
- [独立样本](p2-profile-review/README.md) · [机器契约](../../contracts/ir-derived-obligations/v0.2/README.md)

## 已有读取与候选格式

- [Evidence v0.1](axiom-evidence-v0.md) · [验证说明](axiom-evidence-v0-validation.md) · [group 漂移与迁移决策](../adr/0009-axiom-evidence-v0-drift-and-migration.md)
- [v0.2 最小支持范围](evidence-v0.2-minimal-support-review.md) · [AX-B01 候选契约](ax-b01-evidence-v0.2-contract-review.md) · [机器材料与读回边界](evidence-v0.2-machine-contract/README.md)
- 结构支持 · [IR 结构](ir-structure-result-v0.2-review.md) · [空效果](effect-empty-result-v0.2-review.md) · [字段来源](field-origin-result-v0.2-review.md)
- [后端结果与信任绑定](ax-b01-evidence-v0.2-backend-support-review.md) · [独立交换](evidence-v0.2-independent-check-review.md) · [合成复核](../records/2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)
- [AX-B01 查询发送中止与 stdin 原件](ax-b01-stdin-v0.2.md) · [跨仓回归](../records/2026-12-23-stdin-contract.md)
- [AX-B01 输出中止来源候选](ax-b01-delivery-plan.md#output-source) · [stderr 跨仓回归](../records/2026-12-24-ax-b01-stderr.md) · [stdout 交付审阅](../records/2026-12-24-ax-b01-stdout.md)
- [AX-B01 stdout 尝试归属](ax-b01-delivery-plan.md#ownership) · [重试与多用途对照](../records/2026-12-24-ax-b01-stdout-ownership.md)
- [AX-B01 整批预检与读取顺序](ax-b01-delivery-plan.md#preflight) · [目录枚举、重读与计费对照](../records/2026-12-24-ax-b01-preflight.md)
- [AX-B01 集合项与回执资格](ax-b01-delivery-plan.md#receipt) · [停止点与读取量对照](../records/2026-12-24-ax-b01-receipt.md)
- [AX-B01 真实原件交付与资源预算](ax-b01-delivery-plan.md) · [原件清点与边界测试](../records/2026-12-23-ax-b01-delivery.md)

## 迁移与独立验收

- [M1 首题、M2 分组、M3 历史与角色](evidence-v0.2-minimal-support-review.md#adr-0009-迁移演练) · [M1 阻断与恢复](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#阻断与恢复顺序)
- [独立 Checker 语义验收与跨仓交接](../development-plan.md#独立-checker-语义验收与跨仓交接) · [结果消费](../runtime/checker-runtime-result-consumer-slice-review.md)

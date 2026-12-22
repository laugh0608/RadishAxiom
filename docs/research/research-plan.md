---
maintenance: living
status: open
---

# 研究工作与采用条件

供表达设计和评估维护者核对技术借鉴的适用范围、试验方法与退出条件。研究不改变[当前顺位](../status/current.md)，外部结论不能替代本项目验收。

<a id="rattle-plan"></a>

## Rattle 长期技术对标

以[Rattle 与 AnTT 的官方资料](agent-oriented-language-design-evidence.md#rattle)为研究依据，围绕[维护者如何审阅一次修正](../product-definition.md#维护者如何审阅一次修正)安排工作。把实际命题的可读说明纳入 [AX-B01 验证结果解释](../development-plan.md#claim-review)，复用现有材料，不依赖真实求解。

后续优先用[独立合成案例](../development-plan.md#规范质量与资源可行性)检验规范缺口和修复时的契约变化。到[独立复核](../development-plan.md#独立-checker-语义验收与跨仓交接)、[目标执行](../development-plan.md#target-comparison)和[反馈实验](../development-plan.md#agent-装置与人类反馈)各自的验收阶段，再分别检验材料复用、执行一致性和修复效果。证明内核与证书保留为长期研究。上述工作沿用原里程碑，不增加首题的运行前置，不引入 AnTT、Lean 或新的后端。

当前成熟度判断、借鉴项和风险边界集中记录在[技术对标备忘](agent-oriented-language-design-evidence.md#rattle)，连续复核按[《Rattle 进展追踪》](rattle-tracking.md)执行。每四周做一次公开资料检查，出现语言、编译器、证明器、目标平台、威胁模型或许可证的重大变化时提前检查。追踪只产生研究记录，不改变 AX-B01 顺位、P6 门控、现有 ADR、IR / Evidence 版本或实验注册。季度汇总若需要改变公共语义、信任或兼容性，必须另提专题或 ADR。

本项目优先借鉴分层信任、契约邻近程序、可执行参考规范、显式目标模型和可复现失败材料。必须避免把后端验证外推到源码翻译、把模型测试外推到真实平台、让生产实现自证、用示例输出抵消错绑或漏保证，以及因上游快速迭代提前扩张语法、平台或包管理。

<a id="surface-syntax"></a>

## `.rax` 表面语法与程序表达设计

[研究专题](surface-syntax.md)归属[语义、IR 与义务](../topics.md#semantics-ir)。参考 [Rattle 的契约写法与前端风险](surface-syntax.md#rattle)，比较 A 类 Rust 契约、B 声明式数据流和 C 结构化 Agent 表示。先核对表达是否准确，再评估生成、修复与审阅成本。研究不增加首题或既有 P0–P9 的前置条件。

配合[横向开发路线](../development-plan.md#horizontal)，从已有的四题纸面对照继续往回核查。用仓内工具从 B01 的 `contract-guarantee` 找到保证、量化绑定和查键分支，对照同一候选的实际筛选节点。让维护者看出为什么 `wrong-drop-zero` 可以满足本侧行覆盖却违反业务保证。保留修改前后的 IR 与各自的义务 ID，不以简写或行号认定命题相同。

再用 B02 同区域不同客户、B03 分组前改值、B04 只改敏感字段的成对输入核对误读。每例列出原条件、错误读法、可区分输入、预期观察和对应 IR 路径，明确工具能读回哪部分。现阶段可运行部分从规范 IR 开始，三种源码写法仍作人工对照。

申请原型评审时说明如何构造声明与内容 ID、保留作用域和分支、绑定源码与 IR 摘要以及拒绝不完整翻译。`normalize_document` 不会补造缺失的 ID。原型若获准，先限订单子集，比较预期规范字节和完整 P2。前端误译、来源映射错绑或遗漏契约时，停在该写法的设计审阅，保留原 IR 入口。

| 工作 | 交付与判断依据 | 暂停或退回条件 |
| --- | --- | --- |
| 比较写法 | 用[四题对照稿](surface-syntax-examples.md)固定类型、标签、键、容量、效果和契约。按[订单绑定与筛选变体](surface-syntax-examples.md#order-bindings)、[嵌套查找与连接投影](surface-syntax-examples.md#customer-bindings)、[分组与聚合绑定](surface-syntax-examples.md#usage-bindings)核对原文、局部名字、表达式路径及受影响目标，再审非干扰 | 一段写法存在多种绑定或暗含额外假设时，保留能区分读法的反例并修改草案 |
| 核对翻译 | 按[源码与 IR 对照要求](surface-syntax.md#mapping)列出正例、错误实现与拒绝用例。后续若批准原型，核对相同程序的规范字节、完整义务、反向定位和错绑拒绝 | 误译、静默补值或丢失契约时停止该方案的收益评估，不能用样例输出相同抵消差异 |
| 比较使用成本 | 另行登记[生成、修复和人工审阅对照](surface-syntax.md#evaluation)。分别报告首答、修复轮数、token、时间、误读与提示 | 样本污染、证据不完整或未达预先登记的判据时，保留未决或淘汰方案。不改原 H1 / H4 注册 |
| 评审是否定稿 | 汇总映射一致性、失败样本、使用成本、剩余信任与版本迁移方案。若考虑 A 与 B 组合或 C 单独供 Agent 使用，须有对应对照 | 根据信息不足之处继续研究或放弃候选。正式语法、前端接入与公共兼容承诺另行决策 |

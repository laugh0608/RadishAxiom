---
maintenance: living
status: open
---

# 研究工作与采用条件

供表达设计和评估维护者核对技术借鉴的适用范围、试验方法与退出条件。研究不改变[当前顺位](../status/current.md)，外部结论不能替代本项目验收。

<a id="tracking"></a>

## 长期对标怎样复核

按[语言设计目标](../architecture/language-design.md#goals)复核 Rattle 和 Blood 时，增加一次维护视角的对照。选一个相同的局部修改，查作者需要读哪些声明、一次修改牵连哪些引用、调用者依赖的约束如何保留、失败怎样回到可编辑位置。分开记录上游主张、从资料可核对的机制和实际测量。缺少复现条件时保留未知。

维护者每四周分别复核 [Rattle](rattle-tracking.md) 与 [Blood](blood-tracking.md) 的公开材料，重大变化提前查，每季度结合两份记录更新[研究备忘](agent-oriented-language-design-evidence.md)。逐次记录所读提交或发布版本、变化、已披露限制、本仓用例及取舍。上游改进若影响公共语义、信任、许可或兼容性，先说明影响，再另提专题或 ADR。

两项研究共用一个问题。维护者拿到一次修正后，能否沿原始材料看清[检查了什么、改变了什么、结论能覆盖什么](../product-definition.md#维护者如何审阅一次修正)？追踪只产生研究记录，不改 AX-B01 顺位、P6 门控、IR / Evidence 版本或实验注册。

<a id="rattle-plan"></a>

## Rattle 长期技术对标

以[Rattle 与 AnTT 的官方资料](agent-oriented-language-design-evidence.md#rattle)为研究依据，围绕[维护者如何审阅一次修正](../product-definition.md#维护者如何审阅一次修正)安排工作。把实际命题的可读说明纳入 [AX-B01 验证结果解释](../development-plan.md#claim-review)，复用现有材料，不依赖真实求解。

后续优先用[独立合成案例](../development-plan.md#规范质量与资源可行性)检验规范缺口和修复时的契约变化。到[独立复核](../development-plan.md#独立-checker-语义验收与跨仓交接)、[目标执行](../development-plan.md#target-comparison)和[反馈实验](../development-plan.md#agent-装置与人类反馈)各自的验收阶段，再分别检验材料复用、执行一致性和修复效果。证明内核与证书保留为长期研究。上述工作沿用原里程碑，不增加首题的运行前置，不引入 AnTT、Lean 或新的后端。

本项目优先借鉴分层信任、契约邻近程序、可执行参考规范、显式目标模型和可复现失败材料。必须避免把后端验证外推到源码翻译、把模型测试外推到真实平台、让生产实现自证、用示例输出抵消错绑或漏保证，以及因上游快速迭代提前扩张语法、平台或包管理。

<a id="blood-plan"></a>

## Blood 长期技术对标

先用仓内材料审阅 [Blood 的测试反馈设计](agent-oriented-language-design-evidence.md#blood)。以下是研究问题与判断依据，现有记录只说明各个案例的行为。自动生成反例、增量复用和随工具分发指南均未在本轮实施。

### 缩减后，还在检查同一件事吗？

结合 [Blood 的调用位置回归](blood-tracking.md#review-20261227)和 [Rattle 的前端边界](rattle-tracking.md#review-20261227)，分两次提问。先对[三行订单](../records/2026-12-26-closeout.md#multi)逐次删行，核对失败行、被引用行和规范子句。再固定规范 IR，调换等式左右、次序或重复来源，核对当前源码下实际读到的位置与值。无法确认原始出处时，保留规范诊断，收起不确定的源码详情。

[班次冲突试验](../records/2026-12-27-reference-conflict.md#counts)从每份原输入单独试删时，864 次仅剩别的冲突，其中 384 次连被查键、字段和两个要求值都相同。保留两条要求的来源才能识别替换。[指定行对复核](../records/2026-12-27-reference-pair.md)已把配对次数从 10,656 降到 5,472，未测量加速比。

[两式约束同一字段的变体](../records/2026-12-27-reference-requirements.md#counts)中，882 组输入同时出现三类冲突。[首对选择与全量枚举](../records/2026-12-27-reference-first.md#counts)在两份契约下均一致。[双方定位](../records/2026-12-27-reference-locations.md)的 56 组对照保留原诊断。[同次预览试验](../records/2026-12-27-reference-preview.md)已验公开字段、缺行算术和剩余预算。[本机预览内部](../records/2026-12-27-reference-internal.md)已接入，源码位置与提示超限时保留原首错。[终端对照](../records/2026-12-27-reference-terminal.md)中 204 次默认输出与原程序逐字节一致。[显式展示](../records/2026-12-27-rax-show-conflict.md)已限仓内表转换开放。[修改对照](../records/2026-12-27-reference-changes.md)已核对 35 组运行。

[原保证复核](../records/2026-12-27-original-guarantees.md)在同次预览中复用候选表，四组只检查存在性就通过的输出均违反原保证。[完整报告试验](../records/2026-12-27-compare-report.md)用 35 份进程输出核对原文，附加段超限时整段撤回。[仓内选项和生成器变更](../records/2026-12-28-original-guarantees.md)已按新旧身份复核。选项默认关闭，保留[原有归因边界](table-diagnostic-feedback.md#consistency)。能否帮助读者识别保证削弱仍待独立试读。

[双输入订单](../../crates/axiom-ir/guides/order-inputs.md#同一程序换输入后的逐目标观察)是独立合成扩展示例，另加了从输出查回输入的保证。它有 14 项义务、10 项具体观察，与 AX-B01 原题每候选 13 项义务、9 项观察分开计数。

| 两表总行数 | 输出键 `x` 查回 `orders` | 从 `orders` 查输出 | 可以向维护者解释什么 |
| --- | --- | --- | --- |
| 6 行 | 查不到 | `a,b` 金额相符 | 原保证没有遍历多出的 `x` |
| 3 行 | 仍查不到 | `a,b` 均缺行 | 缩减保留了所选失败，同时暴露另一处违反 |
| 1 行 | 仍查不到 | `orders` 为空 | 缺行不再报告，因为这次没有检查 `a,b`，实现没有改变 |

现有[两轮删行回归](../../crates/axiom-ir/src/verification/tests/explanation/output_keys/reduction.rs)已按完整诊断保留失败，逐轮重新核对所有目标。值得另验的是，预先写明期望触达的分支后，生成式测试能否自行找到这三种情况。若开展试验，保留生成条件和每份输入，按原义务、契约、查找方向、路径及键重放，以全量观察为对照。换成另一失败键、漏报其他目标变化或把未触达当成已修复时，停止评估缩减收益。空表仍按现有语义判断。

### 怎样排除碰巧通过？

| 对照 | 借用已有材料检验什么 | 何时不接受结论 |
| --- | --- | --- |
| 指定预期错误再换实现 | [B02 唯一错连](../../crates/axiom-ir/guides/offline-review.md#replay)能保持行覆盖却给错等级。B03 在分组前改写用量，直接来源守恒仍不能保证原始总和 | 只命中多匹配故障、只查覆盖或只查守恒，都没有检出预期的业务错误 |
| 分开检查两个世界与各自的保证 | [B04 只改备注](../records/2026-12-23-pair-replay.md#同一输入对上的两个问题)时，错误筛选在两侧都漏行，导出仍相同 | 不能把该输入对未触发非干扰违例写成两侧都正确。重放仍按原规则隐藏键与值 |
| 全量重算与允许复用的结果对照 | 沿用[缓存与离线重放](../adr/0007-first-verification-first-compilation-pipeline.md#缓存恢复与离线重放)。固定 IR 换输入，再单独换契约、工具、策略或限额，比较受影响目标的身份、判定和剩余信任 | 若沿用旧观察、漏查新目标或改变失败归因，先追查差异，暂停比较耗时 |
| 给出与版本对应的简短指南 | 用[独立库存案例](../semantics/stock-review-acceptance.md)比较读者能否从报告找到原条件，分清恢复零库存行、收窄前提与削弱保证 | 指南与实测输出不符就回查来源。记录提示和首次定位，自动回归不代替真人试读。不得改动正式 H4 两组的信息量 |

<a id="surface-syntax"></a>

## `.rax` 表面语法与程序表达设计

[研究专题](surface-syntax.md)归属[语义、IR 与义务](../topics.md#semantics-ir)。参考 [Rattle 的契约写法与前端风险](surface-syntax.md#rattle)和 [Blood 的范围与效果表达](surface-syntax.md#blood)，比较 A 类 Rust 契约、B 声明式数据流和 C 结构化 Agent 表示。先核对表达是否准确，再评估生成、修复与审阅成本。研究不增加首题或既有 P0–P9 的前置条件。

[横向第二批](../records/2026-12-22-language-location.md)已从 B01 保证回读量化绑定、查键分支和实际筛选节点，核对漏零时行覆盖与保证的差异。[四题定位](obligation-location.md)还用同区错连、分组前改值和仅改敏感字段的输入区分误读。该批工具从规范 IR 开始。[后续原型](../records/2026-12-25-rax-examples.md)另验 A 类订单、连接和汇总。工单和其他写法仍作人工对照。

按[原型用例](obligation-location.md#prototype)评审声明与内容 ID、作用域与分支、源码与 IR 摘要绑定及不完整翻译的拒绝。`normalize_document` 不会补造缺失的 ID。原型已对照三题规范字节与完整 P2，并用文本问候验证结果展示。[简写对照](concise-rax.md)分开计量行数与词法标记，未评价模型成本。[无参纯文本原型](../semantics/pure-text-entry-design.md)另用同组文字对照无参、单行与空表，不纳入表语法的等价性比较。[纯函数可读投影](../semantics/pure-functions.md)能回译核对绑定。

[问候对照](../records/2026-12-26-greet-bindings.md)与[位置基线](../records/2026-12-26-machine-entry.md)已验。[三组编辑](../records/2026-12-26-reference-edits.md#results)均有合法错绑仍满足保证的例子，符号未显示相对直接源码的附带改写优势。[转运签复核](../records/2026-12-26-transfer-repair.md#review)发现三份判定相同的修复可按实参来源区分。[实参反馈对照](../records/2026-12-26-argument-feedback.md)观察到看源码前的判断差别，最终结果相同。[返回路径复审](agent-program-representation.md#repair-feedback)停在原测试。[重放反馈](../records/2026-12-26-replay-feedback.md)、[连接投影](../records/2026-12-26-join-projection.md)与[分组来源](table-diagnostic-feedback.md#group)已做限定对照。[灯光排练单](table-diagnostic-feedback.md#lighting)试读能用差异和补测区分候选，直接减法合取已能缩减并回指来源唯一的失败等式。[直接比较](../records/2026-12-26-precondition-location.md)和[单次查找的两种写法](../records/2026-12-26-short-precondition.md)可解释受限前提拒绝。[同键输出查找](../records/2026-12-26-output-lookup.md)已核对三类保证违例的原始调用、值序与缩减身份。[跨行引用](../records/2026-12-26-output-reference.md)另核对被引用行、缺行原因和多轮删行依赖。

[非主键命中后的减法合取](../records/2026-12-27-reference-repair.md)已接入本机诊断，末轮用原源码复核。[班次小域对照](../records/2026-12-27-reference-consistency.md#enumeration)中，2,197 个输入有 36 个同时缺键且要求冲突。评估修正前，独立核对合规输出或相互矛盾的两条要求。不能由首错或缩减结果单独归因。暂停新增机器语法与机器 CLI。误译、来源错绑或遗漏契约就退回设计，停止评估收益。保留原 IR 入口。

| 工作 | 交付与判断依据 | 暂停或退回条件 |
| --- | --- | --- |
| 比较写法 | 用[四题对照稿](surface-syntax-examples.md)固定类型、标签、键、容量、效果和契约。按[订单绑定与筛选变体](surface-syntax-examples.md#order-bindings)、[嵌套查找与连接投影](surface-syntax-examples.md#customer-bindings)、[分组与聚合绑定](surface-syntax-examples.md#usage-bindings)、[逐行保证与非干扰](surface-syntax-examples.md#ticket-bindings)核对原文、局部名字、表达式路径及受影响目标 | 一段写法存在多种绑定或暗含额外假设时，保留能区分读法的反例并修改草案 |
| 核对翻译 | 按[源码与 IR 对照要求](surface-syntax.md#mapping)列出正例、错误实现与拒绝用例。A 类前三题已核对规范字节、完整义务、反向定位和错绑拒绝 | 误译、静默补值或丢失契约时停止该方案的收益评估，不能用样例输出相同抵消差异 |
| 比较使用成本 | 另行登记[生成、修复和人工审阅对照](surface-syntax.md#evaluation)。分别报告首答、修复轮数、token、时间、误读与提示 | 样本污染、证据不完整或未达预先登记的判据时，保留未决或淘汰方案。不改原 H1 / H4 注册 |
| 评审是否定稿 | 汇总映射一致性、失败样本、使用成本、剩余信任与版本迁移方案。若考虑 A 与 B 组合或 C 单独供 Agent 使用，须有对应对照 | 根据信息不足之处继续研究或放弃候选。正式语法、前端接入与公共兼容承诺另行决策 |

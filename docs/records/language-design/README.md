# RadishAxiom 语言设计讨论

[初心原文](../2026-12-28-founding-intent.md) · [设计纲要](../../architecture/language-design.md) · [当前状态](../../status/current.md) · [历史记录](../README.md)

## 2026-12-28 至 12-29 · 原理与方向确认记录

| 章 | 讨论 | 原理 |
|---|---|---|
| 01 | [换模型后还要保护什么](01-06-program.md#ch-01) | 1–2 |
| 02 | [谁确认规范](01-06-program.md#ch-02) | 3–4 |
| 03 | [约束身份与程序组织](01-06-program.md#ch-03) | 5 |
| 04 | [有限上下文中的阅读与编辑](01-06-program.md#ch-04) | 6–8 |
| 05 | [对象身份与跨版本演化](01-06-program.md#ch-05) | 9–10 |
| 06 | [封装边界与长期维护](01-06-program.md#ch-06) | 11–14 |
| 07 | [数据与状态转换](07-12-behavior.md#ch-07) | 15–19 |
| 08 | [类型、角色与已知事实](07-12-behavior.md#ch-08) | 20–23 |
| 09 | [错误、失败与未知结果](07-12-behavior.md#ch-09) | 24–28 |
| 10 | [效果、能力与信息流](07-12-behavior.md#ch-10) | 29–34 |
| 11 | [时间、并发与一致性](07-12-behavior.md#ch-11) | 35–41 |
| 12 | [所有权、借用、资源与责任](07-12-behavior.md#ch-12) | 42–48 |
| 13 | [行为组合与多个执行主体](13-composition.md) · [八项方向及后续确认](14-evolution.md#confirmation) | 49–56 |
| 14 | [程序演化、兼容性与安全修改](14-evolution.md#question) · [八项方向及后续确认](15-modules.md#confirmation) | 57–64 |
| 15 | [模块边界与有限上下文](15-modules.md#question) · [八项方向及后续确认](16-binding.md#confirmation) | 65–72 |
| 16 | [接口、抽象、多态与依赖绑定](16-binding.md#question) · [八项方向及后续确认](17-specification.md#confirmation) | 73–80 |
| 17 | [规范、契约推导与证明](17-specification.md#question) · [八项方向及后续确认](18-repair.md#confirmation) | 81–88 |
| 18 | [错误、因果关系、调试与程序修复](18-repair.md#question) · [八项方向及后续确认](19-representation.md#confirmation) | 89–96 |
| 19 | [程序表示与编辑模型](19-representation.md#question) · [八项方向及后续确认](20-knowledge.md#confirmation) | 97–104 |
| 20 | [程序知识、语义查询与上下文管理](20-knowledge.md#question) · [八项方向及后续确认](20-confirmation.md#confirmation) | 105–112 |

### 第十三章导读

- [实参绑定](13-composition.md#binding) · [顺序推导](13-composition.md#sequential) · [结果合并](13-composition.md#outcomes) · [责任分配](13-composition.md#responsibility)
- [并发汇合](13-composition.md#parallel) · [取消与退出](13-composition.md#cancel) · [相互等待](13-composition.md#progress) · [Agent 的局部判断](13-composition.md#agent)
- [方案对照与下一问](13-composition.md#proposal)

### 第十四章导读

- [替换方向](14-evolution.md#meaning) · [承诺与旧行为](14-evolution.md#baseline) · [前提与保证](14-evolution.md#refinement) · [观察范围](14-evolution.md#observations)
- [使用者与依赖](14-evolution.md#scope) · [升级与在途责任](14-evolution.md#migration) · [原保证复核](14-evolution.md#verification) · [授权和交付](14-evolution.md#authorization)
- [方案对照与下一问](14-evolution.md#proposal)

### 第十五章导读

- [转运签实测](15-modules.md#experiment) · [怎样形成模块](15-modules.md#formation) · [公开什么](15-modules.md#surface) · [跨操作保证](15-modules.md#protocol)
- [可见性与权限](15-modules.md#visibility) · [何时停止阅读](15-modules.md#enough) · [任务视图](15-modules.md#context) · [组合验证](15-modules.md#verification)
- [边界如何评估](15-modules.md#evaluation) · [方案对照与下一问](15-modules.md#proposal)

### 第十六章导读

- [转运签的四种组合](16-binding.md#example) · [接口要表达什么](16-binding.md#interface) · [成组替换](16-binding.md#relation) · [抽象类型](16-binding.md#abstract)
- [多态与选择权](16-binding.md#polymorphism) · [契约如何满足](16-binding.md#satisfaction) · [依赖绑定](16-binding.md#binding) · [避免过度封装](16-binding.md#growth)
- [工具判断与维护成本](16-binding.md#evaluation) · [方案对照与下一问](16-binding.md#proposal)

### 第十七章导读

- [256 种约定与旧终端](17-specification.md#example) · [性质的来源](17-specification.md#source) · [双向推导](17-specification.md#inference) · [人需要确认什么](17-specification.md#decision)
- [审查规范](17-specification.md#review) · [派生义务](17-specification.md#obligations) · [证明的范围](17-specification.md#proof) · [原保证与新要求](17-specification.md#change)
- [诊断与复查](17-specification.md#feedback) · [方案对照与下一问](17-specification.md#proposal)

### 第十八章导读

- [界定错误](18-repair.md#event) · [对齐两条来源](18-repair.md#trace) · [因果对照](18-repair.md#cause) · [调试上下文](18-repair.md#context)
- [班次查询组合](18-repair.md#matrix) · [修复判据](18-repair.md#criterion) · [候选取舍](18-repair.md#choice) · [修复记录](18-repair.md#report)
- [复现条件](18-repair.md#runs) · [方案对照与下一问](18-repair.md#proposal)

### 第十九章导读

- [旧坐标的反例](19-representation.md#experiment) · [程序原件](19-representation.md#authority) · [三种表达的分工](19-representation.md#forms) · [声明与使用位置](19-representation.md#identity)
- [按任务阅读](19-representation.md#reading) · [局部修改](19-representation.md#edit) · [并行编辑](19-representation.md#merge) · [人类审阅和写回](19-representation.md#review)
- [成本与收益](19-representation.md#evaluation) · [复现条件](19-representation.md#runs) · [方案对照与下一问](19-representation.md#proposal)

### 第二十章导读

- [调用与取值对照](20-knowledge.md#experiment) · [知识来源](20-knowledge.md#sources) · [怎样提问](20-knowledge.md#question-kind) · [查询覆盖](20-knowledge.md#coverage)
- [判断依据是否充分](20-knowledge.md#decision) · [29 处转发与例外](20-knowledge.md#budget) · [复用与失效](20-knowledge.md#validity) · [跨会话交接](20-knowledge.md#handoff)
- [独立确定验收范围](20-knowledge.md#acceptance) · [复现条件](20-knowledge.md#runs) · [方案对照与下一问](20-knowledge.md#proposal)

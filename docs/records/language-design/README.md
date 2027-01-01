# RadishAxiom 语言设计讨论

[初心原文](../2026-12-28-founding-intent.md) · [设计纲要](../../architecture/language-design.md) · [当前状态](../../status/current.md) · [历史记录](../README.md)

[第一轮阶段性总结](01-39-review.md) · [第四十章收官](40-demo.md#question) · [最小开发计划](../../agent-review-demo-plan.md)

## 逐章推导与方向确认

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
| 21 | [语言内核、编译器、验证器与可信基础](21-kernel.md#question) · [八项方向及后续确认](22-execution.md#confirmation) | 113–120 |
| 22 | [编译、优化、执行模型与运行时](22-execution.md#question) · [八项方向及后续确认](23-memory.md#confirmation) | 121–128 |
| 23 | [内存模型、对象表示与存储管理](23-memory.md#question) · [八项方向及后续确认](24-interop.md#confirmation) | 129–136 |
| 24 | [标准库、外部函数接口与宿主交互](24-interop.md#question) · [八项方向及后续确认](25-packages.md#confirmation) | 137–144 |
| 25 | [包管理、依赖解析、构建系统与软件供应链](25-packages.md#question) · [八项方向及后续确认](26-deployment.md#confirmation) | 145–152 |
| 26 | [部署、运行观测与持续验证](26-deployment.md#question) · [八项方向及后续确认](27-testing.md#confirmation) | 153–160 |
| 27 | [测试、模拟、故障注入与验证方法的相互校验](27-testing.md#question) · [八项方向及后续确认](28-evaluation.md#confirmation) | 161–168 |
| 28 | [面向 Agent 的基准、对照实验与长期评估](28-evaluation.md#question) · [八项方向及后续确认](29-review.md#confirmation) | 169–176 |
| 29 | [人类审阅、Agent 协作与变更决策](29-review.md#question) · [八项方向及后续确认](30-workflow.md#confirmation) | 177–184 |
| 30 | [最小的端到端开发与维护流程](30-workflow.md#question) · [八项方向及后续确认](30-confirmation.md#confirmation) | 185–192 |
| 31 | [第一条可复用函数契约](31-contract.md#question) · [八项方向及后续确认](32-elicitation.md#confirmation) | 193–200 |
| 32 | [怎样提出候选契约，哪一个问题值得问人](32-elicitation.md#question) · [八项方向及后续确认](33-storage.md#confirmation) | 201–208 |
| 33 | [最小语义单元与物理存储模型](33-storage.md#question) · [八项方向及后续确认](34-index.md#confirmation) | 209–216 |
| 34 | [增量索引、语义查询与磁盘开销](34-index.md#question) · [八项方向及后续确认](35-incremental.md#confirmation) | 217–224 |
| 35 | [增量编译、验证与缓存失效](35-incremental.md#question) · [八项方向及后续确认](36-agent.md#confirmation) | 225–232 |
| 36 | [Agent 原生的程序阅读和修改方式](36-agent.md#question) · [八项方向及后续确认](37-library.md#confirmation) | 233–240 |
| 37 | [最小可用标准库与宿主交互](37-library.md#question) · [八项方向及后续确认](38-core.md#confirmation) | 241–248 |
| 38 | [第一版语言核心的能力范围](38-core.md#question) · [八项方向及后续确认](39-application.md#confirmation) | 249–256 |
| 39 | [第一个实际应用的选择、需求与验收](39-application.md#question) · [八项方向及后续确认](40-demo.md#confirmation) | 257–264 |
| 40 | [从语言设计走向第一个可用 Demo](40-demo.md) · [合成复核](40-demo.md#runs) | 收官 |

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

### 第二十一章导读

- [第 29 个函数](21-kernel.md#experiment) · [检查范围](21-kernel.md#scope) · [义务充分性](21-kernel.md#sufficiency) · [语义内核](21-kernel.md#kernel)
- [表示与转换](21-kernel.md#translation) · [可信基础](21-kernel.md#trust) · [复核起点](21-kernel.md#checker) · [剩余假设](21-kernel.md#basis)
- [现有两仓边界](21-kernel.md#current) · [复现条件](21-kernel.md#runs) · [方案对照与下一问](21-kernel.md#proposal)

### 第二十二章导读

- [计算复用](22-execution.md#repeat) · [业务事件](22-execution.md#events) · [资源计量](22-execution.md#budget) · [执行模型](22-execution.md#refinement)
- [优化前提](22-execution.md#optimization) · [源码到交付物](22-execution.md#delivery) · [解释与编译](22-execution.md#execution) · [运行时](22-execution.md#runtime)
- [首域现状](22-execution.md#current) · [Agent 诊断](22-execution.md#agent) · [复现条件](22-execution.md#runs) · [方案对照与下一问](22-execution.md#proposal)

### 第二十三章导读

- [标签与版本](23-memory.md#identity) · [访问与复用](23-memory.md#access) · [Rattle 与 Blood 对照](23-memory.md#references) · [不可变值与共享](23-memory.md#storage)
- [并发可见性](23-memory.md#concurrency) · [设备借用的八种时序](23-memory.md#device) · [存储上界](23-memory.md#bound) · [回收策略](23-memory.md#management)
- [Agent 诊断](23-memory.md#agent) · [复现与逐项对照](23-memory.md#runs) · [方案与下一问](23-memory.md#proposal)

### 第二十四章导读

- [保存与后续动作](24-interop.md#save) · [Rattle 与 Blood 对照](24-interop.md#references) · [标准库的责任](24-interop.md#library) · [外部接口](24-interop.md#ffi) · [回调时序](24-interop.md#callback)
- [授权与约束](24-interop.md#authority) · [独立复核排序](24-interop.md#sort) · [提交与恢复](24-interop.md#host) · [按声明复用](24-interop.md#reuse)
- [Agent 诊断](24-interop.md#agent) · [本仓回放](24-interop.md#current) · [复现条件](24-interop.md#runs) · [方案与下一问](24-interop.md#proposal)

### 第二十五章导读

- [两份升级的反例](25-packages.md#experiment) · [包与版本](25-packages.md#identity) · [依赖解析](25-packages.md#resolve) · [同一锁文件与两棵依赖树](25-packages.md#targets)
- [Blood 的依赖与授权](25-packages.md#blood) · [构建与缓存](25-packages.md#build) · [Rattle 自举对照](25-packages.md#rattle) · [来源与撤回](25-packages.md#supply)
- [旧依据复用](25-packages.md#evidence) · [回执绑定](25-packages.md#receipt) · [新旧交接](25-packages.md#migration) · [Agent 自动维护](25-packages.md#agent)
- [两站共用配置的选择](25-packages.md#automatic) · [复现条件](25-packages.md#runs) · [方案与下一问](25-packages.md#proposal)

### 第二十六章导读

- [前提变化与实际违反](26-deployment.md#premise) · [部署与准入](26-deployment.md#deployment) · [Rattle 与部署探测](26-deployment.md#references)
- [相同汇总与不同签发结果](26-deployment.md#observations) · [Blood 的采样与丢弃](26-deployment.md#blood) · [检查位置](26-deployment.md#guard) · [五种策略对照](26-deployment.md#experiment)
- [持续复核](26-deployment.md#continuous) · [异常与在途工作](26-deployment.md#action) · [恢复资格与历史责任](26-deployment.md#restore) · [Agent 处置](26-deployment.md#agent)
- [本仓运行观察检查](26-deployment.md#current) · [复现条件](26-deployment.md#runs) · [方案与下一问](26-deployment.md#proposal)

### 第二十七章导读

- [签发的真实效果](27-testing.md#effect) · [规范与变形测试](27-testing.md#spec) · [三笔订单](27-testing.md#orders) · [故障注入](27-testing.md#fault) · [无法区分的两段历史](27-testing.md#pending)
- [模拟器合并状态](27-testing.md#simulation) · [六种并发交错](27-testing.md#concurrency) · [验证方法互校](27-testing.md#methods) · [Rattle 与 Blood](27-testing.md#references)
- [有限回放对照](27-testing.md#differential) · [拒绝原因对照](27-testing.md#mutation) · [反例回放](27-testing.md#replay) · [缩减测试](27-testing.md#reduction)
- [Agent 主动检查](27-testing.md#agent) · [复现条件](27-testing.md#runs) · [方案与下一问](27-testing.md#proposal)

### 第二十八章导读

- [相同成绩与不同历史](28-evaluation.md#history) · [转运签任务族](28-evaluation.md#benchmark) · [局部与长期比较](28-evaluation.md#paths)
- [拆分收益来源](28-evaluation.md#controls) · [首轮预注册](28-evaluation.md#registered) · [三种编辑方式](28-evaluation.md#repository) · [风险与交付](28-evaluation.md#risk)
- [成本与上下文](28-evaluation.md#cost) · [公开装配实测](28-evaluation.md#bytes) · [评分器反例](28-evaluation.md#gaming) · [保留集](28-evaluation.md#holdout)
- [配对与不确定性](28-evaluation.md#statistics) · [阈值边界](28-evaluation.md#rounding) · [长期评估](28-evaluation.md#longterm) · [Rattle 与 Blood](28-evaluation.md#references)
- [换模型后接手](28-evaluation.md#experiment) · [复现条件](28-evaluation.md#runs) · [方案与下一问](28-evaluation.md#proposal)

### 第二十九章导读

- [维护者要作什么决定](29-review.md#decision) · [五个候选](29-review.md#transfer) · [原保证与输入资格](29-review.md#baseline)
- [审阅首屏](29-review.md#view) · [转运签示例](29-review.md#example) · [阅读预算](29-review.md#limits) · [Agent 分工](29-review.md#collaboration) · [Rattle 与 Blood](29-review.md#references)
- [两行改动的组合](29-review.md#merge) · [整合重查](29-review.md#integration) · [同一条报错](29-review.md#authority) · [需要人决定的选择](29-review.md#choice) · [决定效力](29-review.md#binding)
- [审阅有效性](29-review.md#effectiveness) · [开发者对照](29-review.md#experiment) · [改判与实际后果](29-review.md#impact) · [复现条件](29-review.md#runs) · [方案与下一问](29-review.md#proposal)

### 第三十章导读

- [两次交付](30-workflow.md#unit) · [任务选择](30-workflow.md#scope) · [第一次修订](30-workflow.md#baseline) · [交接依据](30-workflow.md#carry)
- [返程签](30-workflow.md#change) · [两处错误抵消](30-workflow.md#compensate) · [576 个组合](30-workflow.md#matrix) · [文本关系推导](30-workflow.md#relation) · [调用方复用](30-workflow.md#reuse)
- [完成与交付](30-workflow.md#completion) · [预算边界](30-workflow.md#budget) · [语言核心与工具](30-workflow.md#core) · [Rattle 与 Blood](30-workflow.md#references) · [首域对照](30-workflow.md#cross-check)
- [独立接手](30-workflow.md#handoff) · [完整流程](30-workflow.md#workflow) · [一屏审阅](30-workflow.md#review) · [方案取舍](30-workflow.md#controls) · [停止条件](30-workflow.md#threshold) · [复现条件](30-workflow.md#runs) · [方案与下一问](30-workflow.md#proposal)

### 第三十一至三十五章导读

<a id="第三十一章导读"></a>
<a id="第三十二章导读"></a>
<a id="第三十三章导读"></a>
<a id="第三十四章导读"></a>
<a id="第三十五章导读"></a>

- [可复用函数契约](31-35-guide.md#第三十一章导读) · [候选契约与反例](31-35-guide.md#第三十二章导读) · [最小语义单元](31-35-guide.md#第三十三章导读)
- [增量索引与查询](31-35-guide.md#第三十四章导读) · [增量编译与验证](31-35-guide.md#第三十五章导读)

### 第三十六至三十八章导读

<a id="第三十六章导读"></a>
<a id="第三十七章导读"></a>
<a id="第三十八章导读"></a>

- [Agent 阅读与修改](36-38-guide.md#第三十六章导读) · [最小标准库与宿主交互](36-38-guide.md#第三十七章导读) · [第一版语言核心](36-38-guide.md#第三十八章导读)

### 第三十九章导读

- [应用选择](39-application.md#choice) · [输入资格](39-application.md#input) · [计数与复核](39-application.md#rule) · [合成查错](39-application.md#rehearsal)
- [验证与反例](39-application.md#obligations) · [两次交接](39-application.md#handoff) · [日常验收](39-application.md#accept) · [长期维护](39-application.md#maintain)
- [复现条件](39-application.md#runs) · [两份源码和重放驱动](39-replay.md#programs) · [运行结果](39-replay.md#results) · [方案与下一问](39-application.md#proposal)

<a id="ch-39-confirmed"></a>

[第三十九章确认原文](40-demo.md#confirmation) · [身份错接反例](40-demo.md#counterexample) · [换资料与接手](40-demo.md#handoff)

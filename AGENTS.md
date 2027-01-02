# RadishAxiom 协作约定

本文件与 [RadishIntelligence/.github `agent-policy/v1`](https://github.com/RadishIntelligence/.github/tree/main/agent-policy/v1) 对齐，且**单仓完全自包含**（单仓会话启动时无需跨仓读取外部文件）。本仓边界独立，不复用 Radish 家族其他项目的实现边界。

## 称呼、语言与基本原则

- 对话开始或结束总结时称呼项目所有者为 `萝卜SAMA`。
- 默认使用简体中文讨论、说明与编写文档；代码、命令、路径、配置键、类型名、协议字段与外部项目名保留原文。
- `docs/` 是正式文档源；当前阶段、近期顺位、停止线与“当前不做”以 `docs/status/current.md` 为准，长期契约以专题和 ADR 为准。
- 只读最小文档链；文档与实现漂移时查明过期方并统一修正，不靠放宽检查掩盖漂移。
- 项目所有者当次明确要求优先于默认流程；触及语义、信任、公共格式、兼容性、许可证、依赖或外部状态时须先说明影响并确认。
- 严格区分设计、实现、静态检查、合成测试、实机验证以及已提交/已推送/已发布状态；结论不得超过本轮证据，严禁删断言或静默吞错。

## 任务文档路由

| 任务 | 优先读取 |
| --- | --- |
| 当前阶段、下一步、临时门禁 | [当前状态](docs/status/current.md) |
| 模块、上下游或验收进度变化 | 同批更新[架构与进度图](docs/architecture/architecture-map.html)，按[同步约定](docs/governance/agent-collaboration.md#architecture-map)定期复核 |
| 产品定位、命名和长期边界 | [产品定义](docs/product-definition.md) |
| Agent 协作、工作区、验证和交接 | [Agent 协作与执行规则](docs/governance/agent-collaboration.md) |
| 分支、PR、CI 和 Ruleset | [仓库治理](docs/governance/repository-governance.md)、[ADR 0001](docs/adr/0001-branch-and-pr-governance.md) |
| 文档编写标准、元数据与 A/B/C 同步 | [docs/STANDARDS.md](docs/STANDARDS.md) |
| 首域能力与验收边界 | [ADR 0002](docs/adr/0002-first-target-domain-and-benchmarks.md)、[首域语义 v0.2](docs/semantics/keyed-finite-table-semantics-v0.2.md)、[旧语义](docs/semantics/keyed-finite-table-semantics.md) |
| IR、迁移与义务 | [IR v0.2](docs/ir/axiom-ir-v0.2.md)、[旧 IR v0.1](docs/ir/axiom-ir-v0.md)、[显式迁移](docs/ir/ir-v0.1-to-v0.2-migration.md)、[P2 义务](docs/evidence/ir-derived-obligations-v0.2.md) |
| Axiom Evidence 与独立复核 | [Evidence v0.1](docs/evidence/axiom-evidence-v0.md)、[v0.2 候选及迁移范围](docs/evidence/README.md) |
| 基准或 Agent 实验 | [基准语料](docs/benchmarks/keyed-finite-table-corpus-v0.md)、[实验预注册](docs/experiments/agent-representation-preregistration-v0.md) |
| 版本、实现宿主或兼容性 | [ADR 0003](docs/adr/0003-version-identities-and-compatibility-layers.md)、[ADR 0004](docs/adr/0004-raxc-production-implementation-language.md) |
| 许可证、第三方材料和商业边界 | [许可证与生态策略](docs/licensing-strategy.md) |

完整索引见 [docs/README.md](docs/README.md)。

## 协作与推进规则

- **脏工作区保护**：开工先查 `git status`、分支、上游和暂存区；基线与描述不符先报告，保护用户与并行修改。
- **项目生命周期口径**：以 `docs/status/current.md` frontmatter 的 `projectLifecycle` 为准（`active` 持续迭代、`maintenance` 观察维护且不停止迭代、`paused` 外部阻塞暂缓、`frozen` 整仓只读）。**仅 `frozen` 锁定整仓只读**；`maintenance` / `paused` 期间仓库治理、文档维护、缺陷修复与所有者安排的新功能照常推进，且**不得因发布正式版或阶段收口自行切换生命周期**。
- **两级方案确认**：审阅或诊断保持只读；需求明确且不触及语义、信任、公共格式、兼容性、依赖、许可证或外部状态时直接实施。
- **高风险先查证再确认**：存在实质歧义或触及上述高风险边界时，先完成独立只读查证，再一次性集中列出方案与待确认项。
- **带建议提问**：遇到无法确定、需要项目所有者决策的事项时，提出问题的同时须附带推荐方案或建议及简短理由。
- **原子工作流包与防 AI 噪音**：未要求提交时只交付本地差异与验证结果；用户可一次授权整条“精确提交 → 推 dev → PR → 合入 master → 快进回流 dev”原子流；默认不将 push、PR 或部署作为下一步建议或反复追问。

## 子代理调度

- 默认由主代理独立完成任务；仅当存在边界清晰、低耦合、可并行或适合独立验证的子问题时，才派发子代理。任务难度本身不是增派子代理的理由，难而耦合紧密的工作由主代理亲自推进。
- 每个子代理只承担一个明确的交付物，派发时说明目标、范围、输出格式和停止条件；需要写文件时，各子代理的写入范围不得重叠。
- 控制规模：简单任务不派；一般任务允许派 1～2 个；确有多个独立子问题时再并行派发 3～4 个，单轮任务最大并发不超过 5 个，如需更大并发可向用户申请增派；非用户明确要求不做多层嵌套。
- 子代理只回传结论、关键证据（文件路径与行号、命令或测试结果）、不确定性和未完成项；不回传原始日志、大段代码和探路过程。
- 主代理负责汇总、决策、写回和最终验收；子代理的结论须核对关键证据后方可采信。

## 操作与授权边界

### 可直接执行

- 任务范围内的代码、文档与配置读写。
- 文本卫生、格式化、静态分析、构建、测试及只读 Git 操作。

### 须事前说明并取得当次授权

（事前说明目标、副作用、时长与回滚方案；历史授权不延续。）

- 安装、升级或移除依赖，以及会改变 lockfile 的命令。
- 启动长期服务、桌面应用或交互进程。
- 写入 GitHub Rulesets、仓库设置、Secrets、环境或其他远程状态。
- push、创建 PR、发布包、tag / Release、部署或外发消息。
- 修改系统配置、权限、证书、密钥链、注册表或全局工具。
- 破坏性 Git 操作、共享分支历史重写或删除数据。

### P0 不可逾越红线

- 严禁未要求提交时自动 commit、未授权改写共享历史，或使用 `reset` / `checkout` / 清理破坏脏工作区。
- 严禁对仓库根、用户目录、未解析变量或宽泛 glob 执行递归删除、覆盖或批量移动。
- 严禁将凭据、token、私钥、恢复码与真实敏感输入写入命令参数、日志、截图、fixture、Evidence、提交或对话。
- 严禁生产实现自证正确，或互换五态（`proved`、`checked`、`unknown`、`failed`、`trusted`）及将测试/静态检查升级为形式证明。
- 严禁通过删除断言、静默吞错、占位冒充完成或放宽检查掩盖漂移。

## 本项目长期边界与领域红线

- **规范相对性**：正确性只能相对于明确规范成立，不得将“满足规范”写成“符合真实意图”。
- **显式信任边界**：外部调用、求解器假设、未验证代码、运行时依赖、可信输入与副作用必须显式进入信任或能力边界。
- **`proved` 可追溯**：任何 `proved` 声明须可追溯义务、规则、假设、工具版本与未覆盖边界；命令或测试成功不自动升级证据级别。
- **独立复核架构**：同一语义尽量唯一规范化；Axiom Evidence 须版本化、可导出并可由小于生产验证器的独立检查路径复核；参考验证器、优化验证器与独立 checker 职责分离。
- **规范变更审查**：规范变更是高风险变更，须审查过弱、遗漏或错误假设，并补正例、负例、反例与兼容性验证。
- **语义先于语法**：先定义类型化语义、IR、义务与 Evidence，再扩展表面语法。
- **第三方与数据边界**：引入第三方代码、数据、模型或资产须记录来源、版本、许可证与归属（“公开可访问”不等于“可自由再分发”）；生成产物与测试只用合成或脱敏数据并可追溯生成入口。
- **许可证传播红线**：生成产物与用户程序不得因使用编译器而被意外施加项目许可证；嵌入运行时或模板时单独确认授权边界。

## Git、验证与高频命令

- **常态开发与分支**：常态串行任务直接在 `dev` 开发（`dev` 不启用 branch protection，普通 push 不触发 CI），不自动创建临时分支或 worktree；隔离、并行写入、高风险改动或外部贡献使用 `agent/<topic>` 或对应主题分支。
- **主线 PR 与回灌**：`master` 为稳定主线，只通过 PR 合并（允许 merge / rebase，禁 squash），合并后须立即将最新主线快进回流至 `dev`；详见[仓库治理](docs/governance/repository-governance.md)与 [ADR 0001](docs/adr/0001-branch-and-pr-governance.md)。
- **机械兜底与交接**。启用 `.githooks` 后，`commit-msg` 检查 Conventional Commits 标题与 AI 署名，范围与 [PR 检查](docs/governance/repository-governance.md#提交检查范围)有差异。运行 `./scripts/check-repo.sh` 检查文本、路径、体量、链接与架构图，交接前复核 `git diff`、`git status` 和未跟踪文件。
- **单文件体量门禁**：单文件源码与文档体量由 `.radish-size/check.sh`（`.radish-size/policy.tsv`）在 Git 钩子与 CI 强制约束（行数、UTF-8 字节数、最长单行与非空行平均字节数四维硬上限；存量超标文件只许缩小或持平，禁止压成长行规避）。
- **目录门禁**见[仓库治理](docs/governance/repository-governance.md#目录与契约路径)。新增机器契约使用 `contracts/<domain>/vX.Y/`，不得改写已绑定的旧路径和生成器来迁就目录变更。

```sh
bash .radish-layout/check.sh --audit
./scripts/check-repo.sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
cargo test --workspace --all-targets --locked --offline
```

## 入口文件维护

- 仅跨任务、跨阶段且必须在读取专题前生效的长期约束写入 `AGENTS.md`；阶段状态、临时门禁与批次事实归 `docs/`。
- `CLAUDE.md` 保持精确 3 行 `@AGENTS.md` 指针模板，不复制正文。
- 入口文件硬上限为 `300 行 / 20 KB`（由 `scripts/check-repo.py` 强制校验）。

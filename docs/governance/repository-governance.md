---
maintenance: normative
---

# RadishAxiom 仓库治理

本文面向维护者、贡献者和自动化协作者，统一说明仓库内规则、GitHub 远程强制项及其演进方式。具体分支决策见 [ADR 0001](../adr/0001-branch-and-pr-governance.md)。

## 规则层级

发生冲突时按以下职责判断，不用低层文件覆盖高层边界：

1. `LICENSE` 与第三方许可证决定法律授权。
2. `SECURITY.md` 决定漏洞报告与披露方式。
3. `docs/product-definition.md` 决定产品长期定位和语义原则。
4. `docs/adr/` 决定已接受的长期架构与治理决策。
5. 本文决定仓库操作、PR、CI 和远程设置的一致口径。
6. `AGENTS.md` 与 `docs/governance/agent-collaboration.md` 决定协作者在任务中的执行方式。`CLAUDE.md` 只指向根入口。
7. `docs/status/current.md` 决定当前阶段、近期重点、临时门禁和当前验证入口。
8. `.github/` 和 `scripts/` 实施可自动执行的门禁，不自行创造与文档冲突的新政策。

如果规则与实现不一致，应先判断哪一方已经过期，再在同一变更中统一修正；不得仅修改检查器来掩盖政策漂移。

## 仓库内治理资产

| 资产 | 职责 |
| --- | --- |
| `AGENTS.md` | 启动级长期协作、执行边界、可信性红线和任务路由。`CLAUDE.md` 只保留三行指针 |
| `docs/governance/agent-collaboration.md` | 按任务读取的稳定协作、工作区、验证和交接细则 |
| `CONTRIBUTING.md` | 面向外部贡献者的最小入口 |
| `CODE_OF_CONDUCT.md` | 社区讨论、审查和违规处理边界 |
| `SECURITY.md` | 私下漏洞报告与安全问题范围 |
| `.editorconfig` / `.gitattributes` / `.gitignore` | 编码、换行、生成物和本地状态边界 |
| `scripts/check-repo.*` | 无第三方依赖的本地与 CI 仓库基线 |
| [本地钩子](../../.githooks/)、[资产](../../.radish-assets/check.sh)、[体量](../../.radish-size/check.sh)与[目录](../../.radish-layout/check.sh) | 按事件检查提交消息、二进制资产、源文件与文档体量和目录结构 |
| `.github/PULL_REQUEST_TEMPLATE.md` | PR 影响面、证据、风险和回流记录 |
| `.github/ISSUE_TEMPLATE/` | 缺陷复现、语义提案与安全报告分流 |
| `.github/workflows/pr-check.yml` | PR 自动检查和稳定聚合 context |
| `.github/rulesets/` | 远程 `master` 保护的声明式模板与运维说明 |
| `docs/adr/` | 已接受治理决策及理由 |

## 分支与提交

- `master` 是 GitHub 默认稳定主线；`dev` 是常态开发与集成分支。
- 串行推进的普通任务直接进入 `dev`；外部贡献、并行写入、风险隔离或明确评审需求通过主题分支 PR 进入 `dev`，阶段性稳定化和 hotfix 才进入 `master`。
- 需要主题分支时，使用 `feature/*`、`fix/*`、`docs/*`、`proposal/*`、`experiment/*`、`chore/*` 或 `hotfix/*`；Agent 不自动创建 `codex/*` 分支或额外 worktree。
- 共享分支禁止 force push 和破坏性历史重写。
- 提交遵循 Conventional Commits，允许类型以 [CONTRIBUTING](../../CONTRIBUTING.md#提交信息) 为准；其中 `research` 用于研究方案、测量与有限比较，不自动代表生产能力、工具接受或形式证明。允许 Git 生成的正常 merge commit。
- 提交使用真实贡献者身份，不加入 AI 协作者署名。

### 提交检查范围

| 入口 | 实际检查 |
| --- | --- |
| `core.hooksPath` 指向 `.githooks` 时 | [pre-commit](../../.githooks/pre-commit) 按 `--staged` 检查资产、体量和目录，[commit-msg](../../.githooks/commit-msg) 检查标题及署名模式，[pre-push](../../.githooks/pre-push) 将同一组拟推送引用交给三项检查 |
| [仓库检查](../../scripts/check-repo.py) | 指定 `--base-ref` 时检查提交范围内的标题和 PR 差异。不带该参数时检查工作树及暂存区差异，不检查提交历史 |
| [PR 工作流](../../.github/workflows/pr-check.yml) | `Repo Hygiene` 对 PR 运行资产和体量的 `--range <base> <head>`，仓库检查传入基线。手工调度跳过这两项范围检查，仓库检查不传基线。两种入口都执行目录全量审计和契约布局回归。独立文档回归另跑 |

[体量策略](../../.radish-size/policy.tsv)固定采用基线。范围检查排除该基线及其祖先，逐次核对其余提交。脚本按文件类别限制行数、总字节数和最长行字节数，非空行达到 20 行时另核对非空行平均字节数。已有超限维度不得增长。仅运行 `./scripts/check-repo.sh` 不能覆盖这项检查。

本地钩子与提交范围检查的标题规则存在差异。`research` 符合贡献指南和范围检查，本地钩子仍会拒绝。`style` 和带大写 scope 的标题可通过本地钩子，但会被范围检查拒绝。范围检查只读标题，不扫描正文署名。现行提交约定不变，钩子实现待单独对齐。

### 目录与契约路径

[目录策略](../../.radish-layout/policy.tsv)采用家族 [layout-policy/v1](https://github.com/RadishIntelligence/.github/tree/main/layout-policy/v1)。检查器随仓保存，无需相邻仓库。运行 `bash .radish-layout/check.sh --audit` 检查索引中的全部路径和工作区顶层嵌套仓库。新增文件暂存后再跑 `bash .radish-layout/check.sh --staged`。策略升级时复核中央脚本摘要与版本，例外须限定规则、路径、理由和退出条件。

新引用使用 [`contracts/<domain>/vX.Y/`](../../contracts/README.md)。旧版清单中的路径、生成器源码以及部分规范和 ADR 的原文已参与摘要计算。例如 AX-B02、AX-B04 的试验清单还绑定了生成脚本的字节。为复现原结果，Git 须检出[固定清单](../../scripts/contract_layout.py)中的仓内相对符号链接。将链接检出为普通文本的工作区无法复核这些材料。

仓库检查在调用生成器前验证旧入口及其目标。隔离实验只复制普通文件，再在临时副本内重建清单中的相对链接。运行 `python3 -B scripts/test-contract-layout.py` 核对错指、缺失、转接目录及新增平铺版本等拒绝路径。新版本不添加别名。仅在原绑定已按版本迁移或退役、历史复现入口可用，且生成器、Rust、隔离副本和跨仓对照均通过后，才逐项移除旧入口。

示例脚本使用 [`./scripts/rax`](../../scripts/rax)。cvc5 的[无盘首启](../../scripts/cvc5-build-support/bootstrap/)和[块存储](../../scripts/cvc5-build-support/block-storage/)按功能归档。历史回执中的路径、启动器名称、签名标识和协议值沿用当时的记录。仅本机合成夹具使用当前 macOS SDK，正式构建的工具链锁定和[暂停范围](../status/current.md#暂停轨道与恢复依据)不变。

## PR 审查重点

所有 PR 都应说明目标、范围、实际验证、未验证内容、风险和回滚。以下变化还必须额外说明：

| 变化 | 必需说明 |
| --- | --- |
| 表面语法 | 对规范化语义的唯一映射、歧义和迁移 |
| 类型 / 效果 / 契约 | 新验证义务、错误路径和兼容性 |
| Axiom IR | schema / version、规范化、序列化和消费者影响 |
| Axiom Evidence | 可复核性、完整性、版本和独立检查器影响 |
| 求解器 / 后端 | 假设、非确定性、资源限制和 `unknown` 传播 |
| 外部能力 / I/O | 权限、信任边界、失败模式和审计信息 |
| 验证状态 | `proved`、`checked`、`unknown`、`failed`、`trusted` 的准确迁移 |
| 安全或供应链 | 威胁、依赖来源、凭据与发布完整性 |

合并门禁验证实现满足已声明规范，不替代对规范本身的审查。

## Ruleset 基线

当前目标状态：

| 项目 | 策略 |
| --- | --- |
| 保护分支 | 仅 `master` |
| PR 要求 | 必须 |
| 删除 / force push | 禁止 |
| required context | `Candidate Quality` |
| strict / up-to-date | 启用 |
| review conversation | 必须解决 |
| 审批数 | 单人阶段为 `0` |
| CODEOWNERS | 暂不启用 |
| 合并方式 | merge commit、rebase merge |
| squash merge | 禁用 |
| 管理员 bypass | 仅 Pull Request 内 |
| commit signature | 暂不强制 |
| tag / release rules | RadishAxiom 产品发布待具体版本后设计；独立 Checker payload 只按 ADR 0010 的专用 namespace / immutable Release 执行 |

远程 GitHub 设置才具有强制力；仓库模板负责审阅、复现和防止口径丢失。修改远程前后都应导出或读取实际状态，并确认没有创建重复 Ruleset。

## CI 契约

`Candidate Quality` 是 Ruleset 唯一绑定的稳定聚合 job。日常 CI 的三个组件 `Repo Hygiene`、`Rust Quality (Linux amd64)`、`Rust Tests (Linux amd64)` 与聚合 job 均使用标准 `ubuntu-24.04` runner。真实远程运行的验收进度见[当前状态](../status/current.md)。`Repo Hygiene` 覆盖：

- 必需治理文件是否存在；
- UTF-8、BOM、LF、末尾换行与尾随空格；
- JSON 可解析性；
- Markdown 相对路径、常用行内链接的同页与跨页标题片段、显式锚点和[逐条历史勘误](link-errata.md)。
- [文档元数据](../STANDARDS.md)与架构图来源、日期及依赖。文档检查的独立回归命令为 `python3 -B scripts/test-doc-checks.py`。
- 路径和大文件上限；
- `AGENTS.md` 入口上限与 `CLAUDE.md` 三行指针；
- Ruleset、PR workflow 与 required context 契约；
- PR diff 空白和 Conventional Commits。

该 job 还通过仓库检查器运行基准、机器契约、摘要链、指定态 bundle、实验注册和 Python launcher 一致性检查，以及以下生成与拒绝检查：

- IR 类型、节点、契约、完整文档和 v0.2 迁移向量：`scripts/generate-ir-{type,node,contract,document,v02}-vectors.py --check`。
- P2 全集与正负例：`scripts/generate-p2-profile-review.py --check`。
- P3 查询支持清单与独立有限求值期望：`scripts/generate-p3-query-review.py --check`、`scripts/generate-p3-query-vectors.py --check`，以及 `scripts/generate-p3-{totality,cardinality,coverage}-vectors.py --check`。
- P3 空效果与字段来源结构记录：`scripts/generate-p3-{effect,origin}-vectors.py --check`。
- source-tar / Debian source-chain 的合成拒绝：`check-source-tar-inventory.py` / `check-debian-source-chain.py`，各限 30 秒，超时或非零退出使仓库门禁失败。

上述 IR / P2 / P3 生成器使用 Python 标准库，不调用 Rust 生产实现；`--check` 核对已提交材料的一致性，不替代 Rust 组件测试。P3 对 Rust 实际输出 SMT 文本的独立解释、对实际结构记录的独立重建及篡改拒绝由 Cargo 测试触发，不由材料生成成功推定；结构记录核对不扩张公共 kernel / certificate 支持集合。来源检查不下载实际归档、不验签、不盘点容器或模拟安装；其他批次独立命令及合成测试也不会因文件位于仓库内而自动进入默认门禁。

`Repo Hygiene` 不运行 Cargo，也不执行真实 checker、cvc5、Node 或 Hypervisor。普通 `dev` push 不自动触发 CI；当前 workflow 由面向 `dev` / `master` 的 PR 或手动调度触发。

### Rust 工程门禁

两个 Rust job 独立执行。`Rust Quality` 运行格式检查和 Clippy，warnings 视为错误。`Rust Tests` 运行 Linux amd64 上的 workspace 全 target 测试，包括该平台启用的合成进程测试。聚合使用 `if: always()` 等待三个组件，只有三个结果全部为 `success` 才通过。失败、取消、跳过或缺失结果均阻塞门禁。

为缩短 IR 和查询回归的执行时间，仅在 `Rust Tests` 的测试步骤设置 Cargo `test` 配置的 `opt-level=1`，显式保留 `debug-assertions=true` 和 `overflow-checks=true`。仓库检查器将这三项与完整测试命令一起核对。本机默认测试、Clippy 和交付构建沿用各自配置。比较耗时时需计入编译开销，并核对测试范围与跳过项。

改动涉及 Darwin Store、Checker 的 Darwin 持久化或相关进程恢复路径时，在受支持的本机 macOS arm64 环境执行[原生回归](../status/current.md#验证入口)，在 PR 记录宿主版本、结果和未覆盖项。独占重命名、跨进程并发和崩溃恢复以这份本机结果为准。GitHub 上的 macOS runner 仅用于必须在其上执行的 macOS 安装包构建。

平台与工具准备由仓库内的 [Rust setup composite action](../../.github/actions/setup-rust/action.yml) 复用：

- 使用 GitHub-hosted `ubuntu-24.04`，执行前核对 `Linux` / `x86_64`，记录内核、runner image 和 rustup 版本。每个 Rust job 上限 20 分钟。标签固定 Ubuntu 发行版，实际镜像版本以运行日志为准。 [GitHub runner 平台表](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)
- 使用 image 已有 rustup，在 `RUNNER_TEMP` 新建独立 `RUSTUP_HOME`。从 Rust 官方 HTTPS dist 读取精确 channel manifest，与现有登记摘要核对后安装 `1.97.1-x86_64-unknown-linux-gnu` 的 `minimal`、`rustfmt`、`clippy`，并禁止 rustup 自更新。这是 CI 用途的工具身份核对。产品工具接受按[制品验收登记](../../contracts/toolchain-payload-acceptance/v0.1/README.md)处理。
- Cargo / rustc 命令显式指定完整 toolchain，避免环境中的 `RUSTUP_TOOLCHAIN` 覆盖 pin；核对实际 rustc release / host 与 Cargo version，并记录 quality component 身份。channel 摘要检查与 rustup 的下载校验仍信任 runner image、rustup 和官方分发服务，不构成工具源码可复现构建或产品供应链 qualification。
- 准备阶段以 `cargo fetch --locked --target x86_64-unknown-linux-gnu` 获取现有 lockfile 对应目标的依赖，后续 Clippy 和测试使用 `--locked --offline`。临时 toolchain 和 Cargo 缓存随 hosted job 销毁。
- 仓库基线检查固定 job、平台、命令、聚合依赖与结果绑定，防止接入后静默退回仅文本检查。修改门禁时应复验一个真实 Rust 故障能阻断聚合，同时核对取消 / 跳过结果；本地执行聚合 shell 不能替代 GitHub 的实际调度和失败传播验收。

这些 job 只检查仓库已有实现，不运行真实 checker、cvc5、Node 或 Hypervisor。远程推送 / 调度仍需按具体任务授权，Ruleset 或设置修改单独授权；首次运行已经完成不构成后续远程动作的授权。本地命令、实际验收与未覆盖范围由[当前状态](../status/current.md)维护。

后续按真实能力与风险把以下组件逐步加入聚合，而不是把所有逻辑堆进一个难定位的 job：

- 解析器、类型与效果系统测试；
- Axiom IR schema 和规范化兼容性；
- 验证义务、反例和状态传播；
- Axiom Evidence 重放与独立检查；
- 参考解释器、代码生成和目标后端；
- 依赖、许可证和供应链安全；
- 跨平台或可复现构建。

## 变更同步矩阵

| 变更 | 必须同步检查 |
| --- | --- |
| 分支或合并策略 | ADR、本文、Ruleset README/JSON、PR 模板 |
| required context 或 CI 组件 | workflow、Ruleset README/JSON、检查器、ADR |
| Agent 协作或执行边界 | 核对 `AGENTS.md`、Agent 协作专题、相关检查器或模板，并复核 `CLAUDE.md` 三行指针 |
| 当前阶段、临时门禁或验证入口 | `docs/status/current.md`，涉及阶段、验收或阻塞时[同批更新架构图](agent-collaboration.md#architecture-map)，公开摘要变化时再更新根 README |
| 语义或公共格式 | 产品定义、对应专题 / ADR、PR 影响面、兼容性测试 |
| 许可证或贡献授权 | `LICENSE`、许可策略、CONTRIBUTING、README |
| 安全报告边界 | SECURITY、PR 模板、相关威胁模型或运行手册 |

## 演进停止线

- 没有真实所有权结构时不创建装饰性 CODEOWNERS。
- 没有可稳定执行的检查时，不把占位 job 设为 required。
- 没有具体产品版本、发布载体、支持矩阵与兼容 / 回滚验收时，不创建产品自动发布和 tag 保护幻象；独立 checker payload 的专用不可变发布只按 [ADR 0010](../adr/0010-checker-runtime-payload-durable-registration.md) 执行，不冒充产品 Release。
- 不复制兄弟项目的语言栈、应用检查、平台脚本或业务风险清单。
- 不把当前阶段、临时门禁、“当前不做”、易过期命令或批次事实复制到 Agent 根入口。
- 不用更多文档替代自动化；稳定规则一旦可机器验证，应进入 `scripts/check-repo.py` 或后续正式检查组件。

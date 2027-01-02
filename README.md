# RadishAxiom

**面向 AI Agent 的验证优先语言与可信语义层**

> Constraints in. Evidence out.

我们希望下一位 Agent 即使没有读过上一次对话，也能知道一次修改必须守住哪些约束。RadishAxiom 以统一语义模型为核心，为 LLM / Agent 设计编程语言，追求强正确性保证，让工程师能读懂、接手和长期维护同一份程序。

[为什么创造这门语言 · 初心原文](docs/records/2026-12-28-founding-intent.md) · [设计目标与总体架构](docs/architecture/language-design.md) · [长期规划](docs/development-plan.md#language-roadmap)

## 命名

- 项目与仓库：`RadishAxiom`
- 规划子域名：`axiom.radishx.com`
- 语言源文件：`.rax`
- 编译器：`raxc`
- 核心中间表示：Axiom IR
- 验证报告：Axiom Evidence

## 设计方向

- 语义先于表面语法。先冻结类型化语义与验证边界，再决定书写形式。首版生产入口使用 Axiom IR。[`.rax` 候选写法](docs/research/surface-syntax.md)中，A 类子集已有仓内原型。
- 约束显式：前置条件、后置条件、不变量、效果和信任边界进入正式语义。
- 编译器即审计员：编译结果必须区分已证明、已检查、未知、失败与受信任假设。
- 证据可复核：验证输出采用稳定、机器可读并可独立检查的形式。
- 人机分层。长期探索机器原生表达。开发者通过可读源码、语义差异和反例审阅程序。不同表达共享语义，具体写法与存储形式仍待验证。
- 小可信内核：优先缩小需要无条件信任的实现与外部依赖范围。

## 当前状态

[第一阶段语言工程总结](docs/records/language-engineering/phase-one-retrospective.md)回顾了两段表程序的类型化交接、三份程序的资源边界、一次独立修复与[正式管线对照](docs/records/language-engineering/04-verification-alignment.md#pipeline)。

[第二阶段语言工程](docs/language-engineering-phase-two.md)四项已完成。[独立接手与阶段总结](docs/records/language-engineering/phase-two-04-independent-handoff.md)记录了一位维护者如何区分保证违反、查询超限、分组编码缺件与重放资源不足。v0.5 的 [`select.rax` 第 19 行保证](docs/records/language-engineering/phase-two-01-select-rendering.md#stop)仍在生成查询时超限。[同槽查找试算](docs/records/language-engineering/phase-two-03-lookup-slots.md)仅在临时副本中渲染出 329,093 字节的全文。

[第三阶段语言工程](docs/language-engineering-phase-three.md)已完成[同槽查找设计](docs/query/same-slot-lookup-review.md)、[P3 编码与对照](docs/records/language-engineering/phase-three-02-same-slot.md)、[P4-A 离线规划](docs/records/language-engineering/phase-three-03-slot-plan.md)和 [P4-B 合成重放](docs/records/language-engineering/phase-three-04-slot-replay.md)。显式选择 v0.6 / 请求 0.3，可在原预算下一次准备 `select.rax` 的 5 项结构材料与 11 份请求。八版合成材料中，240 份候选与直接世界的重放结果一致，48 份非法输入未生成候选。未运行求解器。

[第四阶段语言工程](docs/language-engineering-phase-four.md)已按 [ADR 0040](docs/adr/0040-typed-application-handoff.md)完成[普通构建的类型化交接](docs/records/language-engineering/phase-four-02-ordinary-build.md#run)。[复盘单](docs/records/language-engineering/phase-four-03-application.md)已改用一个 Rust 子进程，Python 核对汇总和实际绑定后放行第二段。[独立维护与阶段验收](docs/records/language-engineering/phase-four-04-independent-maintenance.md#retrospective)已完成。六窗改名前后保持下游行为，改名仅限隔离副本。

[第五阶段](docs/language-engineering-phase-five.md)已完成[分组重放审查](docs/records/language-engineering/phase-five-01-replay-resources.md)与[计算结构对照](docs/records/language-engineering/phase-five-02-aggregate-comparison.md)。保留完整重算和原计费，接下来用复盘单验证 Agent 开发体验与连续维护。

首域为有键有限表的确定性纯转换。目前可用[内部组件](crates/axiom-ir/README.md)核对 IR v0.2、生成义务并在具体输入上重放目标。完整 `raxc` 编译运行入口、产品 checker runtime 和 Agent 收益尚未验收。

[离线 Agent 查阅复盘单](crates/axiom-ir/examples/rax/review/README.md)用两段 `.rax` 处理公开合成窗口。可查阅[应用开发与独立维护总结](docs/records/2027-01-01-agent-review-retrospective.md)和[真实来源审查范围](docs/agent-review-real-source-feasibility.md)。

**从源码运行 Hello World**。在 macOS arm64 的仓库根目录运行下面的命令。带注释的 [`main`](crates/axiom-ir/examples/rax/hello-main.rax) 无需输入文件。驱动核对返回值后向标准输出写一行 `Hello World`。

```sh
./scripts/rax demo hello-main
```

试试 `./scripts/rax demo greet`。[带注释的纯函数](crates/axiom-ir/examples/rax/greet.rax)用参数、局部值和文本拼接生成同一句话。`./scripts/rax view crates/axiom-ir/examples/rax/greet.rax` 从内部表示生成可读源码，回译并核对绑定后才显示。

[纯函数与人机分层](docs/semantics/pure-functions.md)目前只覆盖仓内纯文本原型，未开放独立的 Agent 输入格式，不生成表 IR、P2 或 Evidence。按[小程序与排错指南](crates/axiom-ir/guides/rax.md)试试 `./scripts/rax demo hello-short`，对照表转换如何逐行生成问候，再用 `./scripts/rax demo tiers` 和 `./scripts/rax demo usage` 练习连接与分组。

**从文件审阅候选**。运行[仓内示例 `offline_review`](crates/axiom-ir/guides/offline-review.md)，用 `inspect` 查看完整义务，用 `inspect --target` 查回原条件和上游节点。用 `replay` 重放[连接与汇总](crates/axiom-ir/guides/offline-review.md#replay)或[工单双世界](crates/axiom-ir/guides/offline-review.md#pair)、缩减反例。用 `compare` 对照订单修正或[库存案例](crates/axiom-ir/guides/offline-review.md#stock)中的前提收窄与保证削弱，用 `batch` 导出和复核[订单离线批次](crates/axiom-ir/guides/offline-review.md#batch)。参见[四题定位与三种写法](docs/research/obligation-location.md)和[横向开发路线](docs/development-plan.md#horizontal)。

**从订单示例入手**。对同一笔订单，可以[定位错误并缩减输入](crates/axiom-ir/guides/order-diagnosis.md)，再[对照修正前后](crates/axiom-ir/guides/order-results.md)。只保留订单 `b` 时，净额从错误的 25 分恢复为 15 分。这份输入没有触发丢失零净额行的另一种错误，无法据此判断所有订单。

**看清验证范围**。首题每个候选的 13 项义务可以离线准备 4 项结构材料和 9 份后端请求。实际后端结果、完整 Evidence 与同摘要独立复核仍待验收，P6 关闭。[四题覆盖表](docs/query/verification-coverage.md)分别列出查询编码、请求、重放和未覆盖范围。[隔离索引试验](docs/query/high-capacity-index-review.md#完整查询试验)中，连接的 12 份查询和工单导出的 3 份保证、4 份总性查询在原容量下均小于 1 MiB。现有求解请求入口仍不接收这种编码。

[当前状态与停止线](docs/status/current.md) · [开发目标与验收计划](docs/development-plan.md) · [能力专题地图](docs/topics.md)

## 文档

- [架构与进度图（离线 HTML）](docs/architecture/architecture-map.html)
- [文档入口](docs/README.md)
- [机器契约入口](contracts/README.md)
- [产品定义与首批工作流](docs/product-definition.md)
- [许可证与生态策略](docs/licensing-strategy.md)
- [仓库治理](docs/governance/repository-governance.md)
- [参与贡献](CONTRIBUTING.md)
- [社区行为准则](CODE_OF_CONDUCT.md)
- [安全策略](SECURITY.md)

## 仓库检查

Rust production workspace（工具链与依赖已验收并安装后）：

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
cargo test --workspace --all-targets --locked --offline
```

先核对实际工具链是否为 `rust-toolchain.toml` 的精确版本；环境 override 会影响选择。当前 macOS arm64 主机的显式命令见[验证入口](docs/status/current.md#验证入口)。命令不授权自动安装工具链或依赖。

仓库级检查要求 Git 保留[冻结契约的相对符号链接](docs/governance/repository-governance.md#目录与契约路径)。新引用直接使用 `contracts/<domain>/vX.Y/`。

macOS、Linux 或 Git Bash：

```bash
bash .radish-layout/check.sh --audit
./scripts/check-repo.sh
```

Windows PowerShell：

```powershell
pwsh ./scripts/check-repo.ps1
```

`Candidate Quality` 聚合仓库检查、Rust 格式与 Clippy、Rust 测试，三个组件必须全部通过。PR 还检查[资产、体量与目录](docs/governance/repository-governance.md#提交检查范围)。[PR 工作流](.github/workflows/pr-check.yml)使用 `ubuntu-24.04` 的 Linux amd64 环境。Darwin 原生存储与恢复另在本机验证。普通 `dev` push 不自动触发 CI。详见[仓库治理](docs/governance/repository-governance.md#rust-工程门禁)和[验证入口](docs/status/current.md#验证入口)。

## 许可证

本项目采用 [Apache License 2.0](LICENSE)。第三方组件及精确依赖记录见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)，仍遵循其各自许可证；项目名称与标识不因本许可证而获得商标授权。

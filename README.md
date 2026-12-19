# RadishAxiom

**面向 AI Agent 的验证优先语言与可信语义层**

> Constraints in. Evidence out.

RadishAxiom 是 Radish 家族中面向 AI Agent 的语言与可信语义项目。它将约束、类型、效果和验证义务置于语言核心，由编译器审计程序并输出可复核的证据，而不是只生成可执行产物。

## 命名

- 项目与仓库：`RadishAxiom`
- 规划子域名：`axiom.radishx.com`
- 语言源文件：`.rax`
- 编译器：`raxc`
- 核心中间表示：Axiom IR
- 验证报告：Axiom Evidence

## 设计方向

- 语义先于表面语法。先冻结类型化语义与验证边界，再决定书写形式。当前程序用 Axiom IR 表达，[`.rax` 候选写法](docs/research/surface-syntax.md)仍处于研究阶段。
- 约束显式：前置条件、后置条件、不变量、效果和信任边界进入正式语义。
- 编译器即审计员：编译结果必须区分已证明、已检查、未知、失败与受信任假设。
- 证据可复核：验证输出采用稳定、机器可读并可独立检查的形式。
- 人机分层：Agent 使用规范化表示，人类通过稳定投影、语义差异和反例审阅系统。
- 小可信内核：优先缩小需要无条件信任的实现与外部依赖范围。

## 当前状态

项目处于设计到受控实现阶段。首域为有键有限表的确定性纯转换。[Axiom IR 内部组件](crates/axiom-ir/README.md)已在本机验收 IR v0.2 的严格读取与迁移、完整义务生成、map / filter 的五类限定查询、空效果与字段来源推导，以及模型解码和具体目标重放。结构材料和有限输入上的观察不能单独证明程序对所有输入都满足规范。

首题 AX-B01 的[本地验证计划](crates/axiom-ir/README.md#本地验证计划)能从三个候选各自的规范 IR 生成 13 项义务、4 项结构材料和 9 份后端请求。使用紧凑查询 v0.5 与 P4-A v0.2 时，27 份原容量查询均在 1 MiB 限额内。[诊断宿主](docs/query/solver-execution-implementation-plan.md#验证计划与单目标启动声明)已用合成身份离线核对整批原件和单目标声明。实际求解、完整 Evidence 与同一摘要的独立复核仍待验收。

给定一份订单输入，可以从[本地验证预览](crates/axiom-ir/README.md#ax-b01-本地验证预览)定位出错的行，按目标[缩减反例](crates/axiom-ir/README.md#ax-b01-反例缩减)，并[对照修正前后的结果](crates/axiom-ir/README.md#ax-b01-订单修正前后对照)。例如，只保留订单 `b` 时，能核对净额从 25 分恢复为 15 分。丢失零净额行的错误在这份输入上原本就没有触发。报告分别列出本机观察、所缺的实际结果和独立复核范围。

AX-B01 的 P5 已在指定 Darwin arm64 宿主上用精确 release 制品完成[七案验收](docs/records/2026-11-07-ax-b01-p5-darwin-release-review.md#本机生产接受)。P6 保持关闭。主仓提供 [Evidence v0.2 候选读回](crates/axiom-ir/README.md#evidence-v02-候选读回)及 checker runtime 的身份、归档、存储与结果消费组件。分仓 Go Checker 提供受限范围的离线复核和 CLI，已完成[合成首题的逐义务复核](docs/records/2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)。

求解器执行层已有 E1–E3 模拟与离线组件、F1 共享纯规则和 F2 原生监督源码。诊断启动器已有 [L3 构建与 L4 离线交付记录](docs/records/2026-11-22-closeout.md)。cvc5 无 Poly 候选的[固定输入和许可](docs/records/2026-11-22-cvc5-no-poly-c1-acceptance.md)已获限定接受。[构建宿主资格](docs/records/2026-12-13-ax-b01-g0-block-segmented-v2.md#实际准入评审与暂停决定)、实际链接组成与求解器执行资格仍待验收。

完整 `raxc` 生产管线、产品 checker runtime 和 Agent 收益尚未验收，active runtime 为 0。Darwin 强隔离采用 ADR 0013 / 0014 的逐次 Hypervisor runner 方向；已有合成 Linux guest 观察，真实 checker 负载、产品化与公共身份迁移仍待完成。

现有材料可用于规范审阅与组件回归，尚无面向用户的完整编译运行入口。当前能力、近期顺位和停止线见[当前状态](docs/status/current.md)；核心闭环、运行能力和实验的完成标准见[开发目标与验收计划](docs/development-plan.md)。

## 文档

- [架构与进度图（离线 HTML）](docs/architecture/architecture-map.html)
- [文档入口](docs/README.md)
- [机器契约入口](contracts/README.md)
- [产品定义与首批工作流](docs/product-definition.md)
- [开发目标与验收计划](docs/development-plan.md)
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

先核对实际工具链是否为 `rust-toolchain.toml` 的精确版本；环境 override 会影响选择。当前 macOS arm64 主机的显式命令见[验证入口](docs/status/current.md#验证入口与本次审阅)。命令不授权自动安装工具链或依赖。

仓库级契约与文本门禁：

macOS、Linux 或 Git Bash：

```bash
./scripts/check-repo.sh
```

Windows PowerShell：

```powershell
pwsh ./scripts/check-repo.ps1
```

`Candidate Quality` 聚合仓库检查、Rust 格式与 Clippy、Rust 测试，三个组件必须全部通过。[PR 工作流](.github/workflows/pr-check.yml)使用 `ubuntu-24.04` 的 Linux amd64 环境。Darwin 原生存储与恢复另在本机验证。普通 `dev` push 不自动触发 CI。详见[仓库治理](docs/governance/repository-governance.md#rust-工程门禁)和[验证入口](docs/status/current.md#验证入口与本次审阅)。

## 许可证

本项目采用 [Apache License 2.0](LICENSE)。第三方组件及精确依赖记录见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)，仍遵循其各自许可证；项目名称与标识不因本许可证而获得商标授权。

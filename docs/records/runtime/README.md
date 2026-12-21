# 构建、诊断与宿主记录

[历史记录索引](../README.md) · [当前状态与停止线](../../status/current.md) · [暂停轨道归档](../2026-12-20-paused-tracks-archive.md) · [Linux 诊断](#linux) · [G0 宿主与原始回执](#g0)

## cvc5 依赖与构建

| 2026 年 | 环节 | 资料 |
| --- | --- | --- |
| 10-17 | 方案 | [bootstrap 与 FFI](../2026-10-17-solver-bootstrap-plan-review.md) · [Linux arm64 静态准备](../2026-10-17-solver-preparation.md) · [E0 公开来源](../2026-10-17-cvc5-provenance-followup.md) · [CLI 依赖与许可](../2026-10-17-cvc5-cli-dependencies.md) |
| 10-17 | 组件 | [E1–E2 模拟](../2026-10-17-solver-simulation-validation.md) · [E3 监督设计](../2026-10-17-solver-e3-design-review.md) · [E3 ABI 与监督组件](../2026-10-17-solver-e3-components-validation.md) · [F1 启动声明](../2026-10-17-solver-f1-validation.md) · [F2 原生源码](../2026-10-17-solver-f2-validation.md) |
| 10-17 | C0 | [SDK 元数据](../2026-10-17-cvc5-c0-sdk-metadata.md) · [五项源码获取](../solver-cvc5-source-review-2026-10-17/source-acquisition-review.md) · [许可与组成](../solver-cvc5-source-review-2026-10-17/license-review.md) · [完整源码与构建补丁](../2026-10-17-cvc5-c0-source-review.md) |
| 10-22 | C1 原包 | [第七项停止](../2026-10-22-cvc5-c1-acquisition.md) · [C1 缺口与 C2 准备](../2026-10-22-cvc5-c1-c2-preparation.md) · [第 41 项超时](../2026-10-22-cvc5-c1-continuation.md) |
| 10-22 | C1 接续 | [超时分析](../2026-10-22-cvc5-c1-timeout-review.md) · [Range 与限时](../2026-10-22-cvc5-c1-range-preparation.md) · [代理获取与停止](../2026-10-22-cvc5-c1-proxy-acquisition.md) |
| 10-23 | C1 / C2 | [接续与复用](../2026-10-23-cvc5-c1-continuation.md) · [输入审阅](../2026-10-23-cvc5-c1-input-review.md) · [离线入口](../2026-10-23-cvc5-c2-offline-entry.md) · [SDK 布局与构建事件](../2026-10-23-cvc5-c2-execution-review.md) |
| 10-23 至 27 | LibPoly | [许可历史](../2026-10-23-libpoly-license-history.md) · [澄清草稿](../2026-10-23-libpoly-upstream-clarification-draft.md) · [边界审阅与澄清发送](../2026-10-27-cvc5-c2-boundary-review.md) |
| 10-27 至 11-01 | 本地方案 | [私有 v0.2 离线阶段](../2026-10-27-cvc5-offline-phases.md) · [控制面与资格方案](../2026-11-01-cvc5-control-plane-review.md) · [G0 能力盘点](../2026-11-01-cvc5-g0-capability-review.md) |
| 11-22 | 无 Poly | [C1 限定接受](../2026-11-22-cvc5-no-poly-c1-acceptance.md) |

<a id="linux"></a>

## Linux 输入与诊断通道

来源核验 · [Rust Linux 输入与 kernel 许可](../rust-linux-input-review/README.md) · [Linux 6.18.49 归档盘点](../linux-6.18.49-archive-inventory/README.md) · [Linux 来源与候选 builder](../linux-6.18.49-source-review/README.md) · [构建包来源链与安装差异](../linux-builder-source-chain/README.md)

| 2026 年 | 环节 | 资料 |
| --- | --- | --- |
| 11-01 | 方案 | [最小方案](../2026-11-01-linux-channel-minimum-review.md) · [镜像与读取权限](../2026-11-01-linux-channel-offline-review.md) · [构建与交付](../2026-11-01-linux-channel-delivery-review.md) · [PID 1 监督与回收](../2026-11-01-linux-channel-init-review.md) |
| 11-01 | L1–L3 | [L1 源绑定与报告](../2026-11-01-linux-channel-l1-review.md) · [L2 入口接线](../2026-11-01-linux-channel-l2-review.md) · [L3 构建输入方案](../2026-11-01-linux-channel-l3-review.md) · [输入捕获与包装器](../2026-11-01-linux-channel-l3-implementation.md) |
| 11-07 | L3 来源 | [Apple Git](../2026-11-07-linux-channel-l3-apple-git-readback.md) · [Python 与 libffi](../2026-11-07-linux-channel-l3-python-source-readback.md) · [Rust 工具](../2026-11-07-linux-channel-l3-rust-source-readback.md) · [构建输入审阅](../2026-11-07-linux-channel-l3-input-acceptance-review.md) |
| 11-22 | L3–L5 | [L3 待决项](../2026-11-22-linux-channel-l3-input-decision-preparation.md) · [限定信任](../2026-11-22-linux-channel-l3-limited-trust.md) · [L3 / L4 留存回执](../2026-11-22-closeout.md#l3--l4-留存回执) · [G0 与 L5 预检](../2026-11-22-linux-channel-g0-l5-preflight.md) |
| 12-05 | L5 镜像 | [运行前决定](../2026-12-05-linux-channel-l5-execution-review.md) · [镜像来源](../2026-12-05-linux-channel-l5-source-review.md) · [BusyBox 与 musl](../linux-channel-l5-runtime-2026-12-05/README.md) · [安装包与镜像路径](../linux-channel-l5-runtime-2026-12-05/README.md#全部安装包与镜像路径) · [OCI 签署](../linux-channel-l5-runtime-2026-12-05/oci-signing.md) |
| 12-05 | L5 宿主 | [只读挂载与内存事件](../linux-channel-l5-runtime-2026-12-05/host-mounts.md) · [Mac 交付源](../linux-channel-l5-runtime-2026-12-05/host-mounts.md#mac-交付源与本批独占) · [seccomp](../linux-channel-l5-runtime-2026-12-05/host-seccomp.md) · [存储计量](../linux-channel-l5-runtime-2026-12-05/storage-accounting.md) · [单容器模拟回执](../linux-channel-l5-runtime-2026-12-05/lifecycle.md) |
| 12-08 | 路径与前置 | [L5 真实诊断路径审阅](../2026-12-08-linux-channel-l5-path-review.md) · [P7 发布来源与宿主前置](../2026-12-08-ax-b01-p7-preflight.md) |

<a id="g0"></a>

## AX-B01 G0 宿主、样盘与块耗尽

| 2026 年 | 评审与结果 | 批次材料与原始回执 |
| --- | --- | --- |
| 11-22 | [专用 Linux 宿主决定](../2026-11-22-ax-b01-g0-linux-host-decision.md) · [输入与只读检查](../2026-11-22-ax-b01-g0-linux-host-input-review.md) · [Alpine 发布验签](../2026-11-22-ax-b01-g0-alpine-release-signatures.md) | [无盘首启制品复核](../2026-11-22-ax-b01-g0-diskless-first-boot.md) · [宿主部署](../2026-11-22-ax-b01-g0-diskless-host-deployment.md) |
| 11-29 | [执行身份预检](../2026-11-29-ax-b01-g0-credential-preflight.md) · [宿主验收结果](../2026-11-29-ax-b01-g0-credential-preflight.md#宿主验收结果) · [无盘首启入口](../2026-11-29-ax-b01-g0-first-boot-entry.md) | [单次首启结果](../2026-11-29-ax-b01-g0-first-boot-result.md) |
| 11-29 | [私有存储评审](../2026-11-29-ax-b01-g0-storage-review.md) · [样盘输入](../2026-11-29-ax-b01-g0-storage-inputs.md) · [首批宿主入口](../2026-11-29-ax-b01-g0-storage-entry.md) · [制备结果](../2026-11-29-ax-b01-g0-storage-prepare.md) | [交付](../2026-11-29-ax-b01-g0-storage-delivery.txt) · [制备](../2026-11-29-ax-b01-g0-storage-prepare-receipt.json) |
| 11-29 | [分配与峰值](../2026-11-29-ax-b01-g0-storage-allocation.md) · [第二批封盘入口](../2026-11-29-ax-b01-g0-storage-02-entry.md) | [签名清单](../2026-11-29-ax-b01-g0-storage-02-entry.json) · [交付](../2026-11-29-ax-b01-g0-storage-02-delivery.txt) |
| 11-29 | [第二批制备与封盘](../2026-11-29-ax-b01-g0-storage-02-prepare.md) · [只读启动](../2026-11-29-ax-b01-g0-storage-02-read.md) | [制备](../2026-11-29-ax-b01-g0-storage-02-prepare-receipt.json) · [读回](../2026-11-29-ax-b01-g0-storage-02-read-receipt.json) |
| 12-02 至 03 | [工作区耗尽与留证](../2026-12-02-ax-b01-g0-storage-exhaustion-review.md) · [启动包离线核对](../2026-12-03-ax-b01-g0-block-boot-inputs.md) · [样盘制备预检](../2026-12-03-ax-b01-g0-block-preparation-preflight.md) | [制备入口交付](../2026-12-03-ax-b01-g0-block-prepare-delivery.txt) |
| 12-03 | [块耗尽首案制备](../2026-12-03-ax-b01-g0-block-01-prepare.md) · [首次写入](../2026-12-03-ax-b01-g0-block-01-write.md) | [制备](../2026-12-03-ax-b01-g0-block-01-prepare-receipt.json) · [交付](../2026-12-03-ax-b01-g0-block-01-delivery.txt) · [初始复制](../2026-12-03-ax-b01-g0-block-01-initial-copy.json) · [写入](../2026-12-03-ax-b01-g0-block-01-write-receipt.json) |
| 12-03 | [期限复核与计时诊断](../2026-12-03-ax-b01-g0-block-timing-review.md) | [诊断制备入口交付](../2026-12-03-ax-b01-g0-block-timing-01-prepare-delivery.txt) · [诊断样盘制备](../2026-12-03-ax-b01-g0-block-timing-01-prepare-receipt.json) · [诊断制品交付](../2026-12-03-ax-b01-g0-block-timing-01-delivery.txt) |
| 12-05 | 计时诊断 | [初始样盘复制](../2026-12-05-ax-b01-g0-block-timing-01-initial-copy.json) · [单次计时写入](../2026-12-05-ax-b01-g0-block-timing-01-write-receipt.json) |
| 12-13 | [分段步长与私有回执 v2](../2026-12-13-ax-b01-g0-block-segmented-v2.md) · [准入评审与暂停决定](../2026-12-13-ax-b01-g0-block-segmented-v2.md#实际准入评审与暂停决定) | — |

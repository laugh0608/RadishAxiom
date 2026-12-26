# 运行资格与产品交付

[当前恢复依据](../status/current.md#实际验证恢复条件) · [专题职责](../topics.md#runtime-delivery) · [运行取证与原始回执](../records/runtime/README.md) · [机器契约](../../contracts/README.md)

## Solver 执行与校准

- [E0 制品接受与复用](../query/solver-tool-acceptance-plan.md) · [E0–E6 实施清单](../query/solver-execution-implementation-plan.md) · [单台 Mac 路线复审](../query/solver-execution-implementation-plan.md#single-mac-review) · [执行设计](../query/solver-execution-preparation.md) · [模拟规则](../query/solver-diagnostic-simulation-v0.1.md) · [E6 单次诊断与首题结果](../query/solver-execution-implementation-plan.md#e6-scope)
- [Linux 监督](../query/solver-linux-supervision-design.md) · [ABI](../query/solver-linux-abi-v0.1.md) · [syscall](../query/solver-linux-syscall-policy.md) · [监督策略](../query/solver-supervisor-policy-v0.1.md) · [监督模拟](../query/solver-supervisor-simulation-v0.1.md)
- [bootstrap 封套](../query/solver-bootstrap-wire-v0.1.md) · [启动声明](../query/solver-bootstrap-start-v0.1.md) · [原生边界](../query/solver-bootstrap-native-boundary.md) · [原生监督器](../query/solver-bootstrap-native-supervisor.md)
- [FFI 审阅](../query/solver-bootstrap-ffi-review.md) · [F1 / F2 计划](../query/solver-bootstrap-ffi-implementation-plan.md) · [共享规则](../../crates/solver-supervision-core/README.md) · [12 月 8 日复核](../records/2026-12-08-closeout.md#代码与文档复核)
- [F2 输出跨限与尾帧写入](../records/2026-12-24-ax-b01-output.md#streams) · [接收端正文、残帧与诊断](../query/solver-bootstrap-wire-v0.1.md#receive) · [两端离线对照](../records/2026-12-24-ax-b01-receiver.md#paired)

## cvc5 来源、构建与宿主

| 对象 | 入口 |
| --- | --- |
| 无 Poly 候选 | [离线入口](../query/solver-cvc5-no-poly-offline.md) · [C1 限定输入接受](../records/2026-11-22-cvc5-no-poly-c1-acceptance.md) · [精确 SDK 来源](../query/solver-cvc5-c0-input-selection.md#单一-sdk-来源与精确选择) |
| 本地固定候选 | [ADR 0031 受控来源与对账](../adr/0031-local-cvc5-build-provenance-boundary.md) · [离线 v0.2](../query/solver-local-cvc5-offline-v0.2.md) · [早期阶段计划（安装状态参见后续回执）](../query/solver-local-cvc5-phase-plan.md) · [A1–A10](../query/solver-local-cvc5-build-provenance-review.md#必需验收矩阵) |
| 原发布 CLI 与早期构建方案 | [来源审阅](../query/solver-cvc5-production-source-review.md) · [执行准备](../query/solver-cvc5-execution-preparation.md) · [构建候选](../query/solver-cvc5-build-candidate-plan.md) · [输入](../query/solver-cvc5-input-preparation.md) · [补丁](../query/solver-cvc5-build-patch-review.md) |
| G0 存储与终止 | [适用范围与复审条件](../query/solver-local-cvc5-control-plane-plan.md#g0-scope) · [功能与计时](../query/solver-local-cvc5-control-plane-plan.md#g0-budget) · [历史暂停决定](../records/2026-12-13-ax-b01-g0-block-segmented-v2.md#实际准入评审与暂停决定) · [历史取证](../records/runtime/README.md#g0) |
| P7 Node 宿主 | [来源与硬限预检](../records/2026-12-08-ax-b01-p7-preflight.md) · [目标一致性](../development-plan.md#target-comparison) |

## Linux 管理通道

- [最小范围](../query/solver-linux-management-channel-minimum-plan.md) · [目标构建与交付](../query/solver-linux-channel-build-and-delivery-plan.md) · [L1](../query/solver-linux-channel-l1.md) · [L2 历史切片](../query/solver-linux-channel-l2.md) · [L3 构建规则](../query/solver-linux-channel-l3.md)
- [11 月 22 日 target 已安装、旧 L3 已构建、旧 L4 已离线验收](../records/2026-11-22-closeout.md#l3--l4-留存回执) · [L5 镜像与宿主](../records/2026-12-05-linux-channel-l5-execution-review.md) · [修订版须重做 L3 / L4 和 Mac 绑定回归，L5 等待签署](../records/2026-12-08-linux-channel-l5-path-review.md)

## Checker 产品运行

- [产品化依赖](../checker-runtime-productization-dependency-review.md) · [精确制品身份](../../contracts/checker-runtime-payloads-v0.1/README.md) · [运行政策与隔离复审](../development-plan.md#darwin-隔离决策的产品化审查)
- [Rust 首切片](../checker-runtime-rust-first-slice-review.md) · [manifest](../checker-runtime-manifest-parser-slice-review.md) · [ustar](../checker-runtime-rust-ustar-slice-review.md) · [receipt](../checker-runtime-rust-receipt-slice-review.md)
- [通用存储](../checker-runtime-rust-store-slice-review.md) · [Linux 安装](../checker-runtime-linux-install-slice-review.md) · [Darwin 文件系统](../checker-runtime-darwin-filesystem-review.md) · [Darwin 存储](../checker-runtime-darwin-store-slice-review.md)
- [启动计划](../checker-runtime-spawn-plan-slice-review.md) · [进程隔离限制](../checker-runtime-darwin-process-isolation-review.md) · [Darwin 硬隔离](../checker-runtime-darwin-hard-isolation-review.md) · [guest 来源与构建](../checker-runtime-guest-source-build-review.md)
- [Evidence 持久化](../checker-runtime-evidence-store-slice-review.md) · [结果消费](../checker-runtime-result-consumer-slice-review.md) · [独立检查范围](../evidence/README.md)

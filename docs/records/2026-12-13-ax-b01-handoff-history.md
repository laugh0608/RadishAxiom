# AX-B01 候选交接与早期运行准备记录

从[当前状态](../status/current.md#近期顺位)迁出的批次事实。以下“当前”“今天”与授权只对应原批次。实际运行以[恢复条件](../status/current.md#实际验证恢复条件)和本次授权为准。

## Evidence 与独立复核的候选演进

Evidence v0.2 已记录所有者对 S1 结构结果边界、S2 空效果独立重演及 P1 / P2 前提、S3 字段来源首批范围及充分条件的批准。最小公共结果支持、独立检查矩阵与 ADR 0009 迁移演练方案待审。S1–S3 覆盖 AX-B01 的四项核心义务，完整迁移仍需要其余义务的实际结果及独立检查。 [义务与结果契约审阅](../evidence/ax-b01-evidence-v0.2-contract-review.md) · [汇总审阅](../evidence/evidence-v0.2-minimal-support-review.md)

verification 机器契约已有本仓 Rust 严格读回与 S1–S3 结果绑定，使用实际 IR 重建 P2 全集，并复用 P1、P3-E / F 重建。合成完整文档的字节与独立 Python 向量一致，缺义务的 AX-B01 部分材料被拒绝。公共读取仍须审定机器契约并完成 ADR 0009 的完整迁移演练和独立检查。 [机器契约及本仓读回](../evidence/evidence-v0.2-machine-contract/README.md)

ADR 0009 的 M1 已使用主仓 `CHK-PROOF-02` 精确源包复跑 Go checker 源码级严格检查，在旧策略下得到 `accepted-with-trust`。具名 IR 迁移重建了 13 项核心义务。S1–S3 已复跑本仓组件，九项后端目标已重生成精确查询与离线请求。缺合格的实际执行及新结果支持，目标 Evidence 装配停在迁移准备。 [M1 原件、逐项对照与阻断记录](../records/2026-11-07-ax-b01-evidence-m1-preflight.md)

九项后端结果与信任已有审阅稿和机器绑定候选，覆盖来源封套、attestation、精确反例与未决原因。离线投影使用既有 P4 合成导出，复核 12 份投影及 20 项拒绝用例。 [后端结果与信任审阅](../evidence/ax-b01-evidence-v0.2-backend-support-review.md) · [后端机器绑定候选](../evidence/evidence-v0.2-machine-contract/README.md#后端绑定候选)

11 月 13 日所有者已确认 [D1–D5 候选实施范围](../evidence/ax-b01-evidence-v0.2-backend-support-review.md#所有者确认的实施决定2026-11-13)。重放工具四类漏拒绝已修复；本仓新增外部固定批次 pin、全部运行信任、模式专属中止与历史聚合，完整合成 AX-B01 的 13 项核心义务和九项后端结果可严格读回。五类目标由 Python 有限语义另行核对；真实 solver、独立产品 checker、公共新字节接受及完整 M1 尚未完成，P6 仍关闭。来源事实与验证边界见[实施记录](../records/2026-11-13-evidence-backend-implementation.md)，修复前观察保留于[审查记录](../records/2026-11-13-evidence-backend-review.md)。

两仓提交与代码、文档对照见[11 月 22 日日终回顾](../records/2026-11-22-closeout.md)和[11 月 14 日日终回顾](../records/2026-11-14-closeout.md)。

C1–C6 的[独立交换审阅](../evidence/evidence-v0.2-independent-check-review.md)已物化新 request / manifest / result、来源 pin、结构化中止及合成验收材料，旧 Evidence 与机器基线保持原字节。新包只标记 simulation；没有改写旧 runtime consumer、独立 checker 制品或公共门禁。复核与实际验证见[交换草案实施记录](../records/2026-11-13-evidence-exchange-review.md)。

11 月 14 日完成 R1–R6 本仓候选及复审。新 Rust 入口显式选择 batch / interruption v0.2，从类型化错误生成结构化事实、终态原因码与生产策略，保留旧入口和原指纹。合成验证覆盖 model／replay 资源中止、无效模型、终态及输入错绑和历史信任。真实来源、公共接受与完整迁移仍待验收。 [适配与复审记录](../records/2026-11-14-evidence-structured-backend.md)

分仓 `091c6163bb429ce201f7284797cdafc67e9ce47a` 完成首批合成交换验收。分仓 `ec3eb6fe7bee30a39030c9d6d27da7c72eb821d6` 独立核验 AX-B01 的 P1 / P2 共 13 项核心义务，拒绝错误的覆盖归因及同目标冲突。十个原生包中，缺历史运行信任与同目标冲突两包为 `rejected`，其余八包为 `incomplete`。该批重放使用绑定的具体世界。 [交换及语义验收记录](../records/2026-11-14-evidence-checker-v0.2-exchange.md)

分仓 `92960b77838b602135101164b63c7f2ac849da7c` 已独立从原始合成 SAT 重建符号来源、输入布局及规范世界。调用方提供充足 checker 预算时，三套 AX-B01 的 27 份 world 与 Text 等价类逐字节匹配；错绑拒绝，预算耗尽保留 `incomplete`。原交接请求保留原字节。 [P4-A 复审与预算断点](../records/2026-11-14-evidence-checker-v0.2-exchange.md#第三批合成-p4-a-独立解码复审)

分仓 `1d8a5d384fc15915e9a5af9a1006831696c348a4` 已独立复核三套合成 AX-B01 的 S1 结构判定、S2 空效果推导以及 S3 两项字段来源，共 12 项支持。范围为合法 subject 与公开标量片段。旧 v0.1 反例、一般构造及 rejected-ir 的独立失败重演仍按各自范围验收。 [S1–S3 验收记录](../records/2026-11-14-evidence-checker-v0.2-exchange.md#第四批合成-s1s3-独立支持)

分仓本地 `51d0a51` 与 `e4ff16f` 完成 P4-B 精确重放，以及 attestation 历史、消费侧信任策略、结论聚合与三类结构化中止的合成验收。14 个固定原包、32 个对照回执完成核对。十个原生交接包为 7 个 `accepted-with-trust`、2 个 `rejected`、1 个 `incomplete`。最后一包 `model-invalid` 在充足 Checker 请求预算下完成九条原因复核。真实 solver、产品 payload 接受和公共迁移继续按各自门禁处理。 [11 月 22 日交接与裁决](../records/2026-11-22-ax-b01-checker-and-solver-path-review.md)

### 当前接续（2026-11-07）

本节保留该日的 L3 输入审阅进度。随后安装、构建以及交付结果见[11 月 22 日回顾](../records/2026-11-22-closeout.md#代码与文档复核)。

PR #5 已以 `7c9d14c` 合入 `master` 并快进回流 `dev`。L3 精确输入审阅以 **`not-accepted`** 收口。目标归档与 66 文件清单重核通过，两份 Cargo 解析数据与锁定项一致。宿主观察绑定了 Rust driver、Python / `ctypes`、Apple Git 选择链及系统身份。恢复前仍需补齐精确来源 / 许可与限定宿主信任，单次 target 安装继续阻断。F2 已核对 AArch64 调用约定和 FD 所有权交接，三项宿主单测通过，目标编译及真实 syscall 仍待验。 [审阅决定与原字节引用](../records/2026-11-07-linux-channel-l3-input-acceptance-review.md)

后续已核对两项 Rust 工具来源。本机 `rustup 1.29.0` 匹配官方 Darwin arm64 发布摘要，实际加载的 `librustc_driver` 与已接受的 Rust `1.97.1` Darwin 组件成员逐块相等。L3 总体保持 `not-accepted`。 [来源核对记录](../records/2026-11-07-linux-channel-l3-rust-source-readback.md)

本机 Python `3.14.5` 已对回 Astral `20260510` Darwin arm64 发布制品与完整构建清单。两份发布资产的构建证明已验证，`_ctypes` 链到 libffi `3.4.6` 的静态构建，许可原文和随包年份差异已留存。真实构建前仍需固定或重核实际启动文件和字节码。 [Python 来源核对](../records/2026-11-07-linux-channel-l3-python-source-readback.md)

已在包装器的精简环境观察到 `/usr/bin/git` 执行 Xcode 27.2（27B52）内的 Apple Git-157。Apple 签名、安装收据及 Git 的 GPL v2 随包声明均已核对。源码快照前后已接入选择器和文件摘要检查，覆盖合成漂移与实机 Command Line Tools 选择拒绝。精确 Apple 源码缺口和快照期间宿主稳定约束仍由有限宿主信任审阅处理。 [Apple Git 执行链核对](../records/2026-11-07-linux-channel-l3-apple-git-readback.md) · [包装器检查](../query/solver-linux-channel-l3.md#native-捕获与一次包装器)

### 当前接续（2026-11-01）

本节保留该日的实现基线，现行顺位见[接下来的事项](../status/current.md#接下来的事项)。

G0 以证据不足结束，真实接线仍未放行。L1 / L2 的源绑定、报告与管道 / 截止 / 回收源码已完成原范围本机或离线验证；[L3](../query/solver-linux-channel-l3.md)现已实现私有 v0.2 纯生成 / sidecar 独立复核、native 编译捕获与有界 build / argv recorder，并完成宿主静态 / 合成验证。保留的 v0.1 当前为 53 源；native 拒绝 v0.1 / null / 漂移。没有真实完整 root、target 安装、Linux 制品或环境资格。空 Cargo home 的 workspace 解析缺口已用既有两份索引数据的精确绑定补正，不引入新的 normal 编译依赖。实现已提交为 `bb9d963`；实际命令和边界见[实现记录](../records/2026-11-01-linux-channel-l3-implementation.md)，全天提交与本次文档复核见[日终记录](../records/2026-11-01-closeout.md)；不从离线材料推导实际资格或执行授权。

### 日终交接（2026-11-01）

今天完成控制面方案 / G0 结束决定、最小诊断通道、镜像与权限离线核对、PID 1、构建交付方案、L1 / L2 / L3 源码和规划导航；11 笔实现 / 方案提交逐项见[日终回顾](../records/2026-11-01-closeout.md)。最后源码批 `bb9d963` 的 119 项 Rust、27 项新增 Python、16 项既有 Python 与互操作结果均是限定宿主 / 合成验证，不累加成 Linux 或 solver 验收。日终只补文档、核对源绑定与仓库检查，不重跑无变更代码，也不继续开发或外部执行。

### 历史日终交接（2026-10-27）

原文保留于[历史交接](../records/status-before-planning-alignment-2026-11-01.md#历史日终交接2026-10-27)，不覆盖下列当前顺位。

### 当前接续（2026-10-17）

原组件、工具准备与来源补证序列见[日期化快照](../records/status-before-planning-alignment-2026-11-01.md#当前接续2026-10-17)；旧授权不延续。

### P4 接续（2026-10-13）

原 P4-A / B 组件事实与未覆盖范围见[日期化快照](../records/status-before-planning-alignment-2026-11-01.md#p4-接续2026-10-13)，不替代真实工具与完整管线验收。

# L5 单次诊断运行前决定（2026-12-05）

**决定：暂缓创建或启动 OrbStack 诊断容器。** 固定的 Alpine `3.23.5` Linux arm64/v8 镜像维持 `not-accepted`。已从留存原包复现 L4 交付、镜像内容、源树和 APK 差异。仍缺能把发布者、构建和组成依据绑定到该平台镜像的材料，以及目标宿主的权限与清理依据。本次是本地离线复核，基线为 `dev` 的 `a9c30d7`。G0 专用 VM 的计时结论另见[停止决定](2026-12-03-ax-b01-g0-block-timing-review.md#停止决定与留存)。

**日终对照（截至 `87dd335`）。** 下表记录 `a9c30d7` 时的源码、制品与缺项。随后已复核 16 个签名包与 514 条镜像路径，发布者签署身份仍待确认。兼容第七项内存事件的 L1 源码尚未进入表中 L4 制品。Mac 单 CID 编排、独占登记、只读恢复及终值计量已在模拟端点验证，真实 L5 仍为 `execution_ready=false`。 [日终回顾](2026-12-05-closeout.md) · [模拟端点记录](linux-channel-l5-runtime-2026-12-05/lifecycle.md)

## 镜像与制品

| 对象 | 本次核对 | 接受边界 |
| --- | --- | --- |
| Alpine 镜像 | 对固定导出重跑检查，定位到 index `fd791d74…` 和 arm64/v8 manifest `d858bb5442632a31bd4bca6c5e601dbe6b536fd7942092ea6a08a0a95805693c`。与固定提交 `4ad948cc…` 的 minirootfs 比较，514 项相对树一致。 | SBOM 和 SLSA 来源声明都指向该 manifest，两份记录的 `authentication` 均为 `not-established`。已有 Alpine 发布验签覆盖 `3.24.4` 的 ISO 和 minirootfs，本候选是 `3.23.5` 的 OCI 镜像。 [镜像回执](cvc5-control-plane-2026-11-01/image-offline-inspection.json) · [源树比较](cvc5-control-plane-2026-11-01/image-source-comparison.json) · [验签对象](2026-11-22-ax-b01-g0-alpine-release-signatures.md) |
| 可访问的包与将执行的字节 | 将 16 个安装包的版本、origin、源提交和许可声明对回留存矩阵，重算 10 份 APKBUILD 的 SHA-256。BusyBox、musl loader 和 7 个 applet 入口与前次记录一致。109 项 APK 文件校验中，唯一差异仍为 `etc/shadow`，已复现成像变换。 | 原检查器退出 2，并保留 APK 差异及 SBOM 比安装集多出的 4 个来源条目。现有材料止于固定配方声明和已取得的部分许可原文，完整包来源、补丁与本地诊断用途的许可审阅仍待收口。 [组成与许可矩阵](cvc5-control-plane-2026-11-01/image-offline-materials.json) · [差异复核](2026-11-22-linux-channel-g0-l5-preflight.md#l5-离线结果) |
| L4 单文件交付 | 83 项绑定文件的大小、摘要和模式与 L4 回执一致。`runtime/` 中只有 6,263,080 bytes 的 `axiom-linux-channel-init`。仓内 9,717 bytes 采集正文与交付记录相同，在 ELF 中完整出现一次。 | L4 的 `accepted-for-offline-delivery` 继续适用于这份静态制品。11 月的 daemon 镜像读回作为历史对照，本批未查询当前 daemon。 [L4 交付范围](../query/solver-linux-channel-build-and-delivery-plan.md#交付一个只读-runtime-目录) |

## 单次执行需要哪些观察

| 核对项 | 可在创建前核对的依据 | 如获授权，必须从具体实例取得的事实 |
| --- | --- | --- |
| 身份与 seccomp | 历史 OrbStack daemon 报告 `runc`、cgroup v2 和 `profile=builtin`。L4 采集正文检查 UID/GID、附加组、五组 capability 和 `NoNewPrivs`，其 `identity-checked` 输出未包含有效 seccomp 模式或规则身份。须先把目标 daemon、内核和 OCI 策略与固定启动器的进程创建和回收需求对上。 | 在启动前按完整容器 ID（CID）读回私有 namespace 配置、用户映射策略和安全选项。启动后核对实际 `65532:65532`、空附加组、零 capability、`no-new-privileges`、映射及启动器退出与回收。有效 seccomp 策略要有同实例可关联的依据。 [宿主历史观察](cvc5-control-plane-2026-11-01/host-observation.json) · [固定采集正文](../../scripts/cvc5-build-support/inspect_linux_host.sh) |
| proc 与 cgroup | 固定四个只读观察源为宿主 boot ID、文件系统清单、PID 1 的 mountinfo 和 cgroup 根。仍须定位 daemon 在哪个 Linux 挂载命名空间解析 source，以及对应内核、挂载和 LSM 是否允许普通 UID 读取。 | 对照实际 mount ID、类型、只读与传播属性，核对 `/proc/1/mountinfo` 的来源和打开结果。根层读 controllers / subtree_control，资源限值及 events 只从本实例的非根 cgroup 读回。保留权限错误或缺失项。 [挂载白名单](../query/solver-linux-management-channel-minimum-plan.md#只读挂载和采集白名单) |
| `/mnt` 与宿主写别名 | 归档中的 `/mnt` 为空。此次在 Mac 只读检查发现，交付的 `runtime/` 和 ELF 均为 `0555`，其直接上级交付目录为当前 UID 501 所有的 `0700`，当前用户对该上级有写权限。路径在 bind 前仍可能被替换，本次没有改权限或尝试替换。 | 创建前须确认本批独占、并行写入者和宿主信任范围。创建后读回 daemon 解析的 source、目标 `/mnt`、只读、`rprivate`、禁止递归子挂载及固定入口。容器内观察和前后摘要只能覆盖各自读回时点。 [目录交付与独占条件](../query/solver-linux-channel-build-and-delivery-plan.md#交付一个只读-runtime-目录) |
| 预算与清理 | 沿用一个 CID、一次启动、无网络、只读 rootfs、128 MiB 内存、swap 0、0.5 CPU、16 PID、64 FD。仍缺 daemon 元数据的占用计量与停止边界。仓内有报告解码器，规划中的 Mac 单 CID 编排入口尚未交付。 | 20 秒启动器期限纳入 Mac 的 90 秒总窗口，最迟第 50 秒转入清理。按同一 daemon、CID、批次标签和镜像核对实际退出与停止，再移除该 CID 并读回缺席。若失联则保留最后状态、将残留记为未知并封锁新建。 [生命周期与清理](../query/solver-linux-management-channel-minimum-plan.md#生命周期清理与失败留存) |

**恢复顺序。** 先针对上述平台 manifest 补一份可核验的发布者与构建关联依据，并对照既有 16 包矩阵指出本次本地诊断还缺哪些来源或许可材料。若只能依赖有限宿主或来源信任，由项目所有者另行确认精确对象、用途与剩余缺口。镜像接受和宿主前置均闭合后，才提交包含固定入口、完整参数、资源上限与清理责任的单次执行授权请求。当前 `execution_ready=false`，L5 尚无实例结果。

## 重放与留存

使用已安装的 Python 3.14.5，在 `.tmp/linux-channel-l5-review-20261205/` 独占输出三份结果。输入为原镜像导出、源 minirootfs、同提交 SHA-512 清单和既有 L4 交付。按[原检查入口与输入摘要](2026-11-01-linux-channel-offline-review.md#验证已保留失败与结束决定)重放，镜像检查退出 2，独立相对树比较退出 0。11 月 22 日的 L4 和镜像复核脚本在新目录复跑退出 0。三份输出分别与历史原件逐字节相同。镜像检查的 20 项合成测试和诊断通道的 16 项静态及合成测试通过。

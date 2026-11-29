# AX-B01 G0 专用执行身份预检复核

2026-11-29，在主仓 `867b716` 复核已部署的 Darwin 启动器。G0 本批沿用最多 0.5 人日的投入上限，出口为同一签名制品的 `--preflight-paths` 回执或具名阻塞。已有投入缺少完整工时账。[已有部署与回执](2026-11-22-ax-b01-g0-diskless-host-deployment.md) · [投入与停止条件](../query/solver-local-cvc5-control-plane-plan.md)

## 本机读回

| 对象 | 观察 |
| --- | --- |
| 普通宿主 | macOS 27.0.1，build `26A434`。沙盒内的 `dscl` 查询返回 `eServerError`；同一只读查询在普通宿主读到 `_raxcg0` 的 UID/GID 为 `850:850`，shell 为 `/usr/bin/false`。 |
| 账户组 | `id -G _raxcg0` 返回 `850 12 61 701 100`。`dsmemberutil checkmembership` 和普通宿主的 `dseditgroup -o checkmember` 均答复该账户不属于 admin。沙盒内后者未能连接目录服务。以上均是按账户查询。 |
| 已部署制品 | 对受保护的 `boot/` 中三个文件重算 SHA-256，逐项与 11 月 22 日登记值一致。均为单链接的 `0:0` 普通文件，启动器为 81,728 bytes、0555；Image 为 36,306,944 bytes、0444；initramfs 为 1,801,852 bytes、0444。对部署路径执行 `codesign --verify --strict` 成功。 |
| 历史回执 | 按原登记重算七个留存回执的 SHA-256，逐项一致。首次部署回执记录了启动器的 `execution credentials mismatch`。原生降权探针则在执行启动器之前自行退出。 |
| 本次非交互尝试 | 从工作目录 `/`，用系统 `sudo -n -u _raxcg0 -g _raxcg0` 调用固定路径的 `--preflight-paths`。`sudo` 返回 1 并要求密码；该次调用没有进入启动器。 |
| 本次实际预检 | 所有者允许一次 macOS 系统认证。认证后从 `/` 以同一 `sudo` 参数调用同一制品，启动器报告 `execution credentials mismatch`，退出 1。该分支在检查 admin 成员关系、受保护目录和文件之前返回，早先的静态读回只覆盖各自检查项。 |

## 两种组列表的区别

用 `/usr/bin/nm -um` 检查已部署 Mach-O，启动器导入 `_getgroups`，在身份守卫中调用 `getgroups(2, supplementary)`。旧原生探针导入 `_getgroups$DARWIN_EXTSN`。本机 SDK 的 `unistd.h` 和 `getgroups(2)` 手册说明，扩展接口读取账户默认组列表，进程调用 `setgroups` 后该列表仍可包含原有组。普通接口也有 `initgroups` 特例，仅观察到主组不足以解释资源的全部访问权限。[固定守卫源码](../../scripts/cvc5-build-support/g0-first-boot/host.m) · [Apple 的接口说明](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/man/man2/getgroups.2)

因此，旧原生探针报告的五个组说明了账户默认组列表。它没有取得显式降权后固定启动器所读的进程组列表，也没有取得该次启动器的退出码。原有拒绝与部署事实分别保留。[11 月 22 日原生探针回执身份](2026-11-22-ax-b01-g0-diskless-host-deployment.md#回执与恢复条件)

## 本批决定与恢复条件

本次实际预检再次拒绝现有 sudo 入口，G0 保持 `evidence-insufficient-stop-before-wiring`，暂停沿此入口重试。固定守卫把主组匹配、进程真实及有效 UID/GID、组读取返回值和组内容合为一个错误。本次拿到的是组合错误，具体失败子项仍待同一执行上下文的逐项读回。未启动虚拟机、构建或运行 solver，也未改动宿主配置。

建议所有者优先评审同宿主的专用执行身份方案。该方案可复用三个固定制品和已部署路径；评审成本集中在发起进程的身份转换、实际权限边界，以及降权到进入签名制品之间的交接。一次有限复核应取得同一执行上下文的真实及有效 UID/GID、与启动器一致的进程组读回、单列的账户默认组和非 admin 事实，再运行原签名制品的完整预检。原生探针的五组读回已保留，不能通过丢弃这项观察接受新的信任边界。

若同宿主方案需要新的特权组件、放宽组策略或替换启动器，先提交成本与信任影响供所有者单独裁定。改选宿主还需重新核对系统版本、部署、签名和权限。两种方案均未取得执行资格；同一制品的完整预检返回 0 后，才另行评审一次无盘首启。

# L5 启动器与 OrbStack 默认 seccomp 策略（2026-12-05）

固定 L4 启动器用于创建、执行、监督和回收采集子进程的八项系统调用，均匹配当前 Docker Engine 版本对应的上游默认规则。本次从运行中的 OrbStack 读回宿主身份和 runc 能力，并用已有 L4 制品做离线核对。具体实例的有效过滤器仍待观察，镜像继续保留待接受。 [分项回执](host-seccomp.json) · [镜像签署复核](oci-signing.md)

## 从宿主读回到上游规则

- **宿主。** 对本机 `orbstack` context 只读调用 `docker info` 和 `docker version`，每次限时 8 秒。daemon ID、AArch64、内核 `7.2.12-orbstack-00394-gbecdd6130068`、Engine 29.8.2 及 `profile=builtin` 与 11 月 1 日观察一致。本次 Engine 自报提交 `8af9fe3`，与 Moby 发布标签指向同一提交前缀。runc 1.5.2 的功能报告与版本接口给出相同的 runc 提交，报告列出 libseccomp 2.6.0、AArch64、允许和拒绝动作及掩码比较。这里取得的是 daemon 自报，未取运行中 daemon 二进制的摘要。 [历史宿主观察](../cvc5-control-plane-2026-11-01/host-observation.json) · [Moby 固定提交](https://github.com/moby/moby/commit/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03)
- **规则。** 按固定 Moby 提交核对 daemon 的默认分支、`go.mod` 的 `profiles/seccomp v0.2.3`、随附 Go 实现与 `default.json`。默认分支通过 `GetDefaultProfile` 构造规则，按架构和 OCI 进程的 capability bounding set 筛选。以计划的 arm64、空 capability 集和默认策略为输入，用 libseccomp 2.6.0 的 AArch64 表独立核对调用号。 [daemon 策略选择](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/seccomp_linux.go) · [默认规则实现](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/vendor/github.com/moby/profiles/seccomp/default_linux.go) · [架构与 capability 筛选](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/vendor/github.com/moby/profiles/seccomp/seccomp_linux.go) · [固定调用号表](https://github.com/seccomp/libseccomp/blob/c7c0caed1d04292500ed4b9bb386566053eb9775/src/syscalls.csv)

| L4 用途 | 核对的调用 | 固定上游规则 |
| --- | --- | --- |
| 建立采集子进程 | `clone(SIGCHLD)` | AArch64 对第 0 个参数做掩码比较，固定值 17 与掩码相与为 0，符合允许条件。 |
| 绑定子进程并执行采集器 | `pidfd_open`、`close_range`、`execveat` | 三项均列在无参数条件的允许规则。 |
| 监督与回收 | `rt_sigtimedwait`、`ppoll`、`pidfd_send_signal`、`waitid` | 四项均在同一允许规则。启动器使用精确 pidfd 发信号，以 waitid 观察退出及无剩余子进程。 |

范围限于表中调用。L4 的 ELF、采集正文和所查 Rust 源文件已对回离线交付。本批未执行 ELF 或 BusyBox，未验证其他 syscall、普通 UID 的 proc 访问、实际回收和期限。 [启动与回收实现](../../../crates/solver-bootstrap-linux/src/channel_init.rs) · [L4 交付摘要](../2026-11-22-closeout.md#l3--l4-留存回执)

## 同一实例仍缺哪项观察

固定采集正文通过 BusyBox `head` 打开 `/proc/self/status`，因此该文件描述实际打开它的读取进程。用已有纯 AWK 测试入口分别输入三组合成状态，省略 seccomp 字段、`Seccomp=0` 以及 `Seccomp=2` 都输出相同的 `identity-checked`。把 `NoNewPrivs` 从 1 改成 0 则退出 125，标准输出为空。由此可以区分该回执实际检查的身份字段和还缺的 seccomp 观察。 [固定采集正文](../../../scripts/cvc5-build-support/inspect_linux_host.sh) · [合成输入与分项结果](host-seccomp.json)

恢复宿主验收还需能关联到同一 CID 及目标进程的策略配置和实际过滤模式。单个进程报告模式 2 只能确认启用了过滤，具体规则还需配置来源。普通 UID 对四个宿主观察源的可读性、共享源独占、daemon 元数据计量和单 CID 清理仍按原计划验收。 [宿主验收范围](../2026-12-05-linux-channel-l5-execution-review.md#单次执行需要哪些观察)

## 离线重放

下列命令在仓库根运行，使用已有交付和两份公开输入的固定原始字节，标准输出与回执的 `replay` 字段作 JSON 对照。回执内列有两份输入的地址与 SHA-256。 [重放程序](check-host-seccomp.py)

```sh
python3 -B docs/records/linux-channel-l5-runtime-2026-12-05/check-host-seccomp.py \
  .tmp/linux-channel-l5-host-20261205/default.json \
  .tmp/linux-channel-l5-host-20261205/syscalls.csv \
  .tmp/linux-channel-delivery/a888541af00efe30f85ef4222f2914266d864d156045fc28dde90b45caaccbcc
```

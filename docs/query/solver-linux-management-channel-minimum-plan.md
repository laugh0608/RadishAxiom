---
maintenance: living
status: blocked
statusNote: L5 缺镜像接受与环境资格，原 G0 专用虚拟机已删除
---

# 本地 cvc5：新 Linux 管理通道的最小方案

始于 2026-11-01，更新至 2026-12-23。本文记录 OrbStack 一次性诊断候选的权限、资源、清理和停止条件。旧 L3 / L4 已交付诊断启动器，镜像接受与 L5 环境执行仍待单独评审。原 G0 专用 Linux AArch64 虚拟机已删除，单向 virtio 通道与[两批写入](../records/2026-12-03-ax-b01-g0-block-timing-review.md#停止决定与留存)只保留历史记录。G0 后置不触发 L5，也不自动改用 OrbStack。见[原方案](../records/2026-11-01-linux-channel-minimum-review.md)、[G0 适用范围](solver-local-cvc5-control-plane-plan.md#g0-scope)和[当前状态](../status/current.md)。

后续[离线核对](../records/2026-11-01-linux-channel-offline-review.md)已完成所选平台字节链、原 minirootfs 514 项相对树、16 包 / 10 配方的版本 / 许可声明及参考内核读取路径核对；APK shadow 校验差异和 SBOM 来源记录区分均保留。**仍未接受镜像或实际权限，且发现直接作为 PID 1 的 BusyBox timeout 不能提供原设想的内部强杀保证**；下文启动拓扑与根 cgroup 文件范围据此修正。没有创建或启动环境。

随后完成 PID 1 启动器源码与静态验证。实现复用 Rust Linux syscall 边界，由 PID 1 自行计时、直接启动非 PID 1 采集子进程，并按精确 pidfd 回收被接管的子进程。本次将固定普通 clone 及其余七项进程调用对回宿主版本对应的上游默认规则。具体实例的有效策略及过滤模式仍待核验。该批交付库内私有入口，后续 L2 和制品验收见下文。 [PID 1 实现记录](../records/2026-11-01-linux-channel-init-review.md)

启动器初版为 `be8c620`。后续交付方案选择 Rust 1.97.1 / aarch64-unknown-linux-musl / bundled rust-lld 的静态非 PIE 候选、内嵌采集原字节、单文件 runtime 目录只读挂 `/mnt`，以及 PID 1 独占 stdout 的私有帧报告与 raw exit。L1 / L2 已形成正文、codec、管道与退出源码。20 s 配置窗口分为 18 s 工作、1.8 s 收束、0.2 s 最终导出，实际退出仍待合格宿主观测。 [构建及交付参数](solver-linux-channel-build-and-delivery-plan.md)

11 月 22 日已完成独立 target 安装、真实 v0.2 输入审阅、有界 L3 构建和 L4 离线制品验收。该交付遇到七项 `memory.events` 时会退出 125。修订后的私有采集器已通过 L1 离线验证，若用于 L5，须另行审阅新输入并完成 L3 构建和 L4 验收。实际采集仍待镜像、宿主、权限条件和单次授权。 [七项格式对照](../records/linux-channel-l5-runtime-2026-12-05/host-mounts.md#旧-l4-和新-l1-的离线对照) · [L3 输入审阅](solver-linux-channel-l3.md) · [L4 交付回执](../records/2026-11-22-closeout.md#l3--l4-留存回执) · [L5 运行前复核](../records/2026-11-22-linux-channel-g0-l5-preflight.md)

## 核定结论与选项

推荐在**同一 OrbStack Docker daemon** 上，另经授权创建最多一个短时、非 root、无 capabilities 的只读诊断容器。它只读固定的 Linux 内核 / 挂载 / cgroup 元数据并导出有界报告，随后停止并移除精确实例。使用 Docker 创建后，先检查未启动实例的配置，再启动固定采集命令；不进入交互式 shell，不开放 SSH / 端口，不安装服务。

此通道的覆盖范围为只读采集，创建 / 回收依赖同一个 daemon。冻结、quota 和 daemon 失联后的独立终止须各自取得新宿主的证据。

| 方案 | 本次判断 |
| --- | --- |
| 一次性非 root、只读诊断容器 | 原 OrbStack 方案选用同一 daemon、固定本机镜像、少量只读挂载、无持久卷，新增状态限一个可精确回收的实例 |
| 新建 OrbStack Linux machine / SSH 服务 | 暂不选：引入新的 rootfs、账户 / 服务、网络与持久磁盘，machine 内 root 也不能自动等同 Docker 宿主的管理权限；不直接解决原生文件视图与同宿主关联 |
| privileged 容器、宿主 `/` / socket 挂载、nsenter 宿主 shell | 不选：为少量读回授予可修改宿主的宽泛能力，不符合本步最小权限；失败不得自动切换此路 |

本方案允许把“诊断路径可用”“仍缺材料”或“所需权限超出范围”作为一次结束决定，不保证能仅凭这一容器闭合全部 G0。观察失败就保留具体原因，不重试、换镜像、加 cap 或另起机器。

## 固定目标与工具接受前置

目标仍为 G0 留存的 `orbstack` context / daemon `ad69e9f6-8215-4c61-96df-1178e1368456`、Linux AArch64。实际执行前重新核对 context / daemon / kernel；变化就停止重评，不沿用历史 boot 或 namespace 身份。

本机已有 `alpine:3.23.5` 被选为**待审诊断镜像候选**。只读元数据见[留存](../records/cvc5-control-plane-2026-11-01/channel-image-candidate.json)：image ID `sha256:fd791d74b68913cbb027c6546007b3f0d3bc45125f797758156952bc2d6daf40`，Linux / arm64，reported size 14,468,568 bytes，单个 RootFS diff ID；配置未声明 volume / healthcheck / entrypoint，默认命令为 `/bin/sh`。不借用另外的业务镜像或较大的 Debian 候选，不按 tag 启动，不 pull / build 镜像。

**元数据不是来源、许可或内容验收。** image ID、RepoDigest 与 layer diff ID 分别保留，不能因值相同就混同 config、manifest、index 或原始 blob 身份。执行前须限定审阅该精确镜像的导出内容、平台 manifest / 来源关联、实际包版本 / 来源 / 许可证，以及 BusyBox / loader 等将执行字节。未审阅软件不能仅因“本机已有”接受。若需要获取来源材料、导出制品或新增依赖，先列精确输入、留存大小和授权范围；不恢复全工具链取证。

实际离线链现已定位：原 Id 为多平台 index，arm64/v8 manifest 为 `d858bb5442632a31bd4bca6c5e601dbe6b536fd7942092ea6a08a0a95805693c`，config 为 `1087dfd14fa77fe3bd102f39d42ee9c7e183876bd1a65f38fe2c18198ae976b4`；[实际检查](../records/cvc5-control-plane-2026-11-01/image-offline-inspection.json)保留其余摘要、两份执行文件、初始 PATH 和库依赖。固定上游 rootfs 与镜像的相对树一致，但没有验证发布者签名或完整构建认证，不从数据核对直接转为 accepted。

采集正文由 L3 嵌入目标制品。当前私有 L1 源码已离线验证六项和七项全零的 `memory.events`，旧 L4 只接受六项。Mac 端已对面向旧 L4 的固定创建参数、配置读回和有界 CLI 捕获进行离线核对。单批请求、完整 CID 核对与失败回执留存在临时 Unix socket 上验证。目标 applet 的实际行为仍待 L5 实测。 [采集正文](../../scripts/cvc5-build-support/inspect_linux_host.sh) · [Mac 编排](../../scripts/cvc5-build-support/inspect_linux_host.py) · [批次登记与恢复](../records/linux-channel-l5-runtime-2026-12-05/lifecycle.md#批次登记与中断恢复)

启动器使用默认关闭的专用入口，由可信调用方绑定有界采集正文，固定执行 `/bin/busybox sh -c <字面正文>`。L2 接通有界传输，L3 将 native 输入改为编译期捕获并拒绝 source-only v0.1。11 月 22 日的 L3 回执记录了工具与输入的限定接受和实际链接，L4 验收覆盖该静态 ELF、内嵌正文和交付材料。此后修改的采集源码尚待新的构建与制品验收。 [启动器](../../crates/solver-bootstrap-linux/src/channel_init.rs) · [入口](../../crates/solver-bootstrap-linux/src/channel_entry.rs) · [L3 / L4 回执](../records/2026-11-22-closeout.md#l3--l4-留存回执)

## 权限与输入的闭合范围

| 能力 | 固定候选配置与必须读回的事实 |
| --- | --- |
| 身份 | 显式 `65532:65532`、无附加组、`--cap-drop=ALL`、`no-new-privileges`；保留 daemon user namespace 策略，不使用 `--userns=host` 解除 remap。记录实际 UID / GID / 映射，缺权限就结束，不改 root |
| 执行 | 只执行已审静态启动器、内嵌自有采集器及已审 applet；显式覆盖 image 默认入口 / 命令，仅给 PATH、LANG、LC_ALL、TZ 赋值。固定 CLI 环境须排除 HOSTNAME，创建时另传裸键 HOSTNAME 以移除 Engine 默认加入的同名变量。读回须核对这五条指令以及无 TTY、无容器链接的条件。不能待 main / 子进程清环境后才追认初始环境。无 TTY、无交互 stdin、无 init / healthcheck 隐含载荷、无采集后台任务或任意用户命令 |
| 网络 / 设备 | `network=none`、IPC `none`、不映射端口、不传额外设备 / credentials / agent / daemon socket；不继承宿主环境。不关闭默认 seccomp，不给 mount / ptrace / BPF 能力 |
| namespace | 保留私有 PID / mount / IPC / UTS；仅候选 `cgroupns=host` 用于读实际 cgroup 路径，明确增加 cgroup 层级可见性。不能据此声称进入宿主 PID / mount namespace；若 daemon 策略不允许，拒绝而非关闭 user namespace 或启用 privileged |
| 文件系统 | rootfs 只读，无 volume、无额外用户 tmpfs / `/dev/shm`；默认 runtime 挂载须读回并计量。除下列观察白名单外，只额外 bind 已核对的单文件 runtime 目录到既有 `/mnt`，readonly / rprivate / 禁递归子挂载；不挂整个用户目录、SDK、源码、构建树、宿主 `/`、`/usr` 或 `/proc`。正文内嵌启动器，只在固定子 exec argv 中传字面代码；Docker argv 不接正文或路径覆盖，不用 shell 插值组装命令 |
| 记录 | 报告只经有界 stdout / stderr 传到 Mac；`log-driver=none` 避免 daemon 再复制工具日志。Mac 另存本批配置、CID、退出 / 清理结果与报告；无容器内持久输出目录 |

容器外的 Docker 客户端仍持有 daemon 管理能力；诊断进程不持有该 socket。剩余信任为精确镜像 / applet、自有采集与编排、Docker CLI / daemon、OrbStack 与内核；不能抵御恶意管理员或把同用户进程自动视为可信。报告中的 Linux 路径和身份属于事实材料，不是宿主 root 授权。

### 只读挂载和采集白名单

宿主 source 由 daemon 解析；OrbStack 存在 Mac 路径共享，因此**不能只凭 source 字符串认定它来自 Linux**。下列均为候选固定 source；使用显式 `--mount type=bind,readonly`，禁止 `-v` 和自动创建 source。下表的 cgroup 目录要求 `rprivate` 和显式递归只读。Mac 交付目录挂到 `/mnt` 时要求只读、`rprivate` 和禁止递归子挂载（`bind-recursive=disabled`）。选项不受支持或读回不符时停止。 [Mac 交付源核对](../records/linux-channel-l5-runtime-2026-12-05/host-mounts.md#mac-交付源与本批独占)

| Linux source → 诊断路径 | 只准读取的内容 / 大小上限 | 不能推出的结论 |
| --- | --- | --- |
| `/proc/sys/kernel/random/boot_id` → `/host-observe/boot-id` | 一行 boot ID，4 KiB | boot 相同不能单独证明根 / namespace / 挂载相同 |
| `/proc/filesystems` → `/host-observe/filesystems` | 内核登记的文件系统类型，64 KiB | 支持某类型不代表候选根已用该类型或已启用 quota |
| `/proc/1/mountinfo` → `/host-observe/init-mountinfo` | 同一 Linux 宿主 PID 1 的挂载信息，最多 1 MiB；只导出根、cgroup 及与后续明确候选根相关的非敏感字段 | PID 1 的 mount namespace 不一定等于 daemon 的；这份报告不能独立定位全部实际存储。身份 / 来源不明就报告缺口，不切 `--pid=host` 或读取任意 PID |
| `/sys/fs/cgroup` → `/host-observe/cgroup` | 根层只读 controllers / subtree_control 等定义在根的文件及挂载属性；type / events 与非根限值只在已核对的**本诊断实例非根 cgroup**读取，合计最多 256 KiB，不递归枚举其他工作负载 | 参考实现将 cgroup.type / events 标为 NOT_ON_ROOT，不能要求真正根层存在，也不能把任意 ENOENT 当正常。存在 / 可读不等于可写或 kill 生效；不试写 limits、kill 或建目录 |

此外只读容器自己的 `/proc/self/mountinfo`、`cgroup`、`uid_map`、`gid_map` 和 namespace 链接、固定 uname / 身份字段；逐项记录真实读取错误。启动器另外只读 `/proc/self/task/1/children` 的至多 256 bytes 子进程 PID 清单，不读取其他进程内容，不递归扫描 proc；该路径的 procfs 身份与真实内核行为仍须验收。对 `/host-observe` 的挂载类型、read-only 与 source 关联交叉核对，拒绝 regular file 冒充 procfs、未知中间链接、缺挂载、source 自动创建或与目标内核不符。绑定不同文件仍不构成一次原子快照，报告采集顺序和时间窗口。

挂载报告只保留上述目标对应的 mount ID / parent ID、设备号、文件系统类型、root / mountpoint 和只读标志；不保留任意 source、super options、其他工作负载路径或未筛选原文，以免带入网络挂载凭据 / 私有路径。错误只报告字段和原因，不回显原行或完整环境；格式不认识就拒绝，不保存“方便以后分析”的完整宿主快照。

非 root 读取宿主 PID 1 mountinfo 可能被内核权限拒绝，source 也可能不按预期映射；本方案不假设它一定可用。**权限拒绝就是本候选的有限结果，不加 `CAP_SYS_PTRACE`、不改宿主权限或 bind 整个 host root。** 不读取进程命令行 / environ、凭据、文件内容库存或未知设备。

内核 [proc 文档](https://www.kernel.org/doc/html/latest/filesystems/proc.html)明确区分自身与其他进程信息的权限要求。执行前须沿目标内核 / runtime 的固定路径核清这一单文件绑定的实际读取条件；目前未取得该依据，不能以文件 mode 或 bind 成功假定可读，也不安排一次预期会失败的试跑。若必需更改 UID / capability 或导入新的宿主采集服务，结束本候选的实施准备，另作精确权限 / 信任范围决定，不能在一次授权内自动提权。

v6.18 与 v7.2.12 的上游源码都将 mountinfo 登记为普通用户可读。打开操作选取目标任务的挂载命名空间和根目录，进程目录的 hidepid 检查发生在路径查找阶段。12 月 5 日已对照上游 v7.2.12、daemon 版本和本机签名内核资源。供应商签名内核的线程目录确有 `children`，文件权限为 `0444`。精确供应商源码、同一实例的 bind 来源及 UID 65532 对各文件的实际读取结果仍待核对。 [四个绑定源和启动器的前置读取](../records/linux-channel-l5-runtime-2026-12-05/host-mounts.md#四个绑定源和启动器的前置读取) · [线程目录登记](../records/linux-channel-l5-runtime-2026-12-05/host-mounts.md#线程目录中的-children)

本步不挂 `/var/lib/docker` / 任意现有卷来猜测存储根，也不调用 quota 设置或挂载操作。它只能提供文件系统 / cgroup 拓扑线索；实际候选根的 statfs / hard quota / 防写及独立控制授权仍须在对象明确后收口。

## 资源占用与时间预算

以下是待执行审阅的**候选上限**，没有实测或资格保证；不重解释原构建 8 GiB / 20 GiB / 5,400 s，也不改变 solver 128 MiB / 6 s。诊断期间不运行构建或 solver，不把它变成长期树外辅助服务。

| 项目 | 候选数值、作用范围与限制 |
| --- | --- |
| 数量 / 寿命 | 最多一个新容器、一次启动，无 restart policy、无自动重试；正常目标为数秒内完成，整个批次最多 90 s（含创建、读回、采集和清理请求） |
| Linux 内存 / swap | `memory=128 MiB`，memory-swap 总额同为 128 MiB，即候选 swap 0；启动后读实际 cgroup 限值 / events。不能将 Docker 参数存在当作已强制 |
| CPU / 进程 / FD | `cpus=0.5`，`pids-limit=16`，`nofile=64:64`；计入 PID 1 / shell / applet 的全部进程与线程。PID 1 自行计时，无额外 timeout 守护进程；采集器不派生后台任务、不并行扫描。超额 / OOM / 被拒绝即失败，不增限重跑 |
| 文件写入 | rootfs 只读、无新卷 / 用户 tmpfs、采集器不写盘，默认 runtime tmpfs 等计入内存。Docker 仍创建可写快照和 daemon 状态。固定后端的 `SizeRw` 只报告可写快照的分配字节。daemon 元数据、inode 和峰值缺少单 CID 硬上限，执行前须接受这一范围。 [计量与停止条件](../records/linux-channel-l5-runtime-2026-12-05/storage-accounting.md) |
| 镜像 / 数据 | 使用已在本机的固定候选，不复制 / pull 镜像；reported 14,468,568 bytes 不是实际独占磁盘占用。输出 stdout ≤2 MiB、stderr ≤64 KiB；Mac 新增记录总额 ≤8 MiB，超限保留已有字节与 overflow，不伪称完整 |
| 内部 / 外部期限 | 启动器从首个 BOOTTIME 读数固定 20 s 总截止，18 s 工作 / 设置、末 2 s 收束；任何阶段不得续期。期限或时钟错误保留未确认回收，未来入口必须退出，不能继续服务。Mac 同一单调 90 s 截止、单次管理请求 8 s、启动 / 输出采集 20 s 均不续期，均不是当前资格保证 |
| 清理预留 | 最迟在第 50 s 停止工作，后 40 s 留给精确 CID 的 kill / wait / remove / inspect，每项仍受剩余总期限约束。不承诺 daemon 无响应时能在 90 s 清空：届时必须报告未知残留、禁止新实例，不能重启 daemon 来“修复” |
| Mac 端 | 一个有界编排 / 捕获进程，常驻缓存只保留上述流上限，不缓存整个镜像 / 宿主文件；自身 RSS / daemon 元数据占用尚未实测，不宣称端到端内存硬限已验收 |

若另获单次执行授权，在创建后的配置读回中保存 `SizeRw` 基线。身份、状态或读数不明时不启动。确认停止后若时间允许，在移除前报告同 CID 的终值和净变化。终值缺失时记未知，保留清理时间。 [读回范围及反例](../records/linux-channel-l5-runtime-2026-12-05/storage-accounting.md#两次读数可能遗漏什么)

本通道的收窄在于运行已审只读采集器，没有不可信构建负载，也不接受其输出为完整资格；它仍需明确接受镜像来源、诊断元数据计量和 daemon 故障下无法独立确认清理的限制。若要求执行前就具备与构建相同的块 / inode 硬限及独立终止，当前候选不能提供，保持不执行，不把该限制静默当豁免。

### 内部超时启动拓扑的必需修正

精确 BusyBox `1.37.0` 源码显示 timeout 以 grandchild watchdog 监控原 PID，再在原 PID exec 目标。结合 [PID namespace 信号规则](https://man7.org/linux/man-pages/man7/pid_namespaces.7.html)，直接将这条 exec 链放在容器 PID 1 时，同 namespace watchdog 的 SIGKILL 不能成为强制期限。该结果是静态审阅，不是本机故障复现；原直接入口方向保持停止。

沿既有 BusyBox 原包继续只读检查发现其 timeout 的 daemonize 路径调用 setsid，故仅依赖进程组信号不足以覆盖该守护进程。当前最小实现改由 PID 1 保留监督 / 回收和绝对计时角色，直接 exec 非 PID 1 采集子进程，省去 timeout applet；没有 shell 尾命令替换 PID 1 的路径。

入口先核对 PID / TID=1、PPID=0、四个 UID / GID=65532、附加组为空及 no-new-privileges，关闭继承的 FD≥3，再创建拥有明确所有权的内部 pipe，外部 FD1 / FD2 设非阻塞；复用现有信号冻结，阻塞信号后同步等待取消 / SIGCHLD。固定一次 raw clone(SIGCHLD) 后立即 pidfd_open，无 clone3 尝试或运行时降级；子分支先接内部 stderr，再经 raw 调用接 stdin / stdout、清 FD / 信号掩码、固定 exec；stderr 接通前失败静默 raw exit，之后失败尝试一次内部 16-byte 诊断后 raw exit。库内调用方仍必须证明单线程、私有 PID / proc namespace、无并行 fork / wait / auto-reap；局部身份检查不替代外层配置读回。

监督器保留真实主子进程退出与所有实际回收事件，清理用只读自身 children 清单定位已接管子进程，逐个取得 pidfd 后 SIGKILL，不用负 PID / kill(-1) 或进程组广播。在单一回收者、SIGCHLD 非 IGN / NOCLDWAIT 且不在清单与 pidfd_open 之间 reap 的前提下，已退出子进程仍为 zombie，不会在该区间复用 PID。清单依赖 CONFIG_PROC_CHILDREN，未冻结时可能遗漏项，不当作完整快照；再扫描处理后续接管，仅真实 waitid(P_ALL) 的 ECHILD 能标记无剩余子进程；ESRCH、空清单或客户端退出均不能代替。首错、信号结果、退出状态、关闭错误与观察超额分别保留；意外孤儿即失败，不将强杀后的主退出写成采集成功。

上述 PID 1 路径已作本机类型检查与合成正负例验证，11 月交付的 L4 已完成 Linux AArch64 编译与链接。L2 的报告导出和最终 raw exit 已进入该制品。实际信号、回收、资源占用与退出仍须在目标实例观察。预算沿用 16 PID / 128 MiB，daemon 失联时的独立终止仍待验收。 [制品回执](../records/2026-11-22-closeout.md#l3--l4-留存回执)

## 生命周期、清理与失败留存

以下顺序已用于固定 CLI 和模拟端点的回执重放。真实 L5 暂缓创建与启动。镜像与宿主条件闭合后，按对应制品复核结构化参数、资源预算与清理责任，再提交单次执行授权请求。

1. **准备。** 接受精确镜像 / applet / 脚本，绑定当前 context / daemon / 规则和唯一批次标识；本机独占创建记录文件，确认容量、无相同任务实例。若镜像缺失、source 不明或目标已变，停止；无 pull 或配置补救。
2. **创建后读回。** 只创建一个指定名称 / 本批 label 的容器并保留完整 CID；不用 `--rm`，以免失去失败状态。创建本身已是环境写入，必须另获授权。通过完整 CID 核对 image、原 argv、挂载、UID、cap / security、namespace、资源、日志与重启策略；任何漂移都不启动，只保留并走精确清理。
3. **一次启动与捕获。** `start --attach` 对该 CID 启动已审 PID 1 启动器及非 PID 1 采集子进程，无交互输入；读取有界双流。采集器先检查自身身份 / 限值 / mount，再读白名单；缺事实报告缺失，不填假的零值或成功。超时、取消、超额或观察错误保存首错并转清理。
4. **停止与留证。** 在剩余期限内向同一 CID 请求 kill / wait，留存真实退出 / 信号、OOM / 错误和状态，再对照身份。启动请求超时后也可能已有实例运行，不能把客户端退出当作容器退出。内部计时不是独立管理器的资格证明。
5. **精确移除。** 仅在该 CID / daemon / 本批 label / image 一致且已确认停止后，移除该单个容器，不带 volume 删除、不删镜像、不 prune、不批量按名称清理。移除后按 CID 读回不存在；原镜像、原输入和所有报告保留。Docker 侧 stopped / absent 只说明 runtime 观察，不能代替 A8 的 Linux 整树与回收资格。
6. **未知残留。** daemon 请求无响应、身份不一致、CID 未留全、退出或移除未确认时，记录现存精确身份 / 最后观察和未知项，封锁下一次创建；不 force remove、不重启 OrbStack / daemon、不删全局路径。恢复后先只读重核同一 CID，再对精确对象请求清理授权；不能杀同名替代实例。

固定 CLI 的九个离线样例已核对创建、等待与移除回执。创建回执丢失时，先保留批次身份并停止新建。单项超时后继续记录该 CID 在剩余期限内的只读观察。移除后的不存在提示须在同一 daemon 上与完整 CID、包含所有状态的成功空清单对照，未收到的移除回执仍记未知。Mac 离线判定已覆盖身份变化、期限耗尽和不完整回执。已对固定创建请求和合成配置读回逐项比较。配置通过且取得同 CID 大小基线后才继续判读启动。固定 CLI 已在模拟端点按同一批次时钟捕获两路输出，分别核对 EOF、退出码与每路及跨调用的原字节上限。模拟端点已核对请求序列，覆盖创建丢失、身份变化、配置或大小异常、启动超时和移除回执丢失。同一私有模拟目录已有跨进程独占登记，每次派发前同步意图，下次派发前同步已取得的回执。只读恢复保留完整前缀和待确认意图。帧、元数据和双流原字节合计最多 8 MiB。同 CID 的停止状态读回后可另取快照终值。模拟端点已核对可写层净变化、终值缺失与清理期限。模拟批次已验证创建前经同一端点查询 daemon ID，匹配回执同步后才创建，查询或回执失败时端点收到零次创建请求。 [离线重放与固定版本依据](../records/linux-channel-l5-runtime-2026-12-05/lifecycle.md#创建前的端点身份读回)

采集端只读输入；若实际发现对 host source 的写入、意外网络 / FD / 挂载 / 执行、异常 namespace 或超出预算，则本候选失败。用前后摘要一致不能掩盖意外写入。Linux 内核、daemon 与管理者仍属 trusted，单一 daemon 自报的 inspect / wait / remove 不是三个独立信任源。

## 验收出口与下一步

12 月 5 日离线复核后，L5 暂缓创建和启动。已核对 Docker 发布登记、平台摘要与构建输入，Alpine 原始 minirootfs 验签通过。BusyBox 与 musl 加载器已对回 Alpine 签名包，两份配方列出的 61 个补丁均已核对。后续全量检查将 16 个已安装包的签名载荷与 514 条相对路径对齐，记录了成像变换与安装状态文件。三个 Docker 发布索引已对回固定平台 manifest。已验 Rekor 对该平台 51 条记录的日志签名和收录，两把公钥仍缺发布授权及签署正文。所有者对本机一次只读诊断保留镜像待接受。宿主的实际 proc / seccomp / bind 观察、独占条件与单 CID 清理见[本次决定](../records/2026-12-05-linux-channel-l5-execution-review.md)。G0 专用宿主已单独完成计时诊断，当前逐块耗尽路径暂停。 [宿主与进程调用复核](../records/linux-channel-l5-runtime-2026-12-05/host-seccomp.md) · [固定 OCI 摘要的发布者签署复核](../records/linux-channel-l5-runtime-2026-12-05/oci-signing.md) · [全量复核与镜像信任范围](../records/linux-channel-l5-runtime-2026-12-05/README.md#全部安装包与镜像路径) · [发布者与包来源复核](../records/2026-12-05-linux-channel-l5-source-review.md) · [G0 停止决定](../records/2026-12-03-ax-b01-g0-block-timing-review.md#停止决定与留存)

真实执行如果另获授权，必须分别报告：创建 / 配置读回是否一致；采集是否真实完整；宿主 / namespace 来源是否可定位；资源 / 退出 / Docker 清理各自观察与缺失。身份 / 数据矛盾为失败，缺失为未取得，不合成为资格 success。只能用结果决定同宿主后续具体根 / quota / 控制权限的可行性，不能把本次读回写成 A3 / A4 / A7 / A8 或 C1 / E0 / E4 通过。

接口依据为 Docker [create](https://docs.docker.com/reference/cli/docker/container/create/) / [start](https://docs.docker.com/reference/cli/docker/container/start/)、[run 参数](https://docs.docker.com/reference/cli/docker/container/run/)和 [bind mount](https://docs.docker.com/engine/storage/bind-mounts/)文档，以及 OrbStack [卷 / 路径共享](https://docs.orbstack.dev/docker/file-sharing)。这些文档仅支持配置方向，不证明本机权限 / 路径翻译或时限已验收。新建 machine 的替代成本依据 [isolated machines](https://docs.orbstack.dev/machines/isolated)的范围说明；本批不选择或创建 machine。

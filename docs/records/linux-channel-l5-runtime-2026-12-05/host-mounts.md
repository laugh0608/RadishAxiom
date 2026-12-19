# L5 宿主只读绑定与内存事件兼容性（2026-12-05）

Linux v7.2.12 在非根 cgroup 的 `memory.events` 中列出 `sock_throttled`，表示关联网络套接字受节流的次数。用该版本的七项格式重放时，11 月 22 日交付的 L4 即使读到七个零，也会在过滤该文件时退出 125。项目所有者确认将这个可选字段加入私有采集器源码。L4 离线验收仍对应原 ELF。 [内核输出实现](https://github.com/gregkh/linux/blob/cc9de5d4b5ab6459f5774946aa3195ad51236fa8/mm/memcontrol.c#L4901) · [字段定义](https://github.com/gregkh/linux/blob/cc9de5d4b5ab6459f5774946aa3195ad51236fa8/Documentation/admin-guide/cgroup-v2.rst#L1513) · [L4 交付](../2026-11-22-closeout.md#l3--l4-留存回执)

## 四个绑定源和启动器的前置读取

本机 `orbstack` daemon 自报 AArch64、cgroup v2 / cgroupfs、内核 `7.2.12-orbstack-00394-gbecdd6130068`。在其报告的 Engine 提交中，Moby 按 daemon 侧的绝对路径检查 bind source 是否存在，再把解析出的源写入 OCI 挂载配置。只读挂载的递归属性取决于请求及运行时支持。具体 CID 的 source、挂载命名空间、只读和传播属性仍待读回。 [daemon 身份](host-seccomp.json) · [源路径校验](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/volume/mounts/linux_parser.go#L79) · [OCI 挂载选项](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/oci_linux.go#L596)

| daemon 侧绑定源 | 上游 v7.2.12 与采集器的对应关系 | 仍需从实例取得 |
| --- | --- | --- |
| `/proc/sys/kernel/random/boot_id` | proc sysctl 以 `0444` 提供启动标识。 [实现](https://github.com/gregkh/linux/blob/cc9de5d4b5ab6459f5774946aa3195ad51236fa8/drivers/char/random.c#L1690) | 绑定来源、procfs 身份与普通 UID 读取结果 |
| `/proc/filesystems` | proc 入口列出内核登记的文件系统。 [实现](https://github.com/gregkh/linux/blob/cc9de5d4b5ab6459f5774946aa3195ad51236fa8/fs/filesystems.c#L373) | 同一宿主的来源和有界读回 |
| `/proc/1/mountinfo` | 打开时选取目标任务的挂载命名空间及文件系统根。 [实现](https://github.com/gregkh/linux/blob/cc9de5d4b5ab6459f5774946aa3195ad51236fa8/fs/proc_namespace.c#L234) | daemon 所见 PID 1、目录可见性、实际安全策略及 UID 65532 对绑定文件的打开结果 |
| `/sys/fs/cgroup` | 采集器在根层读控制器，在自身非根 cgroup 读限值和事件。内核的 `cgroup.events` 单列 `populated` 和 `frozen`。 [cgroup 文件表](https://github.com/gregkh/linux/blob/cc9de5d4b5ab6459f5774946aa3195ad51236fa8/kernel/cgroup/cgroup.c#L5496) | 自身路径与宿主层级对应、控制器、文件可读性和实际计数 |

本机 OrbStack 2.2.5（21124）的应用签名通过 `codesign --verify --strict`。其中 arm64 内核资源共 32,700,424 字节，SHA-256 为 `e81637c1d33b70a6fb058daff73dbe1d3220e28cc17551ead0bca2da7febfa89`，与签名资源清单一致。资源中有 daemon 自报的版本串和一处以 NUL 结束的 `sock_throttled %lu\n` 格式串。公开供应商仓库按该版本后缀查询提交返回 HTTP 422，本批采用上游 v7.2.12 作源码参照。运行中内核的字节身份及实例的实际输出仍待确认。 [供应商提交查询](https://api.github.com/repos/orbstack/linux-macvirt/commits/becdd6130068) · [上游固定提交](https://github.com/gregkh/linux/commit/cc9de5d4b5ab6459f5774946aa3195ad51236fa8)

## 线程目录中的 children

**本机签名的 arm64 内核已编入 `children`。** 上游按 `CONFIG_PROC_CHILDREN` 登记此项，线程目录的查找和枚举都使用 `tid_base_stuff`。上一轮读取的 455 行内嵌配置未列出该选项（解压正文 SHA-256 为 `e55e32b0f532b370a26d6e1847e8e4f3d6067721327bb4dc2690324584efef7c`）。本轮直接核对同一内核的已编译目录表。 [上游线程目录表](https://github.com/gregkh/linux/blob/cc9de5d4b5ab6459f5774946aa3195ad51236fa8/fs/proc/base.c#L3641) · [目录查找与枚举](https://github.com/gregkh/linux/blob/cc9de5d4b5ab6459f5774946aa3195ad51236fa8/fs/proc/base.c#L3741)

内核内嵌类型信息（BTF）给出 40 字节的 `struct pid_entry`。名字指针、长度、模式、inode 操作、文件操作和操作联合体在该结构内的字节偏移依次为 0、8、12、16、24、32。按此布局对照两张表，逐项核对指针所指的名字及长度。 [上游结构定义](https://github.com/gregkh/linux/blob/cc9de5d4b5ab6459f5774946aa3195ad51236fa8/fs/proc/base.c#L155)

| 签名内核中的表 | 起始项 | 同一组相邻项 |
| --- | --- | --- |
| 线程目录 | `fd, fdinfo, ns` | `statm, maps, children, mem`。第 17 项名字长 8，模式 `0100444`（普通文件、权限 `0444`），文件操作指针非空。 |
| 进程目录（对照） | `task, fd, map_files, fdinfo, ns` | `statm, maps, mem`。这张表中两个相邻项之间没有 `children`。 |

北京时间 2026-12-05 19:53，向既有 `orbstack` daemon 只读查询，ID、内核发行号、AArch64 和 cgroup v2 与前次记录一致。启动器以 PID/TID 1 打开 `/proc/self/task/1/children`，核对 procfs 和普通文件类型，在首次创建子进程前要求读到空清单。实例实际加载的内核、proc 挂载和 UID 65532 的打开、读取结果仍待同一实例验收。本轮没有创建或启动容器。 [启动器实现](../../../crates/solver-bootstrap-linux/src/channel_init.rs) · [宿主身份回执](host-seccomp.json)

在仓库根执行下列命令可重放签名与目录项检查。脚本限定内核大小和 SHA-256，核对两张表和目标行，输出范围为 `installed-image-only`。 [离线重放程序](check-proc-children.py)

```sh
codesign --verify --strict /Applications/OrbStack.app
python3 -B docs/records/linux-channel-l5-runtime-2026-12-05/check-proc-children.py \
  /Applications/OrbStack.app/Contents/Resources/assets/release/arm64/kernel
```

## 旧 L4 和新 L1 的离线对照

用宿主 `/usr/bin/awk` 对两个版本的内嵌过滤器送入相同的合成字节。下表的退出码和输出均限于单个 `memory.events` 过滤步骤。

| 输入 | 交付的 L4 | 修改后的 L1 源码 |
| --- | --- | --- |
| 原有六项全部为零 | 退出 0，输出 179 字节 | 退出 0，同样的 179 字节 |
| 六项后加 `sock_throttled 0` | 退出 125，输出为空 | 退出 0，输出 217 字节，含第七条 `AXHC01` 记录 |
| 六项后加 `sock_throttled 1` | 退出 125，输出为空 | 退出 125，输出为空 |

六项各自缺失或非零、可选项重复、未知字段和非规范计数均有拒绝用例。`sock_throttled` 缺席时只输出原六项。由 Rust 在宿主重新导出 L1 v0.1 输入，Python 独立核对 53 份源文件及合成报告。新正文为 9,732 字节，SHA-256 为 `a8c2f127c8f068f5d309c2da4c47ade3e62b944588e76b4117de6f795f870ed0`。`build_ready` 和 `execution_ready` 均为 `false`。 [采集器](../../../scripts/cvc5-build-support/inspect_linux_host.sh) · [正反例](../../../scripts/test-linux-channel.py) · [离线输入契约](../../query/solver-linux-channel-l1.md)

旧 L4 的 `records/collector.sh` 为 9,717 字节，SHA-256 为 `e1f884bc7762c5cd64a456b93785860810cd16ba21bb1a67a9bb5607a71f54ae`。按固定交付回执、输入清单和 ELF 中唯一一次出现的原文核对，再用该正文重放 seccomp 检查，结果与历史回执相同。七项格式若要进入 Linux 诊断，需为新源码另行审阅 v0.2 输入、构建和验收交付。本批仅做源码与离线检查，镜像仍为 `not-accepted`，未创建容器或启动 VM。 [重放命令与输入](host-seccomp.md#离线重放) · [镜像接受决定](README.md#镜像输入决定)

## Mac 交付源与本批独占

**固定 L4 的 Mac 路径和制品已对回，单次诊断期间的独占仍待确认。** 核对对象为仓库内 `.tmp/linux-channel-delivery/<ELF-SHA-256>/runtime`。北京时间 2026-12-05 20:01，从文件系统根开始两次分别打开同一路径，每一级目录均禁止跟随符号链接。两次观察的设备号、inode、属主、模式和文件标志一致。`runtime/` 只有 `axiom-linux-channel-init` 一个普通文件，其 6,263,080 字节和 SHA-256 `a888541af00efe30f85ef4222f2914266d864d156045fc28dde90b45caaccbcc` 与固定回执一致。目录和 ELF 在设备 16777231 上的 inode 分别为 71467256 和 71467258。ELF 的硬链接数为 1。以上数值只描述此次留存的旧 L4。 [L4 摘要登记](../2026-11-22-closeout.md#l3--l4-留存回执) · [只读检查程序](check-bind-source.py)

| 路径上的对象 | 本机观测 | 对绑定源的影响 |
| --- | --- | --- |
| 文件系统根、`/Users` | UID 0 所有，均为 `0755`。当前普通用户无写权限。 | 目录项沿此路径向下进入用户目录。 |
| 用户目录、`Code`、仓库根、`.tmp`、`linux-channel-delivery`、摘要目录 | 六级均属 UID 501。用户目录为 `0750`，摘要目录为 `0700`，中间四级为 `0755`。宿主身份对六级均可写、可搜索。 | 从 `Code` 到 `runtime` 的六个具名目录项，各有一个可写父目录。交付摘要出现在路径名中，父目录仍由同一 UID 控制。 |
| `runtime/`、ELF | 均属 UID 501，均为 `0555`。两者无 ACL 条目，文件标志为 0。 | 现行模式不给目录或文件写权限。属主仍控制其模式，已打开的写句柄也无法通过硬链接数排除。 |

权限依据是工作区沙箱外以 Mac 普通用户对固定路径逐项执行的 `/bin/test -w` 和 `/bin/test -x`，并用 `/bin/ls -ldneO` 读取模式、ACL 和文件标志。用户目录上的 ACL 拒绝删除该目录自身，从 `Code` 到 ELF 的各项均未列出 ACL。本次仅查询元数据和读取制品。以下命令可在仓库根重放目录与制品身份检查。

```sh
python3 -B docs/records/linux-channel-l5-runtime-2026-12-05/check-bind-source.py
```

### 按指定的 L4 交付读回

2026-12-08 增加显式交付入口。维护者先从独立核定的 L4 材料取得 ELF 和验收回执各自的 SHA-256，并同时传入。检查从 `.tmp/linux-channel-delivery/<ELF-SHA-256>/` 读取对应回执，核对离线交付决定、固定入口名、模式、长度及精确摘要，再从文件系统根两次打开交付路径，比较目录和 ELF 的元数据及字节身份。

```sh
python3 -I -B docs/records/linux-channel-l5-runtime-2026-12-05/check-bind-source.py \
  --elf-sha256 "$elf_sha256" --receipt-sha256 "$receipt_sha256"
```

以旧 L4 的 6,263,080 字节原件复跑，显式摘要与原调用输出逐字节一致。合成用例核对另一份交付的两项摘要，并拒绝回执摘要不符、回执指向其他 ELF、交付决定未通过、多余目录条目及等长字节变更。读回范围为 `mac-source-observation-only`。 [离线用例](../../../scripts/test-linux-host-lifecycle.py)

**实际批次的确认范围。** 在首次源检查前，批次负责人须能说明哪些同 UID 任务可以修改这条路径或交付内容，并确认它们在该 CID 停止前不会并行写入、移动或清理交付。该确认须绑定本批、确切源和已接受的 ELF 摘要。两次读回只覆盖两个观测点，未来批次仍需独占确认。若改用兼容七项内存事件的新 L4，须对其实际交付重做源核对。 [交付与独占约定](../../query/solver-linux-channel-build-and-delivery-plan.md#交付一个只读-runtime-目录)

OrbStack 通过 VirtioFS 共享 Mac 文件，bind source 由 daemon 解析。后续获准创建时，按同一 daemon 和完整 CID 核对源路径、目标 `/mnt`、只读、`rprivate`、禁递归子挂载和固定入口。采集器将 `/mnt` 的挂载根脱敏，输出挂载 ID、类型和只读位，无法从该行反推 Mac 的 inode 或文件摘要。目前 `batch_exclusivity=not-established`，daemon 侧源和实例挂载均未取得。 [OrbStack 文件共享](https://docs.orbstack.dev/docker/file-sharing) · [Docker bind 来源](https://docs.docker.com/engine/storage/bind-mounts/#considerations-and-constraints) · [采集器过滤](../../../scripts/cvc5-build-support/inspect_linux_host.sh)

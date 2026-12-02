# AX-B01 G0 私有存储、输入冻结与独立终止评审

2026-11-29，在首启回执提交 `5028cf1` 后完成离线评审。**继续保留一个候选**，即专用 Linux 虚拟机上的固定长度 `work.raw`，内设独立的工作和留证 ext4 分区。已定位格式化工具的实际字节，并算出固定 SDK 布局对工作区的部分需求。现有证据仍不足以接线，决定为 `evidence-insufficient-stop-before-wiring`。下一个可验证结果是从已知几何的合成样盘读回两个文件系统的身份与容量。 [原存储选型](2026-11-22-ax-b01-g0-linux-host-input-review.md#存储与写入主体) · [首启原始回执](2026-11-29-ax-b01-g0-first-boot-host.jsonl)

## 格式化工具已在验签发布物内定位

重算本机留存的 Alpine `3.24.4` aarch64 Virtual ISO，SHA-256 与已验签对象 `cf88d8ba67389d20d9ed307366b52e487c15d7d3ee3233b62b95f709daa1d430` 相符。从 ISO 的 `apks/aarch64/` 以流方式读取七个 APK，用包内 `.PKGINFO`、ELF 的 `PT_INTERP`、`DT_NEEDED` 与 `DT_SONAME` 核对启动时声明的动态依赖。下表中的版本、摘要均来自这一份 ISO。 [发布对象的验签记录](2026-11-22-ax-b01-g0-alpine-release-signatures.md)

| APK 与版本 | 本次核对的内容 | APK SHA-256 |
| --- | --- | --- |
| e2fsprogs 1.47.4-r0 | `sbin/mke2fs`、`etc/mke2fs.conf` | `52fd401e79ce6b0ff7648733ba4de3135083cd0132543534e72106e7ea767a00` |
| e2fsprogs-libs 1.47.4-r0 | libe2p.so.2、libext2fs.so.2 | `52124971ae397d599aadd79263fcd68fc9e271922ccf8185b124f35fe24c60c8` |
| libcom_err 1.47.4-r0 | libcom_err.so.2 | `a75b5955ff57046e33fc2842cfe466dc77d8e68305d5c86c6646b38a069490a2` |
| libblkid 2.42.3-r1 | libblkid.so.1，另依赖 libeconf.so.0 | `9d0f24976c575c53c12526b6e078edf34c980c153bc8e5f1c1053cbece5b8cfa` |
| libuuid 2.42.3-r1 | libuuid.so.1 | `9ce20c7ffe2ccaa7c321893c10564abbca13c3f2edb82f60a35f1f68e004f86c` |
| libeconf 0.8.3-r0 | libeconf.so.0 | `cf0899d49ded0a6891e3cdf1b37887f2ecd77293afe1d8f3cb8937763c83f183` |
| musl 1.2.6-r3 | 解释器 `/lib/ld-musl-aarch64.so.1` 和 libc.musl-aarch64.so.1 | `2e17864102278d9049c3a56f1bceed9e8cf287065617e579325123443daed8a5` |

`mke2fs` 为 133,304 bytes，SHA-256 为 `3677d24ae90aebe408167c0e91e0778932000144c3c40221919b875e3f82610e`。其配置为 813 bytes，SHA-256 为 `c998d64f9b58c2235186f8ee75ba602d1fdb2991d94695fd687ab0e8096b6727`。默认节给出 4,096-byte 块、256-byte inode、每 16,384 bytes 一个 inode；`small` 节另列 1,024-byte 块。制盘时须固定选用的参数，再从成品读回实际数值。此处的字节身份覆盖 ELF 声明的库，实际装载、运行时读入的配置、工具接受和制盘均待核定。

用本机留存的原件可只读复核主程序摘要。替换最后一级读取的成员名可核对配置；将摘要命令换为 Xcode 的 `llvm-objdump -p -` 可读取程序的动态依赖。

```sh
iso=.tmp/ax-b01-g0-host-review-20261122/alpine-virt-3.24.4-aarch64.iso
/usr/bin/bsdtar -xOf "$iso" apks/aarch64/e2fsprogs-1.47.4-r0.apk |
  /usr/bin/bsdtar -xOf - sbin/mke2fs |
  /usr/bin/shasum -a 256
```

## 20 GiB 中已能核算的部分

将无 Poly C1 清单的 SDK 内容库存与 10 月 27 日的布局输入逐项对齐，两者绑定同一摘要 `2b97d59f72e9d2abe1c348e356213d29af9ac1e17ff676c517bf52d1ba9efff5`。从摘要为 `b2620482bb3c7609d8016c2e1ad16f02268090c589e3cd86c716a1e9d77962ae` 的布局逐行统计唯一相对路径，五个硬链接的目标均是布局内的普通文件。 [C1 固定输入](solver-cvc5-no-poly-2026-11-22/candidate-inputs.json) · [布局原件位置与生成入口](2026-10-27-cvc5-c2-boundary-review.md#实际离线验证)

| 对象 | 根据现有输入可核算的值 | 尚需计入 |
| --- | --- | --- |
| SDK 条目 | 12,525 个普通文件、1,367 个目录、822 个符号链接、5 个硬链接，共 14,719 个路径。若原样组装并保留硬链接，所列条目对应 14,714 个独立 inode | 根目录、文件系统自身、源码、构建输出、运行时及留证另计；`etc/rmt` 的处置仍按布局评审 |
| SDK 普通文件 | 正文合计 537,445,262 bytes。假设逐文件稠密分配、块长 4 KiB，按文件大小向上取整后共 139,180 块，即 570,081,280 bytes | 目录、inode 表、日志、扩展属性、冻结树并存和批次峰值仍需单列 |
| 全批空间 | 20 GiB 包含至少 128 MiB 留证可用空间，仅扣这项后剩 21,340,618,752 bytes | 留证文件系统本身的开销、GPT 和宿主实际分配还会占用额度。留证进程可用块数与可用 inode 要分别读回 |

上述数字只支持估算 SDK 的一部分。生产工作区 inode 上限、留证 inode 余量、控制进程与工作进程的 PID 分配仍缺实际负载依据。还须把 Docker / containerd 的数据、状态、日志与临时写入纳入同一归属，并对宿主后备文件及其他批次写入核算实际占用。 [G0 资源与预留](../query/solver-local-cvc5-control-plane-plan.md#资源记录与终止) · [ext4 超级块字段](https://docs.kernel.org/filesystems/ext4/super.html)

## 冻结和终止的判定

| 边界 | 当前事实 | 足以推进该项的观察 |
| --- | --- | --- |
| 工作与留证分区 | 首启回执中 `data_disks=0`。固定内核把 `virtio_blk`、`ext4` 编为模块，首启 initramfs 内只有 `virtio_mmio.ko` | 将实际附件、分区范围、ext4 UUID 与块 / inode 计数绑定到同一新实例。后续在工作区触及硬限后，外围记录仍能写入预留。只读读盘和实际耗尽分别验收 |
| 发布冻结输入 | 宿主先前验证了三个启动文件的防写。批次磁盘的所有者、可写句柄和消费者挂载尚无实例读回 | 阶段结束收束所有写入者与打开的 FD / 可写映射。由控制面独占发布，核对消费者所见的同一根。普通宿主主体和工作身份均须实际无法经替换、块设备或其他挂载改写它 |
| 失联终止 | 首启的 PID 1 只采集并主动关机。来宾将 cgroup2 挂为只读，报告控制器名称；宿主记录正常关机和 EOF | 树外 Linux 监督进程绑定同一 boot 的非根、非 threaded 工作 cgroup，保持自身资源预留。驱动或 daemon 失效时能独立终止后代，读回 `populated=0`，并记录受管子进程回收结果 |

单向报告到达 Mac 的时刻无法给出来宾检测 Mac 或 daemon 失联的时间。后续需在 Linux 的同一条时间轴核对故障触发、独立检测、终止与留证，给出检测、调度、终止确认和留证四段合计不超过 60 秒的依据。本次首启的 90 秒外层窗口仅属于无盘诊断。 [同一实例的首启结果](2026-11-29-ax-b01-g0-first-boot-result.md) · [G0 负向矩阵](../query/solver-local-cvc5-control-plane-plan.md#a3--a4--a7--a8-真实负向矩阵) · [cgroup v2 接口](https://docs.kernel.org/admin-guide/cgroup-v2.html)

## 合成样盘候选与下一次决定

建议用一份 **256 MiB 合成样盘** 核定首个读盘目标。候选按 1 MiB 对齐，工作分区取 `[1, 65) MiB`，留证分区取 `[65, 255) MiB`，首尾各余 1 MiB 给分区表与对齐。留证分区 190 MiB，扣除要求的 128 MiB 后有 62 MiB 供元数据等开销；实际可用量由成品决定。64 MiB 工作分区只用于合成输入。该尺寸是本次提出的诊断候选，生产分区尺寸继续待定。

| 512-byte 逻辑扇区 | 起始扇区 | 扇区数 | 4 KiB 块数 | 请求的 inode 数 | 合成 ext4 UUID |
| --- | ---: | ---: | ---: | ---: | --- |
| 工作 | 2,048 | 131,072 | 16,384 | 4,096 | `a2b93e7a-8c40-5deb-9f88-bfc944091a04` |
| 留证 | 133,120 | 389,120 | 48,640 | 12,160 | `c9d9c92d-5fd1-5179-94f1-560c4f2e5c91` |

这些 inode 请求按候选分区每 16 KiB 一个计算；读回需报告实际总数和空闲数。样盘的 GPT 磁盘 GUID 候选为 `76e7795b-8d0c-5e7d-9a74-87526d8bd03e`。两个 UUID 只标识合成内容，宿主还需独立绑定封盘摘要、文件身份和来宾实例。制备、封盘与读回分三步。

1. **制备。** 候选由隔离的 Linux 制备进程操作一份全新、大小为 268,435,456 bytes 的专用文件。仅向它交付这个目标的写权。使用同一 ISO 的 `sfdisk 2.42.3-r1` 写 GPT，两个分区分别用上述 `mke2fs` 与配置，固定 ext4、块长 4,096、inode 长 256、各自的块数、inode 请求和 UUID。本次同时从 ISO 核到 `sbin/sfdisk` SHA-256 为 `81186b79eee836c846f706a323a8d6b33dbf53ef282ace555ded68ad1320b31b`，其声明依赖还涉及 libfdisk、libsmartcols、libncursesw，以及包层的 ncurses-terminfo-base。用实际受信制备制品绑定最终参数和环境。 [mke2fs 1.47.4 参数定义](https://raw.githubusercontent.com/tytso/e2fsprogs/v1.47.4/misc/mke2fs.8.in)
2. **封盘。** 写入者退出并释放可写句柄后，受保护的交付方核对长度、GPT 主备表和两份超级块，再登记整盘 SHA-256、实际宿主分配、所有权及访问权限。预算须覆盖后备文件、制备和交付时并存的副本及回执。读回方获得固定文件的只读附件，普通开发进程无法替换其路径或保有写句柄。
3. **读回。** 新读盘入口使用匹配的块设备模块，通过同一实例的单向回执报告磁盘只读标志、分区界限、两个 ext4 UUID、总块 / 保留块 / 空闲块、inode 总量 / 空闲量与 clean 状态。发现几何不符、需日志恢复、配额或留证余量未知时分别记录。只有在块长 4 KiB 且留证分区至少有 32,768 个可用块时才满足本项空间门槛；真实写入主体的可用量和耗尽后留证仍待实测。结束时核对同一实例退出、EOF 与原盘摘要。

**下一步先核定制备与只读入口制品。** 核定带盘执行前，需固定工具的实际运行根及许可范围、宿主保护路径、制备与读取两种身份的权限、峰值占用和时限。真实制盘、受保护交付和带盘启动会改变宿主状态，按精确目标另行确认。首启的一次性登记已消耗。若无法限定该批成本或写入主体，保留缺口并暂停运行准备。 [开发顺位](../status/current.md#接下来的事项)

本次投入为一次留存发布物、SDK 布局与首启回执的离线复核，新增生产代码 0 行。现有工时不足以推算人日余额。后续核定仍沿 G0 原建议最多 0.5 人日到一次路径决定；真实接线与负向资格的估算另列。此次没有创建或挂载磁盘、运行 VM、OCI、格式化工具或 solver。C3、E4 和 P6 按各自条件继续阻断。 [投入与结束决定](../query/solver-local-cvc5-control-plane-plan.md#投入维护与本批结束决定)

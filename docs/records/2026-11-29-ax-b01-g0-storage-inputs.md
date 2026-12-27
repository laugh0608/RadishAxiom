# G0 合成样盘的制备与只读启动输入

2026-11-29，基线为 `9f758b7`。两套来宾 PID 1、启动包、对应的 Darwin 配置核对程序及整盘读取工具已完成离线构建与复核。普通 macOS 宿主分别接受了可写和只读配置对象。对应源码存于提交 `508b19b`。在该批离线核对时，真实样盘尚未创建。工作区块与 inode 硬限、冻结输入的所有写入路径及失联终止仍待实测。 [样盘规格](2026-11-29-ax-b01-g0-storage-review.md#合成样盘候选与下一次决定) · [制品与来源清单](2026-11-29-ax-b01-g0-storage-inputs.json)

## 实物与入口

| 对象 | 字节数 | SHA-256 |
| --- | ---: | --- |
| Linux AArch64 `Image` | 36,306,944 | `a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17` |
| 制备来宾 `prepare.cpio.gz` | 3,267,482 | `d8704df0674fde4cc73e98c287a8cf842b18b57df7c038840e3b327c0ad9563e` |
| 只读来宾 `read.cpio.gz` | 2,544,004 | `8a3c07386dc5f336b6d48f2a105d12b1e4b183e18d7d3d838c098ac92ead33de` |
| Darwin `config-prepare` | 57,520 | `a0e18277f9b02cc795f14d9693c926d96ae1190e551bb18d276608e960131ef6` |
| Darwin `config-read` | 57,504 | `c19c07b0ceff8f725beacbb3e1304d0adc4ebc0f5f58857ed861a9948eba4e15` |
| Darwin `storage-inspect` | 3,644,096 | `5f431adc791816680b3829bc73547a4d8f7b5de503acbabc2b842f8b53460b95` |

两份归档各自的 `/init` 为 Go 1.26.7 离线交叉编译的静态 AArch64 ELF，由编译标签固定角色。制备归档有 41 个成员。只从原验签 ISO 的 12 个精确 APK 取两个工具、解释器、SONAME 链接、库、mke2fs 配置和 dumb 终端数据。对归档中 ELF 重读得到 10 个所需 SONAME，均有对应库。包名、版本、原始摘要和各自的 `.PKGINFO` 许可声明保存在清单中。该批使用范围为内部离线诊断制品，归档保存在本机忽略目录。实际执行接受和第三方材料对外分发仍需各自审阅。 [构建入口](../../scripts/cvc5-build-support/block-storage/build_inputs.py) · [发布验签](2026-11-22-ax-b01-g0-alpine-release-signatures.md)

只读归档有 13 个成员，含静态 `/init` 和六个同版内核模块。模块的 ELF `.modinfo` 均声明 `GPL` 和 `6.18.60-0-virt`，ext4 列出的 jbd2、mbcache、crc16 都在归档中。该归档没有制盘工具、shell 或用户态共享库。两个角色都从 devtmpfs 节点、sysfs 设备号、virtio 盘序列 `raxc-g0-sample-v1`、256 MiB 长度、512-byte 扇区与内核只读标志核对目标。 [来宾入口](../../scripts/cvc5-build-support/block-storage/init_linux.go)

| 入口 | 使用真实目标时的判据 |
| --- | --- |
| 制备 `/init` | 逐块核对整盘全零才调用固定 `sfdisk`。校验 GPT 主备表、分区身份与界限后，逐分区执行固定 `mke2fs`。同步落盘并清理整盘设备旧页缓存后读回 GPT、超级块及整盘 SHA-256。首错产生失败回执或缺帧，不安排重试。 [固定制备调用](../../scripts/cvc5-build-support/block-storage/prepare_linux.go) |
| 读回 `/init` | 整盘和两个分区均须读到内核只读标志。按固定位置复核 GPT CRC、两份分区表、ext4 校验和、UUID、几何与 clean 状态，再以 `ro,noload` 依次挂载。读取 `statfs` 实际可用块与空闲 inode，留证区至少须有 32,768 个 4 KiB 可用块。每次卸载成功后才继续。 [来宾读回](../../scripts/cvc5-build-support/block-storage/read_linux.go) · [格式字段](https://docs.kernel.org/filesystems/ext4/super.html) |
| Darwin `storage-inspect IMAGE [PREPARE-FRAME [READ-FRAME]]` | 只读打开定长、单链接普通文件，直接核对两端 GPT 和两个超级块，记录宿主文件身份、分配量与整盘摘要。提供来宾原帧时逐字节核对结构、角色、整盘摘要和分区事实；第二个来宾还须有不同的 boot ID。宿主与来宾共用布局解析代码，此结果属于同案一致性核对。宿主侧实例退出及信任来源另由执行回执绑定。 [宿主工具](../../scripts/cvc5-build-support/block-storage/inspect_darwin.go) |

## 宿主交接与预算

两种 VZ 配置均固定 1 vCPU、512 MiB、单一 virtio 数据盘、单向具名串行端口、无网络或目录共享。使用普通 RAW 文件 URL、uncached / full 同步模式。两个配置核对程序只接受自身固定摘要的内核、启动包和 4 KiB 测试文件，只有 `--review-bundle` 入口，未实现 VM 启动。 [VZ 配置源码](../../scripts/cvc5-build-support/block-storage/host/storage_config.m)

未来受保护路径拟以 `/private/var/db/radishaxiom/ax-b01-g0/storage-01/` 为批次根，管理员控制根和各父目录。制备角色仅对 `staging/work.raw` 有磁盘写权。收齐成功帧、EOF、同一制备实例正常停止及进程退出后，再封盘。封盘方在 `sealed/` 独占新建普通文件并复制，核对源和副本的不同 inode、相同摘要、实际分配量与权限，完成持久化后才发布 `sealed/work.raw`。副本拟由 root 所有、专用组可读（0440）。读回角色只取得该副本的只读 VZ 附件。这样，即使有人仍持有 staging 文件的旧 FD，它也无法修改已封盘的 inode。失败或无法确认退出时保留本批文件和回执。此路径和权限属于交付设计，本机尚未部署。

| 占用 | 本批核算或待测范围 |
| --- | --- |
| 宿主新增文件 | 制备原件和封盘副本同时保留为 512 MiB，表中六个制品合计 45,877,550 bytes。两者合计 **582,748,462 bytes**。建议本次样盘批次按 576 MiB 新增持久存储预算审阅，尚余 21,231,314 bytes 供回执、文件系统开销及控制文件。现有留存材料另记。独占创建前须核对并限制实际分配；若交付产生额外整盘副本，应重新核算 |
| 时间与内存 | 两个 VM 拟串行运行，各自 512 MiB 来宾内存。来宾工作上下文为 60 秒，宿主每个实例沿用 65 秒工作、25 秒收尾的 90 秒外层窗口。两实例合计最多两个窗口，封盘复制和检查另计。宿主实际峰值、完整复制时长和失联停止上界仍无实测 |

本批新增的五份 Go 实现共 806 行，承担来宾设备与回执、制备、读回、布局解析和宿主字节核对。构建脚本与 Darwin 配置核对程序共 276 行，另有合成测试。以上按源文件行数统计。尚无可靠工时账，后续一次性宿主入口及负向资格工作仍受既有投入重评约束。 [投入与结束决定](../query/solver-local-cvc5-control-plane-plan.md#投入维护与本批结束决定)

离线核对后的接续是把这两个固定角色接入**受保护的一次性宿主执行入口**。执行端需将管理员批准的磁盘和角色绑定到专用身份、原始帧、VM 回调、退出结果与封盘交接。可复用原无盘启动的停止判据；先前的入口固定 `data_disks=0`，其登记已消耗。制盘、系统路径交付或带盘启动的精确目标、时限和保留方式须待该入口核对后由所有者确认。 [首批宿主入口](2026-11-29-ax-b01-g0-storage-entry.md) · [第二批实际读回](2026-11-29-ax-b01-g0-storage-02-read.md) · [当前顺位](../status/current.md#接下来的事项)

## 本批验证

- 两次从相同 ISO 和源文件使用独立冷缓存构建。最终 `.tmp/g0-storage-inputs-20261129-f/` 与 `.tmp/g0-storage-inputs-20261129-g/` 的八个文件逐字节相同。机器清单 SHA-256 为 `96d17e3520ebbda0a7eebacf534571cf4e7282d147ce1eb8984d6b857478b029`。另用 bsdtar、newc 字段及 ELF 程序头核对归档成员、链接目标与内容。
- 在 macOS `26A434` 的普通用户上下文中，两种 `validateWithError` 均成功。沙箱内先前返回 `VZErrorDomain (2)`，普通宿主才确认配置有效。两份最终测试文件在配置校验前后的 SHA-256 相同。错配读回启动包、同长改动测试文件与额外运行选项均被拒绝。
- Darwin 上执行合成 GPT、ext4、回执与文件类型的 Go 测试；三种目标的 `go vet` 和原无盘入口的 13 个回归测试通过。首次 GPT 正例暴露手写夹具的两个分区 GUID 字节序有误，按独立 UUID 小端编码纠正夹具后通过。未改变解析判据。合成测试仅提供固定偏移的元数据，没有格式化或挂载样盘。

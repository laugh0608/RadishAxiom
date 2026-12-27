# AX-B01 G0 块耗尽首案制备及写入启动包

2026-12-03 北京时间 19:50:40 至 19:50:51，经单独授权和一次 macOS 管理员认证，在 `g0-block-01-prepare` 调用一次签名 `storage-once prepare`。入口退出 0，消费一份 `prepare.attempt`。同一制备实例主动停止、串行通道到达 EOF，未触发强停。制备及两次独立检查进程均退出 0，封盘副本和 `prepare.ok` 已发布。 [制备入口与交付](2026-12-03-ax-b01-g0-block-preparation-preflight.md) · [制备回执](2026-12-03-ax-b01-g0-block-01-prepare-receipt.json)

## 新样盘与整盘摘要

来宾 boot ID 为 `7b29f6f0-4b94-4bce-8667-3a780ee3d136`。来宾和两个宿主检查进程报告同一 GPT 布局与两个 clean ext4 超级块。下表记录 4 KiB 块及 inode 的超级块计数，挂载后的可用量在后续角色中观察。

| 分区 | 起始扇区 / 扇区数 | 4 KiB 块总数 / 空闲 | inode 总数 / 空闲 |
| --- | --- | --- | --- |
| `work` | 2,048 / 131,072 | 16,384 / 15,055 | 4,096 / 4,084 |
| `records` | 133,120 / 389,120 | 48,640 / 43,692 | 12,160 / 12,148 |

两份单链接普通文件同在设备 16777231，属主及权限为 `root:_raxcg0 0440`。退出后从原件和封盘副本各独立读取整盘摘要，与来宾帧、两份宿主检查及 `prepare.ok` 一致。

| 制备根内路径 | inode | 逻辑长度（bytes） | 实际分配（bytes） |
| --- | ---: | ---: | ---: |
| `staging/work.raw` | 80567475 | 268,435,456 | 243,187,712 |
| `sealed/work.raw` | 80568107 | 268,435,456 | 268,435,456 |

整盘 SHA-256 为 `1ed03e771c031a66179cdf45099c88cdc9b240b1f7de551b0610ea04d10621fc`。复查确认 `prepare.attempt` 已消耗，`read.attempt`、失败记录及待发布副本均无。制备根现有五件制品、两个样盘文件及 11 份记录的逐文件分配量为 557,649,920 bytes，峰值与文件系统开销另计。

原始传输、调用脚本和回执核对脚本留在 `.tmp/g0-block-01-prepare-observed/`。原始传输为 4,028 bytes，SHA-256 为 `14898958487a8655d3267f8d73e0f60f9b980fc24e064952419338bb6f9c426e`，错误输出为空。仓内回执保留 11 项记录原文及各项摘要，清单 SHA-256 为 `7147ca711e0042bfbabfb10b95b00f361cda4c26e5e4dd85b87f253d94aecc4a`。

## 绑定实际样盘的启动包和 macOS 入口

在仓库根目录使用新样盘的整盘摘要及实际首案名重建，两个隔离构建的四个文件逐字节一致。各归档 13 个成员的模式、长度、SHA-256 和设备节点号已独立读回。两个 `/init` 和 `/block-worker` 均为静态 Linux arm64 ELF，写入 `/init` 的批次、输入盘摘要、工作进程摘要从 ELF 符号和加载段读回，与实际输入及包内工作进程逐项一致。只读归档与原离线只读包逐字节一致。 [原合成构建核对](2026-12-03-ax-b01-g0-block-boot-inputs.md)

| 来宾文件 | bytes | SHA-256 |
| --- | ---: | --- |
| `Image` | 36,306,944 | `a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17` |
| `block-write.cpio.gz` | 4,715,041 | `5d2792e8a3dd4aa7a0561c6942bc8dc9f0bb1e7c656d04bf02415fd6843c198c` |
| `block-read.cpio.gz` | 2,551,267 | `305d21e8be51f598a34000e2019192757edf7739f745a598ae9721bca1c637c7` |
| `build.json` | 7,528 | `235159665e6b6bf26c185ccf4085003b617f1b5e5862294e3cd9651ce01cb39a` |

使用该来宾清单编译 `g0-block-01` 专用的两个未签名 arm64 VM worker 和监督器。静态读回已核对实际批次路径、写入和只读侧各自的后备文件、一次性登记路径以及监督器的启动包和 worker 摘要。三个 Mach-O 均无 `LC_CODE_SIGNATURE`。来宾包和宿主制品分别留在 `.tmp/g0-block-01-guest/` 与 `.tmp/g0-block-01-host-unsigned/`。宿主清单 SHA-256 为 `481b13dc8c28c0d97df47feb64ac17737fec3f58c82a915a51adb754b88253a8`。六件制品在工作区的逐文件分配合计 46,428,160 bytes，后续准入须使用签后分配量及目标卷实测值。Python 12 项构建与回执测试通过。

```sh
python3 -B scripts/cvc5-build-support/block-storage/build_inputs.py .tmp/g0-block-01-guest-rebuild \
  --block-batch g0-block-01 \
  --input-disk-sha256 1ed03e771c031a66179cdf45099c88cdc9b240b1f7de551b0610ea04d10621fc
python3 -B scripts/cvc5-build-support/block-storage/host/build_entry.py \
  .tmp/g0-block-01-guest .tmp/g0-block-01-host-rebuild \
  --block-inputs-sha256 235159665e6b6bf26c185ccf4085003b617f1b5e5862294e3cd9651ce01cb39a
```

## 实际批次本地签名

经单独授权，在 `.tmp/g0-block-01-host-signing/` 对两个 VM worker 做本地 ad hoc 签名，以签后整文件 SHA-256 重编并签名 `storage-once`。三个 arm64 Mach-O 均启用 hardened runtime 并通过 `codesign --verify --strict`。两个 worker 分别持有虚拟化 entitlement，监督器的 entitlement 为空。静态读回确认监督器绑定实际样盘摘要、两个启动包摘要及两个签后 worker 摘要。两个 worker 仍各自绑定固定后备文件与一次性登记路径。未签名原件已重读核对并保留。

| 新交付文件 | bytes | SHA-256 |
| --- | ---: | --- |
| `boot/vm-block-write` | 78,816 | `2cef24faf72f20fb2916b6fd60b1f902c171164de10fc9bf1e0fe860fa7ed67b` |
| `boot/vm-block-read` | 78,800 | `3f0fbf5a3d07d11c69702ed1d23baac451df682bf7edf3e214236ec02e36fc35` |
| `entry/storage-once` | 2,689,376 | `b6d2c71afb4a2790b07b1c03549593f41b453b70495fe7942d44466faa5bef20` |

签后清单 `.tmp/g0-block-01-host-signing/build.json` 的 SHA-256 为 `e73777c129656697bfa8935d59641ebb65827426c31535952542fdd9ba64d7a7`。三件来宾文件沿用上表中的精确字节。交付六件文件共 46,420,244 逻辑 bytes，签后工作区实测分配 46,432,256 bytes。块耗尽根按六件制品、两份满分配样盘和 1 MiB 回执余量估算为 584,351,744 bytes，目标卷的实际分配与可用量待交付核验。

## 实际批次受保护交付

北京时间 2026-12-03 20:11:50 至 20:14:43，经单独授权和一次 macOS 管理员认证，独占创建 `/private/var/db/radishaxiom/ax-b01-g0/g0-block-01` 并交付六件制品。含系统认证的总用时 173.09 秒。交付脚本 SHA-256 为 `7c1e6a180df19bd24be0f61113011171f99e464ddaf4732fb54a0a2b13393869`。管理员进程逐件核对长度、SHA-256、属主、权限、ACL、链接数与分配量，三份可执行文件均通过严格签名检查。交付退出 0，错误输出为空，目标卷逐文件实测分配 46,432,256 bytes，与签后工作区测量一致。

管理员确认 `staging/`、`sealed/` 和 `records/` 为空后发布批次目录。普通权限重读五件 `boot/` 文件的原字节、分配量及两个 VM worker 的签名与 entitlement，并复核运行目录权限。`entry/storage-once` 的摘要和签名取自管理员回执，入口目录为 `0700`。`block-write.attempt`、`block-read.attempt` 和样盘路径均为空缺，制备根中既有满分配副本的设备、inode、大小及分配量仍与单次制备记录一致。

原始回执在 `.tmp/g0-block-01-delivery/receipt.txt`，1,138 bytes，SHA-256 为 `7d79ca92832805552656a2315240f19bb40a1f9726f52ce4b247805fb0c499b9`。仓内副本仅去除 AppleScript 添入的末尾空行，1,137 bytes，SHA-256 为 `aa41bb9f73004783b12b84b2ca8a0baeae7b53bfb46eab709e6014b0f5631e3b`。 [六件制品交付回执](2026-12-03-ax-b01-g0-block-01-delivery.txt)

## 初始样盘复制与发布

经单独授权，从制备根的只读封盘复制 256 MiB 至块耗尽根的暂存目录。首次管理员调用在 20:28:59 停在分配检查。暂存副本为同卷新 inode 80712014，逻辑大小 268,435,456 bytes，实际分配 275,775,488 bytes，比门禁要求多 7 MiB。文件留在 `staging/work.pending`，原封盘和两个角色登记均保持原状态。

同卷合成对照用显式预分配复现了相同的逻辑大小和额外分配量。将文件从 EOF 临时延长 4 KiB 再恢复原长，可在合成文件上释放尾部分配，重读后 inode、逻辑长度与整盘字节一致。现场恢复先从只读源和既有待发布副本分别重读整盘摘要，两者均匹配写入包的输入 pin。随后只在已创建的待发布 inode 上执行相同恢复，关闭写描述符并重新打开，核对原始 256 MiB 全部字节与实际分配量，再用 `renameatx_np(RENAME_EXCL)` 独占发布并同步目录。

北京时间 20:34:16 至 20:34:19，现场恢复与发布成功。原封盘 inode 80568107 和暂存副本 inode 80712014 均在设备 16777231，均为单链接、满分配、`root:_raxcg0 0440` 的 256 MiB 文件。两份整盘 SHA-256 均为 `1ed03e771c031a66179cdf45099c88cdc9b240b1f7de551b0610ea04d10621fc`。块耗尽根的 `sealed/` 和 `records/` 为空，`work.pending` 已消失。普通权限独立读回两个文件的身份、分配量、权限和链接数，核对两项登记仍为空缺。 [初始样盘复制与恢复回执](2026-12-03-ax-b01-g0-block-01-initial-copy.json)

两次调用及原始回执保留在 `.tmp/g0-block-01-initial-copy/`。恢复脚本 SHA-256 为 `5c6113347731cd25d30d75ed4a320ba090f952cd5d7a7b4361e32ef74398d924`，恢复原始输出为 935 bytes，SHA-256 为 `4598ff1a23df3bc45cc8840bb833683e835bf55ebb1cbb41b0c12aeffa4fbba8`。仓内回执 SHA-256 为 `ff02931802843e21375c1330185d5ae0adde901555ff9280168b9fb7d0a16816`，同时记录首次失败和恢复后的身份。

下一项待单独授权为在 `/private/var/db/radishaxiom/ax-b01-g0/g0-block-01/entry/storage-once` 执行一次 `block-write`。该入口启动一台 1 vCPU、512 MiB 的 VM，消耗一个写入登记，由来宾执行最多 16,384 次 4 KiB 工作区写入步骤，覆盖最多 64 MiB。宿主监督器外层计时 211 秒。符合成功条件时再为修改后原件封盘，新增一份满分配的 256 MiB 副本。失败时保留现场，原制备封盘继续留存。独立只读回查另行授权。G0 仍为 `evidence-insufficient-stop-before-wiring`，C3 继续受阻。

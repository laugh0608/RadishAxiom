# AX-B01 G0 首份块耗尽样盘制备预检

2026-12-03，基于 `dev` 的 `d5ac408` 和前一轮宿主接入工作区，给首案选定 `g0-block-01`。先在同一宿主的独立批次 `/private/var/db/radishaxiom/ax-b01-g0/g0-block-01-prepare` 制备一份全新的 256 MiB 双 ext4 样盘。制备入口只接受一次 `prepare`，复用既有格式化包、内核和 GPT / ext4 检查器。块耗尽写入与回查使用另一个根目录 `/private/var/db/radishaxiom/ax-b01-g0/g0-block-01`。旧 `storage-01` 与 `storage-02` 现场按现状留存。 [第二批制备证据](2026-11-29-ax-b01-g0-storage-02-prepare.md) · [块耗尽宿主交接](2026-12-03-ax-b01-g0-block-boot-inputs.md#macos-宿主接入)

## 制备输入与签前基线

| 文件 | 逻辑长度（bytes） | SHA-256 |
| --- | ---: | --- |
| `boot/Image` | 36,306,944 | `a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17` |
| `boot/prepare.cpio.gz` | 3,267,482 | `d8704df0674fde4cc73e98c287a8cf842b18b57df7c038840e3b327c0ad9563e` |
| `boot/storage-inspect` | 3,644,096 | `5f431adc791816680b3829bc73547a4d8f7b5de503acbabc2b842f8b53460b95` |
| `vm-prepare`（未签名） | 77,880 | `4cbca641576454d6232200d86b4c7fd232ac5deac81402a8f1a98431db952f89` |
| `storage-once`（未签名） | 2,683,872 | `f5cca0951eab64e4df6de9fcd578bfe70e4ebdfe6a2d3733ce1681fb3995d919` |

使用 Go `1.26.7`、Xcode `27B52` 和 Python `3.14.5` 对既有输入清单及三件输入重核摘要。两个新 Mach-O 均为 arm64，静态读回确认了新根目录、制备角色登记路径和 worker 摘要，均无 `LC_CODE_SIGNATURE`。两次构建的机器码和清单逐字节一致，本机构建清单 `.tmp/g0-block-01-prepare-unsigned/build.json` 的 SHA-256 为 `a865d0e524438118455f222d97407479ffa254b5a3a8e3eecbe2b8f358ba3883`。Go 两包各 15 项测试通过，`go vet` 通过。登记测试覆盖制备专用入口对其他角色、旧批次、实际写入根和缺失摘要的拒绝。原块耗尽合成入口复编通过，Python 12 项测试、Objective-C 四角色模拟及仓库级检查通过。 [制备构建入口](../../scripts/cvc5-build-support/block-storage/host/build_entry.py) · [登记与复制](../../scripts/cvc5-build-support/block-storage/host/entry/main_darwin.go)

```sh
python3 -B scripts/cvc5-build-support/block-storage/host/build_entry.py \
  .tmp/g0-storage-inputs-20261129-f .tmp/g0-block-01-prepare-rebuild --prepare-block
```

## 本地签名与交付清单

经单独授权，在 `.tmp/g0-block-01-prepare-signing/` 完成本机 ad hoc 签名。先签 `vm-prepare`，再以其签后整文件 SHA-256 重编并签名 `storage-once`，签名和编译核验共耗时约 3 秒。两份 Mach-O 均为 arm64、启用 hardened runtime 并通过 `codesign --verify --strict`。只有 `vm-prepare` 带 `com.apple.security.virtualization=true`。静态读回核对了制备根、固定角色与签后的 worker pin。两份原始未签名文件及其清单的 SHA-256 复核一致。

| 新交付文件 | 逻辑长度（bytes） | SHA-256 |
| --- | ---: | --- |
| `boot/vm-prepare` | 78,800 | `28222f22be23c60303c6d7dde65dc9c50acd33edb82621e5c7fd1edec1640a03` |
| `entry/storage-once` | 2,689,376 | `ebd7c3b6cd63b539f667227ad56dfe307163e310ffcf870c8d1e8393b8365389` |

三件复用启动输入以签前表格的原字节交付，`storage-inspect` 的既有签名已严格复核。五件文件共 45,986,698 逻辑 bytes，工作区逐文件实测分配 45,993,984 bytes。签后清单 `.tmp/g0-block-01-prepare-signing/build.json` 的 SHA-256 为 `c7fdd5dd3fe8adc9f42078108d08b9179cabe173ef6b587f42e7e6ac2b5353cf`，包括五件文件的来源路径、目标权限、完整摘要和三个可执行文件的签名核验结果。

## 受保护交付结果

北京时间 2026-12-03 19:43:49 至 19:44:42，经单独授权和一次 macOS 管理员认证，在 `/private/var/db/radishaxiom/ax-b01-g0/g0-block-01-prepare` 独占建立制备根并交付五件制品。交付脚本 SHA-256 为 `c7a914ef4d5cb0c03e1664aa96692c34198c2e1bc36c2c9e90c02d58c806fa42`。脚本核对固定专用身份及其非管理员成员关系，逐件确认长度、摘要、属主、权限、ACL、单链接及实际分配量，三份可执行文件均通过严格签名检查。目标卷逐文件实测分配 45,993,984 bytes，与签后工作区测量一致。

管理员回执记录 `staging/`、`sealed/` 与 `records/` 均为空，五件文件核验完成后制备根发布为 `0755`。普通权限回查三个空运行目录的元数据和已知登记、样盘路径的缺席，重新核对四件 `boot/` 文件原字节、分配量及其中两份可执行文件签名与 entitlement。`entry/storage-once` 的摘要和签名取自管理员回执，入口目录保持 `0700`。新批次的 `prepare.attempt` 尚未产生。

管理员交付进程退出 0，传输错误输出为空。AppleScript 在输出末尾多加一个 LF，导致外层启动脚本的最后一行断言失败。保留原始回执并逐行复核全部字段，仓内副本仅移除这个额外 LF。原始回执在 `.tmp/g0-block-01-prepare-delivery/receipt.txt`，1,004 bytes，SHA-256 为 `bc0db8b08fc43b31f501b0977f36883a9652d04f84efe50c27e4aa2d672c738b`。仓内 1,003 bytes 回执的 SHA-256 为 `134690ec17b7eed34dcfea787b0ede9e3412bd74a42a9864e5fd6eb89a9807fa`。 [交付原文归档](2026-12-03-ax-b01-g0-block-prepare-delivery.txt)

## 容量与时限

本机 macOS `26A434` 上，仓库和 `/private/var/db` 均位于设备 16777231（Data 卷）。一次普通权限只读检查显示现有受保护父目录为 `root:wheel 0755`，两个新批次名均空缺。同卷当时可用 131,200,000 KiB。下表把制备原件与副本、块耗尽暂存副本与封盘副本各按满分配计算，两阶段各留 1 MiB 宿主回执空间。当前块耗尽制品分配量取上一轮的合成制品，用实测启动包和最终签名文件刷新后才可用于准入。

| 场景 | 规划 bytes | MiB |
| --- | ---: | ---: |
| 制备根，已交付五个文件实测分配加两份样盘及回执余量 | 583,913,472 | 556.86 |
| 块耗尽根，六个合成制品实测分配加两份样盘及回执余量 | 584,347,648 | 557.28 |
| 两个新根并存 | 1,168,261,120 | 1,114.14 |
| 计入旧两批保守留存 877,772,800 bytes | 2,046,033,920 | 1,951.25 |

实际目标目录、可用空间、文件分配量和留存须在每次授权执行前重新核对。峰值预算还须计入额外工作区副本、文件系统开销、快照和同卷并发写入。制备和回查沿用 65 / 90 / 95 秒的工作截止、worker 硬截止和宿主等待。首案以 4 KiB 为步长，最多 16,384 步，最多覆盖 64 MiB。来宾工作进程协作期限 60 秒、写入角色 90 秒，写入宿主候选截止 100 / 125 / 130 秒，监督器外层 210 / 211 秒。系统调用阻塞及失联终止资格仍待实测。 [样盘与空间历史](2026-12-02-ax-b01-g0-storage-exhaustion-review.md#两层预算) · [工作进程](../../scripts/cvc5-build-support/block-storage/block_work_unix.go) · [宿主串行和截止](../../scripts/cvc5-build-support/block-storage/host/storage_run.h)

## 分段准入与留存

1. **本地签名已完成。** 签名文件及清单保留在 `.tmp/g0-block-01-prepare-signing/`，未签名原件保留在原目录。撤回时停用签名目录。
2. **受保护交付已完成。** 固定制备根内的五件制品及空运行目录已得到管理员核对，四件启动文件已独立读回。两批历史现场保留。 [本次回执](2026-12-03-ax-b01-g0-block-prepare-delivery.txt)
3. **单次制备已完成。** 入口 `/private/var/db/radishaxiom/ax-b01-g0/g0-block-01-prepare/entry/storage-once prepare` 调用一次并退出 0，已留存主动停止及串行 EOF、两份独立检查、`prepare.ok`、原件与满分配封盘副本。 [制备回执](2026-12-03-ax-b01-g0-block-01-prepare-receipt.json)
4. **真实输入绑定与副本发布已完成。** 已核对制备封盘的设备、inode、满分配、长度和整盘 SHA-256，并以该摘要重建写入启动包。块耗尽根已接收同卷不同 inode 的满分配副本 `staging/work.raw`（`root:_raxcg0 0440`）。首次复制的额外分配经同 inode 恢复后复核整盘摘要并发布，保留制备封盘。块耗尽根的 `sealed/` 与 `records/` 均为空。 [样盘复制与恢复](2026-12-03-ax-b01-g0-block-01-prepare.md#初始样盘复制与发布)
5. **首案执行。** 用实测写入包和最终签名 worker 重核块耗尽宿主制品与目标卷，分别取得该批受保护交付、一次写入和独立只读回查的授权。仅将成功退出的写入帧与封盘副本交给独立只读实例核对，再用 Python 入口逐字节复核回执。留存两批初始及最终磁盘与有界记录，清理另行确认。

当前已完成制备根的签名、交付和单次制备。实际样盘摘要已绑定到写入启动包，块耗尽根的六件制品已交付，满分配初始样盘已发布。写入与只读回查仍待各自授权。G0 维持 `evidence-insufficient-stop-before-wiring`，C3 继续受阻。 [初始样盘复制回执](2026-12-03-ax-b01-g0-block-01-initial-copy.json)

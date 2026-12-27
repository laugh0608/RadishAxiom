# AX-B01 G0 块耗尽启动包离线核对

2026-12-03，在 `dev` 的 `51185f9` 基线与本次工作区源码上，以合成输入摘要完成一次可重复构建复核。现有构建器同时接收 `--block-batch` 与 `--input-disk-sha256` 时，输出块耗尽写入和独立只读回查两个启动包，以及固定内核和构建清单。写入入口在编译时绑定批次、输入盘 SHA-256 和包内工作进程的实际 SHA-256。 [构建入口](../../scripts/cvc5-build-support/block-storage/build_inputs.py) · [来宾准入](2026-12-02-ax-b01-g0-storage-exhaustion-review.md#来宾启动与独立发布)

## 制品与来源

批次为 `g0-block-offline-20261203`，输入摘要由字面量 `RadishAxiom G0 offline build fixture 2026-12-03` 的 UTF-8 字节计算，结果为 `cd831900d2e5cdb839116386610d9fed983fafc17a0868ca49ef22815f868111`。该摘要只用于合成绑定。进入实测前，以全新格式化样盘的整盘摘要重建写入包。

使用本机 Go `1.26.7`、Python `3.14.5` 和留存的已验签 Alpine `3.24.4` AArch64 ISO，复用既有内核、模块摘要与来源。两次构建分别使用空缓存，其中一份留在仓库忽略目录 `.tmp/ax-b01-g0-block-offline-20261203/`。 [ISO 签名与来源](2026-11-22-ax-b01-g0-alpine-release-signatures.md) · [已有样盘启动输入](2026-11-29-ax-b01-g0-storage-inputs.md)

| 文件 | bytes | SHA-256 |
| --- | ---: | --- |
| `Image` | 36,306,944 | `a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17` |
| `block-write.cpio.gz` | 4,715,020 | `61e3972be99e2df326f9a226ccc8606b237894c08d57bf677a96820da6d605a7` |
| `block-read.cpio.gz` | 2,551,267 | `305d21e8be51f598a34000e2019192757edf7739f745a598ae9721bca1c637c7` |
| `build.json` | 7,542 | `4be8eea016c3e9e76c50afc0010887dda9e20be03caa387286f81d2c6d38c7c4` |

## 离线核对

- 两轮的四个文件逐字节相同。重读两份 `newc` 归档的各 13 个成员，实际模式、所有者、长度及 SHA-256 与清单、启动入口和设备节点合同一致。两个 `/init` 及写入包内的 `/block-worker` 均为静态 Linux arm64 ELF。只读包内有 `/inspect` 供只读挂载使用。
- 通过 ELF 符号与加载段读取写入二进制里的三个 Go 字符串，值与清单中的批次、合成输入摘要和工作进程摘要逐一一致。包内 `/block-worker` 的 SHA-256 为 `295dd5f17a2e02e2d7c9d7f2880ac6d18e589f65cb460c5adad64211fae974da`，与写入二进制里的绑定一致。
- 12 项 Python 测试通过，覆盖只给一个构建选项、非法绑定、角色与成员选择、回执归因及读回帧核对。 [构建测试](../../scripts/cvc5-build-support/block-storage/test_build_inputs.py) · [回执测试](../../scripts/cvc5-build-support/block-storage/test_block_exhaustion.py)

在同一源码和本机留存输入下，从仓库根目录复现。

```sh
python3 -B scripts/cvc5-build-support/block-storage/build_inputs.py .tmp/ax-b01-g0-block-offline-repeat \
  --block-batch g0-block-offline-20261203 \
  --input-disk-sha256 cd831900d2e5cdb839116386610d9fed983fafc17a0868ca49ef22815f868111
python3 -B -m unittest discover -s scripts/cvc5-build-support/block-storage -p 'test_*.py'
```

## macOS 宿主接入

以 `dev` 的 `d5ac408` 为宿主接入基线。新增两个固定角色 `block-write` 与 `block-read`。监督器绑定批次目录、输入盘 SHA-256、两个启动包与两个宿主 worker 的摘要，每个角色使用自己的独占 `.attempt`。两个串行接收与宿主标准输出捕获上限均为 16,384 bytes。原 `prepare`、`read` 与诊断标准错误仍限 8,192 bytes。写入角色的宿主候选上限为 100 秒内确认工作完成、125 秒 worker 最外层计时、130 秒子进程等待，供实测准入复核。其他角色沿用 65 / 90 / 95 秒。 [宿主一次性入口](../../scripts/cvc5-build-support/block-storage/host/entry/main_darwin.go) · [串行接收与退出](../../scripts/cvc5-build-support/block-storage/host/storage_run.h)

1. 写入前核对同卷空间与空封盘目录，核对预置 `staging/work.raw` 的属主、单链接、满分配与初始整盘 SHA-256。写入进程正常返回或报告错误后，监督器尝试将原件恢复为 `0440`。开始封盘须已有同一实例主动停止和串行 EOF 对应的成功进程退出，以及带批次、输入和写入 boot 绑定的发布回执。
2. 监督器在同一卷创建不同 inode 的满分配副本，把初始文件身份、写入退出与串行帧摘要、原件及副本身份写入 `block-write.ok`。来宾的退出前整盘摘要、宿主原件复制摘要和副本整盘摘要须一致；已写摘要须与初始摘要不同。
3. `block-read` 要求写入登记已解锁，且无失败或待发布失败记录。它核对写入退出和帧摘要，重新散列封盘副本，再由独立实例只读挂载。读回实例退出后重核封盘设备、inode、大小、分配量与整盘摘要。只读帧须报告不同 boot、相同整盘摘要、两个固定只读分区，以及逐字节相同的发布原文。匹配后输出 `block-expected.json`、`block-published.json` 和 `block-read.ok`。最后一份为独立 Python 核对入口的采集记录，配合原始 `block-read.out` 使用。 [块耗尽交接](../../scripts/cvc5-build-support/block-storage/host/entry/block_darwin.go) · [独立离线核对](../../scripts/cvc5-build-support/block-storage/check_block_exhaustion.py)

```sh
python3 -B scripts/cvc5-build-support/block-storage/check_block_exhaustion.py --readback-frame \
  block-expected.json block-read.ok block-published.json block-read.out
```

## 宿主离线验证

在 macOS `26A434`、Xcode `27B52` 与 Go `1.26.7` 上编译了两个 arm64 VM worker 和监督器。三份 Mach-O 均绑定合成批次目录，均无 `LC_CODE_SIGNATURE`。输入与输出摘要和编译源码清单留在忽略目录 `.tmp/ax-b01-g0-block-host-offline-20261203-final/build.json`。在仓库根目录用上述既存来宾构建目录和清单摘要复现。

```sh
python3 -B scripts/cvc5-build-support/block-storage/host/build_entry.py \
  .tmp/ax-b01-g0-block-offline-20261203 .tmp/ax-b01-g0-block-host-repeat \
  --block-inputs-sha256 4be8eea016c3e9e76c50afc0010887dda9e20be03caa387286f81d2c6d38c7c4
GO111MODULE=off go test -count=1 -tags=g0allocationreview \
  ./scripts/cvc5-build-support/block-storage ./scripts/cvc5-build-support/block-storage/host/entry
python3 -B -m unittest discover -s scripts/cvc5-build-support/block-storage -p 'test_*.py'
python3 -B -m unittest discover -s scripts/cvc5-build-support/block-storage/host -p 'test_*.py'
```

Go 的来宾共用包和宿主入口分别通过 15 和 14 项测试，`go vet` 通过。Python 通过 12 项启动包与回执测试。Objective-C 的四角色模拟各执行主动退出、错误实例通知、异常停止、取消、恰好满帧和多一字节六种情况。旧 worker 按原批次路径离线编译通过。Go 宿主还验证了并发登记、退出与封盘身份、串行截断、两份回执原字节比较和已有写句柄对独立副本的影响。用 8,192 bytes 合成回执串联 Go 采集记录和独立 Python 命令，得到回执 SHA-256 `4061cf99b1fed38a5f72361f3a64c0d84310a932a8a6bb1e6d4e4737344a5989`。独立回查改动一个字节后，Python 命令拒绝。仓库级 `./scripts/check-repo.sh` 通过。

本轮使用合成帧和普通临时文件核对宿主流程。实测前须以全新格式化样盘的整盘 SHA-256 重建写入启动包，并重新核定制品、目标卷占用、步数与时限、留存和清理范围。正式监督器的 worker 摘要须取自最终签名后的文件。实际签名、受保护登记与交付、启动 VM、实测样盘写入均待单独授权。真实耗尽、持久留证、冻结写别名拒绝与失联终止仍待验。G0 维持 `evidence-insufficient-stop-before-wiring`，C3 继续受阻。

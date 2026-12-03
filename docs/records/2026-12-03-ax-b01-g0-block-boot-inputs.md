# AX-B01 G0 块耗尽启动包离线核对

2026-12-03，在 `dev` 的 `51185f9` 基线与本次工作区源码上，以合成输入摘要完成一次可重复构建复核。现有构建器同时接收 `--block-batch` 与 `--input-disk-sha256` 时，输出块耗尽写入和独立只读回查两个启动包，以及固定内核和构建清单。写入入口在编译时绑定批次、输入盘 SHA-256 和包内工作进程的实际 SHA-256。 [构建入口](../../scripts/cvc5-build-support/g0-storage/build_inputs.py) · [来宾准入](2026-12-02-ax-b01-g0-storage-exhaustion-review.md#来宾启动与独立发布)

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
- 12 项 Python 测试通过，覆盖只给一个构建选项、非法绑定、角色与成员选择、回执归因及读回帧核对。 [构建测试](../../scripts/cvc5-build-support/g0-storage/test_build_inputs.py) · [回执测试](../../scripts/cvc5-build-support/g0-storage/test_block_exhaustion.py)

在同一源码和本机留存输入下，从仓库根目录复现。

```sh
python3 -B scripts/cvc5-build-support/g0-storage/build_inputs.py .tmp/ax-b01-g0-block-offline-repeat \
  --block-batch g0-block-offline-20261203 \
  --input-disk-sha256 cd831900d2e5cdb839116386610d9fed983fafc17a0868ca49ef22815f868111
python3 -B -m unittest discover -s scripts/cvc5-build-support/g0-storage -p 'test_*.py'
```

## 宿主接入边界

本轮构建和核对均未启动虚拟机、读取或写入验收样盘、签名或登记宿主制品。块耗尽角色的串行帧上限为 16,384 bytes。现有宿主只接受之前的角色登记，串行接收和捕获仍限于 8,192 bytes。宿主接入须同时更新新角色的一次性登记、串行接收和捕获，并绑定写入实例退出、全分配封盘身份与独立读回。实际新样盘、精确宿主制品、卷预算、时限和执行授权齐备后再开始实测。 [现有宿主执行](../../scripts/cvc5-build-support/g0-storage/host/storage_run.h) · [宿主一次性入口](../../scripts/cvc5-build-support/g0-storage/host/entry/main_darwin.go)

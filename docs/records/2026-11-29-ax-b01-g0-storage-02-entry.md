# G0 第二批样盘封盘入口

2026-11-29，以 `050b4c8` 为基线，完成 `storage-02` 的离线实现。macOS `26A434`、arm64 宿主上，两次独立构建得到相同的三个签名制品和构建清单。新入口仅在制备实例成功退出后接受分配量低于逻辑长度的原件。首次可写交接、封盘副本和读回仍要求满分配。七个文件已完成本机受保护交付，随后分别完成一次制备封盘和一次新实例只读挂载。 [构建清单](2026-11-29-ax-b01-g0-storage-02-entry.json) · [分配实验及计算依据](2026-11-29-ax-b01-g0-storage-allocation.md)

## 制备与读回

| 时点 | 新入口的判定 |
| --- | --- |
| 可写交接 | 独占创建、写零、同步并核对 256 MiB 原件满分配。调度进程保留只读句柄，关闭原写句柄后启动制备实例 |
| 实例退出 | 制备子进程须报告同一实例主动停止、串行 EOF 并退出成功。收回组写权限后，按 `root:_raxcg0 0440` 重新打开原件，核对 ACL、普通文件、单链接及初始设备和 inode。固定逻辑长度，允许实际分配在一个 512 字节计量单位至 256 MiB 之间 |
| 复制与发布 | 原件检查程序核对 GPT、两个 ext4 分区及来宾制备帧。调度进程从固定句柄复制完整逻辑内容，前后核对长度、分配量、身份和 ctime。同步并关闭待发布文件的写句柄，从只读句柄重读并核对满分配、同卷不同 inode 和相同 SHA-256。原件和副本还须分别与检查程序报告的设备、inode、长度、分配量和摘要一致，才独占发布并登记 `prepare.ok` |
| 读回 | 成功交接中的两份记录分别按本阶段的长度和分配条件验收。读回实例前后均重读封盘副本并核对身份、满分配和摘要，读回检查程序还须匹配两次来宾回执。缺少交接、制备仍持锁或有失败登记时继续拒绝读回 |

调度程序与两个 VM 程序编译时共用固定目录 `/private/var/db/radishaxiom/ax-b01-g0/storage-02/`。制备和读回各有独占登记。旧 `storage-01` 保留失败现场，原交付脚本可从提交 `bc60f0e` 读取。 [文件检查](../../scripts/cvc5-build-support/block-storage/host/entry/files_darwin.go) · [制备与读回顺序](../../scripts/cvc5-build-support/block-storage/host/entry/main_darwin.go) · [旧批次回执](2026-11-29-ax-b01-g0-storage-prepare-receipt.json)

## 制品和离线验证

| 新制品 | 逻辑长度（bytes） | SHA-256 |
| --- | ---: | --- |
| `entry/storage-once` | 2,393,504 | `a6995ce4c3a86876accf6eaa69be7b338b2723fa1f0f2d7b1132bb9740607ab4` |
| `boot/vm-prepare` | 78,800 | `8bb670eb6c6aaccbd50cb52129fe18c318ea9bd9e628e0aba690b41f87c13fd6` |
| `boot/vm-read` | 78,752 | `a4f9ac3f7a2aebcb2bff6d83132d96ab704fc496da20a18c0fe2f698ea7f013b` |

两次构建分别使用 `.tmp/g0-storage-02-entry-a/` 和 `.tmp/g0-storage-02-entry-b/`，均使用 Go 1.26.7 和 Xcode `27B52`。三个制品逐字节一致，并在错误参数下返回各自的预期拒绝。另四个启动输入沿用原摘要。七个文件的长度、摘要和预定权限已与交付脚本逐项比对。四个可执行文件通过严格签名检查，只有两个 VM 程序带虚拟化 entitlement。构建清单的 SHA-256 为 `6f0da1e78b1a258142300fe2311a2a2b5291bbf974c063eb258685b528bf549a`。 [构建入口](../../scripts/cvc5-build-support/block-storage/host/build_entry.py) · [交付脚本](../../scripts/cvc5-build-support/block-storage/host/deliver_storage.sh)

九项入口测试带竞态检查连续三轮通过，`go vet` 通过。256 KiB 合成原件释放全零区后只分配 192 KiB，实际封盘复制函数产生 256 KiB 满分配副本，重读摘要与预期相同。同内容的稀疏副本、复制期间被改写的原件、短写、模拟空间不足、交接字段及检查回执不符均按预期被拒绝。实例循环的五种模拟情形通过。真实制备和读回实例的结果见末节。块与 inode 写入硬限、耗尽后留证及失联时的独立终止仍待验收。 [分配对照](../../scripts/cvc5-build-support/block-storage/host/entry/allocation_review_darwin_test.go) · [入口负例](../../scripts/cvc5-build-support/block-storage/host/entry/files_darwin_test.go)

在仓库根目录，以已核对的本机构建工具运行以下命令。构建输出须为 `.tmp/` 下尚不存在的目录。

```sh
python3 -B scripts/cvc5-build-support/block-storage/host/build_entry.py \
  .tmp/g0-storage-inputs-20261129-f .tmp/g0-storage-02-rebuild
env TMPDIR="$PWD/.tmp" GO111MODULE=off GOENV=off GOWORK=off GOTOOLCHAIN=local GOPROXY=off CGO_ENABLED=1 \
  go test -tags g0allocationreview -race -count=3 ./scripts/cvc5-build-support/block-storage/host/entry
python3 -B -m unittest discover -s scripts/cvc5-build-support/block-storage/host -p test_storage_vm.py
```

## 新旧批次并存预算与交付范围

七个交付文件的逻辑长度合计 **48,313,582 bytes**，在工作区实测分配 **48,328,704 bytes**。按两份满分配 256 MiB 样盘、1 MiB 回执余量计算，新批预计 **586,248,192 bytes**。沿用旧批留存估算 291,524,608 bytes，两批文件合计 **877,772,800 bytes（837.11 MiB）**。旧私有入口按同摘要本地制品估算，新批目标卷的实测分配见下表。 [旧现场逐项核算](2026-11-29-ax-b01-g0-storage-allocation.md#保留失败现场时的峰值)

原建议的 576 MiB 新批额度在上述新批估算之外还余 **17,731,584 bytes**。旧批估算加这份完整新额度约为 **854.02 MiB**。逐文件分配量未计入快照与其他并发写入，也不包含工作区构建副本。启动前的同卷可用量检查只反映当时状态，遇空间不足仍须保留失败现场。实际执行预算随制备另行确认。

## 本机受保护交付结果

北京时间 2026-11-29 21:09:17 至 21:09:23，经一次系统认证，执行了提交 `b0700f2` 中 SHA-256 为 `2a9581fc50b384328c7b0e1a79457690f7bf669d69ac7bad64f85b123be8d850` 的交付脚本。脚本在固定宿主上独占创建 `storage-02/` 并交付七个文件。交付和随后的分配量读取退出 0，错误输出为空。 [宿主回执](2026-11-29-ax-b01-g0-storage-02-delivery.txt)

| 核对项 | 交付后的结果 |
| --- | --- |
| 制品 | 管理员逐件核对长度、SHA-256、单链接、`root:wheel`、权限及 ACL，四个可执行文件通过严格签名核验。调度入口为 `0500`，所在目录为 `0700`。普通账户再次读取六个 `boot/` 文件并复算摘要，复核三个可执行文件的签名和 entitlement，只有两个 VM 程序带虚拟化权限 |
| 空间 | 七件制品逻辑长度共 48,313,582 bytes。管理员在目标卷上逐件读取 `st_blocks`，共 94,392 个 512 字节单位，即 **48,328,704 bytes**，与工作区核算一致。837.11 MiB 为交付时的两批并存估算，其中包含旧批留存和当时尚待创建的新样盘 |
| 运行现场 | 管理员核对 `staging/`、`sealed/`、`records/` 均为空且为 `root:wheel 0711`。普通账户复核根目录与五个子目录的权限和 ACL，并确认两个角色均无登记、原件和封盘路径尚未创建。首批失败现场保留 |

原始系统输出位于 `.tmp/g0-storage-02-delivery-20261129/receipt.txt`，1,854 bytes，SHA-256 为 `1df600308b81ab054b38a36927ae5d2e45b36a97ef0979941aaa8933ed37b049`。仓内回执仅将传输行结束符统一为 LF，保留全部 21 行，包括七个文件的分配量。

交付后，本批已分别完成一次制备和一次读回，生成 `prepare.ok` 和 `read.ok`。 [单次制备与封盘回执](2026-11-29-ax-b01-g0-storage-02-prepare.md) · [读回结果](2026-11-29-ax-b01-g0-storage-02-read.md) · [当前顺位](../status/current.md#接下来的事项)

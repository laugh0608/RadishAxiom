# G0 第二批封盘样盘的单次只读启动

2026-11-29，北京时间 21:25:55 至 21:25:57，经本批单独确认，已交付的 `storage-02/entry/storage-once read` 调用一次并退出 0。新的来宾实例以只读方式挂载 `work` 和 `records`，主动关机，宿主复核封盘身份与整盘摘要后生成 `records/read.ok`。本批制备和读回的两个一次性登记均已使用。 [读回回执](2026-11-29-ax-b01-g0-storage-02-read-receipt.json) · [制备与封盘交接](2026-11-29-ax-b01-g0-storage-02-prepare.md)

## 来宾看到的空间

读回来宾报告 `read_only=true`，两份 ext4 挂载均报告 `mount_read_only=true`。分区 UUID、扇区边界、超级块计数与宿主检查程序及制备回执逐项一致，两个文件系统均为 clean。下表的可用块与空闲 inode 来自来宾挂载后的 `statfs`，每块 4,096 字节。 [来宾挂载与空间判据](../../scripts/cvc5-build-support/block-storage/read_linux.go) · [宿主回执核对](../../scripts/cvc5-build-support/block-storage/inspect_darwin.go)

| 分区 | 超级块空闲块 | 挂载后可用块 | 可用空间 | 空闲 inode / 总数 |
| --- | ---: | ---: | ---: | ---: |
| `work` | 15,055 | 14,728 | 57.53125 MiB | 4,084 / 4,096 |
| `records` | 43,692 | 42,720 | 166.875 MiB | 12,148 / 12,160 |

留证分区超过本项门槛 9,952 块，即 38.875 MiB。本次测得的是只读来宾当时的可用空间。工作负载触及块或 inode 硬限后，外围记录器能否使用独立预留保存完整记录，仍须通过写入实验验收。 [G0 资源与记录边界](../query/solver-local-cvc5-control-plane-plan.md#资源记录与终止)

## 实例退出与封盘身份

制备 boot ID 为 `7570e9b3-4d51-46e5-8924-de5731626116`，读回 boot ID 为 `f0b67600-ba39-4800-9f60-01b6a6494fe0`。宿主从读回实例取得 831 字节来宾回执，并记录同一实例主动停止、状态为已停止、串行 EOF、强停标记为 0。读回进程 PID 21387 和宿主检查进程 PID 21392 均退出 0。

调用前核对了已签名入口、制备回执、成功交接和封盘副本。调用前后独立采集的宿主设备号均为 16777231，inode 均为 77162366。封盘副本为单链接普通文件，权限 `root:_raxcg0 0440`，逻辑长度和实际分配均为 268,435,456 字节。两次独立计算的 SHA-256、来宾报告、宿主检查和 `read.ok` 均与制备交接中的 `f105ea27d151d73e2f06b49f4b7c22e19e68e12fd049eeebad2fcbaa76ae4e5f` 一致。 [第二批固定入口](2026-11-29-ax-b01-g0-storage-02-entry.md)

仓内回执保留全部 8 个读回记录的原文、长度和摘要，并绑定上批制备回执。原始采集位于 `.tmp/g0-storage-02-read-observed-20261129/transport.txt`，2,934 字节，SHA-256 为 `2cd83c12fc950c8164f0ba95a0ea30f81b58eb690451bcd531bd3982ce2feb75`。下一批按 G0 矩阵离线评审块、inode 耗尽及失败后留证的验收方案。当前封盘副本与两批现场均保留。 [当前顺位](../status/current.md#接下来的事项)

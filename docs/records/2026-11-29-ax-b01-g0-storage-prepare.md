# G0 样盘单次制备结果

2026-11-29，北京时间 20:40:44 至 20:40:53，已交付的 `storage-01/entry/storage-once prepare` 调用一次，退出码为 **1**。来宾完成分区和格式化，制备 VM 正常退出，宿主核对原件通过。封盘时原件的实际分配量低于逻辑长度，入口在复制前拒绝。**本批未发布只读副本，读回仍受阻。** [本次回执](2026-11-29-ax-b01-g0-storage-prepare-receipt.json) · [入口及交付依据](2026-11-29-ax-b01-g0-storage-entry.md#本机受保护交付结果)

## 来宾与宿主读到了什么

调用基线为 `bc60f0e`。本批经所有者单独授权。调用前重读了六个公开 boot 文件的长度与 SHA-256，并在管理员上下文中核对调度入口的固定摘要、严格签名、受保护路径及三个空的运行目录。制备 VM 程序通过固定身份与登记守卫后工作，来宾报告的 boot ID 为 `ab1edbd2-193d-43c8-acf8-d0daf4e5fbba`。宿主从该实例取得一帧 672 bytes 的制备回执，记录主动关机、同一实例的停止状态和串行 EOF，未请求强停。制备进程 PID 83717 退出 0，原件检查进程 PID 83753 退出 0。 [实例停止判定](../../scripts/cvc5-build-support/block-storage/host/storage_run.h) · [来宾帧与整盘检查](../../scripts/cvc5-build-support/block-storage/inspect_darwin.go)

| 分区 | 起始扇区 / 扇区数 | 4 KiB 块总数 / 空闲 | inode 总数 / 空闲 | ext4 状态 |
| --- | --- | --- | --- | --- |
| `work` | 2,048 / 131,072 | 16,384 / 15,055 | 4,096 / 4,084 | clean，保留块 0 |
| `records` | 133,120 / 389,120 | 48,640 / 43,692 | 12,160 / 12,148 | clean，保留块 0 |

来宾与宿主检查工具报告的两个分区 UUID、边界、块与 inode 读数逐项相同。来宾、宿主检查工具及入口退出后的宿主只读散列均得到整盘 SHA-256 `abe67d2079abdbabc58fa9e8b7328fda042ae46d247507798cdcbee6f32d15dc`。表中空闲块来自超级块。只读挂载后的可用块数、实际写入硬限及耗尽后的留证能力仍待验收。

## 封盘拒绝与现场

入口在启动前完整写零并通过满分配检查。来宾退出后，宿主检查工具读到原件逻辑长度 **268,435,456 bytes**，实际分配 **243,187,712 bytes**，相差 **25,247,744 bytes**。原件仍为单链接普通文件。封盘函数重新检查原件时要求 `st_blocks * 512 == st_size`，此处拒绝，尚未写入副本数据。现有回执能定位失败条件，不能判定是哪一层在运行期间释放了分配。 [原件与副本的长度及分配检查](../../scripts/cvc5-build-support/block-storage/host/entry/files_darwin.go) · [制备与发布顺序](../../scripts/cvc5-build-support/block-storage/host/entry/main_darwin.go)

| 受保护现场 | 调用结束后的状态 |
| --- | --- |
| `staging/work.raw` | 保留，inode 77013400，`root:_raxcg0 0440`，摘要与制备帧一致 |
| `sealed/work.pending` | 保留，inode 77013763，0 bytes，`root:_raxcg0 0440` |
| `records/` | 已有 `prepare.attempt`、制备帧、实例日志、原件检查结果、子进程退出码及 `prepare.failed`。未生成 `prepare.ok` 或 `sealed/work.raw`。本批没有重试，读回登记仍为空缺 |

仓内回执保留了八个受保护记录的原文字节（UTF-8 文本）、长度和 SHA-256，以及磁盘身份、权限、实际分配和退出信息。未提交磁盘镜像。外层采集保存在 `.tmp/g0-storage-prepare-observed-20261129/transport.txt`，2,844 bytes，SHA-256 为 `b2bf5a805f9a84919a841e7db229c5097f0f5cb2a702fbbf19268a689d88659b`。采集进程退出 0，错误输出为空。另用普通账户复核了文件元数据、交叉摘要、实际缺少的发布文件和读回登记。现有的分配量拒绝及失败制备阻断读回两项合成回归通过。

下一步在工作区用小型合成文件核对原件与副本各阶段的分配要求，明确哪一步需要完整的物理空间预留，以及如何保持固定逻辑容量、同内容新 inode、失败拒绝和峰值预算。修订或另批执行前，需计入本次保留现场的占用。真实读回须有成功封盘交接。本批保留失败状态。 [当前顺位](../status/current.md#接下来的事项)

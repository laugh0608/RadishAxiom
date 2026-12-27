# AX-B01 G0 块耗尽首案期限复核

2026-12-03，在 `dev` 的 `a9c30d7` 基线和首案失败记录上，复核原 64 MiB 工作区、60 秒期限、4 KiB 写入及每步同步与分配检查。首案写入登记已消耗，改写后的暂存盘和失败回执保留在原批次。复核使用已有记录和普通权限宿主临时文件。 [单次写入结果](2026-12-03-ax-b01-g0-block-01-write.md) · [写入回执](2026-12-03-ax-b01-g0-block-01-write-receipt.json)

## 首案期限与可观察范围

工作分区的净可用量在本轮 60 秒工作期限内从 14,728 块降至 7,345 块，按该期限计算为 123.05 块/秒。若从同一可用量起步并在同一窗口看到归零，净可用量平均每秒需减少 245.47 块，约为首案的 1.995 倍。这是分区计数的预算比较。来宾文件系统及日志的分配可能同时影响净变化，成功写入步数和每步平均耗时仍无记录。

记录器在启动子进程前建立 60 秒上下文，工作进程在身份及访问探测之后才建立自己的 60 秒上下文。首案记录器上下文先到期，工作进程被终止。现有工作进程把最终观察存在进程内，退出写入循环后再一次性发送。因而失败帧只有工作进程回收、时间错误及分区前后计数，未返回具体完成步数、首错操作或延迟分布。 [记录器计时与子进程捕获](../../scripts/cvc5-build-support/block-storage/write_block_linux.go) · [工作进程最终回执](../../scripts/cvc5-build-support/block-storage/block_worker_linux.go)

## 宿主分项计时

在 macOS `26A434`、arm64 和 Go `1.26.7` 下，用同一 `observeBlockWork` 循环处理六份独占临时文件。每份在 1,024 个成功分配步后取消上下文，执行了等量 `pwrite`、同步和 `fstat`，并独立读回完整的 4 MiB 写入模式。两组分别调用本机 `fsync` 和 `F_FULLFSYNC`，按交替顺序各执行三轮，总计写入 24 MiB 普通宿主临时文件。每个分项是该轮累计时间除以完成步数，下表取三轮中位数。

| 宿主同步调用 | 单轮总时间范围 | 每步总时间 | `pwrite` | 同步 | `fstat` |
| --- | ---: | ---: | ---: | ---: | ---: |
| `fsync` | 124.736–183.205 ms | 144.846 µs | 10.168 µs | 130.801 µs | 0.676 µs |
| `F_FULLFSYNC` | 4,084.854–4,112.744 ms | 3,998.968 µs | 58.774 µs | 3,931.263 µs | 6.086 µs |

三轮 `F_FULLFSYNC` 调用占所在轮总时间的 98.31%–98.64%。这给出优先测量来宾同步链路的依据。此处计时涵盖宿主临时文件操作，首案实际路径还包括 Linux ext4、virtio 和虚拟磁盘后备文件。Apple 将虚拟磁盘的 `full` 模式定义为把数据同步至持久介质。实际来宾一次 `fsync` 引发的宿主同步次数、各层延迟及整个路径的持久性仍需各自的证据。 [宿主磁盘配置](../../scripts/cvc5-build-support/block-storage/host/storage_config.m) · [Apple 虚拟磁盘同步模式](https://developer.apple.com/documentation/virtualization/vzdiskimagesynchronizationmode/full)

原始计时输出留在 `.tmp/g0-block-01-timing-review/run.txt`，SHA-256 为 `08a8ca4f9ffda8f2aac2062549299d0d0a09522f78f52fb0363fa4c0c5d19575`。测量入口仅在专用测试标签下启用。 [宿主计时代码](../../scripts/cvc5-build-support/block-storage/block_work_timing_darwin_test.go)

```sh
env TMPDIR="$PWD/.tmp" GO111MODULE=off GOTOOLCHAIN=local GOPROXY=off \
  go test -count=1 -v -timeout 45s -tags g0worktimingreview \
  -run '^TestBlockWorkTimingReview$' ./scripts/cvc5-build-support/block-storage
```

## 下一批只验证耗时归因

将下一批限定为一次分项计时诊断。继续使用固定 256 MiB 双分区几何、64 MiB 工作区、60 秒期限、独立 128 MiB 留证余量和原宿主 `Uncached / Full` 配置。诊断包复用现有三步写入循环及一次性登记。单独登记诊断制品和全新格式化样盘，先核定精确摘要、目标卷峰值和留存范围。

计时记录复用工作进程已有的 stderr 管道。在进入写循环时记录一次，此后每 1,024 个成功步记录一行，最多 17 行。每行以定宽十进制字段记录累计成功步数和四个微秒计数，分别为 `pwrite`、同步、分配检查和工作进程经过时间。每行 53 bytes，最大 901 bytes，可由现有 1,024 bytes 捕获保留。期限触发后读取最后一个完整检查点，记录可能缺失的尾段。该诊断制品的出口仅为耗时归因记录，现有验收回执继续要求工作进程 stderr 为空。制作后先在合成路径复核尺寸、制品身份、异常退出与截断拒绝。实际交付、样盘和诊断 VM 启动分别授权。 [stderr 捕获与期限](../../scripts/cvc5-build-support/block-storage/write_block_linux.go) · [验收回执门禁](../../scripts/cvc5-build-support/block-storage/block_write_evidence.go)

实际执行范围包括新样盘的一次制备、暂存副本交接和一次计时诊断 VM。卷预算按新制品、现有保留现场、目标卷可用量及额外文件系统开销刷新。 [首案制备预算](2026-12-03-ax-b01-g0-block-preparation-preflight.md#容量与时限) · [首案签后预算](2026-12-03-ax-b01-g0-block-01-prepare.md#实际批次本地签名)

这一批只有一个出口。记录足够的完整检查点后，依据来宾的三项实测耗时判断是否存在能在原期限内验证的候选改动。若同步耗时已经占据需要节省的窗口，或样本不足以归因，则按原停止线保留现场并暂停该路径。同步语义、每步检查、声明容量和期限的变化都须另行评审。G0 仍维持 `evidence-insufficient-stop-before-wiring`，C3 继续受阻。 [G0 投入与结束决定](../query/solver-local-cvc5-control-plane-plan.md#投入维护与本批结束决定)

## 隔离探针离线实现与验证

为 `g0-block-timing-01` 实现单独的计时构建。工作进程在身份及访问探测后、写入循环前提交第 0 行，此后只在本步写入、同步、分配量检查均成功时累计检查点。首次检查点写入失败则在进入写入循环前停止。计时程序沿用工作描述符和 stderr，无新增文件句柄或写权限。父进程沿用 60 秒期限和 1,024 bytes stderr 捕获限制。普通 Linux arm64 worker 已经交叉编译核对，沿用原工作路径。 [来宾计时插桩](../../scripts/cvc5-build-support/block-storage/block_work_timing.go) · [现有工作进程入口](../../scripts/cvc5-build-support/block-storage/block_worker_linux.go)

Mac 监督器仅接受该批次的写入角色。它确认写入 VM worker 退出后，以诊断终态保留原始帧，跳过封盘复制和成功交接。普通验收构建仍从原来的首错、回执发布与封盘门禁推进。离线读取器要求诊断帧属于写入角色并携带失败结果，只输出完整、顺序正确、计时单调且与总经过时间相容的检查点。 [宿主门禁](../../scripts/cvc5-build-support/block-storage/host/entry/block_darwin.go) · [计时帧读取器](../../scripts/cvc5-build-support/block-storage/check_block_timing.py)

Go 合成测试确认满步数输出 17 行、共 901 bytes。发生 `ENOSPC` 的本步不增加成功计数，首行短写在实际工作前停止。以 `exec.CommandContext` 终止合成子进程后，管道仍保留已写出的两行。Python 的 16 项测试包含异常退出后读回检查点、截断和非诊断结果拒绝。四角色宿主循环模拟通过，普通范围和计时标签下的 Go 测试及 `go vet` 均通过。

使用合成摘要 `36e4bdd8e2777c1a4a07ee15865f62a67752769a9752591ebe543b2065a48b06` 完成两次相同的诊断来宾构建。该摘要为字面量 `RadishAxiom G0 block timing offline diagnostic fixture 2026-12-03` 的 UTF-8 SHA-256。两轮输出的内核、诊断写入包和清单逐字节一致。对 CPIO 中 13 个成员及写入 ELF 的实际批次、合成输入摘要和计时 worker 摘要完成独立读回。诊断包仅含写入角色。

| 制品或清单 | bytes | SHA-256 |
| --- | ---: | --- |
| `block-write.cpio.gz`（合成输入） | 4,721,121 | `26778caa599276a536c53370b1064c7fd9472eda1495918a0daa82088607a7f8` |
| 来宾 `build.json` | 5,463 | `db77cacdb89c91f325b69cabf42aa9543eb86dfc7e88063333e731257f6432a5` |
| 未签名诊断宿主 `build.json`（合成输入） | 3,436 | `fb646848eb061830debb68b1a03a1d272229ff37c6fa82e3c0bd4ce2b9f1099b` |
| 未签名样盘制备宿主 `build.json` | 3,202 | `b41181a284b0f118215d2e745a26827f73325f40ce2584485995dae07a5013f6` |

在 `.tmp/g0-block-timing-01-host-synthetic/` 验证两个未签名 arm64 制品绑定独立写入根、精确启动包和固定 `block-write` 登记。普通清单的作用域不能用于预留诊断批次。在 `.tmp/g0-block-timing-01-prepare-unsigned/` 验证两个未签名 arm64 制备制品绑定独立的 `g0-block-timing-01-prepare` 根，复用后备文件制备包和宿主检查器。两套本地制品按文件实际分配共 89,788,416 bytes。计入制备根两份满分配样盘、诊断根一份满分配样盘及两份 1 MiB 回执预算，新批次当前工作估算为 897,191,936 bytes，签后以精确制品与目标卷重新核定。

```sh
python3 -B scripts/cvc5-build-support/block-storage/build_inputs.py .tmp/g0-block-timing-01-guest-rebuild \
  --block-batch g0-block-timing-01 --block-timing-review \
  --input-disk-sha256 36e4bdd8e2777c1a4a07ee15865f62a67752769a9752591ebe543b2065a48b06
python3 -B scripts/cvc5-build-support/block-storage/host/build_entry.py \
  .tmp/g0-block-timing-01-guest-synthetic .tmp/g0-block-timing-01-host-rebuild \
  --block-inputs-sha256 db77cacdb89c91f325b69cabf42aa9543eb86dfc7e88063333e731257f6432a5
python3 -B scripts/cvc5-build-support/block-storage/host/build_entry.py \
  .tmp/g0-storage-inputs-20261129-f .tmp/g0-block-timing-01-prepare-rebuild --prepare-block-timing
```

## 诊断制备入口本地签名

经单独授权，在 `.tmp/g0-block-timing-01-prepare-signing/` 对精确 `vm-prepare` 副本完成本地 ad hoc 签名，以签后整文件 SHA-256 重编并签名同一诊断制备根的 `storage-once`。两个 arm64 Mach-O 均启用 hardened runtime 并通过严格签名核验。只有 `vm-prepare` 持有虚拟化 entitlement。静态读回确认监督器绑定 `g0-block-timing-01`、独立制备根和签后的 worker 摘要。两份未签名原件及原清单的摘要重核一致。

| 交付文件 | bytes | SHA-256 |
| --- | ---: | --- |
| `boot/vm-prepare` | 78,800 | `0de84fc41fe308b52e225875174c269d9554d3e8fe7f07eeb4db8c567f414e98` |
| `entry/storage-once` | 2,689,376 | `d3695274dc944f2d0fc9029adab33ed6d0af8b026e3a1b9e607e46de6e3fbce7` |

另三件输入取自已核对的 `Image`、`prepare.cpio.gz` 和 `storage-inspect`，检查器的既有签名已严格复核。五件制品的逻辑大小共 45,986,698 bytes，工作区实测分配 45,993,984 bytes。签后清单 SHA-256 为 `5cecf22d6b8a4b16c2bb28b94cb6edba0f2b843b6d09ca04c53abe92726821d5`，含五件来源路径、摘要、目标权限和签名结果。制备根按签后五件制品、两份满分配样盘及 1 MiB 回执预算估算为 583,913,472 bytes，实测卷占用在交付时核对。

## 诊断制备入口受保护交付

北京时间 2026-12-03 21:25:10 至 21:27:56，经单独授权和一次 macOS 管理员认证，独占创建 `/private/var/db/radishaxiom/ax-b01-g0/g0-block-timing-01-prepare`，交付签后清单中的五件制品。管理员逐件复核长度、SHA-256、属主、权限、ACL、单链接和分配量，三个可执行文件均通过严格签名核验。交付退出 0，错误输出为空，目标卷实测分配 45,993,984 bytes。

管理员在逐件核验完成后发布制备根，三处运行目录均为空。普通权限独立读回四件 `boot/` 文件的原字节与分配量，并复核其中两件可执行文件的签名与 entitlement。`entry/storage-once` 的摘要及核验结果来自管理员回执，目录保持 `0700`。`prepare.attempt`、暂存盘和封盘副本均为空缺，诊断写入根尚未创建。

交付脚本 SHA-256 为 `c9343a0f7a7fa96d942fcdfb2e1246c0ca152432d79b4aa44f11b1366ff96012`。原始回执留在 `.tmp/g0-block-timing-01-prepare-delivery/receipt.txt`，1,011 bytes，SHA-256 为 `f950946ff665ea627e07a799c8fd52b450e8ccd76cbde73d1625deabeeb98e30`。仓内副本仅去掉输运末尾增加的 LF，1,010 bytes，SHA-256 为 `5c6171c16e82bb30914e6d0d49551bbc06c2d8cebdf8bdc69fec81377b04b946`。 [五件交付回执](2026-12-03-ax-b01-g0-block-timing-01-prepare-delivery.txt)

## 新样盘单次制备

北京时间 2026-12-03 21:33:28 至 21:33:39，经单独授权及一次管理员认证，在独立制备根运行一次 `storage-once prepare`。入口退出 0，制备登记已消耗。boot ID 为 `f674ff14-f663-4139-a355-ef42cef7fd54` 的来宾主动关机，同一实例停止且串行 EOF，宿主强停标记为 0。制备原件与封盘副本的两个宿主检查进程均退出 0，来宾帧与两份宿主检查的 GPT 及 clean ext4 分区观察一致。 [单次制备回执](2026-12-03-ax-b01-g0-block-timing-01-prepare-receipt.json)

| 制备根内路径 | 设备 | inode | 逻辑大小（bytes） | 实际分配（bytes） |
| --- | ---: | ---: | ---: | ---: |
| `staging/work.raw` | 16777231 | 80783529 | 268,435,456 | 243,187,712 |
| `sealed/work.raw` | 16777231 | 80783961 | 268,435,456 | 268,435,456 |

两份文件均为 `root:_raxcg0 0440` 的单链接普通文件。制备来宾、宿主检查、`prepare.ok` 与退出后的整盘重读均绑定 SHA-256 `3fa2dec5384aa8601e53eb6fda91b26d2c36e41293a486138b5ed70ef3d8960b`。普通权限回查两个文件的身份、分配量及权限。制备根中五件制品、两份盘文件和 11 项记录的逐文件分配合计为 557,649,920 bytes。

原始调用脚本及传输在 `.tmp/g0-block-timing-01-prepare-observed/`，调用脚本 SHA-256 为 `9af2005c3e24d674e5ec37629aa9474c0ff16a5d7d83f59a825f901aa7152802`。传输 4,028 bytes，SHA-256 为 `507a4dd890fff5c724793f46ed0621069a7131dc320417cb2c08caf02ace2eb2`，错误输出为空。仓内制备回执保留 11 项原始记录及摘要，文件 SHA-256 为 `f7af7f14f7712f8c55febb55d4af92a13841744c08d0181613db6ba1a6564f7b`。

## 实测摘要的诊断制品

使用新制备封盘的整盘 SHA-256 重建 `g0-block-timing-01` 的计时诊断包。两次独立构建的内核、写入包与清单逐字节一致。再次核对 CPIO 的 13 个成员及静态 Linux arm64 ELF，写入 `/init` 内的批次、实测摘要和计时 worker 摘要均与清单一致。计时 worker 字节与此前合成批次一致。合成摘要制品保留供对照。

| 实际批次文件 | bytes | SHA-256 |
| --- | ---: | --- |
| `Image` | 36,306,944 | `a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17` |
| `block-write.cpio.gz` | 4,721,116 | `3c77f908282d2b8b67782c67fbb17de63e49a5af870413dbb888777ef9e9576a` |
| 来宾 `build.json` | 5,463 | `804f34930fc144dae882fc24ad5be0979ec2a18f5ab53ac9fe6332f2130ab978` |
| `vm-block-write`（未签名） | 77,880 | `8b117aad34931c49c82968369a6d3f1bb5bbededb06725d02cb32dfcd0b6a289` |
| `storage-once`（未签名） | 2,683,872 | `e5ff76f78e68154f6c0315e99a4e616dfb9d5424f14ac1dd3288ad87d536bbb9` |
| 宿主 `build.json` | 3,436 | `b4905df13156a124fc1cb7c08efcf798ee4bbbe8bf45cfc18096f3fd8b936e5f` |

来宾包留在 `.tmp/g0-block-timing-01-guest/`，两个未签名 arm64 宿主制品留在 `.tmp/g0-block-timing-01-host-unsigned/`。静态读回确认两者绑定独立诊断根，监督器含实测磁盘、写入包及写入 worker 摘要，VM worker 仅绑定写入登记与暂存后备文件。四件拟交付文件在工作区实测分配 43,798,528 bytes，随后按签后制品及目标卷实测刷新。诊断宿主当前沿用写入入口原有卷空间检查。Python 16 项构建与回执测试通过。

## 诊断写入入口本地签名

北京时间 2026-12-03 21:49，经单独授权，在 `.tmp/g0-block-timing-01-host-signing/` 对精确 `vm-block-write` 副本完成 ad hoc 签名，再用签后整文件 SHA-256 重编并签署 `storage-once`。两个 arm64 Mach-O 均启用 hardened runtime，并通过严格验签。只有 `vm-block-write` 持有 `com.apple.security.virtualization`。静态读回确认 worker 绑定独立诊断根与写入登记，监督器同时绑定该根、批次、实测整盘摘要、写入启动包摘要与签后 worker 摘要。来宾输入和两份未签名宿主原件摘要重核一致。

| 拟交付的签名文件 | bytes | SHA-256 | CDHash |
| --- | ---: | --- | --- |
| `boot/vm-block-write` | 78,816 | `14a20161214a41cab0d39dbd383b9da0193ddef0eff47ee4acd0727f4d2371ee` | `0b19685bf15e8f0c065c0bfc5096da7c07cf9e9f` |
| `entry/storage-once` | 2,689,376 | `bbf6475a31e11b0231bffe46db78c3dbb11f83ddecacf54b57d74fb6a100fc2e` | `48dea22774c2d9cdfaa77ce28d8a418de23e4a11` |

签后清单 `.tmp/g0-block-timing-01-host-signing/build.json` 为 6,119 bytes，SHA-256 为 `96db89aa3be83bf4095940ec40e72d74a1cb36b2ef1e7b3fdd25f634b0ee9bc4`。清单逐件列出两件签名宿主制品和既有的 `boot/Image`、`boot/block-write.cpio.gz` 的来源、摘要、权限及适用签名结果。签名调用留在 `.tmp/g0-block-timing-01-sign-host.py`，其摘要由清单绑定。

四件文件共 43,796,252 逻辑 bytes，工作区实测分配 43,802,624 bytes。加一份满分配暂存样盘和 1 MiB 回执预算，诊断根的文件占用估算为 313,286,656 bytes。现有写入入口在运行前要求 269,484,032 bytes 可用。按签后制品、暂存盘和此门禁估算，交付前可用空间基线为 581,722,112 bytes，另留文件系统开销。签名时目标卷可用 115,097,600,000 bytes，交付时按目标卷重新核对。

## 诊断写入入口受保护交付

经单独授权，首次管理员认证等待 240 秒超时，未创建诊断根，未收到交付输出。失败传输保留在 `.tmp/g0-block-timing-01-delivery/attempt-01-timeout/`。重新核实目标为空后，第二次调用在北京时间 2026-12-03 22:01:20 至 22:01:26 完成，含认证耗时 5.23 秒，退出 0，错误输出为空。

管理员独占创建 `/private/var/db/radishaxiom/ax-b01-g0/g0-block-timing-01`，按签后清单逐件复核长度、SHA-256、属主、权限、ACL、链接数及实际分配量。两件宿主制品通过严格验签，签名标识、CDHash、hardened runtime 和 entitlement 与清单一致。管理员确认 `staging/`、`sealed/` 和 `records/` 为空后发布诊断根。四件制品实际分配 43,802,624 bytes，目标卷可用量由 112,165,004 KiB 变为 112,122,212 KiB。

普通权限从目标卷逐字节回读三件 `boot/` 制品并复核 `vm-block-write` 的签名和 entitlement。`entry/` 保持 `0700`，`storage-once` 的核验来自管理员回执。暂存目录设备 16777231、inode 81074114。原制备封盘仍为同设备的 inode 80783961，满分配 268,435,456 bytes、单链接、`root:_raxcg0 0440`。样盘路径和写入、读取登记均为空缺。

交付脚本 SHA-256 为 `ef7db68b264bcc59925cd7fead20fb1d8ded3555f27d6c86c8160d41f9c47e8b`。原始回执在 `.tmp/g0-block-timing-01-delivery/receipt.txt`，1,215 bytes，SHA-256 为 `bf414eb2f31a3244d067efae2a70b22d8d7d7391c72fba9bf749e15c51dc5a5a`。仓内回执仅去除传输末尾多出的一行，1,214 bytes，SHA-256 为 `838b33f5fb0fc11f66843f0bb7539a0bbf47e0b3fb39d5606c5edef2ab7c2b75`。 [四件制品交付回执](2026-12-03-ax-b01-g0-block-timing-01-delivery.txt)

## 计时诊断初始样盘复制（2026-12-05）

经本次单独授权，北京时间 14:58:53 至 14:58:56 从制备根的只读封盘复制 256 MiB 到诊断根。复制程序独占新建 `staging/work.pending`，先设定最终长度，再逐字节写入。它在复制时计算源盘摘要，关闭写描述符后重新打开并重读整个副本。两次 SHA-256 均为 `3fa2dec5384aa8601e53eb6fda91b26d2c36e41293a486138b5ed70ef3d8960b`，与制备回执、计时启动包及签后监督器绑定的摘要一致。副本通过精确分配检查后，以 `renameatx_np(RENAME_EXCL)` 独占发布为 `staging/work.raw` 并同步目录。管理员调用退出 0，错误输出为空。

| 文件 | 设备 | inode | 逻辑大小（bytes） | 实际分配（bytes） |
| --- | ---: | ---: | ---: | ---: |
| 制备根 `sealed/work.raw` | 16777231 | 80783961 | 268,435,456 | 268,435,456 |
| 诊断根 `staging/work.raw` | 16777231 | 81216053 | 268,435,456 | 268,435,456 |

普通权限独立核对两份文件的身份、长度、分配量、单链接、`root:_raxcg0 0440` 和 ACL，并确认待发布路径及两项角色登记均为空缺。管理员回执确认诊断根 `sealed/` 和 `records/` 为空。复制脚本和原始输出来自本机 `.tmp/g0-block-timing-01-initial-copy/`，仓内回执绑定脚本、原始输出、制备回执、签后清单和交付回执的摘要。 [初始样盘复制回执](2026-12-05-ax-b01-g0-block-timing-01-initial-copy.json)

## 单次计时 VM 结果（2026-12-05）

北京时间 15:07:02 至 15:08:04，受保护入口核对四件制品和初始样盘后，执行一次 `storage-once block-write` 并消耗登记。来宾 boot ID 为 `7fd24026-765c-4958-91cd-486bf3f7efa9`。记录器的 60 秒期限触发，来宾工作进程收到终止信号并被回收。随后来宾主动关机，宿主 VM worker 退出 0，同一实例已停止，串行通道读到 EOF，宿主强停标记为 0。诊断监督器按设计退出 1，保留 `block-write.failed` 与 1,460 bytes 原始串行帧。 [单次执行与原始帧回执](2026-12-05-ax-b01-g0-block-timing-01-write-receipt.json)

### 来宾分项耗时

计时读取器从工作进程的 424 bytes 原始 stderr 解出 8 个完整检查点，步数从 0 到 7,168，每 1,024 个成功步一条。最后一条覆盖 28 MiB 的逐步写入、同步与分配检查。下表以工作进程启动至该检查点的 59.247709 秒为分母。期限终止前的尾段没有下一个完整检查点，其步数和分项时间未知。

| 分项 | 累计时间（秒） | 占检查点经过时间 | 每个成功步均值（µs） |
| --- | ---: | ---: | ---: |
| 4 KiB 定位写入 `pwrite` | 0.166335 | 0.28% | 23.21 |
| 逐步同步 `fsync` | 59.045510 | 99.66% | 8,237.38 |
| 分配量查询 `fstat` | 0.024514 | 0.04% | 3.42 |
| 三项调用之外的经过时间 | 0.011350 | 0.02% | 1.58 |
| 合计 | 59.247709 | 100% | 8,265.58 |

工作分区可用的 4 KiB 块由 14,728 降至 7,473，空闲 inode 保持 4,083。留证分区前后均有 42,719 个可用块和 12,146 个空闲 inode。工作分区净减少的 7,255 块是文件系统计数，7,168 步是工作进程已完成并报告的下界。本次未取得首个 `ENOSPC` 或独立留证文件。

### 停止决定与留存

按本批开始前约定的出口，暂停当前宿主配置下的逐块耗尽验收路径。七个 1,024 步区间均由同步主导。在最后一个完整检查点，全部非同步时间合计仅 0.202199 秒。按 60 秒窗口作预算比较，本次每秒净减少 120.92 块，而从同一起点到零需要每秒净减少 245.47 块。测量定位到来宾 `fsync` 调用，未分解 ext4、virtio 和宿主后备存储各层耗时。恢复条件是审阅一个能在原容量、逐步同步和分配检查、原期限下验证的具体候选，或由所有者单独评审边界变更。G0 维持 `evidence-insufficient-stop-before-wiring`，C3 继续受阻。

诊断根保留五份 `records/block-write.*` 原始记录和写后的暂存盘。该盘仍为设备 16777231、inode 81216053、单链接、满分配 256 MiB、`root:_raxcg0 0440`，退出后整盘 SHA-256 为 `5c1197fc321a2f49a8f35089fac9ccd80d7306ccc1bbe8fb7059d57ebe7c052d`。本批没有生成封盘或 `block-write.ok`，只读登记为空缺。原制备封盘和首案现场分别保留。

原始调用、传输和抽出的原始帧保留在本机 `.tmp/g0-block-timing-01-write-observed/`。仓内回执逐字保存五份记录，绑定调用脚本、签后清单、初始样盘回执与传输摘要。普通权限独立核对文件身份、模式、分配量、缺席路径及回执字节摘要。使用项目已登记的 Python 3.14.5 运行下列读取器，另从原始检查点逐行复算累计值和占比。该版本通过读取器的三项测试。本机 Xcode Python 3.9.6 缺少 `zip(strict=True)`。

```sh
/Users/luobo/.local/share/mise/installs/python/3.14.5/bin/python3.14 -B \
  scripts/cvc5-build-support/block-storage/check_block_timing.py \
  .tmp/g0-block-timing-01-write-observed/block-write.out
```

## 分段步长离线评审

2026-12-13，项目所有者仅同意离线设计和合成验证一个候选。**保留候选，实际验收继续暂停。** 本轮只在内存中模拟写入，未启动 VM、接触样盘或改变工作进程、挂载参数和回执格式。原两批登记均已消耗。

### 原步长的时间缺口

重新核对[计时回执](2026-12-05-ax-b01-g0-block-timing-01-write-receipt.json)中 `block-write.out` 的长度和 SHA-256，从 8 个检查点复算。最后一个检查点的每步均耗为 `59.247709 s / 7,168 ≈ 8.266 ms`。假设每写 4 KiB 净消耗一块，初始 14,728 块需要约 121.736 秒。即使把 60 秒全给成功步，每步仍需节省约 4.192 ms。

现有[挂载调用](../../scripts/cvc5-build-support/block-storage/write_block_linux.go)沿用 ext4 默认批处理设置。上游 Linux 6.18 的 [ext4 选项](https://docs.kernel.org/6.18/admin-guide/ext4.html#options)给出的 15 ms 是批处理等待上限。[JBD2](https://github.com/torvalds/linux/blob/v6.18/fs/jbd2/transaction.c#L1766-L1796) 按同步写入任务等条件决定是否等待，[ext4 同步路径](https://github.com/torvalds/linux/blob/v6.18/fs/ext4/fsync.c#L120-L166)还包含数据写回和日志提交。没有该来宾逐次等待的观测，无法据此给 `max_batch_time=0` 计入所需的节省量。

### 唯一候选与停止条件

- 以原工作分区的 64 MiB 为上界，从文件偏移 0 开始连续写入。前 48 MiB 固定每步 16 KiB，共 3,072 步。到达偏移 50,331,648 后每步固定 4 KiB，最多再写 4,096 步。到达容量上界仍无目标首错即停止。工作期限仍为 60 秒。
- 每步仅发起一次定位写入。写足后同步，同步成功后检查长度恰至本步末尾、分配扇区覆盖文件且未减少。三项均通过才登记成功。前段每四块有一次同步和分配观察，失去其中三个中间观察点。分别累计成功步数与完成的 4 KiB 块数，偏移按后者换算。
- 第一处短写、错误、分配异常或到期即停止，不重试。前段的 `ENOSPC` 也不得改用小步重试。只有尾段原始 `write` 返回 `-1 / ENOSPC` 且写入 0 字节，或写足 4 KiB 后该步 `fsync` 返回 `-1 / ENOSPC`，才继续核对原判据。工作区可用块须归零、空闲 inode 正数且不变，留证区计数须不变且保留至少 128 MiB。身份与写别名、[退出码](2026-12-02-ax-b01-g0-storage-exhaustion-review.md#工作进程退出码复核)、独立发布及只读回查仍须逐项核对。

### 合成预算与反例

沿用每 4 KiB 净消耗一块的假设，前段覆盖 12,288 块，尾段还需 2,440 个成功步。共 5,512 个成功步，下一次在偏移 60,325,888 注入写入失败。尾段含失败尝试共按 2,441 次原均耗计，前段单步预算须低于约 12.963 ms，且还需为启动、访问探测和退出报告留时。

| 假设每个 16 KiB 步耗时 | 到注入首错所需时间（含末次尝试） | 合成时钟结果 |
| --- | ---: | --- |
| 12 ms | 57.040 s | 期限内可观察到尾段首错 |
| 13 ms | 60.112 s | 仅取得前 5,499 步结果，期限先到 |

模型只使用严格早于截止的结果，恰好 60 秒也停止。16 KiB 步耗时、接近耗尽时的延迟、元数据占用和额外开销均未实测。表中数字只用于比较假设，不能给出真实耗尽位置或期限保证。

合成反例在相同偏移注入同一首错。原 4 KiB 循环完成 14,728 次同步，分段模型完成 5,512 次，两者的 v1 工作观察逐字段相同。现有记录器可核对末次失败，无法从该观察复原步长。若继续，须由所有者另行评审前段观察粒度和版本化绑定方案，将分段规则、制品、批次及分段成功步数关联核对，避免把候选当成原方案验收。实际执行另需完成宿主准入并取得单次授权。G0 仍为 `evidence-insufficient-stop-before-wiring`，C3 继续受阻。

### 离线复核入口

macOS arm64，Go 1.26.7、Python 3.14.5。[分段模型](../../scripts/cvc5-build-support/block-storage/block_work_segmented_test.go)只接受内存夹具，未加入来宾构建。四项测试覆盖切换前后首错、短写与中断、分配缺失、全部偏移与容量上界、v1 反例和期限。两个包的常规测试分别通过 19 项和 15 项，计时回归通过 4 项，`go vet` 通过，Python 测试通过 17 项。

```sh
(
  set -e
  export GO111MODULE=off GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off
  cd scripts/cvc5-build-support/block-storage
  go test -count=1 -timeout=60s . ./host/entry
  go test -count=1 -timeout=60s -tags g0blocktiming -run '^TestBlockTiming' .
  go vet . ./host/entry
  python3 -I -B -m unittest discover -s . -p 'test_*.py'
)
```

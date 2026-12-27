# G0 样盘一次性宿主入口

2026-11-29，基线 `508b19b`。已构建并离线核对三个 Darwin arm64 制品。在模拟实例中，宿主能区分主动关机、其他实例的回调、框架错误和强停。在宿主临时文件中，封盘后经旧写句柄修改原件，独立 inode 上的副本保持原字节。随后七个文件已完成本机受保护交付。本记录按首批交付时点列出实现与检查，后续制备结果见末节。 [启动输入](2026-11-29-ax-b01-g0-storage-inputs.md) · [源文件与制品摘要](2026-11-29-ax-b01-g0-storage-entry.json)

## 制品与保护路径

交付目标为本机 macOS `26A434` 的新目录 `/private/var/db/radishaxiom/ax-b01-g0/storage-01/`。入口只接受一个角色参数。每个角色有独立、持久的一次性登记，制备成功后仍需另行调用读回。原无盘首启的入口、登记和回执属于另一批次。

| 目标 | 角色 | 字节数 | SHA-256 |
| --- | --- | ---: | --- |
| `entry/storage-once` | root 调度、留证及封盘，签名无虚拟化 entitlement | 2,377,072 | `f50684413dde8f914e96e1c8ee41d1aa777b0c8c80b36a1e2937511d9db244d9` |
| `boot/vm-prepare` | 单盘可写、固定制备启动包 | 78,800 | `acb0d5eb0389e570ef088ef6eff8b66a13f98c476963790590ec6e244e8461c2` |
| `boot/vm-read` | 单盘只读、固定读回启动包 | 78,752 | `7731728f1e7676bdceae8d180406889ba2ec77667bca94d405d78e8935c42fa3` |

清单中的另外四个文件为 `boot/Image`、`boot/prepare.cpio.gz`、`boot/read.cpio.gz` 和 `boot/storage-inspect`，摘要沿用上一批。七个文件的逻辑长度合计 **48,297,150 bytes**。若获准制备，两份 256 MiB 镜像并存时合计 **585,168,062 bytes**。与原建议的 576 MiB 相差 18,811,714 bytes，供回执、目录和分配开销使用。制备前检查同一卷有两份镜像及 1 MiB 回执余量，每次登记镜像时要求实际分配等于固定长度。这项核算只覆盖本样盘批次，生产存储硬限仍需实测。

| 路径 | 交付及运行判据 |
| --- | --- |
| 批次根、`boot/`、`entry/` | 前两者为 `root:wheel 0755`，`entry/` 为 `0700`。调度入口为 `0500`，三个子程序为 `0555`，内核和启动包为 `0444`。逐级核对父目录、所有者、模式和 ACL，要求普通文件为单链接。交付时须从外部核对调度入口摘要，入口内固定两个已签名 VM 程序、检查工具及启动输入的摘要。 |
| `staging/`、`sealed/`、`records/` | 均为 `root:wheel 0711`。专用身份能穿越目录，只有 root 能新增或替换目录项。子进程的真实和有效 UID/GID 为 850，显式设置附加组。调度入口核验账户、主组、非交互 shell 和非管理员身份。VM 程序还核对进程组、安装位置及从 stdin 继承的本角色登记文件身份。 |
| `staging/work.raw` → `sealed/work.pending` → `sealed/work.raw` | 独占新建原件，整盘写零后授予专用组写权。制备子进程退出后收为 `root:_raxcg0 0440`。先以固定检查工具验证原件与制备帧，再独占创建单独 inode，复制、同步并重读整盘摘要。关闭副本的写句柄并核对权限，检查工具再次匹配制备帧后，同目录独占发布。 |
| `records/` | 每个角色的 `.attempt` 独占创建并同步。子进程的 `.out` 保存原始输出，`.log` 保存诊断和实例终态，两者各限 8 KiB。`.exit` 记录实际等待的 PID、退出码和错误。成功才发布 `prepare.ok` 或 `read.ok`。失败保留登记、已有输出及部分文件。读回拒绝仍持锁、缺少成功交接或已登记失败的制备批次。 |

两份 VM 程序与原配置核对程序共用设备构造与校验。成功需启动回调通过、该 VM 对象收到主动停止回调、读到该对象的 `Stopped` 与串行 EOF，且未超时或请求强停。宿主进程退出 0 后，专用身份的检查工具再逐字节匹配来宾帧、整盘摘要与布局。读回前后均重读已封盘的设备号、inode、实际分配、长度和摘要。读回帧还须对应不同来宾 boot ID。 [设备配置](../../scripts/cvc5-build-support/block-storage/host/storage_config.m) · [实例与串行回执](../../scripts/cvc5-build-support/block-storage/host/storage_run.h) · [一次性调度](../../scripts/cvc5-build-support/block-storage/host/entry/main_darwin.go)

每个角色最多启动一个 VM，固定 1 vCPU、512 MiB。实例工作窗口 65 秒，90 秒外层闹钟到期退出。调度方对 VM 子进程限 95 秒，每次磁盘检查限 30 秒。登记后每角色的操作上下文为 210 秒，211 秒外层退出兜底保留现场。失联后的独立终止、块与 inode 耗尽后的留证，以及生产级冻结仍按 G0 负向矩阵单独验收。 [G0 资格矩阵](../query/solver-local-cvc5-control-plane-plan.md#a3--a4--a7--a8-真实负向矩阵)

## 离线验证与接续

- 使用 Xcode `27B52` 和 Go `1.26.7`，从两份已核对的启动包分别冷构建。最终 `.tmp/g0-storage-entry-20261129-f/` 与 `.tmp/g0-storage-entry-20261129-g/` 中三个签名制品和清单逐字节相同。清单 SHA-256 为 `368f093e1501a9bd36bb1458cf938d24787660d79924f9dad1918c201fc72451`。核过签名、entitlement 和实际参数拒绝。原有两个仅校验配置的可执行文件重新构建后也与上批逐字节相同。 [离线构建入口](../../scripts/cvc5-build-support/block-storage/host/build_entry.py)
- 普通用户的五项 Go 用例覆盖并发及重复领取、进行中或失败的交接、实际文件分配与长度、链接拒绝、另建 inode、原件旧写句柄、原子发布冲突、输出上限与继承 FD。一次测试发现 Darwin 的 `/dev/fd` 枚举会包含无效描述符，现按名称枚举并将打开的额外描述符标记为 exec 时关闭。 [宿主文件测试](../../scripts/cvc5-build-support/block-storage/host/entry/files_darwin_test.go)
- 同一采集循环在五个模拟场景下分别验证正常关机、其他对象的停止回调、框架错误、取消强停和超长串行帧，逐案检查返回值和原始输出。样盘布局与来宾回执回归通过，旧无盘入口的 13 项测试也通过。新增 Go 模块通过静态分析和竞态检测。早期调度制品虽通过签名检查，因缺少 Mach-O 的 `LC_UUID` 被 dyld 拒绝加载。最终构建保留 UUID，并要求实际返回预期的参数错误。 [生命周期测试](../../scripts/cvc5-build-support/block-storage/host/test_storage_vm.py)
- 本批三个调度源文件合计 655 行，新增的实例循环文件 117 行，分别负责文件与身份检查、进程调度与封盘、实例判定。磁盘检查工具与来宾输入复用上批。没有可核准的人日账。离线评审提出先由所有者确认向新目录交付七个固定文件，核对摘要、权限、签名及空的运行目录。预计占用约 48.3 MB，耗时数十秒。交付撤销范围为本批七个具名文件和空目录。交付时，真实制备及随后带盘读回各待单独授权，实际运行失败保留现场。

复核首批制品时，使用提交 `c3f83ba` 的源码树，并对照首批构建清单中的九个源文件摘要。以下命令从该版本的仓库根运行，构建目标须为其 `.tmp/` 下的新目录。自 `b0700f2` 起，同名构建脚本生成的是 `storage-02` 入口。 [首批构建清单](2026-11-29-ax-b01-g0-storage-entry.json) · [第二批入口](2026-11-29-ax-b01-g0-storage-02-entry.md)

```sh
python3 -B scripts/cvc5-build-support/block-storage/host/build_entry.py \
  .tmp/g0-storage-inputs-20261129-f .tmp/g0-storage-entry-rebuild
python3 -B -m unittest discover -s scripts/cvc5-build-support/block-storage/host -p test_storage_vm.py
env GOROOT=/Users/luobo/.local/share/mise/installs/go/1.26.7 GO111MODULE=off \
  GOENV=off GOTOOLCHAIN=local GOPROXY=off CGO_ENABLED=1 \
  /Users/luobo/.local/share/mise/installs/go/1.26.7/bin/go test -race ./scripts/cvc5-build-support/block-storage/host/entry
```

## 本机受保护交付结果

2026-11-29，代码基线 `c3f83ba`。所有者确认本批只交付和核对。一次 macOS 系统认证后，交付进程在 `/private/var/db/radishaxiom/ax-b01-g0/storage-01/` 独占创建批次目录，退出码为 0。七个文件共 **48,297,150 bytes**。首批交付脚本可用 `git show bc60f0e:scripts/cvc5-build-support/block-storage/host/deliver_storage.sh` 读取，摘要见下文。 [交付回执](2026-11-29-ax-b01-g0-storage-delivery.txt)

| 核对范围 | 实际观察 |
| --- | --- |
| 宿主与传输 | macOS `26A434`、arm64，`_raxcg0` 的 UID/GID 均为 850，shell 为 `/usr/bin/false`，非管理员。源文件由普通 UID 501 限长读取，经管道交给 root 写入。两套留存的七个输入均匹配已提交清单。离线负例覆盖长度错误、符号链接、硬链接和 FIFO。 |
| 目标文件 | 管理员逐件核对长度、SHA-256、单链接、所有者、模式和 ACL。四个可执行文件通过严格签名检查。`entry/storage-once` 为 `root:wheel 0500`，其父目录为 `0700`。普通账户随后独立核对了六个 `boot/` 文件的摘要与元数据，以及其中三个可执行文件的签名与 entitlement。调度入口本体的核对依据为管理员回执。 |
| 运行现场 | 管理员确认 `staging/`、`sealed/`、`records/` 均为 `root:wheel 0711` 且为空。普通账户复核批次根及五个子目录的元数据，并确认固定样盘路径及两个角色的 `.attempt` 均不存在。两个一次性登记均可供后续获准的调用使用。 |

认证执行前按 SHA-256 `7b7a40eab4f68b59d684e09a1ab2c6838ddb82a2d97102515ab24025cad3c9e8` 核对了实际传入系统 shell 的脚本文本。原始回执位于 `.tmp/g0-storage-delivery-20261129/receipt.txt`，共 1,124 bytes，SHA-256 为 `aedf326d03c4b5c4dcb0b7a740bd7e9dc1ab1bdd9313f28476ecf112c123772e`。仓内回执移除了传输层末尾的一个空行，错误输出为空。

首批交付后获准调用了一次 `entry/storage-once prepare`。来宾主动关机且子进程退出 0。宿主因原件实际分配不足 256 MiB 拒绝封盘，留下 `prepare.failed` 和空的 `sealed/work.pending`。首批现场保留，读回条件未满足。后续成功读回来自独立的第二批 `storage-02`。 [首批制备回执](2026-11-29-ax-b01-g0-storage-prepare.md) · [第二批读回结果](2026-11-29-ax-b01-g0-storage-02-read.md)

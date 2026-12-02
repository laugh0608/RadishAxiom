# AX-B01 G0 单次无盘首启结果

2026-11-29，所有者授权使用已交付的入口执行一次无盘首启。macOS `27.0.1 (26A434)` 上的入口退出 0，启动器从指定单向端口收到一帧来宾回执，并确认同一虚拟机已主动关机。**本次无盘首启通过。** [宿主原始两行回执](2026-11-29-ax-b01-g0-first-boot-host.jsonl)

## 调用与身份

入口实现和交付记录先提交为 `5d07de6`。调用前复核了受保护路径的所有者、权限和 ACL，以及入口、原启动器、内核和 initramfs 的长度与 SHA-256。两个可执行文件通过严格签名校验。一次性标记和宿主回执路径当时均为空缺。四个制品的固定摘要见[入口交付记录](2026-11-29-ax-b01-g0-first-boot-entry.md)。

宿主于北京时间 14:09:42 发起调用，14:09:44 取得退出码（时间精确到秒）。受保护的 `run-entry/identity-run` 接受一次无参数调用，以专用账户 `_raxcg0` 交接至原签名启动器的固定 `--run`。首行记录 UID/GID 均为 850。首行的完整 `plan` 与首启前核定的配置逐字节对齐后，SHA-256 为 `01c6ad71f6d0246ea8d9f7a81870f41d505a540a29f0a8a269c1bed911d0443a`。配置为 1 vCPU、512 MiB、无数据盘、无网卡、无共享目录、无 socket 设备，工作与收尾预算分别为 65 秒和 25 秒。 [首启配置](2026-11-22-ax-b01-g0-diskless-first-boot.md#单次启动参数)

## 来宾回执与实例退出

| 核对项 | 实际观察 |
| --- | --- |
| 来宾身份 | Linux `aarch64`，内核 `6.18.60-0-virt`，本次 boot ID 为 `64542fa1-cc76-4f79-9676-f7998bf4ef3d` |
| 单向报告 | 端口 `org.radishaxiom.ax-b01.g0`，来宾字符设备 `vport0p0`，设备号 `247:0`。解码出一帧 377 bytes，SHA-256 为 `0804c3d40c843cffc1958f435abfb5a522ceb11f1c0a8836bed611b4fe325028` |
| 挂载 | 来宾报告 `/proc`（proc）、`/sys`（sysfs）、`/dev`（devtmpfs）和 `/sys/fs/cgroup`（cgroup2）均为只读 |
| 控制器 | cgroup v2 报告 `cpu`、`cpuset`、`dmem`、`hugetlb`、`io`、`memory`、`pids`。本次仅观测控制器可见性 |
| 宿主终态 | `boot-report-confirmed`，`vm_stopped=true`，`transport_eof=true`，`forced_stop_requested=false`，`execution_ready=false` |

同一实例的依据来自已核定的启动器。它对一个 `VZVirtualMachine` 发起一次启动，接收该实例的来宾关机回调，读回该对象的 `Stopped` 状态，并在串行管道读到 EOF。有效报告、启动回调成功及全程未请求强停也是写出上述成功终态的必要条件。退出后以普通身份单独运行原启动器的 `--check-report` 复核已留存的来宾帧，退出 0。 [宿主判定实现](../../scripts/cvc5-build-support/g0-first-boot/host.m) · [来宾采集与关机实现](../../scripts/cvc5-build-support/g0-first-boot/guest.go)

## 现场与接续

宿主原件保留在 `/private/var/db/radishaxiom/ax-b01-g0/` 下。一次性标记 `run-entry/attempt` 属主为 root:wheel，模式 0400，单链接，0 bytes。专用账户以只读方式打开 `records/first-boot.jsonl`，核对属主 850:850、模式 0600、单链接和读取期间的文件身份。仓内回执保留原始 1,460 bytes，SHA-256 为 `8712724ed48ef0e71c43310d41658e55ce6a7d357d09a90245439d77b28cb95f`。本机外层采集原件保留在 `.tmp/g0-first-boot-observed-20261129.uLrLrk/transport.txt`，2,283 bytes，SHA-256 为 `06ef764bfbee3f4189153be6efe67e272ff9134776b429b65f431a24751d9879`。此次调用已消耗登记，未重试。

G0 总体仍为 `evidence-insufficient-stop-before-wiring`。下一项评审核对私有存储的块与 inode 硬限、留证预留、冻结输入的所有写入路径，以及管理通道失联时独立终止整棵工作树的条件。本次观测覆盖一次正常关机。C3 构建、L5 诊断与真实 solver 执行仍需各自资格，P6 保持关闭。 [G0 资格矩阵](../query/solver-local-cvc5-control-plane-plan.md#a3--a4--a7--a8-真实负向矩阵) · [当前顺位](../status/current.md#接下来的事项)

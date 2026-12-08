# L5 单容器存储计量与停止条件（2026-12-05）

**在当前 OrbStack 后端，按完整容器 ID（CID）可以观察可写快照的字节数。Docker inspect 没有给出这个 CID 的 daemon 元数据总字节数、inode 数或运行峰值。** Mac 留证的 8 MiB 上限仅约束本地记录。若单次诊断必须有 daemon 侧块数或 inode 硬上限，现有方案在创建前停止。允许这部分占用保持未知，需要项目所有者对具体批次作出决定。 [诊断预算](../../query/solver-linux-management-channel-minimum-plan.md#资源占用与时间预算) · [Docker 对容器大小的说明](https://docs.docker.com/engine/storage/drivers/#container-size-on-disk)

## 本机接口和固定版本的计算范围

北京时间 20:05，对既有 `orbstack` context 只读查询。daemon ID 与前次记录一致，Engine 为 29.8.2（`8af9fe3`），协商 API 为 1.56，后端为 `overlayfs / io.containerd.snapshotter.v1`，containerd 为 v2.3.6（`ee273536`）。下表依据自报版本对应的固定上游代码。 [前次宿主身份](host-seccomp.json) · [Engine 大小字段](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/api/types/container/container.go#L144)

| 对象 | 单 CID 能观察到的内容 | 解释边界 |
| --- | --- | --- |
| `SizeRw` | `inspect --size` 对该 CID 调用快照器的 `Usage`。活动快照扫描 upper 目录，按设备号和 inode 去重，累加 `st_blocks × 512`。 | 快照器也统计 inode，Engine 这里只返回字节数。创建基线可以非零。前后差值只表示两个时点间的净变化。 [Engine 取值](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/containerd/service.go#L327) · [overlay 取值](https://github.com/containerd/containerd/blob/ee2735368117d2eb259779949d5e75cdafec9761/plugins/snapshots/overlay/overlay.go#L235) · [块数算法](https://github.com/containerd/continuity/blob/ed9828dc553bfc7531268b0a1c9afe466b5abe0b/fs/du_unix.go#L50) |
| `SizeRootFs` | Engine 把可写快照的大小与父快照链用量相加，其中可以包含初始化层及共享镜像层。 | 父链查询出错时该实现会记警告，并可能返回部分和。读取该值无法算出本 CID 的独占成本。 [父链遍历](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/containerd/image_snapshot.go#L286) · [错误处理](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/containerd/service.go#L342) |
| daemon 状态与物理占用 | 创建阶段分配可写层，并建立容器状态目录和 checkpoint 目录。daemon 还单独持久化 `config.v2.json` 和 `hostconfig.json`。本地镜像若尚未解包，创建路径还可能触发解包。 | 即使使用只读 rootfs 和 `log-driver=none`，这些状态仍有开销。元数据的完整占用、共享数据库分摊和 OrbStack 磁盘映像的实际分配均无法从两个大小字段取得。`system df` 的容器项也汇总各容器的 `SizeRw`。 [创建路径](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/create.go#L263) · [配置持久化](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/container/container.go#L193) · [条件解包](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/containerd/image_snapshot.go#L118) · [全局统计](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/disk_usage.go#L17) |

北京时间 20:07，以 64 个零组成的合成 CID 调用 `docker --context orbstack container inspect --size`，输出模板只取两个大小字段。CLI 退出 1，标准输出只有换行，stderr 显示 `No such container`。本次只取得 CLI 的不存在提示，未记录 HTTP 状态或该 CID 的成功空清单。后续重放确认 404 与 500 可以产生相同的 CLI 输出。本批没有创建诊断容器，也没有取得真实诊断 CID 的大小读数。固定源码中，inspect 读取状态后释放容器锁，再计算大小。如果第二次查找时容器已消失，大小函数可成功返回两个零。单凭两个零无法区分真实读数与对象消失，须将无法确认的样本记为未知。 [回执反例](lifecycle.md#九个重放样例) · [inspect 调用顺序](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/inspect.go#L20) · [第二次查找](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/containerd/service.go#L327)

本次缺席查询可用以下只读命令重放。

```sh
docker --context orbstack container inspect --size \
  --format '{{json .SizeRw}} {{json .SizeRootFs}}' \
  0000000000000000000000000000000000000000000000000000000000000000
```

## 两次读数可能遗漏什么

在 Mac 临时目录内用两个并列的合成目录模拟扫描范围，分别记录分配字节和 inode 数。下表包含目录自身。重放命令为 `python3 -B docs/records/linux-channel-l5-runtime-2026-12-05/check-storage-scope.py`。不同文件系统的分配结果可能不同。 [合成输入与计数程序](check-storage-scope.py)

| 本机合成操作 | upper 字节 / inode | 旁侧元数据字节 / inode |
| --- | ---: | ---: |
| 两个空目录 | 0 / 1 | 0 / 1 |
| 仅在元数据目录写入 4 KiB | 0 / 1 | 4,096 / 2 |
| 在 upper 新建空文件 | 0 / 2 | 4,096 / 2 |
| 在 upper 写入临时文件 | 8,192 / 3 | 4,096 / 2 |
| 删除该临时文件 | 0 / 2 | 4,096 / 2 |

元数据已经增长时，upper 仍显示零字节。创建空文件也能只增加 inode。若只取临时文件出现前与删除后的两次读数，两端均为零，期间的 8,192 字节不会体现在差值中。

## 单次诊断的停止条件

1. **创建前。** 先确认所有者接受该批 daemon 元数据和 inode 缺少可归属硬上限，以及其余镜像和宿主前置条件。当前仍处于待接受状态。Mac 留证预算、镜像大小和宿主总剩余空间均不能充当此项额度。
2. **启动前。** 若另获授权创建，随配置读回对同一 daemon、完整 CID、批次标签和镜像核对 `created` 状态，保存 `SizeRw` 基线及供解释的 `SizeRootFs`。缺字段、无效值、缺席、身份矛盾或超时均保留原因，停止启动并进入原有精确清理流程。计量失败不补零。
3. **结束与清理。** 同一 CID 已确认停止且预留时间足够时，在移除前读回同样字段并报告净变化。若出现与只读预期不符的增长，保留差值，结束本批工作并按原流程清理。大小变化的原因需独立核对。差值为零只说明两个时点的报告值相等。计量请求服从单次 8 秒和批次 90 秒期限，最迟第 50 秒转清理，不能为补采样挤占清理所需时间。取不到终值就记未知并依原顺序清理，禁止自动重建。已确认移除后，按 CID 读回缺席只确认对象状态，释放的物理块数仍未知。 [生命周期与清理](../../query/solver-linux-management-channel-minimum-plan.md#生命周期清理与失败留存)

## 停止后的终值与清理预留

固定 CLI 在临时 Unix socket 上先用普通 inspect 确认停止，再对同一完整 CID 单独发出一次 `inspect --size`。只有创建基线已取得，且计量回执中的 daemon、CID、名称、批次标签、镜像和停止状态均与原观察相符，才记录终值。保留两次的 `SizeRw` 和 `SizeRootFs`。带符号的净变化按终值 `SizeRw` 减基线 `SizeRw` 计算。若可写层增长，保留数值并登记异常，继续普通移除和缺席读回。 [编排与回执判定](../../../scripts/cvc5-build-support/inspect_linux_host.py)

| 合成输入或故障 | 模拟端点与回执结果 |
| --- | --- |
| 可写层从 4,096 增至 8,192 字节 | 日志重放得到 +4,096 字节、增长异常与同 CID 移除回执。离线用例另核对负差额，以及仅根文件系统总值变化时可写层差额为零。 |
| 大小字段缺失、CLI 报错或查询超时 | 终值和差额保持未知，保留计量故障。此前确认停止的 CID 继续走普通移除、精确 inspect 和全状态清单。若计量回执出现替代 CID 或状态已变，停止派发。 |
| 停止读回较晚，或已有记录占去清理所需空间 | 跳过可选查询，结束记录保留跳过原因。端点只收到一次带大小的创建后查询，随后完成清理。 |

计量最多使用 8 秒，且最迟在同一 90 秒批次时钟的第 65 秒截止。剩余 25 秒为本地 CLI 回收预留 1 秒，并为普通移除和两次读回各预留 8 秒。记录空间同样先扣除这三次调用的双流上限与意图、回执帧开销。本机调度和文件同步耗时仍计入批次时钟，真实 daemon 的响应与资源释放仍待实测。可用 `python3 -B scripts/test-linux-host-lifecycle.py` 和 `python3 -B docs/records/linux-channel-l5-runtime-2026-12-05/check-lifecycle.py` 重放。 [边界用例](../../../scripts/test-linux-host-lifecycle.py) · [固定 CLI 端点重放](check-lifecycle.py)

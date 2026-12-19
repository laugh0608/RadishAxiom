# L5 单容器创建、退出与移除回执（2026-12-05）

**失去创建回执后，容器可能已经登记。移除超时后，同一 CID 可能仍在，也可能已从 daemon 视图消失。** Mac 端须分别保留发出的请求、收到的回执、最后一次对象观察和采集结果。后来的读回可以更新对象状态，无法补回先前丢失的回执。

本次使用本机 Docker CLI 29.8.2（`7fc2dff`）和临时 Unix socket 重放 API 1.56 合成响应。每个样例使用空客户端配置，地址固定到该样例的 socket。没有连接 OrbStack 或产生真实容器。Engine 行为按前次宿主自报版本对应的 Moby `8af9fe3` 源码核对。重放命令为 `python3 -B docs/records/linux-channel-l5-runtime-2026-12-05/check-lifecycle.py`。 [重放程序](check-lifecycle.py) · [宿主版本记录](host-seccomp.json)

## 九个重放样例

| 操作及合成响应 | 本机 CLI 的实际结果 | 本批可以记录的事实 |
| --- | --- | --- |
| 创建请求到达后断开，按原名称查询时返回一个 CID | 创建退出非零，stdout 为空，未留下 cidfile。只读查询成功并返回 64 位十六进制 ID | 该名称现在有候选对象。原创建回执和归属仍待核对，禁止再发创建或按名称变更对象 |
| `wait` 正文给出状态码 137 | 命令退出 0，stdout 为 `137` | daemon 报告了 137。信号、OOM 与实际采集结果须另取证 |
| `wait` 正文同时给出状态码 0 和非空 `Error.Message` | 命令退出 0，stdout 为 `0`，stderr 为空 | CLI 的数字会遗漏 Engine 的状态错误。须对照启动记录、停止后的 `State.Error`、`OOMKilled`、退出码和启动器报告 |
| `wait` 返回 HTTP 200，正文缺失 | 命令退出非零，未输出退出码 | 等待响应不完整，退出未知 |
| 单 CID 移除超时，随后 inspect 和清单均返回原 CID | CLI 在等待移除回执时被测试端终止，后续两次读取均成功 | 对象在读回时仍可见，移除结果未知 |
| 同样的移除超时，随后 inspect 提示不存在，精确清单成功且为空 | 无移除回执，后续清单没有该 CID | daemon 的本次对象视图未列出该 CID，移除请求的结果仍未知 |
| 同样的移除超时，随后 inspect 返回服务错误 | 无移除回执，读回退出非零 | 对象状态与移除结果均未知 |
| 移除收到 204，随后 inspect 提示不存在，精确清单成功且为空 | 移除命令退出 0 并打印完整 CID，后续清单没有该 CID | 同一 daemon 确认了移除请求，随后也未列出对象。释放的物理块数仍未知 |
| inspect 分别收到 404 和 500，两份错误正文完全相同 | 两次退出码都是 1，stdout 和 stderr 逐字节一致 | CLI 的 `No such container` 不能还原 HTTP 状态。只拿到这行文字时，缺席未确认 |

超时样例均等到测试端收到唯一的 DELETE，才对客户端施加 150 ms 等待期限。后续读回由样例独立给出。实测的是客户端如何呈现这些响应，真实 daemon 的删除耗时和成功率仍待验收。

## 固定版本怎样处理这些请求

- **创建。** Engine 先登记容器，再向客户端传回 201 和 ID。CLI 收到创建结果后才写 cidfile 和 stdout，错误退出时会尝试清除尚未写入的 cidfile。若回执丢失，保留本批名称、标签、镜像、daemon 身份和最后请求。恢复时可以按名称只读定位候选，再用返回的完整 CID 复核身份与配置。候选不明或在途请求尚未结束时，单次查空也不能判定创建从未发生。 [Engine 登记](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/create.go#L283) · [201 响应](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/server/router/container/container_routes.go#L803) · [CLI 的 cidfile](https://github.com/docker/cli/blob/7fc2dff9bceb96b266a3b2c3117c0955a0d9e616/cli/command/container/create.go#L170)
- **停止。** Linux 默认 SIGKILL 路径脱离请求取消后可等待 10 秒，必要时再等待 2 秒，已超过本批单项 8 秒。客户端超时只结束本地等待。`wait` 默认条件为 `not-running`，未启动的 `created` 也满足；只有已绑定到本次启动的观察才能解释为这次运行的退出。CLI 仅读取返回对象里的状态码。 [信号与等待](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/kill.go#L172) · [等待条件](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/container/state.go#L201) · [Engine 等待响应](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/server/router/container/container_routes.go#L463) · [CLI 输出](https://github.com/docker/cli/blob/7fc2dff9bceb96b266a3b2c3117c0955a0d9e616/cli/command/container/wait.go#L42)
- **移除。** 只对已核定身份且已确认停止的单一 CID 请求普通移除。运行中的对象会被 Engine 拒绝。Engine 在后端处理后返回 204，CLI 成功时打印传入的标识。读回时核对同一 daemon 和完整 CID；只接受完整、无错误且无截断的输出。以限定该 CID、包含所有状态的清单复核不存在提示，过滤项为 `id=<完整 CID>`，输出仅取未截短的 ID。清单来自同一 daemon 的索引视图，能够确认该时点是否列出对象。身份变化、结果矛盾、通道故障或没有足够读回时间均保留未知。 [Engine 移除](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/delete.go#L92) · [204 响应](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/server/router/container/container_routes.go#L1091) · [清单过滤实现](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/list.go) · [清单参数](https://docs.docker.com/reference/cli/docker/container/ls/)

沿用 90 秒总期限、最迟第 50 秒转入清理和单项最多 8 秒。超时后不重发变更请求。未取得退出或移除确认时，保留首错和最后读回，封锁新建。Mac 端的离线判定和对应回归见下节。真实诊断仍待镜像接受、宿主核定与单次授权。 [生命周期与清理](../../query/solver-linux-management-channel-minimum-plan.md#生命周期清理与失败留存) · [存储计量范围](storage-accounting.md)

## Mac 端离线判定

私有入口 `review_lifecycle` 在内存中判读预先登记的批次和串行调用记录。每条记录包含 daemon、请求目标、参数、同一批次时钟下的起止毫秒、CLI 退出码、双流原字节与捕获故障。当前判读要求先核对身份回执。创建参数按本批 run ID 和固定 L4 生成，创建回执与配置读回分别判定。旧夹具由调用方预先核对 daemon，以 `version=1` 显式复核。 [实现](../../../scripts/cvc5-build-support/inspect_linux_host.py)

| 观察 | 判定 |
| --- | --- |
| 创建丢失，随后按名称查到对象 | 核对名称、镜像、批次标签和完整 CID 后只记录候选 ID。创建回执仍缺，后续针对候选的变更不予认定 |
| 完整的启动器报告、等待回执和停止读回 | 复用原报告解码器。分别保留报告选定值、wait 数字及 inspect 状态。在本批启动后，只有退出状态、进程标记、错误、OOM 和 wait 的核对通过，才记录宿主确认的退出码。报告与该码矛盾时另记错误 |
| 移除回执和最后一次对象观察 | 只有目标已确认停止、普通单 CID 移除成功并返回完整 CID，才记为已收到移除回执。不存在提示与成功的全状态精确空清单共同形成 `not-listed`。失去移除回执仍可记该时点的清单观察 |
| 身份漂移、输出不完整、期限耗尽 | 保留首错、后续问题及最后一次有效对象观察。使用同一单调时钟，工作在第 50 秒切换清理，整个批次到第 90 秒截止，管理调用最多 8 秒、附着采集最多 20 秒。到达截止点的答复按超时处理。离线时间检查使用调用方记录的时刻 |

运行 `python3 -B scripts/test-linux-host-lifecycle.py` 可复核生命周期和创建配置的合成测试。运行 `python3 -B docs/records/linux-channel-l5-runtime-2026-12-05/check-lifecycle.py` 可复核固定 CLI 与模拟端点之间的请求、输出和回执。两组测试均在本机离线运行。 [离线用例](../../../scripts/test-linux-host-lifecycle.py) · [固定 CLI 重放](check-lifecycle.py)

## 固定创建配置与离线读回

Mac 端按一个 64 位小写十六进制 run ID 生成名称、标签和创建参数。当前实现绑定已留存的 OrbStack daemon、旧 L4 交付目录、编译输入和采集正文摘要。固定 CLI 29.8.2 向临时 Unix socket 发出请求，测试对照完整查询参数与 JSON 请求体。样例仅替换与工作区位置有关的 runtime 源路径，环境条目按字符串排序后保留全部元素。inspect 成功响应由测试构造。 [配置实现](../../../scripts/cvc5-build-support/linux_host_config.py) · [创建请求样例](create-request.fixture.json) · [固定 CLI 重放](check-lifecycle.py)

| 创建后核对 | 通过条件 |
| --- | --- |
| 镜像、入口与身份 | 创建使用本地索引摘要并禁止 pull，指定 `linux/arm64/v8`。按完整 CID 核对 `Image` 与 `Config.Image`，另核对 `ImageManifestDescriptor` 中的平台 manifest、类型、长度和平台。启动路径、参数、标签、工作目录及 UID/GID 与本批一致 |
| 初始环境 | 对 PATH、LANG、LC_ALL、TZ 逐项核值，另须有一条不含等号的 `HOSTNAME`。固定 Engine 在 Linux 上会先加入 PATH 和 HOSTNAME，再合并容器环境。裸键指示移除默认值。隔离 CLI 的合成反例加入 `HOSTNAME=l5-host-fixture` 后，实际请求体带上该值，配置读回被拒绝。真实捕获端须在启动 CLI 前构造固定环境。 [默认环境](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/container/container.go#L802) · [环境合并规则](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/container/env.go#L8) |
| 挂载与隔离 | `HostConfig.Mounts` 和解析后的 `Mounts` 各恰有五个不同目的地。两处的源、目的、只读和传播属性须一致。请求层还须记录 cgroup 目录强制递归只读，三个 proc 文件及单文件 runtime 目录禁止递归。另核对只读 rootfs、无网络及宿主 PID/UTS 共享、无附加组与设备、丢弃全部 capability、禁止提权，以及默认屏蔽和只读路径。具体实例的权限和挂载来源仍待观察 |
| 资源、日志与清理 | 核对 128 MiB 内存、内存加 swap 总额 128 MiB、0.5 CPU、16 PID、64 个 FD，固定日志、重启与移除策略。通过配置比对后另外读取同次 `inspect --size` 的 `SizeRw` 与 `SizeRootFs`。固定镜像有非空父层，总值为零或小于可写层时停止。配置漂移或大小基线不明均封锁启动判定，已核实身份且确认停止的对象仍可判读精确清理回执 |

该 containerd 后端以索引摘要登记镜像 ID，另保存选中的平台 manifest 描述符。两处均已对回固定材料。源码与模拟端点覆盖配置层，实际 OCI 进程环境、资源强制、挂载及宿主独占仍待实例验收。 [Engine 镜像选择](https://github.com/moby/moby/blob/8af9fe3a36bab3e039862a2ab1cef1880c9b4d03/daemon/containerd/image.go#L39) · [镜像离线材料](../cvc5-control-plane-2026-11-01/image-offline-inspection.json) · [存储计量与停止条件](storage-accounting.md)

## 固定 CLI 的有界捕获

Mac 端在调用方持有的临时 Unix 监听 socket 上运行 `/usr/local/bin/docker`。每次调用使用空的临时客户端配置、HOME 和工作目录，固定端点、API 版本、PATH、LC_ALL 及 CLI 提示设置，标准输入接空设备。测试在父环境注入 HOSTNAME、DOCKER_HOST 和 DOCKER_CONTEXT，再比对实际身份查询及创建请求。正常路径涵盖身份读回、创建、配置与大小读回、附着启动、等待、停止状态读回、移除及两次缺席检查。预算允许时在停止和移除之间增加一次终值查询。模拟端点提供 Engine 响应，按 Docker 附着协议发送带流编号的报告字节，固定 CLI 将它们交给原报告解码器。 [捕获入口](../../../scripts/cvc5-build-support/inspect_linux_host.py) · [固定 CLI 重放](check-lifecycle.py)

| 核对项 | 已观察的结果 |
| --- | --- |
| 双流和批次字节 | stdout 每次最多保留 2 MiB，stderr 为 64 KiB，整个批次的双流原字节合计最多 8 MiB。恰到上限后读到 EOF 可接受。再读到一个字节即记录超额，并保留此前已读的前缀。连续五次只读查询覆盖跨调用耗尽预算。 |
| 期限、EOF 和退出 | 各调用共用批次单调时钟。取单项截止（管理 8 秒、附着 20 秒）和阶段截止（工作 50 秒、整批 90 秒）中较早者。分别记录两路 EOF 与本地 CLI 退出码。即使已读到完整报告，只要连接持续到截止，报告仍未确认。到期后再次调用，模拟端点收到的请求数保持不变。 |
| 本地回收 | 捕获故障后只向本次尚存的 CLI 发 SIGKILL。回执保留首错、已读字节和实际观察到的 EOF。仍待回收的客户端会阻止后续调用。独立的 `reap()` 可在回执结束后最多再等待 1 秒收取本地退出状态，超时返回失败。该等待可以跨过第 90 秒，期间不会向 Engine 发请求或变更回执。 |

这些字节限额针对管道留存的原始输出。进程调度、Mac 端 RSS 和 daemon 侧资源释放仍待实测。 [双流读取实现](../../../scripts/cvc5-build-support/linux_host_capture.py) · [EOF 与退出的独立用例](../../../scripts/test-linux-host-lifecycle.py)

## 模拟端点的单批请求编排

`ReplayCapture.run_batch()` 消耗一个新建的捕获会话，返回按顺序留存的 CLI 回执和判定结果。每条回执只判读一次，下一步据此选择请求目标。启动前必须同时具备创建回执中的完整 CID、同一批次及镜像的配置读回、正常的初始状态和大小基线。首个故障保留在问题列表首位，后续观察可以分别确认退出、移除回执或对象缺席。固定 CLI 的请求序列由临时 Unix socket 的服务端记录，正常路径也与离线回执判定逐项对照。 [编排与判定](../../../scripts/cvc5-build-support/inspect_linux_host.py) · [端点重放](check-lifecycle.py)

| 模拟条件 | 服务端收到的请求与判定结果 |
| --- | --- |
| 同一会话被两个调用方竞争，创建连接在回执前断开 | 一次创建、一次按原批次名称查询。查询所得 CID 仅登记为候选，再次运行该会话被拒绝。若客户端连临时目录都未能创建，端点收到零条请求。 |
| 创建读回的权限配置漂移 | 跳过启动，按原完整 CID 再查一次停止状态。确认对象仍处于未启动状态后才发一次普通移除，随后读回确认缺席。 |
| 缺少大小基线，停止读回显示运行中 | 身份查询后，端点收到创建和两次 inspect。首错为缺失的大小字段，随后记录停止未确认。 |
| 读回出现替代 CID，或准备启动时模拟 daemon 身份已变化 | 身份查询后，端点收到创建和第一次 inspect。保留原始批次身份和此前回执，结束本批。 |
| 附着连接持续到工作截止，移除回执随后丢失 | 只对原 CID 发一次 kill 和一次普通移除。wait 与停止读回确认退出码 137。首错仍是附着超时，报告未确认。随后精确清单观察到缺席，移除回执仍缺失。 |
| 配置读回已完成，本地临时目录清理报错 | 保留这次读回的原字节、EOF 和大小基线，记录本地错误并停止派发。端点未收到启动。 |

表中创建及后续请求均以身份回执核对通过为前提。真实宿主的交付源独占、镜像接受和执行授权仍待各自核定。 [批次条件](../../query/solver-linux-management-channel-minimum-plan.md#生命周期清理与失败留存)

### 创建前的端点身份读回

2026-12-08 在固定 CLI 29.8.2（`7fc2dff`）的模拟端点上复核了 `docker info --format '{{.ID}}'`。创建前只派发一次 API 1.56 的 `GET /v1.56/info`。该次调用使用本批预登记的 Unix socket 和原单调时钟，受 8 秒单项限制及第 50 秒工作截止约束。回执记录期望 ID、实际双流、EOF、退出码和耗时，`daemon` 字段在这次查询中为 `null`。CLI 退出 0、双流完整、stderr 为空且 stdout 恰为一行完整的小写 UUID 时，才可逐字核对该 ID。匹配回执同步后，端点才收到本批唯一一次创建请求。 [端点顺序与原字节断言](check-lifecycle.py)

模拟端点对缺字段、多行、截短、另一完整 ID、HTTP 500、超时及身份回执残缺逐一观察到零次创建请求。固定 CLI 遇到样例 HTTP 500 时，stdout 为一个换行且退出码为 0，实际错误在 stderr。回执保留这些字节，判定为 `cli-error`。身份结论绑定这次 CLI 读回时点，真实 daemon 的资格与 socket 路径独占仍待核定。 [失败与恢复用例](check-lifecycle.py)

## 批次登记与中断恢复

单批编排在模拟 socket 的私有父目录以 `O_CREAT | O_EXCL` 创建一份 `l5-batch.journal`。登记绑定批次名称、期望 daemon、镜像、平台 manifest、报告输入和创建参数。登记文件及父目录同步成功后才进入编排。每次派发先追加请求意图并 `fsync`，取得 CLI 回执后再写入两路原字节、EOF、退出状态和时间。写入或同步失败会停止后续请求。版本 2 的登记在恢复创建意图时要求已有完整、匹配的身份回执。版本 1 仍可按原语义只读恢复，daemon 读回状态为未知。登记文件在进程退出后保留。 [登记与文件帧实现](../../../scripts/cvc5-build-support/linux_host_journal.py) · [编排与只读恢复](../../../scripts/cvc5-build-support/inspect_linux_host.py)

| 中断点或故障 | 从文件和模拟端点观察到的结果 |
| --- | --- |
| 身份查询意图已同步，写入者在启动 CLI 前退出 | 只恢复身份查询意图，端点收到零条请求。另一进程尝试登记时收到文件已存在。 |
| 身份查询已返回，写入者在记录回执前退出 | 只恢复身份查询意图，端点仅收到一次身份查询。没有生成创建意图，另一进程无法取得登记。 |
| 创建请求已到达端点，创建回执尚未写入 | 写入者存活和退出后，另一进程均无法取得登记。文件保留完整的身份回执和待确认的创建意图。创建是否已派发须另有证据。 |
| 创建回执已同步，尚未登记下一次请求 | 只读恢复得到完整 CID、原始输出和退出状态，无待确认意图，批次结束记录缺失。 |
| 停止回执已保存，移除请求已到达端点，回执尚未写入 | 恢复得到最后一次停止回执以及绑定完整 CID 的移除意图。移除结果仍未知，读文件不会触发重发。 |
| 意图同步失败或回执只写入部分帧 | 意图同步失败的用例观察到零次派发，即使文件中已经能读到该意图。回执阶段写满的用例只派发一次，恢复时标记残缺尾帧，保留此前完整记录。完整帧的校验值不匹配时拒绝读回。 |

8 MiB 限额计入文件头字段、JSON 元数据、两路原字节和逐帧 SHA-256。派发前为本次回执和结束记录预留空间。精确边界用例写至 8,388,608 字节，下一帧被拒绝，文件大小保持原值。完整批次从磁盘恢复的每条回执均与内存原件相等。用 `python3 -B scripts/test-linux-host-lifecycle.py` 复核文件边界，用 `python3 -B docs/records/linux-channel-l5-runtime-2026-12-05/check-lifecycle.py` 重放独立进程竞争、中断和模拟端点请求。 [文件边界用例](../../../scripts/test-linux-host-lifecycle.py) · [跨进程重放](check-lifecycle.py)

### 恢复时复核批次截止

2026-12-08，以 `6649fab` 为基线。先前的日志读回只核对结束记录中的既有问题前缀，未重算批次截止，导致缺报、重复或多报超时的结束记录通过。现在恢复入口使用与批次结束时相同的判定，从完整回执和结束时间重算。到第 90 秒仍只有移除回执、尚未确认对象缺席时，日志必须恰好记录一次批次超时。移除回执和缺席观察均已在期限内形成时，迟写结束记录也保持原判定。

版本 1 和 2 分别覆盖第 90 秒前一毫秒、恰好到期、移除回执但缺席未确认、及时确认缺席及异常超时记录。有效旧格式日志按原字节读回。37 项离线测试与 45 项固定 CLI 模拟端点测试通过。 [截止重算与回归](../../../scripts/test-linux-host-lifecycle.py)

验证范围是同一受信任临时目录内的进程中断和记录文件逻辑长度。宿主断电、同 UID 并行改写交付源、文件系统实际分配量及真实 daemon 残留仍待核定。终值查询现作为可选步骤登记，原八次调用的旧记录仍可读回，其终值与净变化均为未知。 [终值与清理顺序](storage-accounting.md#停止后的终值与清理预留)

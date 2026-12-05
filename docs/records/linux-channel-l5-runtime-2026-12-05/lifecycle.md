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

沿用 90 秒总期限、最迟第 50 秒转入清理和单项最多 8 秒。超时后不重发变更请求。未取得退出或移除确认时，保留首错和最后读回，封锁新建。下一步把这些观察接到 Mac 编排的离线回执判定，覆盖不同 daemon、批次、镜像或 CID，以及清理预算耗尽。真实诊断仍待镜像接受、宿主核定与单次授权。 [生命周期与清理](../../query/solver-linux-management-channel-minimum-plan.md#生命周期清理与失败留存) · [存储计量范围](storage-accounting.md)

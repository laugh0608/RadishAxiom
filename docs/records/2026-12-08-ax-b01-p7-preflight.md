# AX-B01 P7 发布来源与宿主前置复核（2026-12-08）

本轮以 `bcaab28` 为基线，提前核对 AX-B01 运行 Node.js `24.19.0` 所需的发布身份、平台和外层资源前置。**官方摘要清单签名已核实，登记的七个条目全部匹配。** 精确 payload 和宿主仍待验收，`node-24-esm-invocation-v0.1` 为 `specified-not-materialized`。P6 门控仍为 `closed / p6-not-evaluated`。 [收口顺序](../development-plan.md#首题收口与运行投入边界) · [目标运行时决定](../adr/0006-first-target-runtime-and-execution-path.md)

## 发布身份和摘要

从 Node.js `v24.19.0` 发布目录读取 `SHASUMS256.txt` 和原始分离签名。发布页登记日期为 2026-08-03，版本 README 将主指纹 `5BE8A3F6C8A5C01D106C0AD820B1A390B168D356` 列为发布密钥。公钥原字节取自 `nodejs/release-keys` 的固定提交 `481637f813e912c4aa3622d7964ab426c97b8e8d`。 [发布页](https://nodejs.org/en/blog/release/v24.19.0) · [版本内发布密钥列表](https://github.com/nodejs/node/blob/v24.19.0/README.md#release-keys) · [固定公钥](https://github.com/nodejs/release-keys/blob/481637f813e912c4aa3622d7964ab426c97b8e8d/keys/5BE8A3F6C8A5C01D106C0AD820B1A390B168D356.asc)

| 原始输入 | 字节 | SHA-256 |
| --- | ---: | --- |
| `SHASUMS256.txt` | 2,967 | `be0629ee2bcd8e40bb856abdd3407f0762101b76bd60a36b8867f637733631c0` |
| `SHASUMS256.txt.sig` | 119 | `801534e2d4c769c087e2e3eec89e879032872357e64e82336f86f03e72ece630` |
| 公钥 ASCII armor | 924 | `5115095e2f8010c75da052ecb1cfb3af630e084f0f8daa93a863557b01b0f90a` |

用现有 Debian arm64 验证环境的 `sqv 1.3.0-3+b2` 对原始清单执行离线 OpenPGP 验签，限制签署时间在 `2026-08-02T00:00:00Z` 与 `2026-08-04T00:00:00Z` 之间。工具退出 0，输出与公布的完整主指纹一致。改动第一行摘要的一位后，按相同签名验签被拒绝。签名判定采用 `sqv` 的验证策略和此次固定的公开证书。初次预检发现该镜像未装 GnuPG，实际验签使用镜像内已有的 Sequoia 工具。 [Node.js 官方分离签名验证方式](https://github.com/nodejs/release-keys#verifying-release-packages)

再对清单 32 条文件名和摘要做唯一性检查。`node-runtime` 登记的六个运行平台归档和一个源码归档均按文件名逐字匹配。验证范围止于签署的发布元数据。各平台归档仍需按其整包长度、SHA-256、只读归档清单、Node/V8 随附第三方依赖和许可证分别验收。 [现有工具登记](../../contracts/toolchain-adapters/v0.1/registry.json) · [制品验收边界](../../contracts/toolchain-payload-acceptance/v0.1/README.md#验收边界)

## P7 宿主缺口

| 前置 | 当前可用依据 | 恢复时要求 |
| --- | --- | --- |
| 精确平台和 payload | Darwin arm64 和 Linux arm64 均有已核对发布摘要，当前无获准的 P7 宿主或精确制品 | 先确认一个能按现行契约验证的实际宿主，再获取并检查对应精确归档。记录工具及宿主信任，不从已安装的 PATH 版本推导资格。 |
| 6 秒与 128 MiB OS 硬限 | 已有 Darwin 原生探针未能建立 128 MiB 的物理工作内存硬限。Linux cgroup v2 的 `memory.max` 提供 cgroup 级限制，内核文档允许某些情况下短时超过，实际计量范围和整组回收尚待限定。Node 的 `--max-old-space-size=64` 对应 V8 old space | 选定 launcher 后核对 6,000 ms、134,217,728 bytes 的落实范围和实际强制行为。验证超时、OOM 和输出超限的真实失败归因，以及取消后终止和回收。若现有平台不能满足工作内存契约，须先另审宿主或 profile。 [Darwin 原生探针](../checker-runtime-darwin-process-isolation-review.md#128-mib-hard-working-memory-limit) · [Linux cgroup v2](https://www.kernel.org/doc/html/latest/admin-guide/cgroup-v2.html#memory-interface-files) · [Node 内存参数](https://nodejs.org/download/release/v24.19.0/docs/api/cli.html#--max-old-space-sizesize-in-mib) |
| 最小权限与收尾 | 现行 invocation 已规定入口及唯一模块读取许可、空环境、单输入新进程、外层断网与有界双流。Node 官方将 Permission Model 定位为可信代码的纵深约束 | 对精确 launcher 和制品核验模块路径、继承环境及描述符、主机文件与网络隔离。保持 module、stdin、stdout 各 1 MiB 和 stderr 64 KiB。实际能力失败保留回执并按现行契约关闭。Checker 的 guest 资格须按其有权范围使用。 [固定 invocation](../../contracts/execution-profiles/v0.1/manifest.jcs) · [Node 权限模型](https://nodejs.org/download/release/v24.19.0/docs/api/permissions.html) |
| 目标门控 | 现有 P5 回执仍是 `closed / p6-not-evaluated` | 等实际 P4 结果与同案 P5 检查通过，再由 P6 生成绑定目标，获得具体执行授权后进入 P7。 [P6 / P7 契约](../adr/0007-first-verification-first-compilation-pipeline.md#p6确定性目标生成) |

## P7 宿主选型结论

宿主评审以 `969c564` 为基线。**现行调用 profile 下仍无可进入资格验收的宿主与 launcher，P7 停在选型。** 日常开发继续在本机 macOS。真实求解所需的 Linux 隔离按 AX-B01 的既定范围验收，Linux / Windows 产品移植按发布规划后置。受控 P7 原型还须满足 ADR 0006 的入场条件，包含三平台制品审阅。若计划限缩为单平台原型，须由所有者先确认该条的适用范围。 [近期规划](../status/current.md#近期顺位) · [目标原型入场条件](../adr/0006-first-target-runtime-and-execution-path.md#进入受控原型的验收条件)

在本机 macOS `27.0.1`（`26A434`）arm64、SDK `27.2` 上，用 Apple clang `21.0.0`（`clang-2100.4.1.1`）构建一个合成探针。每行来自新进程，探针只降低自己的软、硬限额，并在读回后退出。`RLIMIT_RSS` 和 `RLIMIT_AS` 在该 SDK 同为编号 `5`。 [探针源码](ax-b01-p7-host-2026-12-08/probe-darwin-rlimits.c)

| 本机探针 | 请求值 | 实际结果 |
| --- | ---: | --- |
| `RLIMIT_AS` / `RLIMIT_RSS` | 134,217,728 bytes | 分别返回 `-1` / `EINVAL`（22），前后软、硬限均为 `RLIM_INFINITY` |
| `RLIMIT_DATA` | 134,217,728 bytes | 返回 `-1` / `EINVAL`（22），前后软、硬限均为 `RLIM_INFINITY` |
| `RLIMIT_NOFILE` 正对照 | 64 个描述符 | 返回 `0`，读回软、硬限均为 64 |

该观察用于裁决当前普通进程的 `setrlimit` 路径。128 MiB 物理工作内存要求仍缺少可用的强制依据。`posix_spawn` 监管、App Sandbox 和 Node Permission Model 各自的能力见既有审阅和目标契约。 [Darwin 进程隔离审阅](../checker-runtime-darwin-process-isolation-review.md#128-mib-hard-working-memory-limit) · [目标执行边界](../adr/0006-first-target-runtime-and-execution-path.md#生成与执行边界)

| 路径 | 当前证据与裁决 |
| --- | --- |
| macOS arm64 原生启动器 | 当前的 `setrlimit` 路径无法配置所需限额。既有 `task_set_phys_footprint_limit` 普通进程探针返回 `KERN_NO_ACCESS`。工作内存强制和进程树收束还缺可用机制。 |
| 本机 `Virtualization.framework` 的现有 G0 入口 | 当前 SDK 把 `memorySize` 定义为 guest 可见物理内存。G0 入口固定为 512 MiB，并专用于其现有角色。此前 128 MiB 的 VZ 配置探针只建立配置对象。P7 没有精确启动器、执行字节绑定或同批回收证据。 [G0 配置](../../scripts/cvc5-build-support/block-storage/host/storage_config.m) · [VZ 配置探针](../checker-runtime-darwin-hard-isolation-review.md#virtualization-配置表达力) |
| 本机 `Hypervisor.framework` 的逐次 Linux AArch64 guest | 旧合成实验记录了固定 128 MiB guest 映射、三次约 120–130 ms 的 cold 正常结束，以及一次从 spawn 到强制结束和回收的 5,956.120 ms 观察。guest 当时报告可用 RAM 为 94,769,152 bytes。原实验源码及完整输入未持久留存，且没有 Node 负载或宿主总量硬限证据。ADR 0015 对计量域的限定只适用于 Checker。此路径可供单独评审 Node 隔离方案时参考。 [历史 microguest 观察](../checker-runtime-darwin-hard-isolation-review.md#synthetic-linux-microguest-feasibility) · [既有资源决定](../adr/0015-virtualized-checker-resource-profile.md#决策及替代范围) |
| Linux AArch64 的 cgroup v2 路径 | `memory.max` 提供 cgroup 硬限制，内核文档明确存在短时超额条件。当前缺固定宿主、P7 启动器、工作内存计量与整组回收的验收证据。Solver 的隔离设计和 L5 模拟记录适用各自的执行范围。 [内核内存控制器](https://www.kernel.org/doc/html/latest/admin-guide/cgroup-v2.html#memory-interface-files) · [Solver Linux 监督决定](../adr/0029-solver-linux-supervision-and-capabilities.md) |

### 恢复与验收出口

- 维持现有资源语义时，须有具名宿主和启动器能强制 134,217,728 bytes 的工作内存，并能对照 P7 的失败出口核对实际终止与回收。先登记计量对象、OS 强制机制和证据，再限定一个平台的精确 Node 归档。
- 若要单独评审逐次 guest 方案，可从本机 macOS arm64 上的独立 `Hypervisor.framework` 冷启动器和 Linux AArch64 guest 入手。评审须明确 guest 物理内存上界、宿主运行开销和 Node 工作内存的各自计量域，并由所有者确认适用范围。现有 Checker 决定不提供这项授权。
- 仅在明确资源语义和精确对象之后，才申请一次有限资格批次。验证入口与 module 的精确身份、空环境、最小只读能力、断网和有界双流。记录冷启动到 teardown 与 reap 的整段单调时间。按 6 秒期限预留收束时间，覆盖正常返回、超时、OOM、输出超额和取消后的回收。不能确认停止或完整输出时，保留原始事实与失败回执。真实 AX-B01 仍须等实际 P4 / P5 结果打开 P6 门控。 [P7 既有调用与失败映射](../../contracts/execution-profiles/v0.1/manifest.jcs) · [P7 / P8 门控顺序](../adr/0007-first-verification-first-compilation-pipeline.md#p7node-宿主执行)

本轮使用公开资料、历史证据及本机合成探针完成裁决。Node 制品验收、真实读写权限、实际 OOM 与期限回收仍待具名资格批次。近期交付仍为 AX-B01 的实际后端结果和同一摘要的独立复核。

## 留存与复核

公开元数据、验证脚本和原始结果留在忽略目录 `.tmp/ax-b01-p7-node-release-metadata-20261208/`。离线验证使用已缓存镜像 `sha256:cd67b70bf3a9c2f064349e7283a73412e726b053d309dc36f1960600e745395b`，禁止拉取及联网，只读绑定该目录。镜像内 `/usr/bin/sqv` 的 SHA-256 为 `0bb84a94982de8ce5481d2d32b91bc14d7510c6665d6714bef01ad57c3aee061`。`verify-sqv.sh` 和 `verification-sqv.txt` 分别为 `07f3c02b34573780f762fc256c0ec1201579c49c1b9d4b70330d71a39c8e3f36` 和 `f190577922c48a0e6a9b5183fcf97e8ffbbaac48de1f37f2a839ff4d1d0093af`。从仓库根运行 `python3 -B .tmp/ax-b01-p7-node-release-metadata-20261208/compare-registry.py` 可复算登记比对。

Darwin 探针源码的 SHA-256 为 `9fc893e969af8f3fa90efb9d58bc48e8a3c381e198714e7726d4b4197bfb83c3`。原始输出留在 `.tmp/ax-b01-p7-host-20261208/observations.txt`，SHA-256 为 `3198fa628554f5a9b57493d533950771ff5ecb98e46efa136a165e48055ee9d3`。在 macOS 上从仓库根新建工作目录重放。

```sh
ax_probe_dir=$(mktemp -d "${TMPDIR:-/tmp}/ax-b01-p7-rlimits.XXXXXX")
/usr/bin/clang -std=c17 -Wall -Wextra -Werror \
  docs/records/ax-b01-p7-host-2026-12-08/probe-darwin-rlimits.c -o "$ax_probe_dir/probe"
for resource in RLIMIT_AS RLIMIT_RSS RLIMIT_DATA RLIMIT_NOFILE; do
  "$ax_probe_dir/probe" "$resource"
done
```

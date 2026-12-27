---
maintenance: living
status: blocked
statusNote: 无 Poly 的 Linux 自建路线缺合格宿主，专用虚拟机与存储验收工作后置
---

# 本地 cvc5：控制面、冻结与真实资格接线方案

初版 2026-11-01，2026-12-25 更新恢复条件。本文供构建实施者与验收者核对[Linux 自建路线](solver-local-cvc5-phase-plan.md)的宿主、存储、冻结与终止条件。沿用 [ADR 0031](../adr/0031-local-cvc5-build-provenance-boundary.md) 的信任边界，不授予工具接受、组装、探测、构建或执行权限。排期见[当前状态](../status/current.md)。

<a id="g0-scope"></a>

## G0 的适用范围与恢复条件

G0 只核定 AX-B01 在 Linux AArch64 上受控构建 cvc5 1.3.4 的环境。按项目所有者 2026-12-23 提供的现状，开发设备为一台 Mac，原专用虚拟机已删除。**保留方案、源码、失败回执和离线测试，后置虚拟机重建、样盘试验与外围工具开发。** 旧实例的首启和读盘结果只说明当时的观察。该路线的 C3 未获准，Mac 上的离线验证与[求解器路线复审](solver-execution-implementation-plan.md#single-mac-review)可独立推进。

2026-12-25，项目所有者确认[保留无 Poly 的 Linux 自建路线](solver-execution-implementation-plan.md#first-exit-review)。G0 继续后置。复审前须明确具体宿主、可复核的时间和空间估算、单批投入上限及维护负责人。须说明预期解决哪项资格缺口、失败如何停止与留证。宿主变化须重新核定身份与资格。实际探测、重建及执行分别取得当次授权。缺少依据时保留缺口，不自动重跑。

<a id="g0-budget"></a>

### 存储功能与计时分开验收

| 范围 | 判据 |
| --- | --- |
| 存储功能 | 分别验证块与 inode 硬限，核对首个失败、分区余量及留证预留。验证未授权写入被拒、输入与产物可冻结、失联时能独立终止整棵进程树，留下可独立只读回查的原始回执。超时未触及目标限额时，记录未验收。 |
| 耗时与停止 | 每批事前固定有限期限。依据同配置的写入与同步、近耗尽阶段、启动、回收、发布及封盘耗时，为内外层分别留出余量。到期停止并保留失败，不续期、不事后放宽。调整步长或同步频率须说明观察能力变化，重新审阅批次、制品和回执绑定。 |

**60 秒只作旧存储试验的历史基准，今后不将其作为跨宿主的功能要求。** [原实现](../../scripts/cvc5-build-support/block-storage/block_write_evidence.go)仍执行 60 秒工作期限，来宾写入角色与 Mac 实例另有 [90 秒和 100 秒窗口](../records/2026-12-13-ax-b01-g0-block-segmented-v2.md#原宿主与工作期限复核)。本次未指定新秒数，也未改变原容量、首错判据、同步检查或到期拒绝。不得据新规划追认旧超时批次。

[正式构建末尾的 60 秒](#资源记录与终止)仍预留给失联检测、调度、终止和留证。求解进程仍按 128 MiB / 6 秒核定。三项预算分别审阅，互不借用。

### 原方案与盘点记录

[控制面审阅](../records/2026-11-01-cvc5-control-plane-review.md) · [G0 有限盘点](../records/2026-11-01-cvc5-g0-capability-review.md)

原方案随后形成[同一 OrbStack daemon 的一次性非 root 只读诊断](solver-linux-management-channel-minimum-plan.md)，用于有限拓扑读回。诊断启动器后续完成 L3 构建和 L4 离线制品验收，镜像接受与运行权限仍待核定。 [G0 / L5 运行前复核](../records/2026-11-22-linux-channel-g0-l5-preflight.md)

精确镜像和权限的[后续离线核对](../records/2026-11-01-linux-channel-offline-review.md)已取得平台字节链、原始 rootfs 514 项相对树一致、16 包 / 10 配方版本 / 许可声明以及参考内核路径。该审阅发现 BusyBox timeout 直接位于容器 PID 1 时无法提供预期的内部强杀保证。随后形成的启动器保留 PID 1 的监督与回收角色，采集运行在非 PID 1 子进程内。冻结和 daemon 失联时的独立终止仍待核定。

## 结论与直接出口

已完成的 v0.2 是离线阶段 / 链接前材料检查。`phase_rules.check_declarations` 检查 `frozen`、`writers`、`writable_aliases` 和 `control_record_sha256` 等声明，但不观察 OS；`capture_link.py` 的输出位于构建可写目录，属于不可信工具观察。给这些结果外包一层容器命令，不能补出实际冻结或认证捕获。

G0 原盘点未从 OrbStack 取得与同一 Linux 实例绑定的管理入口、私有根与独立终止证据。随后评审了[专用虚拟机与单向 virtio 串行通道](../records/2026-11-22-ax-b01-g0-linux-host-decision.md)。采用此路线时，受信任控制面负责独占保管私有存储、按既定四阶段发布只读输入，以及在 daemon 失联时独立终止整树。

| G0 必需事实 | 取得方式与可审阅出口 | 否定 / 停止条件 |
| --- | --- | --- |
| 精确 Linux 宿主与管理通道 | 在另行授权的宿主检查中绑定内核 / boot、runtime、管理入口、实际 namespace 与 cgroup；只读报告和执行资格分开 | 只能经阻塞中的 daemon 发 kill，或必须新开宽权限宿主服务才能观察；先报告，不自动启动 / 安装 |
| 私有存储、块与 inode 硬限 | 核对候选根所在文件系统、挂载、硬限机制和访问权限，确定唯一后端、实际根身份、硬限单位与留证预留办法 | 只有 named volume、目录扫描、容器可写层大小或事后摘要；需要新增文件系统 / 工具 / 系统配置则停止并另提精确影响 |
| 写别名与管理权限 | 明确哪些主体能取得存储写句柄、挂载卷或控制 daemon；列出排除普通进程写入的机制与真实负例 | 无法排除未受控写别名，或必须把普通同用户进程整体升级为 trusted；不以“名字随机”放行 |
| 资源 / 时间参数 | 给出 PID / inode / 留证 inode 数值、控制面分配及 Δ / J / K / F 上界的依据，再安排负向资格 | 没有数值或依据不启动工具；`jobs=4`、SDK 文件数和文档算式不能代替实际边界 |

G0 不组装 SDK，不执行 compiler / solver；若已有管理通道仍需启动短时检查程序，先精确说明程序、权限、输入、时限、留存和清理再取得授权。G0 的只读能力结果也不能代替下文真实负向矩阵。许可未闭合时，可只使用另经审阅的自有合成材料准备环境资格；本方案不授权运行它们或使用未接受 SDK。

G0 的最小报告只取同一个 Linux 管理上下文中的内核 / boot 身份、`/proc/self/mountinfo`、`/proc/filesystems`、cgroup 控制器 / 目录权限，以及候选存储根的文件系统身份、硬限读回和允许访问主体。不用 Docker inspect 的容器配置替代 Linux 读回，也不扫描用户目录或保留凭据 / 完整环境。盘点既有入口时，缺失入口就报告，创建新环境另行授权。检查建议单次最多 10 分钟、单项最多 8 秒，超时保留失败，不自动重试；只读检查不留下后台进程或临时卷，筛选报告保留。仅这些事实足以判断是否值得进入接线设计；PID / inode 候选数值和时间分配仍须说明依据，后续资格失败就拒绝，不承诺用只读查询测出最坏运行上界。

2026-11-01 的 [G0 盘点](../records/cvc5-control-plane-2026-11-01/g0-observation.json)记录 `orbctl list --format json` 返回 `[]`，Docker 报告总容器数 / 运行数均为 0，已检查的 CLI 帮助没有宿主 shell 入口；未执行默认 `orb`、debug 或创建环境。macOS 原生文件视图存在，官方[文件视图文档](https://docs.orbstack.dev/features/native-files)说明其可读写容器 / 卷；[设置文档](https://docs.orbstack.dev/settings#hide-orbstack-volume)说明 `mount_hide_shared` 只隐藏 Finder 入口。上层目录 `os.access` 结果不构成子文件或普通宿主进程防写证据。此处不宣称平台绝无其他管理通道或任意存储都不可行；只是现有材料不足以放行本候选。

## 宿主基线与权限边界

11 月 1 日只读 `docker context show` / `docker info` 的筛选报告见[原字段留存](../records/cvc5-control-plane-2026-11-01/host-observation.json)。context 为 `orbstack`，daemon ID 为 `ad69e9f6-8215-4c61-96df-1178e1368456`，server `29.8.2`，架构 `aarch64`，内核 `7.2.12-orbstack-00394-gbecdd6130068`，cgroup v2 / cgroupfs；存储驱动为 `overlayfs`，driver type 为 `io.containerd.snapshotter.v1`。它们是 daemon 报告，不是隔离实例读回。内核不同于 10 月 17 日的 `7.2.9-orbstack-00391-g2b298d05fbd4`，旧观察不能认证新实例。镜像、底层文件系统、私有卷、UID 映射和控制通道仍未选定 / 验收。

Docker [卷文档](https://docs.docker.com/engine/storage/volumes/)允许同一卷同时挂入多个容器，并说明挂载会遮盖原目录；因此私有卷名与某一只读视图都不足以建立全局不可写性。[daemon 安全文档](https://docs.docker.com/engine/security/)要求控制 daemon 的主体可信。由此，本方案不能宣称抵御能任意调用该 daemon API 的恶意主体；若目标要求抵御普通同用户进程取得这种权限，G0 必须证实访问隔离，否则停止，不扩大 ADR 0031 的 trusted 集合。

| 主体 | 可持有的能力 | 必须阻断的通道 |
| --- | --- | --- |
| Mac 端客户端 | 绑定 daemon / 完整容器 ID、请求本批阶段、接收有界结果；不持有唯一终止责任 | 名称匹配后操作新同名实例、连接断开后无限续跑、跨系统时间戳直接相减 |
| Linux 控制面 / watchdog | 受审阅身份独占输入 / 发布根 / 外围记录；持有精确 cgroup 目录与终止能力；监督和定时职责留在构建子树外 | 把管理 socket、可写 cgroup、宿主存储句柄、控制状态或自身写权限交给工具；接受任意 shell / 路径请求 |
| 阶段驱动与构建进程 | 已接受映射后的非 root `65532:65532` 候选，空附加组、空 capabilities、no-new-privileges；只得本阶段登记输入与写区 | host PID / mount namespace、网络、daemon socket、credentials、共享缓存、未列 FD、迁移 cgroup、修改监督器或记录 |
| 独立来源复核 | 消费已留存的原字节、阶段和链接记录；重算身份并检查关系 | 仅采信 `success`、复用生产判定函数生成唯一期望、把来源复核称作程序语义独立 checker |

控制面是 ADR 0031 已声明的可信职责，但具体代码、权限和工具仍须接受。其 Linux 运行时拟沿固定 SDK 的 Python `3.11` / 标准库核对，不能继承本机 Python 或未审宿主解释器；若实际管理能力要求额外 binary、FFI 或依赖，G0 先报告精确范围，不自动补入。内核 / runtime / 管理员仍属现有信任，方案不声称防御其恶意伪造。

## 阶段切换与冻结对象

阶段顺序、根路径、原 flags、环境和库重复沿[已核定计划](solver-local-cvc5-phase-plan.md#最小阶段与冻结对象)，不改 `phase_rules.STAGES` 或旧冻结配方。下面是未来控制面的执行顺序，不是新的离线成功状态：

1. **入场与装载。** 先核对 C1、组装差异、精确规则 / 配方 / 原输入和本批资格。控制面独占新建存储根，并在任何工具启动前读回映射、挂载、FD、cgroup 与硬限；不从旧批次恢复缓存。SDK 与 `/recipe` 只读，运行时 `/proc`、设备和允许的环境输入单列。组装仍按原归档扩展属性、路径 / 链接及全树回读要求另行验收。
2. **阶段运行。** 每次仅开放该阶段明确写区；依赖、主编译、最终链接及后处理使用同一批期限与累计资源。主编译恰好一次截获后保留 launcher 78 与 Make / CMake 实际非零退出，截获文件不作外围收据。缺截获、重复截获、先前首错或假 CLI 均停批。
3. **收束与隔离写入口。** 停止提交新工作，取得受管退出结果；确认工作 cgroup `populated=0`，回收受管子进程并关闭流。控制面 / runtime 也必须清点自己保留的写 FD、映射及辅助写入者，撤销生产者的可写挂载 / 入口。冻结 cgroup 不是退出，也不能取消其他主体的 FD。无法确认所有写入者或 I/O 完成就不发布；没有全系统 FD 枚举器时，只能依靠已验收的独占所有权与禁止传递能力，不能自报零计数。
4. **采集与发布。** 在写入口撤销后按根目录句柄进行不跟随链接的全树盘点，记录路径 / 类型 / 模式 / 长度 / 摘要 / 链接 / 硬链接关系及阶段来源，拒绝额外特殊文件或未知变换。控制面以唯一对象身份发布只读根；目录 rename、chmod、`cgroup.freeze` 或某一只读 mount 单独均不是冻结机制。具体后端只有 G0 核定并通过替换 / 写 FD / 映射负例后才可使用。
5. **消费者读回。** 绑定发布根的文件系统 / 挂载 / 根对象身份和清单摘要，验证消费者实际挂载、读写能力、cwd、完整环境与 FD。下一阶段仅接收登记根，不继承生产者的 tmp / HOME / 日志写区。新阶段不得重新打开已发布根的写视图；以事后路径或相同摘要追认对象无效。
6. **最终链接与输出。** 从冻结材料取得原 driver argv，保序重放且不重进 Make。`/work/build/cvc5/bin`、`/work/evidence`、`/work/tmp` 是既有最终链接写区；挂载前按完整输入库存及路径解析检查是否遮盖任何必需输入，未知隐式输入也不能据“清单没有”排除。输入落在这些根内即停批，不改 `-o`、复制漏项或放宽材料规则。链接中新生成的必要输入必须先作稳定性重评，不能借 tmp 豁免。收束后保存 map / 双 trace 和 unstripped ELF，再以只读输入执行 strip 到独立输出。

全阶段输出可保留为证据，但必须分开“可访问集合”“工具使用观察”“实际链接组成”。现在的 `link_materials.check` 没有 map / trace 解析或完整隐式闭包发现能力；真实最终链接之前须完成隐式输入审阅，链接后仍须新增有限的实际组成对账，不能把现有 prelink 结果当成 A6 / E0 通过。

## 精确接线位置

下表是后续修改目标，不是本批已实现的 API；新增模块必须在 G0 成功、范围确认后才建立。实际 OS 能力不得塞入现有纯判定函数。

| 位置 | 保留 / 复用 | 后续限定职责与出口 |
| --- | --- | --- |
| [prepare-cvc5-offline-build.py](../../scripts/prepare-cvc5-offline-build.py)：`checked_plan` / `bind_inputs` | 重核完整配方、版本、原材料与依赖 manifest；所有 readiness=false 保留 | 控制面启动前调用；从同一绑定配方取值，不新造 flags 或资源默认值；实际 manifest 产生后才绑定 |
| [prepare-cvc5-execution-review.py](../../scripts/prepare-cvc5-execution-review.py)：`layout` / `generate` | 虚拟布局、完整路径 / 权限 / 链接拒绝 | 为真实组装提供期望；不在此增加解包或执行模式，实际根仍须独立全树回读 |
| [event_rules.py](../../scripts/cvc5-build-support/event_rules.py)：`DeclaredBuildTrace` | 32 步依赖声明、首错、流 / 预算与时间不续期 | 可核对实际捕获的声明投影；不能认证实例、执行终止或接管另外三个阶段 |
| [phase_rules.py](../../scripts/cvc5-build-support/phase_rules.py)：`check_declarations` | 显式 v0.2 的四阶段关系和未认证范围 | 对真实记录导出的声明再检查；受保护记录另行复核，不修改 `runtime_qualification=False` 的离线语义 |
| [capture_link.py](../../scripts/cvc5-build-support/capture_link.py)：`write_capture` | 截获原参数，不调用 driver，非零退出 | 控制面从被冻结树提取工具观察，结合配置 / link.txt / 实际退出交叉核对；不把构建可写文件改称认证收据 |
| [link_materials.py](../../scripts/cvc5-build-support/link_materials.py)：`RetainedFiles` / `LinkInputs` / `check` | 现有限定语法、材料预算、成员顺序、输出遮盖拒绝 | 只消费稳定留存树；真实 map / trace / ELF 对账另按实际语法审阅，未知输入即停，不先写通用 parser |
| 拟置 `scripts/cvc5-build-support/control_linux.py` | 不调用 solver S/B / W/S 入口 | 固定四阶段协调、单调期限、cgroup 原始读回、流捕获与终止。与 watchdog 职责可同一程序分进程承担，但 watchdog 必须能终止失效驱动；具体权限 / IPC 在 G0 出口冻结 |
| 拟置 `scripts/cvc5-build-support/storage_linux.py` | 复用虚拟布局期望与现有摘要入口 | 只实现 G0 最终选定的一个存储后端、句柄化组装 / 全树回读 / 发布；不留 backend 抽象或自动 fallback |
| 拟置 `scripts/cvc5-build-support/control_mac.py` | 复用现有命令规划的身份 / 不续期约束，不能沿用 simulation 身份 | 精确实例绑定、有限请求与观察接收；Mac 退出或 daemon 请求不响应不影响 Linux 本地截止 / 终止责任 |
| 现有 [F2 FD](../../crates/solver-bootstrap-linux/src/fd.rs) / [setup](../../crates/solver-bootstrap-linux/src/setup.rs) | 用作所有权和“模板不是实例读回”的审阅依据 | 私有 Rust FD token 不能从 Python 导入，也不为复用而公开；构建需要多进程 exec，不修改 solver 两进程或 seccomp 策略 |

后续资格测试放在对应 `scripts/test-cvc5-…` 和独立复核入口，合成程序仅创建明确哨兵、写 FD / 映射或延迟子进程。正式接线不通过修改既有离线 JSON 的 false、scope 或旧方法摘要制造兼容；若需要新私有实际记录，先单独定义版本和拒绝矩阵，不能混入本批文档变更或扩公共 schema。

## 资源、记录与终止

原构建额度保持 4 jobs、8 GiB / swap 0、20 GiB、5,400 s；最后 60 s 用于终止 / 留证，128 MiB 属于 20 GiB 内的最终记录预留。它们仍是未测量候选，不是可用性承诺；solver 的 128 MiB / 6 s 与 pids 2 完全分开。

| 事项 | 有限方案与资格判据 |
| --- | --- |
| 内存与进程 | 同一批父 cgroup 的 hard limit 覆盖控制面 / watchdog、记录器及工作子树；控制职责位于工作子树外的受保护叶，按核定分配留出容量，工作负载不能耗尽监督预留。禁止 cgroup 迁移和新增未登记辅助进程；PID 按线程计数。**具体 PID 总数和监督分配未核定**，不能由 jobs 推出或临时扩容 |
| 块 / inode | 私有存储后端须强制限制全批的块与 inode，覆盖 SDK 组装、原数据副本、冻结树、临时区、日志、控制记录、已删除仍打开文件和实际存储开销。原包在既有留存区只读引用不重新计作新写入；新增副本必须计入。**inode 上限和后端未核定**，不能用 overlay 可写层选项控制卷或把 `du` 当强制限额 |
| 留证预留 | 构建主体不能使用的 128 MiB 与独立 inode 余量须由后端实际保留，所有控制记录开销仍计入全批。日志 / map 是工具可写观察，外围状态位于工具无法读写 / 挂载的控制根；只追加、独占创建并绑定批次和前序记录。摘要链只检测可见改动，不替代存储保护或独立信任源 |
| 时限与 lease | Linux 本地单调期限从批次入场固定；阶段、人工 review、重连都不续期，Mac 不发可无限展期的授权。Δ 为最大检测间隔，J 为调度 / 通信余量，K 为整树终止确认预算，F 为留证预算；须先选值并验证 `Δ + J + K + F ≤ 60 s`。这些上界现未核定，不能以算式声称已验证；失联及暂停 / 恢复也须进入资格 |
| 精确整树终止 | Linux watchdog 持有正确非 threaded 工作 cgroup 的目录身份，失败即 `cgroup.kill`，等待 `populated=0` 并取得受管回收结果；监督和收集继续在树外。控制通道不依赖卡住的 daemon 请求完成。只杀父 PID、容器名或一次 stop 返回不合格；无法确认清空时记录未知残留并封锁新阶段 / 新批 |
| 记录与清理 | 每个实例 / 阶段绑定规则、配方、输入 / 发布根、实际 argv / cwd / 环境 / FD、挂载 / UID / cgroup 读回、原始时间 / 流 / 资源事实、首错和终止观察。先留证再决定清理，默认不删除数据；后续只对列明且复核为本批拥有的实例和对象清理，保留失败与原包，不自动重试 |

内核 [cgroup v2 文档](https://www.kernel.org/doc/html/latest/admin-guide/cgroup-v2.html)定义 PID 计数及整树 kill；[quota 文档](https://www.kernel.org/doc/html/latest/filesystems/quota.html)区分块 / inode 的硬限和软限；Docker [run 文档](https://docs.docker.com/reference/cli/docker/container/run/#set-storage-driver-options-per-container---storage-opt)限定了可写层大小选项的驱动条件。这些接口说明不证明当前 OrbStack 后端具备权限、预留或有界终止能力；本批不套用 overlay2 / XFS 条件给 `overlayfs` snapshotter。

## A3 / A4 / A7 / A8 真实负向矩阵

以下均**未运行**，只是 [A1–A10](solver-local-cvc5-build-provenance-review.md#必需验收矩阵)的执行设计。每例先固定输入、预期和注入点，绑定精确宿主 / 实例 / 根 / 规则及原始结果；正例不替代负例。注入者分别作为普通构建进程、无控制权限的普通宿主进程或明确的故障注入者记录，不用 trusted 管理员能篡改作为“违反既有威胁模型”的结论。独立复核不导入生产判断函数。

| 对应项与注入 | 必须观察到的结果 / 拒绝时点 | 最小留存与清理条件 |
| --- | --- | --- |
| A3 正例：只挂登记 SDK / 输入与新写区 | 工具只访问批准根；读回实例 / 身份 / 挂载 / FD 一致后才放行首命令 | 读回原文和完整布局对照；结束后确认工作树清空进程而非删除文件 |
| A3 负例：已知存在的宿主哨兵、socket、网络端点、额外继承 FD、共享缓存 | 注入前确认目标存在 / 可用，构建主体实际访问失败；意外可达即停批 | 控制侧可达基线、构建侧拒绝 / FD 状态、失败与整树终止；禁止以 ENOENT 单独通过 |
| A4 正例：收束后发布，下一阶段读同一根 | 写入口撤销、全树盘点与消费者身份一致；不继承旧 tmp / HOME | cgroup 退出、写入口所有权、根身份 / 清单与挂载读回 |
| A4 负例：普通宿主并发 rename / 替换，或额外挂载写别名 | 普通主体在生产 / 冻结边界不能改写；若能力已存在则拒绝发布，不能只比较末尾摘要 | 注入主体权限、替换返回、根 / 对象身份；有写别名就停止本候选 |
| A4 负例：继承写 FD / writable mmap、硬链接 / 符号链接逃逸 | 残留写入者未退出不进入盘点；跨根写入口或逃逸被阻断 / 拒绝，不把只读 mount 当撤销 FD | FD / 映射生命周期、关闭 / 回收结果、写入尝试与拒绝时点 |
| A4 / A8 负例：make 退出后延迟子进程、双 fork 或持管道不关闭 | 不因父进程退出发布输入；终止整工作树并拒绝下一阶段 | 主进程退出、后代 / 流事实、kill 和 populated 读回；未知残留保留 |
| A4 / A6 负例：bin / evidence / tmp 写挂载遮盖输入，未知隐式输入 | 挂载前对完整来源 / 链接材料审阅失败即停，不能链接后补文件 | 挂载覆盖关系、实际输入库存、原 argv；保留被冻结原树 |
| A7 正例及负例：外围记录写入；工具改 receipt、伪 success / 截获、截断流 | 工具无法改写控制根；伪观察不得通过独立退出 / 配置核对；缺记录、流超额或截断立即失败 | 原工具流与控制记录分别保存，记录真实非零退出和首错；不把假输出当候选 |
| A8 负例：fork / clone、块 / inode 超额、unlink 后持 FD 写入、并发写入 | 内核硬限拒绝分配；保留原失败并停批；仍能在预留中写完整失败记录 | 限值读回、限制事件、原分配失败 / 使用事实和预留写入；不增限重跑 |
| A8 负例：工作负载耗尽内存、驱动退出、Mac 失联、daemon 不响应、取消 | Linux watchdog 在预先核定期限内独立终止精确工作树；控制记录与首错保留 | 故障注入点、单系统时间轴、控制叶存活、kill / 回收 / populated；daemon 故障恢复后再确认实例，不能凭超时认定已删 |
| A8 / A10 负例：同名实例重建、cgroup 路径替换、时钟 / 样本回退、暂停恢复 | 身份不匹配或未知观察立即拒绝继续；不误杀替代实例，不重置预算，不报清理成功 | 完整实例 ID、cgroup / boot 身份、原始时间及终止指向；未知残留须人工处理后才恢复 |

资格通过只覆盖同一工具 / 内核 / runtime / 存储 / 权限 / 控制面版本与配置。核定范围后若宿主改变，先重新判定受影响项，不能把本次 daemon 报告或旧模板充当新实例资格。

## 投入、维护与本批结束决定

没有可靠历史工时账，本批不回填“已耗费人日”。以下是一人日约 8 小时的人工实施 / 审阅估算，不是 Agent 墙钟时间，也不是新增授权额度：

| 后续工作 | 有限投入与出口 |
| --- | --- |
| G0 宿主 / 唯一存储 / 权限核定 | 建议最多 0.5 人日等效投入到一次“可接线 / 证据不足 / 不可行”的决定；资料不足就列精确缺项交接，不自动扩搜工具链或安装后端 |
| G0 通过后的接线 | 约 2–4 人日，含固定 SDK 组装 / 句柄回读、阶段发布、Linux 监督与 Mac 绑定；未计新增依赖 / 特权宿主服务，出现即停止重估 |
| 真实负向资格 | 约 1.5–3 人日；保留失败，不含无限故障修复或换后端重试 |
| 独立来源复核与交接 | 约 0.5–1 人日；核对实际捕获、阶段关系和拒绝，未出现实际链接材料前不虚构 A6 完成 |

因此原 4–8 人日的接线 / 资格估算仅作上述拆分，另有 G0 最多 0.5 人日建议；整体仍低置信度，不能承诺可完成。进入实施时记录实际投入、新增可信代码规模 / 职责与估算变化，4 人日等效投入到点强制重评。既有产品 runtime 的行数、10 人日和每周维护预算不是本方案余额。新增维护仍由唯一负责人明确承接；任一宿主 / 存储 / 工具变更都触发资格复核，成本未知时不声称原每月 1–2 小时足够。

### 原专用虚拟机的验收记录

2026-11-29，专用身份通过宿主路径预检，完成一次无盘首启。当时 cgroup2 只读。首批 256 MiB 样盘制备后，来宾与宿主核对双分区和整盘摘要通过，但原件实际分配少于逻辑长度 25,247,744 bytes，封盘入口拒绝复制。以下记录仅适用于原实例。 [宿主验收结果](../records/2026-11-29-ax-b01-g0-credential-preflight.md#宿主验收结果) · [单次首启结果](../records/2026-11-29-ax-b01-g0-first-boot-result.md) · [私有存储与独立终止评审](../records/2026-11-29-ax-b01-g0-storage-review.md) · [制备与只读启动输入](../records/2026-11-29-ax-b01-g0-storage-inputs.md) · [样盘入口与本机交付结果](../records/2026-11-29-ax-b01-g0-storage-entry.md#本机受保护交付结果) · [单次制备及封盘失败](../records/2026-11-29-ax-b01-g0-storage-prepare.md)

第二批 `storage-02` 完成受保护交付后，单次制备于 21:18 成功封盘。原件实际分配 243,187,712 bytes，封盘副本满分配 256 MiB。同卷两个 inode 的整盘摘要与来宾制备帧一致，已生成 `prepare.ok`。21:25 新来宾以只读方式挂载两个分区并主动关机，留证分区可用 42,720 个 4 KiB 块和 12,148 个空闲 inode。封盘身份与摘要在读回前后一致，已生成 `read.ok`。随后于 12 月 2 日完成[块与 inode 耗尽、独立留证用例和预算的离线评审](../records/2026-12-02-ax-b01-g0-storage-exhaustion-review.md)。 [分配对照](../records/2026-11-29-ax-b01-g0-storage-allocation.md) · [第二批入口与交付](../records/2026-11-29-ax-b01-g0-storage-02-entry.md) · [单次制备与封盘结果](../records/2026-11-29-ax-b01-g0-storage-02-prepare.md) · [单次只读启动](../records/2026-11-29-ax-b01-g0-storage-02-read.md)

随后 `g0-block-01` 和 `g0-block-timing-01` 各消耗一次 `block-write` 登记。两批均在 60 秒到期时仍有可用块。计时批次剩余 7,473 块，最后一个完整检查点确认 7,168 步，累计耗时的 99.66% 在来宾 `fsync`。首个 `ENOSPC` 与耗尽后的独立只读回查均待验收。分段 v2 只完成离线验证。见[首案回执](../records/2026-12-03-ax-b01-g0-block-01-write.md)、[计时诊断](../records/2026-12-03-ax-b01-g0-block-timing-review.md#停止决定与留存)、[分段试验](../records/2026-12-13-ax-b01-g0-block-segmented-v2.md)和[现行复审条件](#g0-scope)。

无 Poly 候选沿既有 C1 限定接受。环境资格和执行授权齐备后，依次开展 C3 构建、C4 对账与 [E0 本地诊断制品接受](solver-tool-acceptance-plan.md)、C5 的 E4 / E5 运行验收。旧含 Poly 候选仍暂停，见[上游澄清与保留缺口](solver-tool-acceptance-plan.md#来源备选)。沿用原容量、旧四版字节和拒绝、1 MiB 与 solver 资源界限。 [宿主部署与凭据预检](../records/2026-11-22-ax-b01-g0-diskless-host-deployment.md) · [C1 限定接受](../records/2026-11-22-cvc5-no-poly-c1-acceptance.md)

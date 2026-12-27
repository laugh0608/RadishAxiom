# AX-B01 G0 分段步长与私有回执 v2

2026-12-13，在 `dev` 的 `899759f` 基线上完成离线实现与合成验证，代码和测试见 `159e693`。项目所有者同意前 48 MiB 每 16 KiB 同步并检查一次，尾段每 4 KiB 一次，保留 v1。**实际验收暂停。** 本次授权仅覆盖离线工作。未启动 VM、读写样盘、签名、交付或消耗登记。G0 仍为 `evidence-insufficient-stop-before-wiring`，C3 继续受阻。

## 评审决定

全程 4 KiB 与分段写入可以产生[完全相同的 v1 观察](2026-12-03-ax-b01-g0-block-timing-review.md#合成预算与反例)。v2 固定一种分段规则，前段每四块只观察一次，不能声称逐个 4 KiB 块均已同步和检查。工作分区 64 MiB、留证预留 128 MiB、工作进程 60 秒和尾段 4 KiB 首错判据不变。独立 Checker 与 Axiom Evidence 的公开契约没有变化。

| 环节 | v2 绑定与拒绝条件 |
| --- | --- |
| [来宾构建](../../scripts/cvc5-build-support/block-storage/build_inputs.py) | `--block-segmented-v2` 必须与专用批次名 `g0-block-segmented-01` 同用，与计时选项互斥。构建时把批次写入工作进程，随后把批次、输入盘摘要和工作进程成品摘要写入记录器。只读包不含工作进程。 |
| [受限工作进程](../../scripts/cvc5-build-support/block-storage/block_worker_linux.go) | `radishaxiom-private-g0-block-worker-v2` 增加批次与 `observation.completed_steps`。[写入循环](../../scripts/cvc5-build-support/block-storage/block_work_unix.go)只在写足、同步成功、长度和分配扇区核对通过后累计相应步数。短写、前段耗尽或其他首错立即停止，不补写。 |
| [来宾记录器](../../scripts/cvc5-build-support/block-storage/block_write_evidence.go) | 按固定批次核对工作报告版本、批次、步数、完成块数、分配量、首错位置及[既有判据](2026-12-02-ax-b01-g0-storage-exhaustion-review.md#失败回执与独立读回)。`radishaxiom-private-g0-block-exhaustion-v2` 增加 `worker_sha256` 和 `completed_steps`。摘要取自[挂载前实际核对的制品绑定](../../scripts/cvc5-build-support/block-storage/write_block_linux.go)，工作进程无权自行声明摘要。 |
| [宿主构建](../../scripts/cvc5-build-support/block-storage/host/build_entry.py)与[交接](../../scripts/cvc5-build-support/block-storage/host/entry/block_darwin.go) | 从摘要固定的来宾清单核对写入包成员与工作进程绑定，单独固定 Linux 工作进程摘要。交接、外部预期和采集记录均保留该摘要。发布检查比对绑定和两段计数，拒绝重复的顶层字段及混入 v1 的 v2 字段。宿主在申请一次性登记之前拒绝此批次的制备、写入和读回。 |
| [Python 离线读回](../../scripts/cvc5-build-support/block-storage/check_block_exhaustion.py) | 以外部预期批次选择唯一版本，交叉核对预期、采集和发布中的工作进程摘要。严格核对字段、整数类型、计数、首错、分区与读回字节。原始回执和只读串行帧使用同一判定。 |

允许继续核对的 `completed_steps.prefix_16k` 必须恰为 3,072，`tail_4k` 为 0 至 4,095。首错偏移必须等于 `16384 × prefix_16k + 4096 × tail_4k`。即使本步写足后 `fsync` 返回 `ENOSPC`，也不把失败步计入成功步。两段计数来自工作进程，读回可核对其内部一致性，仍信任经审阅的制品、记录器和外部预期来源。单靠这些计数无法独立观测每次系统调用。

普通 v1 和原计时构建仍全程使用 4 KiB。v1 回执不附加 v2 字段，计时批次仍只有诊断写入角色。存储串行信封维持 v1，工作报告、发布回执和串行帧上限分别维持 2,048、8,192 和 16,384 字节。

## 合成验证

macOS arm64、Go 1.26.7、Python 3.14.5。按[离线复核入口](2026-12-03-ax-b01-g0-block-timing-review.md#离线复核入口)运行，两个 Go 包分别通过 20 和 17 项，计时回归通过 4 项，`go vet` 通过，Python 通过 22 项。普通工作进程、计时工作进程、写入、读回、原制备和原读取六个目标均通过 Linux arm64 交叉编译。

- [写入测试](../../scripts/cvc5-build-support/block-storage/block_work_segmented_test.go)用内存夹具驱动同一写入循环。第 5,513 次请求写足后注入同步 `ENOSPC`，成功步分别为 3,072 和 2,440，首错偏移 60,325,888。Go 记录器输出与[共享合成回执](../../scripts/cvc5-build-support/block-storage/testdata/segmented-v2.json)逐字节相同。该文件长 1,146 字节，SHA-256 为 `88c6bfe8a74e420f26c8d2b6c631aed73e31d4acf650215ddd7f916e9f46e308`。其中输入和工作进程使用合成摘要，与下节实际编译的制品分开。
- [宿主回归](../../scripts/cvc5-build-support/block-storage/host/entry/block_darwin_test.go)先复现 v1 接受空值摘要和 v2 接受重复版本的问题，修正后均拒绝。[离线测试](../../scripts/cvc5-build-support/block-storage/test_block_exhaustion.py)遍历尾段全部 4,096 个位置，覆盖 `write` 和 `fsync` 两类首错，8,192 个匹配样例通过，8,192 个偏移错一块的样例被拒绝。
- 另用命令行分别核对原始回执和合成只读串行帧。两条路径均返回上述摘要。改错版本、同时替换采集与发布的摘要、保留总字节数但重分配步数、改错偏移，各自重算回执摘要并同步读回后，两条路径合计 8 个反例均退出 1。

## 离线构建复核

沿用[已核定的 Alpine 输入](2026-12-03-ax-b01-g0-block-boot-inputs.md)和 Xcode `27B52`。输入摘要由 ASCII 文本 `AX-B01 G0 segmented v2 offline input` 无换行计算。两次来宾构建的四个输出长度和 SHA-256 分别一致。核对归档成员、三个静态 Linux arm64 ELF 及加载段中的四项 Go 字符串，工作进程的批次与记录器中的批次、输入摘要、工作进程摘要均匹配。

| 产物 | 字节 | SHA-256 |
| --- | ---: | --- |
| `Image` | 36,306,944 | `a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17` |
| `block-write.cpio.gz` | 4,719,023 | `977d17aa36f4744da2e258897018595e697b1423c0a95c6796c51d07c4a2a620` |
| 包内 `block-worker` | 3,594,445 | `b59aa5e43ab0f3028bdf113a31151071782e6f790a98b8930b90f409b73dcb07` |
| `block-read.cpio.gz` | 2,551,467 | `0bf73c4aad18e2155923b64e811897c41ebb71b34e069aa097ce9f0e9c3bb6f7` |
| 来宾 `build.json` | 7,983 | `c8b2919499718708ae76002c409b206455f9be3dff0fa9b4aa32a9a1a0b3bbad` |

末次宿主清单 SHA-256 为 `e3529bda441d1b6d5616771c01738c0afeab82863bada76beb3add457c564cc8`。三件 Mach-O 均无代码签名加载命令，监督器中可找到七项固定值。未执行制品，临时目录已清理。以下命令在仓库根目录使用新的临时输出目录，仅进行离线构建。

```sh
python3 -I -B scripts/cvc5-build-support/block-storage/build_inputs.py .tmp/g0-v2-offline-guest \
  --block-batch g0-block-segmented-01 --block-segmented-v2 \
  --input-disk-sha256 a485d1bfec615a7cb73498c4f8e91102b2d1eabc3170a2e5fbf9ed1e8a397f38
python3 -I -B scripts/cvc5-build-support/block-storage/host/build_entry.py \
  .tmp/g0-v2-offline-guest .tmp/g0-v2-offline-host \
  --block-inputs-sha256 c8b2919499718708ae76002c409b206455f9be3dff0fa9b4aa32a9a1a0b3bbad
```

## 实际准入评审与暂停决定

2026-12-13 完成只读评审。项目所有者确认暂无可靠记录，已用人工时、下一批可用预算和新增维护承接能力均按未知处理。按[投入与结束条件](../query/solver-local-cvc5-control-plane-plan.md#投入维护与本批结束决定)维持暂停，不申请实际登记。保留离线 v2 和两批旧现场，不重复逐块试验或追加外围诊断。

| 复核项 | 依据与限制 |
| --- | --- |
| 时间 | [首案](2026-12-03-ax-b01-g0-block-01-write.md)与[计时批次](2026-12-03-ax-b01-g0-block-timing-review.md#来宾分项耗时)均在 60 秒到期时仍有可用块。计时检查点只覆盖起始 28 MiB 的 4 KiB 步，未到候选的 48 MiB 切换点。按[合成预算](2026-12-03-ax-b01-g0-block-timing-review.md#合成预算与反例)用 3,072 个前段步和含首错的 2,441 个尾段尝试估算。前段每步 12 ms 时，按原均耗或最慢的 1,024 步区间均耗估算尾段，合计约 57.040 或 57.574 秒。前段改按 13 ms 即使沿用尾段均耗也需 60.112 秒。前段、近耗尽延迟和额外开销缺乏实测，无法保证期限。 |
| 空间与留存 | 本机目标卷当时可用约 365.83 GiB，六个既有目录保留。新制备与写入目录均未创建。按四份 256 MiB 盘、两份 1 MiB 预留、既有制备制品及本轮未签名制品估算，新增约 1.09 GiB。再计两套制品副本及 7 MiB 约为 1.27 GiB。这些是规划情景，实际峰值、签后长度及宿主分配上界均未验收。 |
| 投入与维护 | 相对 `899759f`，12 个非测试脚本和源文件增加 260 行、删除 63 行，涉及工作循环、构建绑定、记录器、宿主及读回。行数和机器运行时间不能折算为人工时。原装置的 10 人日和每周 4 小时不计作 G0 余额，也没有超支结论。 |

有新的具名宿主或耗时依据，且能说明投入上限和维护承接时，再按原容量、同步检查、60 秒期限及目标卷峰值复审。须核对块和 inode 硬限、写别名、冻结、失联独立终止与独立只读回查方案。改变约束由所有者单独评审，实际执行另需单次授权。取得真实块耗尽与回查证据前，C3 继续受阻。实际求解仍按 128 MiB / 6 s 验收。

## 原宿主与工作期限复核

2026-12-13，在 `dev` 的 `20617b5` 基线上复核现有 Mac 与专用 Linux 来宾。**保留分段候选和 60 秒工作期限，实际验收继续暂停。** 该数值来自[块耗尽用例](2026-12-02-ax-b01-g0-storage-exhaustion-review.md#来宾启动与独立发布)的试验预算，可以单独评审。构建批次最后 60 秒另用于[失联检测、调度、整树终止和留证](../query/solver-local-cvc5-control-plane-plan.md#资源记录与终止)，实际求解另受 [128 MiB / 6 s](../adr/0031-local-cvc5-build-provenance-boundary.md) 限制。三项分别验收。

| 写入路径 | 期限如何生效 |
| --- | --- |
| [来宾记录器](../../scripts/cvc5-build-support/block-storage/write_block_linux.go)和[受限工作进程](../../scripts/cvc5-build-support/block-storage/block_worker_linux.go) | 记录器在启动子进程前设 60 秒期限，包含启动、访问探测、写入、报告和回收。子进程在探测后才开始自己的 60 秒协作计时。两者重叠，子进程不能延长父进程的期限。 |
| [来宾 PID 1](../../scripts/cvc5-build-support/block-storage/init_linux.go) | 写入角色从入口起有 90 秒上下文，子进程受剩余时间约束。还须给设备准备、挂载、计数、发布和读盘留时。上下文检查无法强制中断阻塞中的系统调用。 |
| [Mac 实例循环](../../scripts/cvc5-build-support/block-storage/host/storage_run.h)和[监督器](../../scripts/cvc5-build-support/block-storage/host/entry/main_darwin.go) | 写入实例从创建前起须在 100 秒内确认同一实例主动停止及串行 EOF。125 秒闹钟、[130 秒子进程等待](../../scripts/cvc5-build-support/block-storage/host/entry/block_darwin.go)和登记后的 210 / 211 秒外层限制均不延长成功窗口。 |

### 现有计时能支持的判断

重算[首案](2026-12-03-ax-b01-g0-block-01-write-receipt.json)和[计时批次](2026-12-05-ax-b01-g0-block-timing-01-write-receipt.json)各五份内嵌记录的长度与 SHA-256。两次工作进程超时后均被回收，无发布回执。用[计时读取器](../../scripts/cvc5-build-support/block-storage/check_block_timing.py)读取后者的 `block-write.out` 原字节。相邻检查点的 `elapsed_us` 差值中最大为 8,688,032 µs，对应第 5,121–6,144 步，每步均耗 8.48440625 ms。这只覆盖早期 4 KiB 写入。

沿用[首错位置假设](2026-12-03-ax-b01-g0-block-timing-review.md#合成预算与反例)，以该区间均耗估算全部 2,441 次尾段尝试。设前段单步均耗为 `p` 毫秒，记录器窗口内未计入两段的耗时为 `h` 秒，须满足 `3,072 × p / 1,000 + 20.71043565625 + h < 60`。等于截止也拒绝。

| 假设前段每步 | 两段合计 | 60 秒下剩余时间 | 假设改为 65 秒时的剩余时间 |
| --- | ---: | ---: | ---: |
| 12 ms | 57.574 s | 2.426 s | 7.426 s |
| 13 ms | 60.646 s | −0.646 s | 4.354 s |

65 秒只用于比较。多给工作进程 5 秒，若用满则来宾 90 秒窗口留给其他工作的名义时间从 30 秒降至 25 秒。直接改到 90 秒或更长还会受先启动的来宾上下文限制。两个失败批次都没走完成功发布和封盘流程，无法用失败时长推定成功路径余量。

取得新耗时依据并明确投入和维护承接后，复审现有宿主时应分别核对同配置 16 KiB 前段、近耗尽尾段、额外开销和目标卷峰值。若只有工作进程期限不足，且能说明外层窗口仍足够，再由所有者评审具体时限和批次绑定。未变更时限、登记或执行权限。

### 截止边界修正与离线验证

原[写入循环](../../scripts/cvc5-build-support/block-storage/block_work_unix.go)只在每步写前检查取消。内存夹具复现了首个尾段 `write` 或 `fsync` 恰在截止或晚 1 ns 返回 `ENOSPC` 时，循环保留首错但未报告超时。记录器原有独立检查，未观察到实际误发布。修正后在写入、同步和分配检查返回时同时核对取消状态与原截止时间。逾期不推进计数或发起下一操作，已返回的原始首错仍随失败报告保留。记录器在启动前及回收后独立核对期限。此项不提供失联终止资格。

用 `go test -overlay` 仅将 `block_work_unix.go` 映射到 `20617b5` 版本，运行[两项新增测试](../../scripts/cvc5-build-support/block-storage/block_work_unix_test.go)。旧循环在操作中取消的五个用例和到期首错的四个用例上失败，退出 1。同一命令去掉映射后退出 0。虚拟时钟覆盖截止前 1 ns、恰好截止和晚 1 ns，模拟截止通知尚未送达。即使退出码为 2，[携带超时错误的 v1 / v2](../../scripts/cvc5-build-support/block-storage/block_write_evidence_test.go)也拒绝发布。

沿用[离线复核入口](2026-12-03-ax-b01-g0-block-timing-review.md#离线复核入口)，Python 3.14.5。临时复现时先排除了 Go 1.26.7 混用 1.26.3 编译器和旧式计时器通道不支持虚拟时钟的问题。Go 与 GOROOT 统一为 1.26.7，仅在虚拟时钟测试内启用同步计时器通道。两个 Go 包分别通过 22 和 17 项，计时回归 4 项，相关竞态检查三轮。六个 Linux arm64 构建及 `go vet` 通过。Python 22 项和宿主模拟循环 4 项通过。可选宿主计时测试改在成功计步后取消，仅编译和静态检查，未重跑磁盘计时。

沿用[离线构建复核](#离线构建复核)的合成输入重建两次，四份来宾输出逐字节一致。内核不变，以下为修正后的 SHA-256。重核归档、三个 Linux arm64 ELF、七项监督器绑定与三个未签名宿主制品，宿主入口测试仍拒绝 v2 的实际登记。原表保留修正前的构建记录。未执行启动包或宿主制品，临时输出已清理。

| 制品 | SHA-256 |
| --- | --- |
| `block-worker` | `75cbc77be91a49b0089f4ac2cc2c7ac2a16d0ab5798f73d3305797230c0354eb` |
| `block-write.cpio.gz` | `b35470593c48342653d66416df413c2d2ae412f7ff6c75236aa1c73b717f7ed0` |
| `block-read.cpio.gz` | `77a2493f04f12dabe534e7549c5db9723ea29777e3753c062ca49a5ab4f12de5` |
| 来宾 `build.json` | `ca4f9f24b2be59d1bdd989e295e13b1941aa0815dd89644175dae41b53d53f23` |
| 未签名宿主 `build.json` | `c8e4ef2b03ef8f3bee8e314cbd5465c66ceef2d47d77e0bb4b7e1b8a9f332ba4` |

### 计时诊断与耗尽回执的离线核对

2026-12-13，复核上述计算所用的既有材料。只改两个 Python 读取器及其回归测试。来宾、宿主、批次登记、制品和原始回执均未改变。

- **批次角色。** [宿主](../../scripts/cvc5-build-support/block-storage/host/entry/block_darwin.go)只给 `g0-block-timing-01` 计时写入角色，`storage-01` 和 `storage-02` 也没有块耗尽回查角色。旧读取器把三个批次都按普通 v1 处理。将合成预期、采集和发布的批次一起替换并重算摘要，原始字节和串行帧共六案均误接受。[耗尽读取器](../../scripts/cvc5-build-support/block-storage/check_block_exhaustion.py)现从外部预期拒绝这三个批次。
- **留证空间。** [来宾写入入口](../../scripts/cvc5-build-support/block-storage/write_block_linux.go)在启动前为最长 8,192 字节的回执另留两个 4 KiB 块。v1 和 v2 的开始、首错两次计数须相同，且留证区至少有 32,770 个可用块。旧读取器误用了发布后的下限。现已拒绝 32,768 和 32,769 块，恰好 32,770 块可继续核对。[只读挂载](../../scripts/cvc5-build-support/block-storage/read_linux.go)后仍按 32,768 块核对。原字节路径只比对已有材料，挂载时的实测计数来自串行帧。
- **诊断结果。** [记录器](../../scripts/cvc5-build-support/block-storage/block_write_evidence.go)收到非空计时输出就不能发布耗尽回执。[计时读取器](../../scripts/cvc5-build-support/block-storage/check_block_timing.py)要求已回收进程的退出观察为整数 `-1` 至 `255`，文件和目录同步标志均显式为假，无发布正文或发布后计数。退出码 2 也只保留计时诊断。
- **区间耗时。** 原读取器只比较累计值。在[原始帧](2026-12-05-ax-b01-g0-block-timing-01-write-receipt.json)的内存副本中，仅将第 5,120 步的 `elapsed_us` 从 42,158,753 改为 42,150,742。前一检查点至此三项调用共增加 8,521,266 µs，经过时间却只增加 8,515,025 µs。旧入口仍给出计时结果。现按[来宾累计计时方式](../../scripts/cvc5-build-support/block-storage/block_work_timing.go)检查任意两个检查点间的耗时，最多 136 对。每个累计值按微秒截断。分项增量的下界按纳秒取 `max(0, 差值 × 1000 − 999)`，起点为第零步时三项精确为零，无需减 999。三个下界之和不得超过 `经过时间差 × 1000 + 999`。检查非相邻点可以识别多个区间重复使用同一份取整余量。

沿用[离线复核入口](2026-12-03-ax-b01-g0-block-timing-review.md#离线复核入口)。将[计时测试](../../scripts/cvc5-build-support/block-storage/test_block_timing.py)、[耗尽测试](../../scripts/cvc5-build-support/block-storage/test_block_exhaustion.py)和共享 v2 样例分别配对 `20617b5` 与当前读取器，执行 `python3.14 -I -B -m unittest discover -s . -p 'test_block_*.py'`。旧版 30 个反例未拒绝，当前 22 项测试通过。含构建测试共 27 项通过。Go 两包与计时回归分别通过 22、17 和 4 项。

两版命令行读取留存的 1,460 字节原帧，输出逐字节一致。八个检查点与最慢区间结论不变。没有新增 16 KiB、近耗尽或成功收尾耗时观测，G0 维持暂停。

# AX-B01 G0 分段步长与私有回执 v2

2026-12-13，在 `dev` 的 `899759f` 基线上完成离线实现与合成验证，代码和测试见 `159e693`。项目所有者同意前 48 MiB 每 16 KiB 同步并检查一次，尾段每 4 KiB 一次，保留 v1。**实际验收暂停。** 本次授权仅覆盖离线工作。未启动 VM、读写样盘、签名、交付或消耗登记。G0 仍为 `evidence-insufficient-stop-before-wiring`，C3 继续受阻。

## 评审决定

全程 4 KiB 与分段写入可以产生[完全相同的 v1 观察](2026-12-03-ax-b01-g0-block-timing-review.md#合成预算与反例)。v2 固定一种分段规则，前段每四块只观察一次，不能声称逐个 4 KiB 块均已同步和检查。工作分区 64 MiB、留证预留 128 MiB、工作进程 60 秒和尾段 4 KiB 首错判据不变。独立 Checker 与 Axiom Evidence 的公开契约没有变化。

| 环节 | v2 绑定与拒绝条件 |
| --- | --- |
| [来宾构建](../../scripts/cvc5-build-support/g0-storage/build_inputs.py) | `--block-segmented-v2` 必须与专用批次名 `g0-block-segmented-01` 同用，与计时选项互斥。构建时把批次写入工作进程，随后把批次、输入盘摘要和工作进程成品摘要写入记录器。只读包不含工作进程。 |
| [受限工作进程](../../scripts/cvc5-build-support/g0-storage/block_worker_linux.go) | `radishaxiom-private-g0-block-worker-v2` 增加批次与 `observation.completed_steps`。[写入循环](../../scripts/cvc5-build-support/g0-storage/block_work_unix.go)只在写足、同步成功、长度和分配扇区核对通过后累计相应步数。短写、前段耗尽或其他首错立即停止，不补写。 |
| [来宾记录器](../../scripts/cvc5-build-support/g0-storage/block_write_evidence.go) | 按固定批次核对工作报告版本、批次、步数、完成块数、分配量、首错位置及[既有判据](2026-12-02-ax-b01-g0-storage-exhaustion-review.md#失败回执与独立读回)。`radishaxiom-private-g0-block-exhaustion-v2` 增加 `worker_sha256` 和 `completed_steps`。摘要取自[挂载前实际核对的制品绑定](../../scripts/cvc5-build-support/g0-storage/write_block_linux.go)，工作进程无权自行声明摘要。 |
| [宿主构建](../../scripts/cvc5-build-support/g0-storage/host/build_entry.py)与[交接](../../scripts/cvc5-build-support/g0-storage/host/entry/block_darwin.go) | 从摘要固定的来宾清单核对写入包成员与工作进程绑定，单独固定 Linux 工作进程摘要。交接、外部预期和采集记录均保留该摘要。发布检查比对绑定和两段计数，拒绝重复的顶层字段及混入 v1 的 v2 字段。宿主在申请一次性登记之前拒绝此批次的制备、写入和读回。 |
| [Python 离线读回](../../scripts/cvc5-build-support/g0-storage/check_block_exhaustion.py) | 以外部预期批次选择唯一版本，交叉核对预期、采集和发布中的工作进程摘要。严格核对字段、整数类型、计数、首错、分区与读回字节。原始回执和只读串行帧使用同一判定。 |

允许继续核对的 `completed_steps.prefix_16k` 必须恰为 3,072，`tail_4k` 为 0 至 4,095。首错偏移必须等于 `16384 × prefix_16k + 4096 × tail_4k`。即使本步写足后 `fsync` 返回 `ENOSPC`，也不把失败步计入成功步。两段计数来自工作进程，读回可核对其内部一致性，仍信任经审阅的制品、记录器和外部预期来源。单靠这些计数无法独立观测每次系统调用。

普通 v1 和原计时构建仍全程使用 4 KiB。v1 回执不附加 v2 字段，计时批次仍只有诊断写入角色。存储串行信封维持 v1，工作报告、发布回执和串行帧上限分别维持 2,048、8,192 和 16,384 字节。

## 合成验证

macOS arm64、Go 1.26.7、Python 3.14.5。按[离线复核入口](2026-12-03-ax-b01-g0-block-timing-review.md#离线复核入口)运行，两个 Go 包分别通过 20 和 17 项，计时回归通过 4 项，`go vet` 通过，Python 通过 22 项。普通工作进程、计时工作进程、写入、读回、原制备和原读取六个目标均通过 Linux arm64 交叉编译。

- [写入测试](../../scripts/cvc5-build-support/g0-storage/block_work_segmented_test.go)用内存夹具驱动同一写入循环。第 5,513 次请求写足后注入同步 `ENOSPC`，成功步分别为 3,072 和 2,440，首错偏移 60,325,888。Go 记录器输出与[共享合成回执](../../scripts/cvc5-build-support/g0-storage/testdata/segmented-v2.json)逐字节相同。该文件长 1,146 字节，SHA-256 为 `88c6bfe8a74e420f26c8d2b6c631aed73e31d4acf650215ddd7f916e9f46e308`。其中输入和工作进程使用合成摘要，与下节实际编译的制品分开。
- [宿主回归](../../scripts/cvc5-build-support/g0-storage/host/entry/block_darwin_test.go)先复现 v1 接受空值摘要和 v2 接受重复版本的问题，修正后均拒绝。[离线测试](../../scripts/cvc5-build-support/g0-storage/test_block_exhaustion.py)遍历尾段全部 4,096 个位置，覆盖 `write` 和 `fsync` 两类首错，8,192 个匹配样例通过，8,192 个偏移错一块的样例被拒绝。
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
python3 -I -B scripts/cvc5-build-support/g0-storage/build_inputs.py .tmp/g0-v2-offline-guest \
  --block-batch g0-block-segmented-01 --block-segmented-v2 \
  --input-disk-sha256 a485d1bfec615a7cb73498c4f8e91102b2d1eabc3170a2e5fbf9ed1e8a397f38
python3 -I -B scripts/cvc5-build-support/g0-storage/host/build_entry.py \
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

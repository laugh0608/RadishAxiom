# RadishAxiom 已完成顺位与暂停轨道历史归档（2026-12-20）

用途：承接自 [当前状态](../status/current.md) 迁出的已完成顺位验收细节、已暂停运行轨道（G0 / L5 / P7 / Solver）历史取证流水以及 PR #8 / #9 CI 耗时基准，以便 `current.md` 保持精炼。本文为历史与暂停事实记录，不授予任何执行、构建、恢复或发布授权。

## 已完成本机限定顺位细节（2026-12-20 归档）

1. **AX-B04 纸面研究与义务边界（本机限定已完成）。** [`.rax` 工单导出](../research/surface-syntax-examples.md#ax-b04)已分别定位逐行保证和非干扰契约，核对三种写法、三份 IR、完整契约 ID、义务数量、成对输入和只改内部备注的控制对照。`crates/axiom-ir/tests/obligations.rs` 现以回归测试固定四题十二候选的完整义务族数量，并固定 AX-B04 三候选中两类契约的独立目标及错误筛选候选的额外结构义务。`wrong-sensitive-filter` 与 `wrong-sensitive-priority` 的行为差异仍只属于静态读图和夹具推演，未启动前端实现或正式实验。[四题义务族回归记录](../records/2026-12-20-four-benchmark-obligation-family-regression.md)
2. **AX-B01 离线批次交接（本机限定已完成）。** `verification::batch` 现支持单候选 canonical manifest（`axiom-offline-verification-batch` v0.1）、多候选批次级汇总（`axiom-offline-verification-batch-summary` v0.1）及整批独立交接核对（`check_offline_batch_handoff`），并已接入诊断宿主 `StartupDeclarationPlan::from_offline_batch`。汇总固定 IR、P2、单候选清单摘要、结构材料数、请求数、四类本机重放观察计数，且把 `backend_result` 固定为 `missing`。AX-B01 三候选已有正例重建（39 义务 = 12 结构 + 27 待求解请求，25 未违反 / 2 违反）和空批、重复、重排、超限、跨候选错绑、请求/查询/清单/汇总变异拒绝回归。AX-B02 至 AX-B04 的 join、group 和双世界目标仍未进入 query / replay 支持集合，不生成占位清单或汇总。[离线批次记录](../records/2026-12-20-offline-verification-batch.md)
3. **AX-B02 `lookup_join` 具体目标重放 v0.2 与嵌套查找诊断（本机限定已完成）。** 所有者已按 [ADR 0035](../adr/0035-p4-lookup-join-concrete-replay.md) 批准 D1–D4 并冻结 [P4-B v0.2](../query/p4-concrete-target-replay-v0.2.md)。`radishaxiom-ir` 已实现显式 `ReplayProfile::MapFilterJoinV0_2`（`axiom-p4-map-filter-join-replay-v0.2`）、闭合 `join-match` 原因、逐左行可达性、双上游先 `left` 后 `right` 与双行上下文，并与扩展后的独立 Python 解释器逐字节核对 34 组用例（含 AX-B02 三候选 × 七组场景、复合/可选 `pairs`、左键重命名换序、连接内算术越界、双上游故障及诊断边界）及差一预算边界。本机逐行诊断已扩展支持嵌套 `match_option(lookup(...))` 枚举不符（`LookupEnumMismatch`）、缺行与缺关联输入（`MissingReferenceRow`），保持规范观察字节与用量不变并在敏感字段下返回 `Unavailable`；`reduce_witness` 在 `wrong-constant-tier` 基础 4 行上经两轮缩减到 2 行（`C1` + `O1`），在 `wrong-unique-match` 3 行上确认全部必要。既有 v0.1 冻结字节与 `lookup_join` 拒绝、`group` / 聚合拒绝及 `verification::batch` 边界均保持不变。[P4-B v0.2 验收记录](../records/2026-12-20-p4b-lookup-join-validation.md)
4. **AX-B03 `group` 与聚合表达式重放 v0.3（本机限定已完成）。** 所有者已按 [ADR 0036](../adr/0036-p4-group-concrete-replay.md) 批准 G1–G5 并冻结 [P4-B v0.3](../query/p4-concrete-target-replay-v0.3.md)。`radishaxiom-ir` 已实现显式 `ReplayProfile::MapFilterJoinGroupV0_3`（`axiom-p4-map-filter-join-group-replay-v0.3`）、`group` 节点、`group-conservation` 义务、`count_where` / `sum_where` 聚合表达式及 `matched_rows` 聚合越界见证，并与扩展后的独立 Python 解释器逐字节核对 21 组用例（含 AX-B03 三候选 × 五组手算区分输入、聚合越界与兄弟可达性、空 `aggregates`、`sum_where` 条件可达性、复合分组键与容量超限、上游依赖故障），另覆盖 5 组局部守恒/覆盖注入负例与七项差一预算边界。v0.1 / v0.2 冻结边界、v0.3 对 `exists_rows` 与 `noninterference` 的拒绝及 `verification::batch` 边界均保持不变。[P4-B v0.3 验收记录](../records/2026-12-20-p4b-group-validation.md)

双输出缩减已完成本机限定验收：结果仍只属于有限输入上的直接重放和解释，未产生 solver 结果、Evidence 或独立证明，也不声称数学最小性。[12 月 19 日日终回顾](../records/2026-12-19-closeout.md)记录逐笔提交、验证与未覆盖边界。[库存试读](../records/2026-12-19-stock-review.md#维护者体验)已结束，补充背景后的版本仅自动核对。

## 已暂停轨道历史取证流水

### L5 身份读回和日志恢复

- 固定 Docker CLI 29.8.2 在同一批次的临时 Unix socket 上只读查询 daemon ID。匹配的完整 CLI 回执同步后，模拟端点收到本批唯一一次创建；缺失、歧义、截短、不符、超时、CLI 错误和身份回执未完整写入时均观察到零次创建。新版登记可只读恢复完整身份回执，旧版继续按原范围读回。[模拟端点验收](../records/linux-channel-l5-runtime-2026-12-05/lifecycle.md#创建前的端点身份读回)
- 日志恢复从完整回执和结束时间复核 90 秒截止，涵盖移除回执已到但缺席仍未确认的情形，v1/v2 边界回归均通过。[截止读回](../records/linux-channel-l5-runtime-2026-12-05/lifecycle.md#恢复时复核批次截止)
- Mac 交付源通过调用方独立核定的 ELF 和验收回执两项摘要进行只读核对，显式摘要路径已用留存 L4 复跑，实际批次的交付源独占和 daemon 侧挂载仍待确认。[交付源读回](../records/linux-channel-l5-runtime-2026-12-05/host-mounts.md#按指定的-l4-交付读回)
- 真实诊断路径复核结论为**等待**：16 个已签名 APK 和固定镜像的 514 条路径已比对，三个发布索引均绑定平台 manifest，仍缺发布者授权与签署正文，镜像维持 `not-accepted`。六份旧制品回执和文件摘要已重核；F2 修复时钟和清理后 53 项旧来源绑定中有十项字节变化。旧 L4 遇到七项全零 `memory.events` 退出 125，修订版用于 L5 前须重新审阅输入并完成 L3 / L4。真实实例的有效 seccomp、UID 65532 读取 `children`、宿主挂载来源、交付目录独占及真实清理均待核对。[路径裁决](../records/2026-12-08-linux-channel-l5-path-review.md) · [镜像与宿主复核](../records/2026-12-05-linux-channel-l5-execution-review.md) · [采集器版本与交付源](../records/linux-channel-l5-runtime-2026-12-05/host-mounts.md) · [宿主 seccomp](../records/linux-channel-l5-runtime-2026-12-05/host-seccomp.md) · [存储计量边界](../records/linux-channel-l5-runtime-2026-12-05/storage-accounting.md)

### G0 块耗尽验收与分段候选

- `g0-block-timing-01` 的 8 个完整检查点确认至少 7,168 个成功步，最后检查点经 59.248 秒（来宾 `fsync` 占 59.046 秒，99.66%），触及 60 秒期限时仍余 7,473 个可用块。两批写入登记均已消耗，暂存样盘和串行帧已保留。[诊断结果与停止决定](../records/2026-12-03-ax-b01-g0-block-timing-review.md#单次计时-vm-结果2026-12-05) · [原始串行帧回执](../records/2026-12-05-ax-b01-g0-block-timing-01-write-receipt.json)
- `g0-block-segmented-01` 仅作离线候选：私有 v2 前 48 MiB 每步 16 KiB、尾段每步 4 KiB，回执绑定工作进程摘要和两段成功步数，保留全程 4 KiB 的 v1；到期首错保留诊断并拒绝发布。修正后启动包重复构建一致，未签名宿主入口仍在登记前拒绝候选。G0 维持 `evidence-insufficient-stop-before-wiring`，C3 继续受阻。[v2 截止与验证](../records/2026-12-13-ax-b01-g0-block-segmented-v2.md#截止边界修正与离线验证) · [诊断与耗尽读回](../records/2026-12-13-ax-b01-g0-block-segmented-v2.md#计时诊断与耗尽回执的离线核对) · [合成预算与反例](../records/2026-12-03-ax-b01-g0-block-timing-review.md#合成预算与反例) · [退出码复核](../records/2026-12-02-ax-b01-g0-storage-exhaustion-review.md#工作进程退出码复核)

### AX-B01 Evidence v0.2 与 P7 宿主前置

- 本仓离线入口按包外 request 和 batch 摘要读回交接包，后端接受回执须绑定 Evidence 与 IR 原件，15 份固定合成回执保持原判定。资格和实际结果齐备后按 M1 → M2（group）→ M3（旧历史迁移）恢复，P6 保持 `closed / p6-not-evaluated`。[合成回执读回](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#合成交接回执读回) · [后端批次回归](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#后端批次与回执范围回归) · [逐义务覆盖](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#后端回执逐义务覆盖复核) · [原件与结论绑定](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#后端回执的原件与结论绑定) · [M1 阻断与恢复](../records/2026-11-07-ax-b01-evidence-m1-preflight.md#阻断与恢复顺序) · [ADR 0009](../adr/0009-axiom-evidence-v0-drift-and-migration.md)
- Node.js `24.19.0` 官方摘要清单已验签（七条目逐字匹配）；本机 macOS `26A434` 合成探针对三种内存 `rlimit` 均返回 `EINVAL`，P7 选型暂缓。[探针结果与恢复条件](../records/2026-12-08-ax-b01-p7-preflight.md#p7-宿主选型结论)

### Solver 与运行交付历史取证

- 共用证据基线：500 / 500 文件、691,605,464 bytes 已复核，172 包内容及 101 `.dsc` 关联已核对；20 个短时验签容器已退出并删除。C2 已交付离线配方、布局与事件检查（`build_ready=false`）；已核对 4 个 Editline 静态归档的 141 个对象与跨归档符号关系（`libedit.a` → tinfo/libbsd、`libbsd.a` → libmd）。[SDK 输入审阅](../records/2026-10-23-cvc5-c1-input-review.md) · [LibPoly 剩余许可缺口](../records/2026-10-23-libpoly-upstream-clarification-draft.md) · [C1 接受记录](../records/2026-11-22-cvc5-no-poly-c1-acceptance.md) · [静态归档核对](../query/solver-cvc5-no-poly-offline.md#editline-静态归档符号核对)
- 原启用 Poly 候选维持暂停，[历史核对](../records/2026-10-23-libpoly-license-history.md)收敛为整体许可冲突、Polyxx 覆盖与旧 `open_memstream.c` 来源授权三项（[issue #113](https://github.com/SRI-CSL/libpoly/issues/113) 已于 10 月 27 日发送，未设自动轮询）。
- L3 构建与 L4 离线验收已完成：`cf49e07` 真实 v0.2 root 与五份 sidecar 复核通过，观测峰值 120,829,772 bytes；静态 AArch64 ELF 为 6,263,080 bytes（SHA-256 `a888541af00efe30f85ef4222f2914266d864d156045fc28dde90b45caaccbcc`），核对 329 个归档成员与许可材料。失败日志及交付物位于本机忽略的 `.tmp/` 目录。[输入限定信任](../records/2026-11-22-linux-channel-l3-limited-trust.md) · [交付边界](../query/solver-linux-channel-build-and-delivery-plan.md#交付一个只读-runtime-目录)
- AX-B01 专用 Linux AArch64 VM 首启、降组 `[850]`、无盘首启 `boot-report-confirmed` 及第二批样盘 `read.ok` 均已完成；块/inode 硬限、写别名与独立终止仍待验收。[G0 宿主决定](../records/2026-11-22-ax-b01-g0-linux-host-decision.md) · [Alpine 发布验签](../records/2026-11-22-ax-b01-g0-alpine-release-signatures.md) · [无盘首启](../records/2026-11-22-ax-b01-g0-diskless-first-boot.md) · [宿主验收](../records/2026-11-29-ax-b01-g0-credential-preflight.md#宿主验收结果) · [单次首启](../records/2026-11-29-ax-b01-g0-first-boot-result.md) · [样盘读回](../records/2026-11-29-ax-b01-g0-storage-02-read.md)
- L5 514 路径、16 APK 与 10 配方（100/139 SHA-512 匹配）复核记录见 [OCI 签署回执](../records/linux-channel-l5-runtime-2026-12-05/oci-signing.json) · [执行文件复核](../records/linux-channel-l5-runtime-2026-12-05/README.md) · [包来源缺项](../records/2026-12-05-linux-channel-l5-source-review.md#16-个安装包的来源与许可缺项)。
- F2 已完成绝对期限、时钟基线与暂存描述符清理回归（含 pidfd 终止与回收）。[清理回归](../records/2026-11-07-linux-channel-l3-input-acceptance-review.md#f2-暂存描述符的失败记录)
- 暂缓工作与预警线详情：headers/GCC/Binutils 来源状态见[来源状态表](../checker-runtime-guest-source-build-review.md#rust-配方剩余输入状态)；guest/runner 产品化与 8,000 行新增生产 TCB 预警线 / 10 人日合成装置投入 / 每周 4 小时维护预算见[产品化责任](../checker-runtime-productization-dependency-review.md#许可证与维护责任)；备份增量见[日终材料状态](../records/2026-09-16-closeout.md#本机材料与外部影响)；G0 0.5 人日决策上限与 4–8 人日初估见[原计划](../query/solver-local-cvc5-control-plane-plan.md#投入维护与本批结束决定)；C3–C5 顺序见[构建候选计划](../query/solver-cvc5-build-candidate-plan.md#批次占用授权与停止线)。

## PR #8 / PR #9 历史 CI 耗时与基准对照

- [PR #8](https://github.com/laugh0608/RadishAxiom/pull/8)：首跑三项 Darwin Store 用例在 Linux 失败（[失败传播](https://github.com/laugh0608/RadishAxiom/actions/runs/48045162345)），`7477af5` 修正平台断言后四 job 全绿（[通过记录](https://github.com/laugh0608/RadishAxiom/actions/runs/48045967594)，Linux Rust 测试 18 分 25 秒），`50d4703` 合入 `master` 并快进回流 `dev`。
- [PR #9](https://github.com/laugh0608/RadishAxiom/pull/9)：四项检查通过，`2918186` 合入 `master` 并回流 `dev`。原配置下 [Linux amd64 测试任务](https://github.com/laugh0608/RadishAxiom/actions/runs/50448283470/job/155660327602) 耗时 19 分 23 秒（IR 单测 677.42 秒、查询集成测试 369.09 秒）。12 月 19 日仅在测试步骤启用 `CARGO_PROFILE_TEST_OPT_LEVEL=1`（保留全部目标、调试断言、溢出检查与 20 分钟上限）。
- `b717aec` macOS 27.3 arm64 对照（Rust `1.97.1-aarch64-apple-darwin`）：调整前后 609 项通过、1 项显式跳过；IR 单测由 435.41 秒降至 88.24 秒，查询集成由 304.93 秒降至 18.88 秒；空 `CARGO_TARGET_DIR` 总耗时 153.90 秒（含编译 40.69 秒）。
- [12 月 19 日日终回归](../records/2026-12-19-closeout.md#本机验证)（`7a26ac7`）：`--workspace --all-targets` 708 项通过（忽略 2 项显式导出），`--workspace --doc` 3 项通过。
- Linux ARM64 musl 交叉验证命令（测试代码使用目标平台 `c_char`，仅链接未在目标机运行）：

```bash
cargo +1.97.1-aarch64-apple-darwin clippy --workspace --all-targets --target aarch64-unknown-linux-musl --locked --offline -- -D warnings
lld="$(rustc +1.97.1-aarch64-apple-darwin --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin/rust-lld"
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="$lld" cargo +1.97.1-aarch64-apple-darwin test \
  -p radishaxiom-solver-bootstrap-linux --lib --target aarch64-unknown-linux-musl --no-run --locked --offline
```

# RadishAxiom 当前状态

更新日期：2026-12-20（AX-B01 本机分析、离线批次交接、AX-B01–B04 全四题 P4-B 重放与本机诊断/缩减、AX-B04 双世界预览及 P3 `lookup_join` 紧凑查询 v0.1 已本机限定验证；AX-B02/B04 原容量查询尺寸已实测；首题仍缺实际求解结果、完整 Evidence 与独立复核；G0 暂停，C3 受阻，P6 关闭）

用途：日常协作者读取现状、顺位、停止线与验证入口。目标见[开发计划](../development-plan.md)，归属见[能力专题地图](../topics.md)；已完成顺位细节、暂停轨道取证流水与历史 CI 耗时已归档至[2026-12-20 归档](../records/2026-12-20-paused-tracks-archive.md)（更早见[11-01 快照](../records/status-before-planning-alignment-2026-11-01.md)与[09-03 归档](../records/status-through-2026-09-03.md)）。

## 当前阶段与能力边界

项目处于设计到受控实现阶段，首域为有键有限表的确定性纯转换。完整 `raxc` 管线、产品 runtime 与 Agent 收益尚未验收。工具 pin：Rust `1.97.1` / 2024、Go `go1.26.7`、cvc5 `1.3.4`、Node.js `24.19.0`（见[工具登记](../../contracts/toolchain-adapters-v0.1/README.md)与[payload 验收](../../contracts/toolchain-payload-acceptance-v0.1/README.md)）；runtime policy `0.3` 仍为 `specified-not-implemented`，制品见[精确登记](../../contracts/checker-runtime-payloads-v0.1/README.md)。

| 主线 | 已有基线与未关闭范围 | 验收与任务来源 |
| --- | --- | --- |
| 语义与 IR | P1 / P2 内部组件已本机验证；四题十二候选义务族回归固定，AX-B04 保持 `noninterference` 与 `contract-guarantee` 分离；非完整生产阶段 | [语义与义务](../topics.md#semantics-ir) · [义务测试](../../crates/axiom-ir/tests/obligations.rs) |
| 验证管线 | AX-B01 三候选已自动准备 P2、结构推导、P4-A 请求与离线批次交接；P4-B 单世界 v0.1–v0.3 与双世界 `noninterference` v0.1 全部完成独立 Python 交叉验收（覆盖 AX-B01–B04 全部动态目标与本机诊断/缩减）；P3 紧凑查询已按 [ADR 0038](../adr/0038-p3-lookup-join-query-encoding.md) 扩展 `lookup_join` v0.1 并完成独立语义验收（v0.1–v0.5 冻结，AX-B02 原容量 12 份查询 1.16–2.68 MiB 超 1 MiB 硬限，P4-A 暂未接入）；P5 本机生产接受；真实 solver、P6 与完整 P0–P9 待验 | [本地验证计划](../../crates/axiom-ir/README.md#本地验证计划) · [管线来源](../topics.md#verification-pipeline) |
| Evidence / Checker | v0.1 受限离线消费；v0.2 完成合成 AX-B01 全链与五类精确归因独立验收（独立证明数为 0）；真实结果独立复核、M1 与公共读取待完成 | [独立复核](../topics.md#independent-checker) · [ADR 0009](../adr/0009-axiom-evidence-v0-drift-and-migration.md) |
| 运行交付 | **运行准备暂停**：G0 块耗尽触及 60s 期限，C3 受阻；L4 静态启动器已离线验收，L5 真实镜像缺发布者签署（`not-accepted`），P7 本机 `rlimit` 返回 `EINVAL` 暂缓 | [运行与交付](../topics.md#runtime-delivery) · [暂停轨道归档](../records/2026-12-20-paused-tracks-archive.md) |
| 实验评估 | 2×3×4×3（72 trial）预注册完成预检与 48 组 P0/P1 离线装配检查；`execution-lock.json`、真实 adapter、正式模型调用未启动 | [实验来源](../topics.md#evaluation) · [离线装配](../records/2026-12-20-agent-experiment-offline-assembly.md) |

<a id="下一步"></a>

## 近期顺位与恢复条件

2026-12-13 起确定的 AX-B01 本机分析四项及 12-20 批次（AX-B04 义务族边界、AX-B01 离线批次交接、AX-B01–B04 全四题 P4-B 重放与本机诊断/反例缩减、AX-B04 双世界预览与原容量尺寸实测、P3 `lookup_join` 紧凑查询 v0.1 与 AX-B02 原容量实测）均已完成本机限定验收，详见[本机分析说明](../../crates/axiom-ir/README.md#ax-b01-验证结果解释)、[双世界预览记录](../records/2026-12-20-ax-b04-dual-world-preview-and-query-size.md)、[P3 `lookup_join` 验收](../records/2026-12-20-p3-lookup-join-query-validation.md)与[2026-12-20 归档](../records/2026-12-20-paused-tracks-archive.md)。

- **两级验收目标不变**（[2026-11-10 审阅](../axiom-pipeline-first-slice-dependency-review.md#收口顺序与两级出口2026-11-10)）：AX-B01 仍须取得 9 项实际后端结果 + 4 项结构支持，装配完整 Evidence v0.2 并由独立 Checker 复核同一摘要，随后接通完整 P0–P9。本地诊断不产生实际求解记录，不改变 Evidence 五态或 P6 门控（`closed / p6-not-evaluated`）。
- **下阶段 P3 高容量查询表示审阅（已排入顺位）**：基于 `capacity = 100` 实测（AX-B02 `MapFilterJoinV0_1` 12 份查询 1.16–2.68 MiB、AX-B04 `contract-guarantee` 3 份单世界 `query v0.5` ~1.42 MiB 均因键唯一性/匹配二次展开超出 1 MiB 硬限），在不放宽 1 MiB `StdinBytes` 硬限与既有冻结 profile 前提下，起草面向高容量的 `QF_UFLIA` 无二次展开 / 未解释函数（`UF`）索引查询表示窄切片审阅草案，单审等价性、模型解码、版本边界与 AX-B02/B04 原容量尺寸预算。
- **G0 维持暂停，不自动扩张取证**：保留[合成独立复核](../records/2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)与[无 Poly 候选 C1 限定接受](../records/2026-11-22-cvc5-no-poly-c1-acceptance.md)（cvc5 `1.3.4` Linux AArch64 glibc `USE_POLY=OFF`）。仅在有新宿主或时间依据且明确投入上限与维护承接时，再复审 G0（块/inode 硬限、60s 期限、独立终止、只读回查）与 C3–C5 / E0 / E4–E6；L5 与 P7 仅在签署或宿主条件变化时复审。
- **日常开发与后置范围**：语义/编译/契约开发使用本机 macOS；Linux/Windows 兼容留到发布准备期。正式 Agent 实验（须先完成[execution lock 预检](../records/2026-12-20-agent-experiment-execution-lock-preflight.md)）、`.rax` 表面语法前端（[纸面示例](../research/surface-syntax-examples.md)）、通用 guest/runner、headers/GCC/Binutils 补证及 SDK/IDE 均后置；Rattle 按[追踪记录](../research/rattle-tracking.md)每四周复核，不引入依赖。

## 当前停止线与红线

- **求解与隔离边界**：保持既有容量、128 MiB / 6 s 上限与旧 profile 冻结字节；禁止自动增限、开放 native 旁路、启用 root broker / URL boot / warm VM fallback 或以 PID 1 / `USER_NOTIF` 纸面方案宣称硬隔离。
- **Evidence 与五态边界**：P4-A 纯解析不产生 attempt/五态；P4-B `target-not-violated` 不是普遍证明；`accepted-with-trust` 不等于独立 proof；本仓 strict 重建不等于独立 checker；新 IR / P2 / query 不得配给旧 Evidence。
- **制品与授权边界**：Darwin payload 保持 `registered-inactive` / `RequiredNotProven`；来源接受、fetch/install、payload 执行、公共迁移、激活与远程写入分别授权，历史授权不延续；规范、IR / Evidence、被绑定 ADR 与实验原文字节不因整理改动。
- **宿主与容器边界**：需要容器/模拟器时先核对授权、隔离与空间；结束或中止只清理本批资源，保留共享卷、原文件与已有模拟器；暂缓轨道来源缺口（headers / GCC / Binutils / LibPoly）保持阻断。

## 验证入口

仓库级契约、生成一致性与文本检查：

```bash
./scripts/check-repo.sh
```

标准 Linux amd64 PR Rust 命令（macOS 本机将工具链替换为 `1.97.1-aarch64-apple-darwin`；下次 PR 须核对 `OPT_LEVEL=1` 在 Linux 上的编译与测试耗时及 `Candidate Quality` 聚合）：

```bash
cargo +1.97.1-x86_64-unknown-linux-gnu fmt --all --check
cargo +1.97.1-x86_64-unknown-linux-gnu clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-x86_64-unknown-linux-gnu test --workspace --all-targets --locked --offline
```

涉及 Darwin Store / 持久化或进程恢复时，在本机 macOS arm64 复跑原生测试并在 PR 登记宿主与结果（[Darwin 审阅](../checker-runtime-darwin-filesystem-review.md)）：

```bash
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-checker-runtime -p radishaxiom-checker-runtime-darwin-store --all-targets --locked --offline
```

更多文档与历史入口见 [docs/README.md](../README.md)、[ADR 索引](../adr/README.md)与[机器契约索引](../../contracts/README.md)。

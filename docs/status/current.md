---
maintenance: living
---

# RadishAxiom 当前状态

更新日期：2026-12-21

**AX-B02 与 AX-B04 合计 6 个单世界保证目标已完成隔离编码试验。** 原容量 100 的试验查询均低于 1 MiB。B04 两个错误候选在小域内违反总数相同，逐输入可区分。现有 P4-A 配对和拒绝路径保持，索引版本尚未立项。

首题 AX-B01 的首个验收出口仍缺实际后端结果、完整 Evidence 和同摘要独立复核。G0 暂停，C3 受阻，P6 关闭。

[两个出口与里程碑](../development-plan.md#里程碑与完成标准) · [专题归属](../topics.md) · [架构与进度图](../architecture/architecture-map.html) · [四题覆盖](../query/verification-coverage.md) · [历史记录](../records/README.md)

## 当前阶段与能力边界

项目处于设计到受控实现阶段，首域为有键有限表的确定性纯转换。完整 `raxc` 管线、产品 runtime 与 Agent 收益尚未验收。

| 主线 | 已验证范围 | 缺口与限制 |
| --- | --- | --- |
| [语义与 IR](../topics.md#semantics-ir) | P1 / P2 内部组件，四题十二候选[义务族回归](../../crates/axiom-ir/tests/obligations.rs) | B04 的 `noninterference` 与 `contract-guarantee` 分开，组件通过不代表生产管线通过 |
| [验证管线](../topics.md#verification-pipeline) | B01 每候选 13 项义务、4 项结构材料、9 份请求，已做[离线批次交接](../records/2026-12-20-offline-verification-batch.md)和限定 P5 本机接受。四题 P4-B 具体重放、诊断与缩减有本机记录 | B01 的 27 份请求均缺真实结果 |
| [P3 连接查询](../query/verification-coverage.md#j5) | join v0.1 的 J5 已核对容量 2 六组和 B02 容量 3 的二值赋值、定向变异及 13 项预算 | 合法满表与下游超限另按样例核对。P4-A 仍拒绝该 profile |
| [P3 索引试验](../query/high-capacity-index-review.md#完整查询试验) | [B02](../records/2026-12-21-b02-index.md) 三份保证为 248,035–248,308 字节，[B04](../records/2026-12-21-b04-index.md) 三份为 100,221–107,057 字节。容量 2、3 分别核对 50,528,256 与 798,720 次二值赋值，均无双向差异 | 容量 100 仅核对结构和定向样例。新编码还缺 B02 的 9 项和 B04 单世界的 12 项，双世界非干扰另计 |
| [P4-A 配对](../query/uf-pairing-review.md) | [27 项原容量复核](../records/2026-12-21-p4-scalar-worlds.md)中 B04 有 12 项可规划。另做[48 次函数模型投影](../records/2026-12-21-p4-uf-pairing.md) | B02 的 12 项版本不匹配，B04 的 3 项保证超过 stdin 限额。合成函数模型只由离线脚本读取 |
| [Evidence 与 Checker](../topics.md#independent-checker) | v0.1 受限读取，v0.2 有[合成首题独立复核](../records/2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)及五类归因 | 独立证明数为 0，真实 M1 与公共迁移待验 |
| [运行交付](../runtime/README.md) | 无 Poly 的 C1 限定输入接受，旧 L3 构建与 L4 离线验收 | 真实执行资格未取得，runtime policy 0.3 为 `specified-not-implemented`，active 为 0 |
| [实验评估](../experiments/README.md) | 2 × 3 × 4 × 3 共 72 个预注册 trial，48 组 P0/P1 离线装配核对 | 未形成 `execution-lock.json`，未启动真实 adapter 或正式模型调用 |

工具锁定 Rust `1.97.1` / 2024、Go `go1.26.7`、cvc5 `1.3.4`、Node.js `24.19.0`。见[工具登记](../../contracts/toolchain-adapters-v0.1/README.md)、[载荷验收](../../contracts/toolchain-payload-acceptance-v0.1/README.md)和[制品登记](../../contracts/checker-runtime-payloads-v0.1/README.md)。

<a id="下一步"></a>
<a id="接下来的事项"></a>
<a id="近期顺位"></a>
<a id="下次开发顺位"></a>

## 近期顺位与恢复条件

1. **下一项建议隔离核对 B02 三个节点总性目标。** 三份[原查询](../records/2026-12-21-p3-capacity.tsv)均为 1,218,152 字节。沿用原容量、前提和完整标量，检查零匹配、多匹配会否使连接失败，避免把输出值错误计作节点失败。逐目标核对完整 stdin、预算、小域双向判定和错绑，差异或超限即停。后续再验键与容量、双向覆盖和[配对条件](../query/uf-pairing-review.md#立项前的下一步)。暂不扩展双世界、生产 profile、重放来源或执行。
2. **维持两级出口**。上述设计不解除 B01 的运行阻断。按[原依赖审阅](../axiom-pipeline-first-slice-dependency-review.md#收口顺序与两级出口2026-11-10)，先为 `correct` 闭合 9 项实际结果、4 项结构支持及同摘要独立复核，再完成 P0–P9。[E5 / E6](../query/solver-execution-implementation-plan.md#e6-scope)仅是校准与单次诊断。
3. **日常范围**。本机 macOS 推进语义、编译和契约。Linux / Windows 兼容留到发布准备期。通用 guest / runner、headers / GCC / Binutils 补证、SDK / IDE、正式实验与[表面语法前端](../research/surface-syntax-examples.md)后置。[Rattle](../research/rattle-tracking.md)每四周复核，不引入依赖。

<a id="实际验证恢复条件"></a>
<a id="solver-与运行交付"></a>

### 暂停轨道与恢复依据

| 轨道 | 当前事实 | 复审条件 |
| --- | --- | --- |
| [G0 → C3–C5](../records/2026-12-13-ax-b01-g0-block-segmented-v2.md#实际准入评审与暂停决定) | 块耗尽触及 60 s 期限，暂停追加取证。[C1](../records/2026-11-22-cvc5-no-poly-c1-acceptance.md)限 Linux AArch64 glibc、`USE_POLY=OFF` | 新宿主或时间依据、明确投入上限和维护承接后，复核块 / inode 硬限、独立终止、只读回查，再分别审 E0、E4–E6 |
| [L5](../records/2026-12-08-linux-channel-l5-path-review.md) | 真实镜像缺发布者签署，`not-accepted`。旧 L4 后 53 项来源中 10 项已变 | 签署与宿主条件复核，修订版重审输入、重做 L3 / L4 和 Mac 绑定回归。旧制品不沿用 |
| [P7](../records/2026-12-08-ax-b01-p7-preflight.md#p7-宿主选型结论) | 本机三种内存 `rlimit` 均返回 `EINVAL` | 宿主硬限条件变化再审，Node 摘要通过不能替代宿主资格 |

详情见[暂停轨道归档](../records/2026-12-20-paused-tracks-archive.md)。历史授权不延续。

<a id="当前停止线与待决策"></a>

## 当前停止线与红线

- 求解保持原容量、stdin 1 MiB、128 MiB / 6 s。旧规范、ADR、实验、IR / Evidence 与查询绑定字节保持不变。
- P4-A 纯解析不产生 attempt 或五态。P4-B `target-not-violated`、`accepted-with-trust` 与主仓 strict 重建均不等价于独立证明。新 IR / P2 / query 不配旧 Evidence，P6 为 `closed / p6-not-evaluated`。
- 不开放 native 旁路、root broker、URL boot 或 warm VM fallback。PID 1 / `USER_NOTIF` 设计不能代替硬隔离。
- Darwin payload 维持 `registered-inactive` / `RequiredNotProven`。来源接受、fetch/install、执行、公共迁移、激活与远程写入分别授权。headers / GCC / Binutils / LibPoly 缺口保留。
- 使用容器或模拟器前核对授权、隔离与空间，结束后仅清理本批资源。

<a id="验证入口与本次审阅"></a>

## 验证入口

仓库级契约、生成一致性与文本检查：

```bash
./scripts/check-repo.sh
```

本批离线复验见 [J5 四组与复跑命令](../query/verification-coverage.md#j5)、[尺寸与索引试算](../records/2026-12-21-p3-capacity.md#复跑)、[既有 P4-A 探针](../query/high-capacity-model-review.md#离线复验)、[新配对试验](../records/2026-12-21-p4-uf-pairing.md#复跑)、[B02 保证](../records/2026-12-21-b02-index.md#复跑)及[B04 单世界保证](../records/2026-12-21-b04-index.md#复跑)。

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

---
maintenance: living
---

# RadishAxiom 当前状态

更新日期：2026-12-21

**AX-B02 与 AX-B04 合计 6 个单世界保证目标已完成隔离编码试验。** 原容量 100 的试验查询均低于 1 MiB。B04 两个错误候选在小域内违反总数相同，逐输入可区分。现有 P4-A 配对和拒绝路径保持，索引版本尚未立项。

首题 AX-B01 的首个验收出口仍缺实际后端结果、完整 Evidence 和同摘要独立复核。G0 暂停，C3 受阻，P6 关闭。

[两个出口与里程碑](../development-plan.md#里程碑与完成标准) · [专题归属](../topics.md) · [架构与进度图](../architecture/architecture-map.html) · [四题覆盖](../query/verification-coverage.md) · [12 月 21 日交接](../records/2026-12-21-closeout.md) · [历史记录](../records/README.md)

## 当前阶段与能力边界

项目处于设计到受控实现阶段，首域为有键有限表的确定性纯转换。完整 `raxc` 管线、产品 runtime 与 Agent 收益尚未验收。

| 主线 | 已验证范围 | 缺口与限制 |
| --- | --- | --- |
| [语义与 IR](../topics.md#semantics-ir) | P1 / P2 内部组件，四题十二候选[义务族回归](../../crates/axiom-ir/tests/obligations.rs) | B04 的 `noninterference` 与 `contract-guarantee` 分开，组件通过不代表生产管线通过 |
| [验证管线](../topics.md#verification-pipeline) | B01 每候选 13 项义务、4 项结构材料、9 份请求，已做[离线批次交接](../records/2026-12-20-offline-verification-batch.md)和限定 P5 本机接受。四题 P4-B 具体重放、诊断与缩减有本机记录 | B01 的 27 份请求均缺真实结果 |
| [P3 连接查询](../query/verification-coverage.md#j5) | join v0.1 的 J5 已核对容量 2 六组和 B02 容量 3 的二值赋值、定向变异及 13 项预算 | 合法满表与下游超限另按样例核对。P4-A 仍拒绝该 profile |
| [P3 索引试验](../query/high-capacity-index-review.md#完整查询试验) | [B02](../records/2026-12-21-b02-index.md) 三份保证为 248,035–248,308 字节，[B04](../records/2026-12-21-b04-index.md) 三份为 100,221–107,057 字节。合计容量 2 和 3 的二值赋值，B02 核对 50,528,256 次，B04 核对 798,720 次，均无双向差异 | 容量 100 仅核对结构和定向样例。新编码还缺 B02 的 9 项和 B04 单世界的 12 项，双世界非干扰另计 |
| [P4-A 配对](../query/uf-pairing-review.md) | [27 项原容量复核](../records/2026-12-21-p4-scalar-worlds.md)中 B04 有 12 项可规划。另做[48 次函数模型投影](../records/2026-12-21-p4-uf-pairing.md) | B02 的 12 项版本不匹配，B04 的 3 项保证超过 stdin 限额。合成函数模型只由离线脚本读取 |
| [Evidence 与 Checker](../topics.md#independent-checker) | v0.1 受限读取，v0.2 有[合成首题独立复核](../records/2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)及五类归因 | 独立证明数为 0，真实 M1 与公共迁移待验。分仓当前提交另有[源码清单漂移](../records/2026-12-21-closeout.md#checker-source) |
| [运行交付](../runtime/README.md) | 无 Poly 的 C1 限定输入接受，旧 L3 构建与 L4 离线验收 | 真实执行资格未取得，runtime policy 0.3 为 `specified-not-implemented`，active 为 0 |
| [实验评估](../experiments/README.md) | 2 × 3 × 4 × 3 共 72 个预注册 trial，48 组 P0/P1 离线装配核对 | 未形成 `execution-lock.json`，未启动真实 adapter 或正式模型调用 |

工具锁定 Rust `1.97.1` / 2024、Go `go1.26.7`、cvc5 `1.3.4`、Node.js `24.19.0`。见[工具登记](../../contracts/toolchain-adapters-v0.1/README.md)、[载荷验收](../../contracts/toolchain-payload-acceptance-v0.1/README.md)和[制品登记](../../contracts/checker-runtime-payloads-v0.1/README.md)。

<a id="下一步"></a>
<a id="近期顺位与恢复条件"></a>
<a id="近期顺位"></a>
<a id="下次开发顺位"></a>

## 接下来的事项

**主仓下一批只做 AX-B02 三个 `totality` 目标的隔离编码。** [原查询与判定基线](../query/high-capacity-index-review.md#b02-totality)已核对，索引版总性尚未开始。

1. 按候选分别重建原容量 100、全部 801 个自由标量、外键前提和精确 P2 义务。正确与常量错误候选的旧正文摘要相同，互换目标或清单仍须被拒绝。
2. 对容量 2、3 逐输入双向核对。区分零匹配、多匹配造成的节点失败和唯一匹配后的输出值错误。另验合法满表、未活动载荷和单行错连。
3. 逐目标核对完整 stdin、构造预算、恰限与减一拒绝。正文超过 1 MiB、判定不一致或错绑未拒绝时停止扩展并保留差异。其余键与容量、双向覆盖及[配对审查](../query/uf-pairing-review.md#立项前的下一步)顺延，不开放生产 profile、双世界查询、重放来源或执行。

**Checker 交接前另核源码身份。** 在仅含候选树的干净副本中处理[清单多列的 5 项](../records/2026-12-21-closeout.md#checker-source)，复核源码清单和分仓门禁。该差异不阻断主仓的离线试验。真实 AX-B01 交接仍等待同一份 Evidence 和实际结果。

### 近期边界与恢复条件

- **维持两级出口**。上述设计不解除 B01 的运行阻断。按[原依赖审阅](../axiom-pipeline-first-slice-dependency-review.md#收口顺序与两级出口2026-11-10)，先为 `correct` 闭合 9 项实际结果、4 项结构支持及同摘要独立复核，再完成 P0–P9。[E5 / E6](../query/solver-execution-implementation-plan.md#e6-scope)仅是校准与单次诊断。
- **日常范围**。本机 macOS 推进语义、编译和契约。Linux / Windows 兼容留到发布准备期。通用 guest / runner、headers / GCC / Binutils 补证、SDK / IDE、正式实验与[表面语法前端](../research/surface-syntax-examples.md)后置。[Rattle](../research/rattle-tracking.md)每四周复核，不引入依赖。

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

仓库级契约、生成一致性和文本检查与文档回归分别运行。提交范围和资产检查见[仓库治理](../governance/repository-governance.md#提交检查范围)。

```bash
./scripts/check-repo.sh
python3 -B scripts/test-doc-checks.py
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

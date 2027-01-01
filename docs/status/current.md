---
maintenance: living
---

# RadishAxiom 当前状态

更新日期：2027-01-01

[.rax 原型](../../crates/axiom-ir/guides/rax.md)可运行 `./scripts/rax demo greet`。[三题九份 IR 与完整 P2](../records/2026-12-25-rax-examples.md)匹配基线，111 项可定位源码。四题 IR 可定位 144 项，仅订单支持离线批次。表转换冲突需显式加 [`--show-conflict`](../records/2026-12-27-rax-show-conflict.md)。

AX-B01 已核对 [E0 原件绑定](../query/solver-tool-acceptance-plan.md#readback)，[55 组跨仓对照](../records/2026-12-25-ax-b01-launch.md)通过。合格制品和宿主仍缺。

[两个出口与里程碑](../development-plan.md#里程碑与完成标准) · [专题归属](../topics.md) · [架构与进度图](../architecture/architecture-map.html) · [四题覆盖](../query/verification-coverage.md) · [历史记录](../records/README.md)

## 当前阶段与能力边界

[前三阶段](../development-plan.md#language-roadmap)完成，限离线组件与合成验收。[同槽查找](../records/language-engineering/phase-three-04-slot-replay.md#retrospective)不扩围，v0.5 仍超限。首域为有键有限表的确定性纯转换。完整 `raxc`、产品 runtime 和 Agent 收益待验。

| 主线 | 已验证范围 | 缺口与限制 |
| --- | --- | --- |
| [语义与 IR](../topics.md#semantics-ir) | P1 / P2 组件，四题十二候选[义务族回归](../../crates/axiom-ir/tests/obligations.rs) | B04 的 `noninterference` 与 `contract-guarantee` 分开，生产管线待验 |
| [验证管线](../topics.md#verification-pipeline) | B01 每候选 13 项义务，4 项结构、9 份请求。[离线批次](../records/2026-12-20-offline-verification-batch.md)与限定 P5 本机接受。四题 P4-B 重放、诊断与缩减有本机记录 | B01 缺全部 27 项真实结果 |
| [查询与请求](../query/verification-coverage.md#四题矩阵) | B02 的 [J5](../query/verification-coverage.md#j5) 已做小域核对。B04 有 12 项可规划 | P4-A 拒绝 B02 的 join 版本，B04 的 3 项保证超限。B03 分组与 B04 双世界缺对应查询 |
| [隔离索引试验](../query/high-capacity-index-review.md#完整查询试验) | B02 为 12 / 12，B04 为 7 / 15。19 份试验正文在原容量下均小于 1 MiB | 容量 100 仅验结构和定向样例。[函数模型配对](../query/uf-pairing-review.md)未开放 |
| [Evidence 与 Checker](../topics.md#independent-checker) | v0.1 受限读取，v0.2 有[合成首题独立复核](../records/2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)及五类归因。分仓 `c988329` 清单 765 项，旧制品不重绑 | 独立证明数为 0，真实来源、M1 与公共迁移待验 |
| [运行交付](../runtime/README.md) | 无 Poly 的 C1 限定输入接受，旧 L3 构建与 L4 离线验收 | 真实执行资格未取得，runtime policy 0.3 为 `specified-not-implemented`，active 为 0 |
| [实验评估](../experiments/README.md) | 2 × 3 × 4 × 3 共 72 个预注册 trial，48 组 P0/P1 离线装配核对 | 未形成 `execution-lock.json`，未启动真实 adapter 或正式模型调用 |

工具锁定 Rust `1.97.1` / 2024、Go `go1.26.7`、cvc5 `1.3.4`、Node.js `24.19.0`。见[工具登记](../../contracts/toolchain-adapters/v0.1/README.md)、[载荷验收](../../contracts/toolchain-payload-acceptance/v0.1/README.md)和[制品登记](../../contracts/checker-runtime-payloads/v0.1/README.md)。

<a id="下一步"></a>
<a id="近期顺位与恢复条件"></a>
<a id="近期顺位"></a>
<a id="下次开发顺位"></a>

## 接下来的事项

**[普通构建交接已验](../records/language-engineering/phase-four-02-ordinary-build.md)，下一项是[复盘单迁移](../language-engineering-phase-four.md#application)。** Python 仍读终端文本。仅准[私有管道](../../contracts/agent-review-handoff/v0.1/README.md)，[真实来源](../agent-review-real-source-feasibility.md)待授权。

[库存首读](../development-plan.md#agent-装置与人类反馈)暂停于 01。`compare` 的[原保证复核](../records/2026-12-28-original-guarantees.md)默认关闭。入口身份已变，旧批次沿用原版本。

**保留[无 Poly 的 Linux 自建路线](../query/solver-execution-implementation-plan.md#first-exit-review)，G0 后置。** 复审前须取得宿主资料，明确维护人、时间与空间预算及单批投入上限。建议用最多 0.5 人日核定可行性。若输入写保护或失联后独立回收进程树无法确认，C3 仍受阻。未批准探测、重建、构建、改限或执行。

E0 先限本地诊断。实际归档、CLI 和接受记录尚无法计量。[真实批次](../evidence/ax-b01-delivery-plan.md#tool-budget)另审 C1、E0 用途与来源版本。输出观察量和首因待取证。

Checker 用干净树交接。v0.2 后端仅限 `simulation`，单件 1 MiB、合计 8 MiB。[完整 4 MiB 前缀样本](../records/2026-12-24-ax-b01-stdout.md#budget)超总额 1,542,863 字节。[两仓件数准入差异](../evidence/ax-b01-delivery-plan.md#receipt)留待真实入口版本审阅。

### 近期边界与恢复条件

- **[两个出口](../development-plan.md#里程碑与完成标准)仍受阻。** 先核对 `correct` 的 9 项实际结果与 4 项结构支持，完整 Evidence 经同摘要独立复核，再验 P0–P9。[E5 / E6](../query/solver-execution-implementation-plan.md#e6-scope)仅是校准与单次诊断。
- **日常范围**。在 macOS 推进语义、语言设计与工具链。原型限 A 类源码与测试内机器输入，仅用公开合成材料。暂停新增机器语法与机器 CLI，不开放公共格式与核心 IO。公开 `raxc`、语法定稿、SDK / IDE、通用 guest / runner、headers / GCC / Binutils 补证与正式实验后置。Linux / Windows 兼容留到发布准备期。[Rattle](../research/rattle-tracking.md) 与 [Blood](../research/blood-tracking.md) 每四周复核，不引入依赖。

<a id="b04-index-pause"></a>

### AX-B04 索引试验暂停范围

暂停四个 `key-cardinality` 和四个 `row-coverage` 的新增索引试验。[八份旧查询](../records/2026-12-22-architecture-review.md#为什么暂停八个索引目标)均在现有限额内且可规划。保留原表示、既有回归和四题验收范围。若原容量出现可复现的资源或正确性问题，或新配对决策确需这些对照，再按受影响目标复审。记录触发依据、最小验证范围和停止条件，经确认后恢复。

<a id="实际验证恢复条件"></a>
<a id="solver-与运行交付"></a>

### 暂停轨道与恢复依据

| 轨道 | 当前事实 | 复审条件 |
| --- | --- | --- |
| [Linux 构建 G0](../query/solver-local-cvc5-control-plane-plan.md#g0-scope) | 原虚拟机已删除，G0 后置，C3 仍受阻。[旧存储试验的 60 秒](../query/solver-local-cvc5-control-plane-plan.md#g0-budget)仅作历史基准，正式构建仍独立预留 60 秒收尾 | 复审时核定块与 inode 硬限、冻结、独立终止及只读回查 |
| [L5](../records/2026-12-08-linux-channel-l5-path-review.md) | 真实镜像缺发布者签署，`not-accepted`。旧构建 [53 项来源中 13 项已变](../records/2026-12-24-ax-b01-output.md#sources) | 签署与宿主条件复核，修订版重审输入、重做 L3 / L4 和 Mac 绑定回归。旧制品不沿用 |
| [P7](../records/2026-12-08-ax-b01-p7-preflight.md#p7-宿主选型结论) | 本机三种内存 `rlimit` 均返回 `EINVAL` | 宿主硬限条件变化再审，Node 摘要通过不能替代宿主资格 |

详情见[暂停轨道归档](../records/2026-12-20-paused-tracks-archive.md)。历史授权不延续。

<a id="当前停止线与待决策"></a>

## 当前停止线与红线

- 求解保持原容量、stdin 1 MiB、128 MiB / 6 s。旧规范、ADR、实验、IR / Evidence 与查询绑定字节保持不变。
- P4-A 纯解析不产生 attempt 或五态。P4-B `target-not-violated`、`accepted-with-trust` 与主仓 strict 重建均不等价于独立证明。新 IR / P2 / query 不配旧 Evidence，P6 为 `closed / p6-not-evaluated`。
- 不开放 native 旁路、root broker、URL boot 或 warm VM fallback。PID 1 / `USER_NOTIF` 设计不能代替硬隔离。
- Darwin payload 维持 `registered-inactive` / `RequiredNotProven`。来源接受、fetch/install、执行、公共迁移、激活与远程写入分别授权。headers / GCC / Binutils 及旧 Poly 候选缺口保留。
- 使用容器或模拟器前核对授权、隔离与空间，结束后仅清理本批资源。

<a id="验证入口与本次审阅"></a>

## 验证入口

[资产、体量与目录](../governance/repository-governance.md#提交检查范围)

```bash
bash .radish-layout/check.sh --audit
./scripts/check-repo.sh
python3 -B scripts/test-doc-checks.py
```

[离线审阅复跑](../../crates/axiom-ir/guides/offline-review.md#预算与复现) · [订单对照基线](../../crates/axiom-ir/guides/order-results.md#ax-b01-订单修正前后对照) · [既有索引复跑](../records/2026-12-22-b04-totality.md#复跑)

[PR Rust 命令](../records/2026-12-22-pr10-ci.md)在 macOS 换用 `1.97.1-aarch64-apple-darwin`。

```bash
cargo +1.97.1-x86_64-unknown-linux-gnu fmt --all --check
cargo +1.97.1-x86_64-unknown-linux-gnu clippy --workspace --all-targets --all-features --locked --offline -- -D warnings
CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true \
  cargo +1.97.1-x86_64-unknown-linux-gnu test --workspace --all-targets --locked --offline
```

涉及 [Darwin Store](../checker-runtime-darwin-filesystem-review.md)、持久化或进程恢复时，在 macOS arm64 复跑原生测试并在 PR 登记宿主与结果。

```bash
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-checker-runtime -p radishaxiom-checker-runtime-darwin-store --all-targets --locked --offline
```

[文档与历史](../README.md) · [ADR](../adr/README.md) · [机器契约](../../contracts/README.md)

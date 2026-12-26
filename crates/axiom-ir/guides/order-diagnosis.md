---
maintenance: living
---

# AX-B01 逐行诊断、缩减与预览

[组件导航](../README.md) · [当前状态](../../../docs/status/current.md)

要复现某笔订单的失败，先用 [P4-B](verification.md#p4-b-具体目标重放) 检查直接输入，再按同一目标缩减见证。若要阅读完整结果及覆盖范围，可直接查看[订单对照](order-results.md#ax-b01-验证结果解释)。

## AX-B01 本机逐行诊断

以下示例使用同一组[手算输入](../../../scripts/generate-p4b-hand-vectors.py)。[本机验证记录](../../../docs/records/2026-12-13-closeout.md#本机验证)列出了三个候选的结果和未覆盖范围。

在仓库根目录运行以下测试，可查看三个候选的逐行诊断。金额单位为分。测试只用直接输入和测试用重放源码摘要，无需求解器或模型。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --release --locked --offline \
  replay::tests::diagnosis -- --nocapture --test-threads=1
```

| 候选 | 所选 `contract-guarantee` 的观察与定位 |
| --- | --- |
| `correct` | 本次输入未违反保证。测试另从输出表核对 `a` 为 0、`b` 为 15 |
| `wrong-add` | `expression/body/then/some` 中，订单 `a` 的小计 10 减去折扣 10 应为 0，`net_cents` 实际为 20。单独保留 `b` 时应为 15，实际为 25 |
| `wrong-drop-zero` | `expression/body/then/none` 中，按 `order_id = "a"` 查找 `net_orders` 未找到行。没有可报告的实际净额。单独保留 `b` 时未违反保证 |

`row-coverage` 检查实际过滤谓词与转换结果是否一致。丢弃零净额订单的候选忠实执行了错误的谓词，因此在该输入上未违反覆盖义务。要求输出已结算订单 `a` 的是业务保证。

调用 [`replay::diagnose_target`](../src/replay.rs) 时，沿用 `replay_target` 的 profile、`ReplayInput` 和显式 `ReplayLimits`。直接重放传入规范 IR、对应的完整 P2、目标义务 ID、重放源码身份及 `ReplayWorldInput::Provided(world)`。返回的 `DiagnosedReplay.observation` 保留原规范字节、摘要和用量。契约为假时原观察仍指向公式根。另查 [`DiagnosedReplay.diagnosis`](../src/replay/diagnosis.rs) 获取本机解释。

```rust
use radishaxiom_ir::replay::{diagnose_target, ReplayProfile, RowDiagnosis};

let result = diagnose_target(ReplayProfile::MapFilterV0_1, input, limits)?;
match &result.diagnosis {
    RowDiagnosis::Explained(row) => println!("{row}"),
    RowDiagnosis::Unavailable => println!("保证为假，无法定位到具体行"),
    RowDiagnosis::NotApplicable => println!("重放结果为 {:?}", result.observation.outcome()),
}
```

- `Explained` 给出义务、契约、所选分支路径、键和两端表名。`ValueMismatch` 保留减法两端的字段与值、契约要求值和输出实际值。`MissingRow` 报告输出缺行，`UnexpectedRow` 报告[不应出现的键](order-rows.md#未结算订单被错误列出)。`MissingInputKey` 报告[输出键查回输入失败](order-rows.md#双输入下的反例缩减)，键取自实际输出行。[库存值对照](stock-review.md#库存值与遗漏的业务约束)使用 `FieldMismatch` 保留直接比较的输入和输出字段名及各自整数值。可用 `Display` 显示，文本键会转义。
- `Unavailable` 表示保证为假但不能可靠定位。只解释根为 `forall_rows` 的有限形状。从输入按单个文本主键查输出时，支持 `if` 与 `match_option` 中的缺行返回假、仅允许缺席、输出整数字段等于输入整数字段或输入两字段之差。从输出查输入时，仅支持按同名单文本主键直接查找并要求命中。任一记录声明含敏感字段时不提供行详情。
- `NotApplicable` 表示未发生上述保证为假的情形。输入拒绝、前置拒绝、程序或公式故障、未违反及其他目标均以原观察为准。错绑、格式或资源错误沿用 `ReplayError`。

[保证最外层的输出查找](rax.md#保证中的输出查找)还可用本行的其他直接文本字段。`RowViolation.reference` 保留查询字段、实际查找键和命中主键，缺行时区分源输入不存在与被指定筛选节点排除。按当前行主键查找时，此字段为 `None`。可解释的合取用 `conjunct_index` 记录规范子句下标。详见[查找与缩减范围](offline-review.md#replay)。

普通诊断只暂存首个失败行的现场，仍按原顺序检查后续行。[逐目标对照](order-inputs.md#同一程序换输入后的逐目标观察)需要核对整张表时，另按该目标重放，记录成功与失败分支。若后续求值发生故障，保留故障原因。诊断只用剩余预算，`DiagnosedReplay.usage` 包含额外的字段检查、值与文本复制用量。`output_bytes` 仍限制规范观察。诊断阶段超限返回 `ReplayStage::Diagnosis` 资源错误，无部分结果。[Evidence 中止映射](../src/evidence_review/backend/interruption.rs)拒绝把诊断或缩减阶段的本机资源错误记为 P4-B 重放中止。

诊断不写入规范制品，不增加 Evidence 或证明覆盖。[诊断回归](../src/replay/tests_diagnosis.rs)另核对改键、分支、多个目标、拒绝路径、预算边界与改动前的三个观察摘要。

## AX-B01 反例缩减

[`replay::reduce_witness`](../src/replay/reduction.rs) 保留 `original_input` 的原件引用以及 `original` 的完整重放和诊断。只有原诊断为 `Explained` 时才试删。输入拒绝、前置拒绝、故障、没有违反目标或无法定位到行时，沿用原观察，尝试次数为零。

一次 `reduce_witness` 调用按规范输入的接口序和主键序逐行试删一轮。每次都将剩余行作为直接输入，用同一份 IR、完整 P2、义务 ID、生成器和重放预算重新检查输入、所有前置条件和所选目标。只接受完整诊断与原件相同的候选。除契约、路径、表、键和错误类型外，还核对适用的规范子句下标、引用信息、输出字段、按序排列的具名操作数及数值、期望和实际值。[离线报告](../src/verification/explanation/direct.rs)跨轮复核时始终与初始诊断比较。若原输入来自模型，原观察保留已核对的模型绑定，删行后的输入始终使用 `Provided`。

以下示例用三行手算输入的测试预算，`input` 和 `limits` 与上节相同。可用 `check_target_replay` 单独复核缩减后的观察。

```rust
use radishaxiom_ir::replay::{
    ReplayInput, ReplayProfile, ReplayWorldInput, ReductionLimits, check_target_replay, reduce_witness,
};

let profile = ReplayProfile::MapFilterV0_1;
let budget = ReductionLimits { replay: limits, max_attempts: 3, max_candidate_bytes: 32_000 };
let run = reduce_witness(profile, input, budget)?;
if let Some(witness) = &run.reduced {
    let smaller = ReplayInput { world: ReplayWorldInput::Provided(&witness.world), ..input };
    check_target_replay(witness.replay.observation.canonical_bytes(), profile, smaller, limits)?;
    println!("试删 {} 次，移除 {} 行", run.attempts, witness.removed_rows);
}
```

原输入和每个候选各使用一份 `replay` 预算。为缩减而解析原输入和构造全部候选合用另一份，沿用 P4-B 平坦编码。`max_attempts` 与 `max_candidate_bytes` 分别限制整轮试删次数和候选输入的累计规范字节，均包含被拒的尝试。超限、格式错误或错绑均返回 `ReductionError`，不交付中间结果。只有严格减少行数且重放确认的输入才返回 `Some`。一轮结束后无可保留的删除则返回 `None`。本机结果只称[已缩减见证](../../../docs/evidence/axiom-evidence-v0.md#最小性)，不证明最小性，不写入 Evidence。

在[反例缩减测试](../src/replay/tests_reduction.rs)中，两个错误候选依次尝试保留 `[b,c]`、`[a,c]`、`[a]`。第一组无法重现原错误，后两组都能重现。最终只需 `a` 即可重现净额不符或缺行。另加一条要求 `b` 存在的前置条件时，结果保留 `[a,b]`。[紧凑查询重放测试](../src/solver/tests/compact_replay.rs)另用合成材料核对模型来源。两组测试都可离线运行。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --release --locked --offline -- \
  replay::tests::reduction compact_candidates_preserve_full_capacity_pre_and_wrong_replay_distinctions \
  --nocapture --test-threads=1
```

## AX-B01 本地验证预览

运行以下[预览测试](../src/verification/tests.rs)，可查看三个候选在[手算输入](../../../scripts/generate-p4b-hand-vectors.py)上的逐义务清单。直接预览只需要规范 IR v0.2、输入原字节、声明的生成器源码身份和显式预算。测试中的身份只用于本机回归。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --release --locked --offline \
  verification::tests::ax_b01_preview_covers_the_complete_set_without_requests -- --nocapture
```

| 候选 | 结构材料 | 本次输入上的九项后端目标 | 尚缺实际后端结果 |
| --- | --- | --- | --- |
| `correct` | 4 项 | 9 项均未违反 | 9 项 |
| `wrong-add` | 4 项 | 8 项未违反，业务保证要求订单 `a` 净额为 0 分，实际为 20 分 | 9 项 |
| `wrong-drop-zero` | 4 项 | 8 项未违反，业务保证要求的订单 `a` 缺行，`row-coverage` 未违反 | 9 项 |

[`verification::preview_verification`](../src/verification/preview.rs) 与[验证计划](verification.md#本地验证计划)共用 P1 严格读取、完整 P2 和结构推导。每个后端目标以同一输入直接调用 `diagnose_target`。预览按 P2 顺序返回 `steps()`，也可用 `step(id)` 查单项。结构项可查看规范 IR、空效果推导和各输出字段的来源推导。`pending_targets()` 中每一项都缺实际后端结果，包含输入拒绝、前置拒绝或观察到违反的情形。仅含结构项时不执行输入重放。

```rust
use radishaxiom_ir::verification::{PreviewStep, preview_verification};

let preview = preview_verification(ir, world, generator, None, limits)?;
println!("{preview}");
if let Some((target, PreviewStep::Solve(pending))) = preview.step(id) {
    let observation = &pending.replay.observation;
    println!("义务 {}，输入 {}，观察 {}", target.id(), preview.world_digest(), observation.artifact_digest());
}
```

传入 `Some(&plan)` 时，预览先核对同一份 IR、P2 和步骤数，再逐项比对结构原件及请求的版本、源码身份与目标绑定。缺项、多项、重复、错序或跨候选错绑会中止整批，即使查询字节相同也不能替换请求。已有请求只供查看，预览不构造请求、不认证求解器、不产生 Evidence。外部交接仍须由 `check_request_artifacts` 核对请求正文及查询原字节，再由[诊断宿主](../../../docs/query/solver-execution-implementation-plan.md#验证计划与单目标启动声明)按指定身份和预算重建单项目标声明。

`PreviewLimits` 分别指定义务、空效果、字段来源和每次重放的预算。`max_total_artifact_bytes` 累计 IR、P2、输入各一次，以及各项推导和规范观察的字节。借用的已有计划不重复计费。超限、格式错误或不支持的目标均不返回部分清单。用[已缩减见证](#ax-b01-反例缩减)再次预览时，按相同义务 ID 对照，保留各自的输入与观察摘要。

需交接请求和观察原件时，见[离线批次交接](verification.md#离线批次交接)。清单和汇总均保留未取得实际后端结果的标记。

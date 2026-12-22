---
maintenance: living
---

# 从文件查看义务与对照修正

[组件导航](../README.md) · [首批验收条件](../../../docs/development-plan.md#offline-review) · [清单与修正验收](../../../docs/records/2026-12-22-offline-review.md) · [定位验收](../../../docs/records/2026-12-22-language-location.md)

用一个问题试跑。订单 `a` 已结算，折扣恰好等于小计。修改程序后，它是否真的回到了结果表？先列出原候选要满足的条件，再让两个候选处理同一份输入。

## 从仓库根目录运行

仅用本地合成文件。以下命令在同一个 shell 中执行，使用已具备的 Rust 1.97.1，示例宿主为 macOS arm64。构建一次后，可以任意替换文件路径。示例只读指定的普通文件，不按文件名猜测候选，不读取预期结果。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example offline_review --locked --offline
review=target/debug/examples/offline_review
ir=crates/axiom-ir/tests/fixtures/v0.2/migrated
world=crates/axiom-ir/examples/offline_review
"$review" --help
"$review" inspect "$ir/ax-b01-wrong-drop-zero.jcs"
"$review" compare "$ir/ax-b01-wrong-drop-zero.jcs" "$ir/ax-b01-correct.jcs" "$world/orders.world.jcs"
```

`inspect` 严格读取 IR v0.2，用 `VerificationV0_2` 派生整个 P2。开头三种身份分别对应文档域、IR 原件与 P2 原件。每行依次列出序号、种类、义务 ID 和位置。数组下标从 0 起，路径相对于本次规范 IR。节点、契约另列内容 ID，字段同时列输出端口和记录字段位置。跨候选要重新找 ID，不按行号配对。生成清单不赋予验证五态。

`compare` 只接受一份直接输入世界。两侧各用自己的 IR 和完整 P2 调用 [`preview_verification`](../src/verification/preview.rs)，复用同一份世界字节和同一生成器声明，不附请求计划。先看[修正对照](../src/verification/explanation/change.rs)中的前提、保证和实现差异，再看具体键、残余违反和覆盖缺口。

<a id="target"></a>

## 从一项保证找到漏行的位置

使用上面的构建产物和 shell 变量。在 `inspect` 清单或 `compare` 的原始义务中，找到 `contract-guarantee` 对应的完整义务 ID。以下两行查的是相同条文在两份程序中的位置。

```sh
"$review" inspect "$ir/ax-b01-wrong-drop-zero.jcs" --target sha256:45a2792543bcdc7c78a5d43dfc9dd54135bb7c264b2979d2aec1da21eb3b592a
"$review" inspect "$ir/ax-b01-correct.jcs" --target sha256:b4ad73cf180f6a36803686d8b04f1449131f8650314d0d8fb23f0362cb94c759
```

1. **谁必须出现？** 两侧 `/contracts/1/definition/expression` 都从输入 `orders` 逐行检查。`body/then/subject` 用当前订单号查输出，`then/none` 是假。已结算的订单即使净额为 0，也不能消失。
2. **字段属于哪一行？** `bound 0 ← …/then/subject` 指命中后解包的输出行。进入 `then/some` 后，原输入行移到 `bound 1`。`else` 的查键重新从 0 读原订单。每个箭头右侧都是本份 IR 中的来源位置。
3. **谁丢了这行？** 漏零版的输出指向 `/nodes/0`，沿 `source` 回到 `/nodes/2`。其 `predicate/values/1` 排除了折扣等于小计的订单。该谓词没选中 `a`，所以筛选自身的行覆盖可以未违反，业务保证仍会在 `then/none` 失败。修正后的筛选移到 `/nodes/0`，只查结算状态。

`--target` 在本次重建的完整 P2 中精确查找，保留原序号。短前缀、契约 ID、其他候选的目标都被拒绝。节点沿前驱回溯，契约沿引用接口追踪，字段从命名输出回查。文档和程序目标停在对应范围。位置报告不读世界，不判断实际走了哪个分支。具体观察仍查 `compare`。另见[四题与三种候选写法](../../../docs/research/obligation-location.md)。

## 用换输入检验判断

```sh
"$review" compare "$ir/ax-b01-wrong-drop-zero.jcs" "$ir/ax-b01-correct.jcs" "$world/orders-b.world.jcs"
"$review" compare "$ir/ax-b01-wrong-add.jcs" "$ir/ax-b01-correct.jcs" "$world/orders.world.jcs"
"$review" compare "$ir/ax-b01-wrong-add.jcs" "$ir/ax-b01-correct.jcs" "$world/orders-b.world.jcs"
```

| 原候选 | [三行订单](../examples/offline_review/orders.world.jcs) | [只保留 b](../examples/offline_review/orders-b.world.jcs) |
| --- | --- | --- |
| `wrong-drop-zero` | 原先缺 `a`，候选恢复该行，实际净额 0 分 | 没有 `a`，原错未触发，归因未确定 |
| `wrong-add` | 首个错误键 `a` 从 20 分恢复到 0 分 | `b` 从 25 分恢复到 15 分 |

手算规则与整表见[订单对照](order-results.md#ax-b01-订单修正前后对照)。漏行的一侧没有可报金额。恢复值取自候选按同键实际执行的等式。前提收窄或保证削弱须单独审阅。即使本次输入不再违反，也没有判定所有输入都正确。

## 保护字段与辨认错误

公开声明可能使表达式、键名和行值进入报告。`inspect --target` 可展开公开 IR 中的名称和字面量，遇到非公开声明只列结构与依赖。`compare` 任一侧含非公开字段时省略两侧详情。若有独立的[敏感字段要求](stock-review.md#输入字段标签审查)，在 `compare` 的路径之前逐项给出，最多 32 项。以下命令**预期失败**，用公开订单模拟外部要求将订单号列为敏感。

```sh
"$review" compare --require-sensitive orders order_id \
  "$ir/ax-b01-wrong-add.jcs" "$ir/ax-b01-correct.jcs" "$world/orders.world.jcs"
```

两侧都必须声明相应输入端口的该顶层字段为 `sensitive`。重复、未知或漏标在读世界前终止。没有外部要求的字段仍未确定，不能从候选自身推断应有标签。审阅成功不授予披露权限。

- **退出 0** 表示报告生成并写出。重复主键属于输入拒绝，未达到前提、程序求值失败和目标违反分别见观察。不要只看退出码。
- **退出非零** 时看标准错误。先查参数与文件，再查 P1 结构或首个非规范字节、P2 预算或 P4-B 的目标 ID 和原因。检查失败不输出部分成功报告，不修改原件或自动重试。规范文件不带尾换行。
- P4-B 本入口固定 `MapFilterV0_1`。连接、分组和双世界目标须按[各自的支持范围](../../../docs/query/verification-coverage.md#四题矩阵)另查。订单每侧 13 项中有 4 项结构材料、9 项具体观察，仍缺 9 项实际后端结果。示例不执行求解器，不签发 Evidence，也没有新增公共 `raxc` 命令。

## 预算与复现

`--help` 列出[显式预算](../examples/offline_review/limits.rs)和编译时[入口源文件](../examples/offline_review/main.rs)的原始 SHA-256。该声明只标识入口源文件，不能认证构建或完整依赖。每文件与最终报告各限 1 MiB。每侧 IR 至多 100,000 个 JSON 值、128 层，P2 至多 256 项、2 MiB。每侧预览计入的材料至多 16 MiB，重放按目标独立计费，额外逐行诊断受同一组限额约束。

[进程回归](../../../scripts/test-offline-review.py)在临时目录运行[手算向量生成器](../../../scripts/generate-p4b-hand-vectors.py)。三行文件取自 `ax-b01-correct.world.jcs`，同时核对另两个候选的世界原件。单行文件只保留第二行 `b`，保留接口及类型身份，按原规范编码。脚本逐字节复核这两份输入，并按[冻结集合](../../../contracts/ir-derived-obligations-v0.2/sets/)检查四题清单。

```sh
python3 -B scripts/test-offline-review.py target/debug/examples/offline_review
```

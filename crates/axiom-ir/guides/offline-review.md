---
maintenance: living
---

# 从文件查看义务、重放目标与对照修正

[组件导航](../README.md) · [首批验收条件](../../../docs/development-plan.md#offline-review) · [清单与修正验收](../../../docs/records/2026-12-22-offline-review.md) · [定位验收](../../../docs/records/2026-12-22-language-location.md)

用一个问题试跑。订单 `a` 已结算，折扣恰好等于小计。修改程序后，它是否真的回到了结果表？先列出原候选要满足的条件，再让两个候选处理同一份输入。

## 从仓库根目录运行

仅用本地合成文件。以下命令在同一个 shell 中执行，使用已具备的 Rust 1.97.1，示例宿主为 macOS arm64。构建一次后，可以任意替换文件路径。示例只读指定的普通文件，不按文件名猜测候选，不读取预期结果。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example offline_review --locked --offline
review="${CARGO_TARGET_DIR:-target}/debug/examples/offline_review"
ir=crates/axiom-ir/tests/fixtures/v0.2/migrated
world=crates/axiom-ir/examples/offline_review
"$review" --help
"$review" inspect "$ir/ax-b01-wrong-drop-zero.jcs"
"$review" compare "$ir/ax-b01-wrong-drop-zero.jcs" "$ir/ax-b01-correct.jcs" "$world/orders.world.jcs"
```

`inspect` 严格读取 IR v0.2，用 `VerificationV0_2` 派生整个 P2。开头三种身份分别对应文档域、IR 原件与 P2 原件。每行依次列出序号、种类、义务 ID 和位置。数组下标从 0 起，路径相对于本次规范 IR。节点、契约另列内容 ID，字段同时列输出端口和记录字段位置。跨候选要重新找 ID，不按行号配对。生成清单不赋予验证五态。

`compare` 只接受一份直接输入世界。两侧各用自己的 IR 和完整 P2 [生成预览](../src/verification/preview.rs)，复用同一份世界字节和同一生成器声明，不附请求计划。先看[修正对照](../src/verification/explanation/change.rs)中的前提、保证和实现差异，再看具体键、残余违反和覆盖缺口。

“转换定义”列出静态节点。对公开输入，若某侧发生前提拒绝，摘要单列该侧首个拒绝前提 ID 和原因。条件为假与前提求值故障都令本次重放停在转换之前。此时“违反 0”不能说明实现已修复。IR 原件没有源码区间，需要定位具体条件时用同一份源码和输入运行 [`rax run`](rax.md#排练单为什么被排除)。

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

`--target` 在本次重建的完整 P2 中精确查找，保留原序号。短前缀、契约 ID、其他候选的目标都被拒绝。节点沿前驱回溯，契约沿引用接口追踪，字段从命名输出回查。文档和程序目标停在对应范围。位置报告不读世界，不判断实际走了哪个分支。具体观察查 `replay`，订单修正对照查 `compare`。另见[四题与三种候选写法](../../../docs/research/obligation-location.md)。

<a id="replay"></a>

## 用同一目标重放与缩减

每笔订单恰好连到一位客户，能说明客户等级一定正确吗？使用上面的 `review`、`ir` 变量。下面的[连接](../../../scripts/generate-p4b-join-vectors.py)与[分组](../../../scripts/generate-p4b-group-vectors.py)生成器只在临时目录准备合成材料。工具只读显式指定的 IR 和世界。示例所选种类各有一项，若清单中同类有多项，按主体位置选定一项并复制完整 ID。

```sh
cases=$(mktemp -d)
python3 -B scripts/generate-p4b-join-vectors.py "$cases/join"
python3 -B scripts/generate-p4b-group-vectors.py "$cases/group"
join_profile=axiom-p4-map-filter-join-replay-v0.2
region="$ir/ax-b02-wrong-region-join.jcs"
base="$cases/join/ax-b02-wrong-region-join-base.world.jcs"
unique="$cases/join/ax-b02-wrong-region-join-wrong-unique-match.world.jcs"
goal=$("$review" inspect "$region" | awk '$2 == "contract-guarantee" {print $3}')
coverage=$("$review" inspect "$region" | awk '$2 == "row-coverage" {print $3}')
"$review" inspect "$region" --target "$goal"
"$review" replay "$region" "$base" --profile "$join_profile" --target "$goal"
"$review" replay "$region" "$base" --profile "$join_profile" --target "$coverage"
"$review" replay "$region" "$unique" --profile "$join_profile" --target "$coverage"
"$review" replay "$region" "$unique" --profile "$join_profile" --target "$goal" --reduce
```

- 两位客户都在同区时，O1 匹配两行，程序求值失败。行覆盖报告含 `ready=false`，表示关系检查不适用。
- 换为唯一错连，覆盖已就绪且未违反。O1 的客户编号指向 C1，按地区却连到 C2。保证报告显示应为 `gold`、实际为 `silver`。三行均须保留才能维持同一诊断。

换一个实现后重新取 ID。等级常量候选用同一份四行输入，先删 O2，再删 C2，最终保留 C1 与 O1。

```sh
constant="$ir/ax-b02-wrong-constant-tier.jcs"
goal=$("$review" inspect "$constant" | awk '$2 == "contract-guarantee" {print $3}')
"$review" replay "$constant" "$base" --profile "$join_profile" --target "$goal" --reduce
```

汇总候选在分组前把每笔用量改成 1。分别查看节点守恒与原始事件的业务保证。

```sh
group_profile=axiom-p4-map-filter-join-group-replay-v0.3
unit="$ir/ax-b03-wrong-unit-sum.jcs"
events="$cases/group/ax-b03-wrong-unit-sum-base.world.jcs"
direct=$("$review" inspect "$unit" | awk '$2 == "group-conservation" {print $3}')
goal=$("$review" inspect "$unit" | awk '$2 == "contract-guarantee" {print $3}')
"$review" replay "$unit" "$events" --profile "$group_profile" --target "$direct"
"$review" inspect "$unit" --target "$goal"
"$review" replay "$unit" "$events" --profile "$group_profile" --target "$goal" --reduce
```

守恒只检查分组的直接来源。定位报告显示上游映射写入常量 1，保证按原事件求和。A1 的两笔用量为 4 和 6，实际合计 2，缩减后仍保留 E1、E2。改用 `unit-one-only` 时原错未触发。

**读缩减报告。** [单目标说明](../src/verification/explanation/direct.rs)先列原始观察和可用的逐行诊断。前提拒绝时，若所有字段均公开，报告列出首个拒绝前提的契约 ID 和原因，转换与保证均未执行。`--reduce` 仅对全公开且有逐行诊断的保证违例按确定顺序尝试删行，直至一整轮无可删行。保留原文件，用相同版本、IR、P2、目标及生成器重放缩减输入，核对原诊断与缩减观察。没有全局最小性声明。报告中的观察 JSON 只展示 `result`，观察摘要对应完整观察原件。单行 JSON 对控制字符另作转义，另存输入须按规范重新编码并核对输入摘要。

合取中的 `values[i]` 按规范顺序从 0 计数，源码书写顺序可能不同。同一目标下，即使键、字段和两侧值相同，改由另一条子句失败也不能接受这次删行。[分组与排练单回归](../../../docs/records/2026-12-26-reduction-equality.md)给出了例子。排练单混入嵌套查找或声明非公开字段时，不显示行详情，也不试删。

[保证最外层的同键输出查找](../../../docs/records/2026-12-26-output-lookup.md)可区分 `none/value` 缺行、`some/value` 意外命中和 `some/eq` 单条减法比较失败。逐轮核对完整义务、契约、路径、输入输出端口、键及失败详情。比较失败还须保留输出字段、减法操作数的名称与顺序、各自的值、期望和实际值。源码合并导致位置有歧义时，`rax run` 只标保证，离线缩减仍用规范逐行诊断。

[按其他直接文本字段查输出](../../../docs/records/2026-12-26-output-reference.md)限公开输入输出、同名单文本主键、同源保键 `map` 或 `filter → map`。例如 A 通过 `ref` 查 B，每次试删和末轮复核还要核对 `ref`、实际查找键 B、命中的输出主键或缺行原因。删掉被筛掉的 B 会把原因改成输入中没有 B，这次删除会被拒绝。保留 A 和 B 仍可能不够，前面已通过的行也可能依赖第三行。

命中分支规范化后仍有多条直接整数减法等式时，按本行主键查询限直接 `map`。按其他直接文本字段查询支持上述两种保键路径，要求缺行分支为假。只有命中后比较失败才扩展缩减。多式未命中、混合条件和嵌套查找不在本次范围。

离线报告中的 `values[i]` 只在同一规范目标内有意义。用原来的 `.rax` 和缩减输入重放才能核对原文左右值。审阅候选时重建新目标，并同时检查原输入。[班次对照](../../../docs/records/2026-12-27-reference-repair.md#trips)中，只用缩减后的 AB 无法发现 C 的提醒时刻错了 4 分钟。

同一个被查键可能收到多行要求。用原输入逐字段核对，再判断具体输出错在何处。[班次的八个子集](../../../docs/records/2026-12-27-reference-consistency.md#subsets)中，缩减保留了 A 查 B 的检票首错，却删掉了与 A 的提醒要求冲突的 C。[冲突复核试验](../../../docs/records/2026-12-27-reference-conflict.md)另选 A 和 C，删去 B 后仍能核对两条要求，但原首错已无法重放。

[同一行的不同等式](../../../docs/records/2026-12-27-reference-requirements.md)也可能冲突。逐项记下两侧的输入行键和规范子句。即使删行顺序与末轮输入相同，两条要求的来源也可能不同。[首对冲突](../../../docs/records/2026-12-27-reference-first.md#order)可能出现在另一个字段，缺行时也可能仍在。[双方定位](../../../docs/records/2026-12-27-reference-locations.md)与[同次预览试验](../../../docs/records/2026-12-27-reference-preview.md)已核对不同来源。两行可以共用同一段等式，换边时按各行的减法计算要求值。`--reduce` 仍只保留所选失败。

[受限规范冲突检查](../../../docs/records/2026-12-27-reference-internal.md)已接入带源码的本机预览内部。两条减法要求即使在缺行时也可能互相矛盾。要查看提示，请在原输入上使用带源码的 [`rax run SOURCE --show-conflict WORLD`](rax.md#show-conflict)。离线 IR 重放和删行不附带提示。缩减只保留原执行失败，删掉某行可能同时消除冲突。不能从终端未显示冲突推断规范相容。

[班次候选对照](../../../docs/records/2026-12-27-reference-changes.md)中，收紧前提会排除原输入，削弱保证会让错误时刻通过。对照时先核对两份契约和输入是否仍被接受，再用原要求检查新输出。当前 `offline_review compare` 列出两侧结构变化和各自的观察。即使候选没有违反自己的保证，也要看它是否删去了原来的等式。

<a id="original-guarantees"></a>

### 候选通过自己的保证后，原保证还成立吗？

给 `compare` 加一次 `--check-original-guarantees`，放在文件名前，可与 `--require-sensitive INPUT FIELD` 交错使用。默认关闭。沿用开头的订单文件。

```sh
"$review" compare --check-original-guarantees "$ir/ax-b01-wrong-add.jcs" "$ir/ax-b01-correct.jcs" "$world/orders.world.jcs"
```

先看完整主报告。附加段从“用原保证复核本次候选输出”开始，标明取表的候选目标和观察，再按原 P2 顺序列出各项原保证。本次输出可能满足、违反某项原保证，也可能因原公式求值失败而无法判断。候选保证自身的公式故障另列。成立仅限本次输入，不能据此认定契约等价或全域修复。

**没有附加段时，原保证的复核结论不可用。** 例如前提排除了输入、两侧接口或类型不一致、存在非公开字段、缺少完整表或保证目标、身份无法核对或额外预算不足。外部要求发现漏标时仍在读取世界前拒绝。退出 0 仅表示审阅命令完成。

[接入记录](../../../docs/records/2026-12-28-original-guarantees.md)说明跨版本差异。[对照脚本](../../../scripts/test-reference-changes.py)另有 `--check-rust-reports`，只供回归使用。

<a id="pair"></a>

## 比较两个世界的工单导出

公开输入不变，只改敏感字段，导出结果会变吗？沿用仓根的 `review`、`ir` 变量。[生成器](../../../scripts/generate-p4b-noninterference-vectors.py)在临时目录准备合成输入对。以下每个候选只有一个 `noninterference` 目标，换候选须重新取 ID。左右文件顺序决定方向。

```sh
pairs=$(mktemp -d)
python3 -B scripts/generate-p4b-noninterference-vectors.py "$pairs"
pair_profile=axiom-p4-noninterference-replay-v0.1
for variant in correct wrong-sensitive-filter wrong-sensitive-priority
do
  ticket="$ir/ax-b04-$variant.jcs"
  goal=$("$review" inspect "$ticket" | awk '$2 == "noninterference" {print $3}')
  for scenario in base-boundary base-note-only public-priority-diff
  do
    pair="$pairs/ax-b04-$variant-$scenario"
    printf '%s %s\n' "$variant" "$scenario"
    "$review" replay --require-sensitive tickets contact_email \
      --require-sensitive tickets internal_note "$ticket" \
      "$pair.left.world.jcs" "$pair.right.world.jcs" \
      --profile "$pair_profile" --target "$goal" --reduce
  done
done
```

1. **先看双世界结论。** `base-boundary` 改邮箱与备注。正确候选未触发违例。错误筛选让一行仅在左侧出现（`row-presence-mismatch`），错误优先级使同键输出值不同（`field-value-mismatch`）。两例均可同步删除一对无关行。
2. **再看左右保证。** `base-note-only` 仅改备注，三份候选均未出现非干扰违例。但错误筛选在两侧都漏行，两侧 `contract-guarantee` 都违反。每侧观察按单世界 v0.3 对原始输入分别重放。
3. **辨认拒绝。** `public-priority-diff` 改动了公开输入，返回 `pair-not-public-equivalent`。输入或前提拒绝另列左右侧。这些情况都停在输出比较之前。若两侧程序都求值失败，`program_ok=false` 表示终止情况相同，没有成功输出可比。

双世界报告隐藏字段名、行键及取值。`values_redacted` 描述规范观察的脱敏情况。即使为 `false`，终端仍省略取值。双世界 `--reduce` 只对该非干扰违例同步扫描一轮，保留原文件，列出缩减输入对摘要。复核要求原目标下的规范结果字节不变，并重新核对缩减观察原件。见[本机验收](../../../docs/records/2026-12-23-pair-replay.md)。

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

<a id="batch"></a>

## 准备和复核订单离线批次

`batch` 按规范 IR 原字节识别一至三个不同的 AX-B01 候选，共用一个输入世界，分别准备[计划与预览](verification.md#离线批次交接)。先看报告，再导出清单与汇总，从文件复核。

```sh
orders="$world/orders.world.jcs"
good="$ir/ax-b01-correct.jcs"
add="$ir/ax-b01-wrong-add.jcs"
drop="$ir/ax-b01-wrong-drop-zero.jcs"
"$review" batch "$orders" "$good" "$add" "$drop"
(
  set -e
  batch_dir=$(mktemp -d)
  printf '批次目录  %s\n' "$batch_dir"
  for variant in correct wrong-add wrong-drop-zero
  do
    "$review" batch "$orders" "$ir/ax-b01-$variant.jcs" --manifest > "$batch_dir/$variant.jcs"
  done
  "$review" batch "$orders" "$good" "$add" "$drop" --summary > "$batch_dir/summary.jcs"
  "$review" batch "$orders" "$good" "$add" "$drop" --check "$batch_dir/summary.jcs" \
    "$batch_dir/correct.jcs" "$batch_dir/wrong-add.jcs" "$batch_dir/wrong-drop-zero.jcs"
)
```

三行订单上有 12 项结构材料、27 份请求。重放 25 项未违反，错加和漏零各违反一项保证，用完整 ID 回查 `inspect --target`。工具身份为合成声明，27 项均缺实际结果（`backend_result=missing`）。

`--check` 按 IR 顺序逐字节核对清单及汇总，不导入外部请求或查询正文。换输入沿用旧清单或给汇总追加换行均会失败。见[本机记录](../../../docs/records/2026-12-23-order-batch.md)。

<a id="stock"></a>

## 换成库存案例，检查保证是否变弱

要求每件在售商品都出现在目录中，包括库存为零的商品。沿用开头的 `review`，用同一行 `A / listed / 0` 对照三个改动。命令只需要仓内示例和[合成文件生成器](../../../scripts/generate-p4b-hand-vectors.py)。

```sh
stock=$(mktemp -d)
python3 -B scripts/generate-p4b-hand-vectors.py --stock-only "$stock"
original="$stock/stock-baseline.ir.jcs"
zero="$stock/stock-baseline.world.jcs"
for variant in fixed narrow weak
do
  "$review" compare --check-original-guarantees "$original" "$stock/stock-$variant.ir.jcs" "$zero"
done
goal=$("$review" inspect "$original" | awk '$2 == "contract-guarantee" {print $3}')
"$review" inspect "$original" --target "$goal"
"$review" replay "$original" "$zero" --profile axiom-p4-map-filter-replay-v0.1 --target "$goal" --reduce
```

从 `then/none` 回查缺行。保证要求在售键出现，筛选却多查了 `stock > 0`。只有 `fixed` 保留原保证并恢复了 A。`narrow` 在执行前排除了 A，`weak` 仍漏掉 A，却不再要求它出现。看附加段，`fixed` 满足原保证，`weak` 违反原保证并指向缺失的 A，`narrow` 无附加段。每个候选仍缺 4 项实际结果。

库存原值是[另一项要求](stock-review.md#库存值与遗漏的业务约束)。库存可以重放，但用 `"$review" batch "$zero" "$original" --manifest` 应收到“仅限 AX-B01”的拒绝。以下[专项回归](../../../docs/records/2026-12-23-stock-files.md)自动核对两组输入及拒绝路径。

```sh
python3 -B scripts/test-offline-review.py "$review" --stock-only
```

## 保护字段与辨认错误

公开声明可能使表达式、键名和行值进入报告。遇非公开声明，`inspect --target` 只列结构与依赖，`compare` 省略两侧详情，单世界 `replay` 只列结论和固定原因。`batch` 不显示行值。在 `compare`、`replay` 或 `batch` 的路径前可给出至多 32 项[敏感字段要求](stock-review.md#输入字段标签审查)。以下要求将公开订单号列为敏感，**预期失败**。

```sh
"$review" compare --require-sensitive orders order_id \
  "$ir/ax-b01-wrong-add.jcs" "$ir/ax-b01-correct.jcs" "$world/orders.world.jcs"
```

每份 IR 都必须声明相应输入端口的该顶层字段为 `sensitive`。重复、未知或漏标在读世界前终止。没有外部要求的字段仍未确定，不能从候选自身推断应有标签。审阅成功不授予披露权限。

- **退出 0** 表示报告生成并写出。重复主键属于输入拒绝，未达到前提、程序求值失败和目标违反分别见观察。不要只看退出码。
- **退出非零** 时看标准错误。先查参数与文件，再查 P1 结构或首个非规范字节、P2 预算或 P4-B 的目标 ID 和原因。检查失败不输出部分成功报告，不修改原件或自动重试。规范文件不带尾换行。
- `compare` 固定 `MapFilterV0_1`。订单每侧 13 项中有 4 项结构材料、9 项具体观察，仍缺 9 项实际后端结果。`replay` 单世界显式选 v0.1、v0.2 或 v0.3，双世界只接非干扰 v0.1。结构义务、输入数量与版本错配、[未支持目标](../../../docs/query/verification-coverage.md#四题矩阵)均拒绝。示例不执行求解器，不签发 Evidence，也没有新增公共 `raxc` 命令。

## 预算与复现

`--help` 列出[显式预算](../examples/offline_review/limits.rs)和编译时[入口文件](../examples/offline_review/main.rs)的 SHA-256，不认证构建或依赖。每文件与报告各限 1 MiB，双世界输入合计限 1 MiB。每侧 IR 至多 100,000 个 JSON 值、128 层，P2 至多 256 项、2 MiB。每份计划、预览或双世界报告各计 16 MiB 材料。每次重放与诊断共用预算。原保证复核另限 1 MiB 材料，所有原保证共用一份独立的重放预算。主报告优先，报告剩余字节装不下整个附加段时只交付主报告。缩减共限 128 次、8 MiB 候选，含左右两侧、被拒的删除和最后一轮。超限无部分报告。

入口文件的字节变化会改变生成器声明，即使选项关闭也会影响观察与批次材料的摘要。复查历史材料请使用原版本。换用新版本时从相同的 IR 和世界成套重建清单与汇总，不能跨版本拼接。

[进程回归](../../../scripts/test-offline-review.py)在临时目录运行[手算向量生成器](../../../scripts/generate-p4b-hand-vectors.py)。三行文件取自 `ax-b01-correct.world.jcs`，同时核对另两个候选的世界原件。单行文件只保留第二行 `b`，保留接口及类型身份，按原规范编码。脚本逐字节复核这两份输入，并按[冻结集合](../../../contracts/ir-derived-obligations/v0.2/sets/)检查四题清单。

```sh
python3 -B scripts/test-offline-review.py target/debug/examples/offline_review
```

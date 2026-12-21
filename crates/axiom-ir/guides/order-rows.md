---
maintenance: living
---

# 订单逐键核对与输出来源

[组件导航](../README.md) · [当前状态](../../../docs/status/current.md)

从[原始三行和订单规则](order-results.md#ax-b01-验证结果解释)出发，逐键检查哪些行已恢复，哪些仍然缺失或算错。双输入是为审查输出键来源构造的合成变体。命令在仓库根目录运行。

## 同一条保证下的部分修正

[合成对照](../src/verification/tests/explanation/partial.rs)保留原始三行和订单契约，只替换 `wrong-add` 映射净额的表达式。条件取自漏行候选对折扣和小计的相等检查。两个分支分别复用原减法和错误加法，互换分支即可改变修正范围。单位为分，未结算的 `c` 在三份输出中都未列出。

| 程序 | `a` 应为 0 | `b` 应为 15 | 首个失败键 | 同一保证的结论 |
| --- | ---: | ---: | --- | --- |
| `wrong-add` | 20 | 25 | `a` | 两行净额均错 |
| 仅相等时减 | 0 | 25 | `b` | `a` 已恢复，`b` 仍算错 |
| 仅不相等时减 | 20 | 15 | `a` | `b` 已恢复，`a` 仍算错 |

首个失败键不变也可能修好后一行。从只修好 `a` 的候选换回 `wrong-add` 时，首个失败键从 `b` 变成 `a`，实际是 `a` 新增错误，`b` 仍算错。只给订单 `b` 对照这两份程序，两侧都是 25，未观察到修正。另用改键、改金额、移除前提、加法越界及诊断和报告预算不足核对归因边界。替换保证后，即使两侧都违反各自的保证，也不能按同一保证归因。

[`explain_change`](../src/verification/explanation/change.rs)在字段公开、只改实现且同一差值保证的违反能定位到数值不符（`then/some`）、缺行（`then/none`）或禁止出现的行（`else/some`）时，按各自预览的原件、目标和预算重放违反侧的保证。两侧都违反时，各重放一次，按输入顺序核对主键与分支。两侧都执行字段等式时，期望值也须相同。只有一侧违反时，逐键列出该侧的错误，另一侧的结论由同一输入上满足全称保证得出。

[本机诊断](../src/replay/diagnosis.rs)保留实际查键结果和命中后等式比较的值。重放生成的规范观察须与本侧预览逐字节相同，首处诊断也须相同。诊断开销使用剩余预算，超限时整份解释失败。普通预览仍只报告首处，求值故障不作逐键修正归因。

三个程序各有一项保证违反。原程序有 13 项义务，合成候选因多一个算术范围目标各有 14 项。分别缺 9 和 10 项实际后端结果，具体输入独立复核为 0/9 和 0/10，后端声明与独立规则或证书覆盖均为 0/12 和 0/13。重放未增加观察数，合成候选不加入首题基准。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::partial::only_one_amount_is_repaired_under_the_same_guarantee -- --exact --nocapture
```

## 同一保证下缺行与净额错误并存

[混合错误回归](../src/verification/tests/explanation/mixed.rs)在测试中组合 `wrong-drop-zero` 的筛选和 `wrong-add` 的加法。原始三行中，`a` 缺行，`b` 算成 25 分，`c` 按要求省略。两个错误落在同一项业务保证上。两项 `row-coverage` 仍按程序实际选择和映射的键双向匹配。

| 对照候选 | `a` 应列出且为 0 分 | `b` 应为 15 分 | 本次观察 |
| --- | --- | --- | --- |
| 相等时减，否则加 | 补回且为 0 | 仍为 25 | 只修好 `a` |
| `wrong-drop-zero` | 仍缺行 | 从 25 恢复为 15 | 只修好 `b` |
| `wrong-add` | 补回却算成 20 | 仍为 25 | 仅恢复行，两个键仍错 |
| `correct` | 补回且为 0 | 从 25 恢复为 15 | 逐行表核实两处恢复，本次未违反 |

缺行时没有执行字段等式。原程序缺行、候选有行时，核对候选实际比较的值。换键并把折扣改成 6 分后，补回的订单 `x` 净额为 14 才符合等式，26 只算恢复行。反向出现缺行时保留原值，候选不填 0。只留 `b` 时，仅移除额外筛选仍算成 25，改回减法才恢复为 15。

前三个候选都留有一项保证违反。混合错误基线、`wrong-drop-zero`、`wrong-add` 和 `correct` 各有 13 项义务，仍缺 9 项实际后端结果。带条件的算术映射有 14 项义务，仍缺 10 项实际结果。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::mixed::distinguish_restoring_a_row_from_correcting_its_amount -- --exact --nocapture
```

## 未结算订单被错误列出

[多余行回归](../src/verification/tests/explanation/unexpected.rs)只在测试中将筛选谓词改为恒真，仍按小计减折扣计算。原始订单 `c` 未结算，原程序却列出该行，净额为 8 分。错误在该键出现。保证在 `expression/body/else/some` 直接返回假，没有执行净额等式。8 分取自另一次执行的结果表。两项 `row-coverage` 仍按实际筛选与映射的键匹配。

| 同一输入 | 放行全部订单 | `correct` | 本次归因 |
| --- | --- | --- | --- |
| 原始三行 | `a=0`、`b=15`、`c=8` | `a=0`、`b=15` | `c` 已移除，另外两行不变 |
| 只留 `c` | `c=8` | 空表 | 原问题仍可重现，修正后输出为空 |
| 去掉 `c` | `a=0`、`b=15` | `a=0`、`b=15` | 原本未触发，无法据此认定修正 |

只有实际查到该键且该分支的 `some` 是常量假、`none` 是常量真时，才诊断为多余行。两臂结构相同也须核对实际执行的位置。原三行可缩减至 `c`，保留对应的目标、路径、键和问题类型，输入与观察摘要随缩减而变化。

另用错误加法和只保留未结算订单的筛选核对混合错误。移除 `c` 后仍可能算错 `a`、`b` 或缺行。只改对净额也可能仍列出 `c`。反向对照会指出新增多余行。每侧各有 13 项义务，仍缺 9 项实际后端结果。表中空表结论来自实际输出行数，不能由某个键缺席推出。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::unexpected::unexpected_order_repairs_on_the_same_input -- --exact --nocapture
```

## 输出键来源与保证的查找范围

**原题的单张输入表不能凭空产生新键。** [合成回归](../src/verification/tests/explanation/output_keys.rs)先放行全部订单，再尝试在 `map` 中保留已结算订单号、把未结算的 `c` 改为常量 `x`。[IR v0.2](../../../docs/ir/axiom-ir-v0.2.md#map)要求输出主键直接读取源主键，允许一一改名，禁止用条件表达式计算键值。`filter` 只能删行。[P1](../src/nodes/typing.rs) 在 `/nodes/0/definition/fields/1/expression` 返回 `InvalidKeyProjection`。即使去掉 `c` 也会拒绝。该候选没有义务集、输出或行覆盖观察。

**另一张表可以提供保证未查的键。** 另建两份独立的双输入程序，都声明 `orders` 和 `other`。两侧的前提、保证、接口、类型和标签一致。前提与保证沿用原题，只遍历 `orders`。同一次对照中输入原件相同，程序只改变筛选来源。两张表共有的 `a`、`b` 内容相同。`orders` 的 `c` 未结算，`other` 的 `x` 已结算，两笔都是小计 8 分、折扣 0 分。下表按手算期望核对另一次实际执行读回的完整输出，金额单位为分。

| `orders` | `other` | 从 `other` 取行 | 从 `orders` 取行 | 原保证查不到的输出键 |
| --- | --- | --- | --- | --- |
| `a,b,c` | `a,b,x` | `a=0,b=15,x=8` | `a=0,b=15` | 仅前者有 `x` |
| `c` | `x` | `x=8` | 空表 | 仅前者有 `x` |
| `a,b` | `a,b` | `a=0,b=15` | `a=0,b=15` | 均无 |

三组对照每侧各重建 13 项义务，9 项本机观察均未违反，仍缺 9 项实际后端结果。保证只按 `orders` 中的键查找 `net_orders`。两项 `row-coverage` 分别核对本侧实际筛选、映射的键，均双向匹配。`x` 有来源，但原保证未检查它。是否要求所有输出键都能在 `orders` 中找到，须另有业务依据。不能把它计作原保证违反或据此认定原题漏写了约束。

对支持的公开单文本主键差值保证，[`explain` 和 `explain_change`](../src/verification/explanation/change.rs)在程序和保证均求值成功时按本侧目标[再次重放](../src/replay/diagnosis.rs)。先固定规范观察，再沿 `filter`、`map` 追溯来源并读取实际行数。来源不同时按主键顺序核对输出表与保证遍历的表，逐项列出未查的键。重放须与预览的规范观察字节和诊断一致，使用本侧重放上限，诊断或报告超限时拒绝整份解释。该检查不增加观察、义务或独立复核次数。

另测原程序列出 `c`、候选只列出 `x`。报告指出候选不再违反原保证，保留未查的 `x`，整体修正未确定。只给 `orders` 留下 `b` 而输出只有 `a` 时，缺少 `b` 仍违反原保证。被遍历的表为空时，另一张表有行也不能据此声称原错误未触发。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::output_keys:: -- --nocapture
```

## 补充输出键保证与修正筛选来源

[双输入回归](../src/verification/tests/explanation/output_keys/requirement.rs)另给一条合成要求，`net_orders` 的每个 `order_id` 都须存在于 `orders` 中。它只约束键是否存在。是否已结算、净额是否正确仍由原保证检查。这里沿用上节两张三行表，金额单位为分。每次只改变一项，重新生成全部义务，另一次执行读回完整输出。

| 实现与契约 | 实际输出 | 本次发现 | 义务数 | 本机观察中违反的项数 |
| --- | --- | --- | --- | --- |
| 从 `other` 取行，只有原保证 | `a=0,b=15,x=8` | 从 `orders` 查输出，未查 `x` | 13 | 0/9 |
| 只增加逐输出键查回 `orders` 的保证 | `a=0,b=15,x=8` | 查到两行，`x` 走 `expression/body/none`，只有补充保证为假 | 14 | 1/10 |
| 保留两条保证，只把筛选来源改为 `orders` | `a=0,b=15` | 不再列出 `x`，两行均查到 | 14 | 0/10 |

三份程序均有 4 项结构材料，两项 `row-coverage` 均双向匹配，仍分别缺 9、10、10 项实际后端结果。只给 `orders` 留下未结算的 `c`、`other` 留下已结算的 `x` 时，前两份都输出 `x=8`，修正后输出为空，补充保证没有执行逐行查找。若两张表都有 `c`，但只有 `other` 将它标为已结算，查回输入成功，原保证仍在 `else/some` 拒绝该行。

调用方须自己提供补充了保证的候选。[解释入口](../src/verification/explanation/change/output_keys.rs)只识别公开的同名单文本主键，核对 `forall_rows` 的输出表、按当前行主键查找的输入表，以及 `some` 为真、`none` 为假的两臂。它将[重放](../src/replay/diagnosis.rs)中每行实际执行的分支与原保证未查的键逐一核对。两侧输入、生成器、实现、前提、原保证、类型与接口均须一致，且原保证未违反、补充保证实际违反，才有区分见证。

用 `explain_change_with_output_key_requirement` 另给 `OutputKeyRequirement { input: "orders", output: "net_orders", key: "order_id" }` 后，报告才会据此指出原保证遗漏了约束。调用方的要求来源未经认证，不生成义务。改用 `explain_change` 保留相同观察，业务遗漏未确定。反向只删补充保证会使违反消失，但 `x` 仍在，属于保证削弱。保持两条保证修正实现时逐条归因，移除 `x` 后仍可能算错 `a`、`b`。

**换输入须重放。** 手选 `orders` 为空、`other` 只有 `x` 时仍可复现同一目标在 `x` 的失败。若保留 `other` 全表，则 `a`、`b` 也查不到。只留 `b` 时同一目标仍为假，失败键已经改变。两表都为空时不再违反。四种输入都拒绝复用原观察。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::output_keys::requirement:: -- --nocapture
```

## 双输入下的反例缩减

[缩减回归](../src/verification/tests/explanation/output_keys/reduction.rs)选择上节补充保证的目标。`MissingInputKey` 的首个失败是输出 `net_orders` 的 `order_id="x"` 在 `orders` 中查找失败，实际走到 `expression/body/none/value` 的常量假。复用[单轮删行](order-diagnosis.md#ax-b01-反例缩减)，每次调用均明确给出输入和预算。试删必须保留这条完整诊断。每轮有结果后另按该输入重建全部 14 项义务，重放 10 项观察，核对其余保证及行覆盖。

| 输入 | `orders` | `other` | 输出（分） | 本次违反 |
| --- | --- | --- | --- | --- |
| 原始见证 | `a,b,c` | `a,b,x` | `a=0,b=15,x=8` | 补充保证查不到 `x` |
| 首轮试删 6 次，保留 3 次删除 | `a,b` | `x` | `x=8` | `x` 仍查不到，原保证另发现缺少 `a,b` |
| 用首轮结果再试删 3 次，保留 2 次删除 | 空表 | `x` | `x=8` | 补充保证仍查不到 `x`，原保证没有输入行可检查 |

首轮先删 `orders.a` 或 `orders.b` 会改变首个失败键，因此这两行要放回。之后删掉 `other` 的对应行，原保证才出现缺行。下一轮才可删去 `orders` 的这两行。**所选目标的失败不变，其他目标仍可能改变。** 每轮分别用相同输入与改从 `orders` 取行的程序对照。首轮可核实恢复两行并移除 `x`，第二轮仅能核实不再列出 `x`。再次尝试删除最后一行不会保留删除，不据此宣称最小性。

每轮上限为 6 次试删、32,000 字节累计候选输入。首轮限制为 5 次或比实际累计字节少 1 时均拒绝交付部分结果。非公开字段抑制行诊断，试删次数为零。原输入和观察单独保留，缩减输入只作直接重放，实际后端结果和独立复核仍缺。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::output_keys::reduction:: -- --nocapture
```

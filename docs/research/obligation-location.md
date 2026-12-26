---
maintenance: living
status: done
---

# 从义务回到原条件 · 四题语言审阅

**先沿完整义务 ID 找到规范 IR，再对照同一条件的三种写法。** [仓内工具](../../crates/axiom-ir/guides/offline-review.md#target)能回读规范位置、绑定和上游节点。A 类 Rust 契约、B 声明式数据流、C 结构化表达仍是[纸面草案](surface-syntax-examples.md)。[后续原型](../records/2026-12-25-rax-examples.md)核对了 A 类前三题的有限翻译，尚未选定正式语法。

## 复跑定位

以下命令在仓根执行。每份样例只有一项所选种类的义务。若出现同类多项，先根据主体和路径选定一项，不能默认取第一个。需要完整 ID 的场合直接使用清单第三列，表内短前缀只供读者核对。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example offline_review --locked --offline
review=target/debug/examples/offline_review
ir=crates/axiom-ir/tests/fixtures/v0.2/migrated
(
set -e
for name in ax-b01-wrong-drop-zero ax-b02-wrong-region-join ax-b03-wrong-unit-sum ax-b04-wrong-sensitive-filter
do
  file="$ir/$name.jcs"
  kind=contract-guarantee
  if [ "$name" = ax-b04-wrong-sensitive-filter ]; then kind=noninterference; fi
  target=$("$review" inspect "$file" | awk -v kind="$kind" '$2 == kind {print $3}')
  "$review" inspect "$file" --target "$target"
done
)
```

每一行 `bound N ← …` 右侧是绑定的来源。表量词和聚合遍历在栈首引入本轮行。`lookup` 的键仍在外层读取，`match_option` 仅在 `some` 中引入命中值。`map` 和 `filter` 各从直接来源重新建立环境。连接投影初始顺序为左行、右行。路径属于[当前规范 IR](../ir/axiom-ir-v0.2.md#绑定环境)，不代表源码行号或分支已执行。

## 四个能区分读法的问题

下列路径均以相应错误候选为准。A、B 以原词定位，C 用从 0 起的数组下标。接口、前提、保证、实现各自核对，不能因为某个样例输出相同便认为绑定相同。

### 订单 · 只检查筛选留下的行会漏掉谁

[三种写法](surface-syntax-examples.md#order-bindings)都应从 `orders` 量化。A 的 `some(n)`、B 的 `must find … as n` 与 C 的 `ensures/0/3/2/3` 对应查到输出后的分支。输入订单 `o` 和输出行 `n` 在此组成 `[n, o]`。

| 从 `wrong-drop-zero` 反查 | 应看见的条件 |
| --- | --- |
| 保证 `45a27925` 的 `/contracts/1/definition/expression/body/then/none` | 已结算但缺行返回假。不得将缺行补成 0 |
| 同保证下 `then/some/right` 的范围 `2cde7cc5` | `int_sub` 从绑定 1 读取小计、折扣。左边从绑定 0 读输出净额 |
| 筛选覆盖 `cf314bde` 的 `/nodes/2/definition/predicate/values/1` | `not` 排除两金额相等的订单。映射覆盖 `c47eba25` 只看该筛选留下的键 |

[三行与单行对照](../../crates/axiom-ir/guides/offline-review.md#用换输入检验判断)中，`a` 的 10 减 10 应为 0。错误实现缺行，两项覆盖在该输入上均未违反，保证违反。修正后保证契约仍为 `91ff1d1c`，但义务变为 `b4ad73cf`。仅保留 `b` 时原错未触发。将 `<=` 收紧为 `<` 会排除 `a`，属于修改前提。

### 连接 · 每笔订单只有一个结果是否足够

[三种写法](surface-syntax-examples.md#customer-bindings)中，A 两层 `match`、B 两层 `must find`、C 的 `ensures/0/3/3/2` 都要求先按编号查到客户，再查订单的输出。`wrong-region-join` 的保证 `6f8efbda` 从 `/contracts/1/definition/expression/body/some/subject/keys/0` 读取绑定 1 的订单号，`some/some` 在 `[r,c,o]` 中比较 0 与 1 的等级。实现却在 `/nodes/2/definition/pairs/0` 按地区匹配。投影的 `[o,c]` 与上述契约局部环境不同。

[连接向量](../../scripts/generate-p4b-join-vectors.py)的 `base` 让 C1、C2 同属一个地区。总性目标 `c8d2f8f5` 发现两个匹配，程序求值失败，关系观察为 `ready=false`。换 `wrong-unique-match`，O1 指向 C1，只有 C2 与 O1 同地区。连接唯一、覆盖未违反，等级却从应得的 `gold` 变成 `silver`。这次违反的是等级等式。

### 汇总 · 直接来源守恒能否说明原始用量正确

[三种写法](surface-syntax-examples.md#usage-bindings)中，A 的 `sum_where`、B 的 `sum … for u`、C 的 `ensures/0/3/3/2/2/2` 都从原事件表求和。`wrong-unit-sum` 的保证 `68eaf44c` 在 `/contracts/0/definition/expression/body/some/values/1/right` 进入 `[u,g,e]`。谓词比较 0 与 2 的账户，取值读取 0 的用量。若反复读外层 `e`，两笔用量 4、6 会算成 8 或 12。

[汇总向量](../../scripts/generate-p4b-group-vectors.py)的 `base` 中，`/nodes/2/definition/fields/2/expression` 已把每笔用量改为 1。`/nodes/0/definition/aggregates/1` 对直接来源求和，A1 计数 2、总量 2，按原事件应有 10。分组覆盖 `63817ef5`、守恒 `db6c286b` 均未违反，保证违反。`unit-one-only` 两笔原值本来都是 1，无法暴露此错。

### 工单 · 删掉敏感输出列是否足够

[三种写法](surface-syntax-examples.md#ticket-bindings)均将 A 的 `noninterference(tickets -> export)`、B 的 `noninterference tickets -> export`、C 的 `noninterference/0` 与逐行等式分开。分别追踪 `/contracts/0/definition` 与 `/contracts/1/definition`。本题有非公开字段，工具只列结构和来源。下述表达式路径由维护者在合成原件中核对。

[配对向量](../../scripts/generate-p4b-noninterference-vectors.py)的 `base-boundary` 保持公开输入相同，只改 T1 的邮箱与内部备注。`wrong-sensitive-filter` 在 `/nodes/2/definition/predicate/left` 读邮箱，目标 `5962ab75` 观察到 T1 在一侧消失。`wrong-sensitive-priority` 在 `/nodes/0/definition/fields/1/expression/condition/left` 读邮箱，目标 `c394cfd1` 观察到 T1 的公开优先级由 `high` 变为 `low`。仅改备注的 `base-note-only` 未触发这两处错误。若改公开优先级，先拒绝不具公开等价性的输入对。

## 如何验证以上观察

`inspect` 只读结构。`compare` 仅接单世界 map/filter。`replay` 可从文件重放[连接 v0.2 和分组 v0.3](../../crates/axiom-ir/guides/offline-review.md#replay)，或按[双世界 v0.1](../../crates/axiom-ir/guides/offline-review.md#pair)检查工单非干扰。工单报告省略键名和取值，T1 的去留与优先级变化见[合成组件回归](../../crates/axiom-ir/src/replay/tests_noninterference.rs)。在仓根执行以下命令，第二条应选中四项回归。

```sh
python3 -B scripts/test-offline-review.py target/debug/examples/offline_review
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- \
  ax_b02_five_hand_scenarios ax_b02_nested_lookup_diagnosis_explains_enum_mismatch \
  ax_b03_five_hand_scenarios ax_b04_distinguishing_pairs
```

<a id="prototype"></a>

## 前端原型的接受与拒绝用例

以下为[翻译评审](surface-syntax.md#mapping)用例。2026-12-25 [仓内原型](../../crates/axiom-ir/guides/rax.md)已核对订单、连接与汇总的九份 A 类源码。工单、B 与 C 仍需人工对照。先构造类型和接口声明，按[身份域](../ir/axiom-ir-v0.2.md)重算类型、拓扑顺序下的节点、契约及文档身份。再独立核对规范字节和本候选的完整 P2。`normalize_document` 不补造 ID。

| 输入或变化 | 预期处置 | 核对依据 |
| --- | --- | --- |
| 三种订单原文，或一致重命名局部 `o`、`n` | 接受，预期同一组规范字节和 13 项义务 | 契约与实现各有独立作用域，保留端口名和操作数方向 |
| 只改实现为加法或漏零 | 接受合法表达，保留错误，分别对照 `wrong-add` 与 `wrong-drop-zero` | 比较新 IR、全部新义务和同一输入的观察，禁止纠正作者的算法 |
| 将连接条件改为地区相等，或投影固定等级 | 保留合法表达，核对连接条件与等级赋值的不同位置 | 每份 8 项义务。契约中的查找与投影分别处理行绑定 |
| 在分组前映射常量，或交换聚合书写顺序 | 前者改变节点，后者保持规范身份。定位仍须跟随当前源码 | 原实现 14 项，两份带映射的变体各 17 项。保证聚合回到原输入，分组读取直接来源 |
| [必须命中或缺席](concise-rax.md)与同名投影 | 展开到既有查找分支和字段读取。原始区间随源码移动 | 命中分支的减法仍取外层行。对照订单三候选各自的 13 项义务 |
| 将保证的量化表换成 `kept`，或在 `none` 使用 `n` | 名字解析或绑定阶段拒绝 | 前者是实现局部名，后者只在 `some` 可用 |
| 缺失查找分支、把缺行默认为 0、连接同名字段未限定左右、算术范围无法确定 | 拒绝不完整或有歧义的展开 | 指出原词和缺失位置，不隐式补分支、补键或扩大范围 |
| 删除保证、收紧前提或把 `must find` 改为只检查已命中行 | 若可表达，记录为不同规范，拒绝作为同一任务的实现修复 | 重查被排除的输入与失去约束的行为 |
| 改注释后复用旧区间、换 IR 后沿用旧路径、换候选后沿用旧义务 | 源码或 IR 摘要不符时拒用来源映射，仍能查看当前 IR。旧义务不属于本集合时定位失败 | 对照[伴随来源映射](../ir/axiom-ir-v0.2.md#伴随来源映射)，简写展开保留一对多关系。三项均有[原型回归](../../crates/axiom-ir/src/surface/tests.rs) |

本页含参考答案，不送入正式实验。示例文本、手算差异和测试都不产生 Evidence 或语法选型结论。

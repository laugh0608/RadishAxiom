---
maintenance: living
---

# AX-B01 结果解释与修正归因

[组件导航](../README.md) · [当前状态](../../../docs/status/current.md)

直接换文件请用[离线审阅示例](offline-review.md)。以下组件回归固定一份输入，对照[本地预览](order-diagnosis.md#ax-b01-本地验证预览)和修正候选。订单均为合成示例，命令在仓库根目录运行。涉及多行混合错误时，另看[按键核对](order-rows.md)。

## AX-B01 验证结果解释

RadishAxiom 用一组虚构订单检查三个程序是否遵守同一条规则。已结算订单须按订单号列出，净额为小计减折扣。折扣允许等于小计，因此净额为 0 的订单也要保留。未结算订单不应列出。

在仓库根目录运行以下测试，查看[三候选报告](../src/verification/tests/explanation.rs)。报告先给出规则与逐行对照，再附三份完整技术说明。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --release --locked --offline \
  verification::tests::explanation::claims_come_from_the_ir_and_findings_from_this_world_only -- --exact --nocapture
```

| 订单 | 状态 | 小计（分） | 折扣（分） | 规则要求 | `correct` | `wrong-add` | `wrong-drop-zero` |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `a` | 已结算 | 10 | 10 | 0 | 0 | **20** | **未列出** |
| `b` | 已结算 | 20 | 5 | 15 | 15 | **25** | 15 |
| `c` | 未结算 | 8 | 0 | 不列出 | 未列出 | 未列出 | 未列出 |

[订单表格](../src/verification/tests/explanation/orders.rs)仅用于公开的合成样本。输入列直接读取本次原件，预期列按上述规则手算。输出列用同一 IR、义务集和输入[再执行一次](../src/replay/tests_diagnosis.rs)，按订单号读取结果表。逐行诊断只定位首处错误，因此 `wrong-add` 对 `b` 算出的 25 来自这次额外执行。它没有增加规范观察或独立复核次数。

通用 [`preview.explain(max_output_bytes)?`](../src/verification/explanation.rs) 生成下方的技术说明，不展开调用方的整张输入或输出表。输出预算按 UTF-8 字节计算。超限时返回 `ExplanationError::OutputLimit`，不返回部分文本。

先核对 [IR 中的命题](../src/verification/explanation/claims.rs)。三候选的前提都允许折扣等于小计。保证要求按订单键查找输出，已结算订单即使净额为零也必须存在，净额为小计减折扣，未结算订单不得出现。候选的筛选条件和映射算式另列。契约和节点后的路径相对于对应的 `definition`。超出支持形状时保留定位和原因，含非公开字段时省略字段、表达式和行详情。

再核对实际输入。报告以 IR 文档及原件、P2、义务 ID 关联输入和观察摘要。对 `wrong-drop-zero`，订单 `a` 的缺行违反业务保证。[逐行诊断](../src/replay/diagnosis.rs)从已求值的筛选节点确认该行未被选中。两处 `row-coverage` 按实际选择及键映射检查，双向匹配均成立。只留 `a` 仍缺行，只留 `b` 则未见缺行。每次重放都保留各自的观察。未选中、关系检查不适用、输入拒绝和前提不成立须分开读。

| 材料范围 | 具体输入或反例的独立复核 | 依赖后端声明 | 独立规则或证书验证 |
| --- | --- | --- | --- |
| 任一候选的直接输入，含附齐请求的情况 | 0/9，逐目标本机观察 | 0/12，无实际声明 | 0/12，无同摘要独立回执 |
| 合成 `attestation` 包，仅本仓读回 | 0/0，无输入重放 | 9/12，仍依赖后端 | 0/12，三份结构推导仍待独立复核 |
| 同一合成包，另核对已接受的回执 | 0/0 | 9/12，回执标为 `trusted` | 3/12，回执报告空效果及两个字段来源的规则重放 |

第一列按目标与输入计。直接输入按预览中每项观察计，合成包只计结果所选、已完成的 P4-B 重放，含仍为 `unknown` 的尝试。后两列分母均为同一 P2 的全部 `prove` 目标。结构读取为 `check`，不计入三列。零分母表示不适用。三行各自解释其材料，不能相加或跨行转移结论。

[`preview.explain_with_simulation(max_output_bytes, evidence_pin, bytes, resolve, limits, context)`](../src/verification/explanation/simulation.rs) 用外部固定的原件和批次摘要执行 [Evidence v0.2 读回](receipts-and-evidence.md#evidence-v02-候选读回)，比较重建的完整 P2 及 IR 绑定。缺件报告所缺摘要，错绑拒绝整份报告。合成区列出程序结论、消费策略、所选执行、工具声明和全部剩余信任。即使合成输入与直接输入摘要相同，来源也不合并。对 `satisfied` 的合成声明改用 `CertificateRequired` 时，消费结果为 `Incomplete`。

另有回执时，使用[离线整包检查](../../../scripts/check-evidence-exchange-result.py)的内部选项。五个摘要都由调用方在包外核定，`--explain` 依次接收 IR、P2 和 Evidence 的原件摘要。

```sh
python3 -I -B scripts/check-evidence-exchange-result.py --bundle-root "$bundle" --result "$receipt" \
  --request-pin "$request_pin" --batch-pin "$batch_pin" --explain "$ir_pin" "$p2_pin" "$evidence_pin"
```

命令只读回模拟范围的报告和引用。只有已接受的回执才统计其报告的覆盖，具体重放须在同一条检查中绑定目标、输入和观察。缺件或拒绝时不推算覆盖。命令不运行 Checker，不认证其执行来源。回归见[合成包与消费策略](../src/evidence_review/backend/tests/independent.rs)和[错绑及缺件](../../../scripts/test-evidence-exchange-result.py)。本机解释不修改规范制品，不补实际后端结果，不开放 P6。

## AX-B01 订单修正前后对照

在仓库根目录运行[四组对照](../src/verification/tests/explanation/orders.rs)。每组先列原程序和修正候选的逐行输出，再给出变更、归因和两侧各自的完整义务清单。金额单位为分。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::orders::order_repairs_on_the_same_input -- --exact --nocapture
```

| 原程序 → 修正候选 | 原始三行 | 只保留 `b` |
| --- | --- | --- |
| `wrong-add` → `correct` | `a` 从 20 恢复为 0，`b` 从 25 恢复为 15。原诊断定位到 `a` | 首处差异变为 `b`，25 恢复为 15 |
| `wrong-drop-zero` → `correct` | `a` 从缺行变为有行且净额为 0，`b` 仍为 15 | 两侧都是 15。原本未触发缺行，无法据此认定修正 |

三行输入中的 `c` 在两侧都未列出。原缺行违反业务保证。两侧各两项 `row-coverage` 都按本侧程序实际选择和映射的键检查，双向匹配均成立。

分别用 [`preview_verification`](../src/verification/preview.rs) 从各自的规范 IR 重建 P2，再调用 [`original.explain_change(&candidate, max_output_bytes)`](../src/verification/explanation/change.rs)。四组对照中前提、保证、输入输出接口、类型和字段标签均未变，变化在实现。直接输入字节或生成器声明不同会拒绝对照。相同契约不代表两侧义务 ID 相同，须按本侧的 IR、P2、目标和观察摘要追溯。

订单归因复用[保证的结构识别](../src/verification/explanation/claims.rs)。订单保证按输入字段选择分支、按键查输出，要求命中时的字段等于两个输入字段之差。输入相同且只改实现时，原失败行的分支和期望值固定。原诊断定位到 `then/some` 的差值不符或 `then/none` 的缺行，且候选在该输入上满足同一保证时，可据此判断原键已恢复。两侧都违反时，还须[逐键核对行是否出现及实际比较值](order-rows.md#同一条保证下的部分修正)。逐行表另用本侧程序执行，能核对第二处错误及恢复行的实际值。通用解释不读取样例名，也不为缺行补值。

同一键从净额错误变成缺行，或补回行后净额仍错，该键仍违反保证。其他键单独核对。改变前提、保证集合或输出接口时保留归因未确定。把 `b` 的小计改为 100000 后，加法结果超出声明范围，候选分别违反数值范围、总性和业务保证。此时看[映射越界的修正对照](order-inputs.md#同一输入下修正映射越界)，区分没有产出净额与保证查不到行。

四组对照每侧均有 4 项结构材料和 9 项本机观察，仍缺 9 项实际后端结果。按[直接输入的覆盖口径](#ax-b01-验证结果解释)，具体输入独立复核为 0/9，依赖后端声明、独立规则或证书验证各为 0/12。

## 多项保证的修正归因

[双输出回归](../src/verification/tests/explanation/guarantees.rs)只在测试中组合 AX-B01 的规范 IR。两份输出都应保留已结算订单，净额为小计减折扣。基线的 `net_orders` 使用 `wrong-add`，`net_copy` 使用 `wrong-drop-zero`。同一张三行表上，两条保证的首个失败键都是 `a`。

| 实现 | `net_orders` 的保证 | `net_copy` 的保证 | 结构材料 + 本机观察 |
| --- | --- | --- | --- |
| 双错误基线 | `a` 净额为 20 分，应为 0 分 | `a` 缺行 | 6 + 18 |
| 只修正 `net_orders` | `a` 恢复为 0 分，本次未违反 | `a` 仍缺行 | 6 + 18 |
| 只修正 `net_copy` | `a` 仍算成 20 分 | `a` 恢复且符合等式，本次未违反 | 6 + 15 |

只修正 `net_copy` 后，两份输出共用筛选节点，少一组总性、键与容量、行覆盖义务。两条保证在 P2 中的排列顺序也发生了反转。[变更解释](../src/verification/explanation/change.rs)在每侧只取 `contract-guarantee` 目标，用 `subject.id` 对应本侧的规范保证，再按契约 ID 关联两侧的目标和观察。测试另从 P4-B 观察正文核对契约 ID。两侧各自按完整义务集计数，仍缺与本机观察等量的实际后端结果。

多项保证只在两侧前提、保证集合、接口、类型和字段标签均未变且实现有变化时逐项归因。报告区分修正、仍违反、新增违反和原本未触发。仅剩相同数量的保证不能支持归因，把一项换成恒真也会报告保证变化。输入或前提拒绝、原程序求值故障均不足以认定某行恢复。全程使用直接输入，不改变原 AX-B01 题集和三候选的 13 项义务。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::guarantees::one_repaired_guarantee_does_not_clear_the_other -- --exact --nocapture
```

## 双输出越界的分步修正

[双输出算术回归](../src/verification/tests/explanation/guarantees/faults.rs)在合成图上保留两条保证。`net_orders` 选择所有已结算订单，`net_copy` 还会筛掉零净额订单。两张映射起初都把小计与折扣相加。每次只换一处加法为减法，前提、保证、接口、类型、字段标签和各自的筛选来源不变。

先只给已结算的 `b`，小计 99996 分，折扣 5 分。两个范围见证的行键、路径 `fields/0/expression` 和数学结果 100001 都相同，锚点不同。这个数学结果没有写入任一输出。

| 已改成减法的输出 | 越界映射数 | 两条保证原观察所指的首个故障 | 本机违反项 |
| --- | --- | --- | --- |
| 无 | 2 | 都指向 `net_copy` 的映射 | 6 |
| 仅 `net_orders` | 1 | 仍指向 `net_copy` 的映射 | 4 |
| 仅 `net_copy` | 1 | 都转到 `net_orders` 的映射 | 4 |
| 两份输出 | 0 | 两条保证都执行，分别查到 `b=99991` | 0 |

每处越界违反范围和总性，键与容量、行覆盖均为 `ready=false`。先修好的一张映射已可核对范围、总性、键唯一、容量和双向覆盖。只要另一张仍越界，两条保证都报告 `program-fault`，保证内减法各到达 0 次，不能声称任一保证已查到净额。全部恢复后，两条保证内的减法各到达 1 次。

再加入已结算的 `a`，小计和折扣均为 60000 分。两张表最早越界的键分别是 `a`、`b`。算术全修后，`net_orders` 查到 `a=0,b=99991`，`net_copy` 只查到 `b=99991`。两条保证内的减法分别到达 2、1 次，仍有 1 项缺行违反。单独给 `a` 时，`net_copy` 的算式前后均未触发，改成减法也没有修复缺行。

**范围检查无法确认净额。** 保持 `a` 不变，把 `b` 的小计改回 20 分，折扣仍为 5 分。`net_orders` 在 `a` 越界。`net_copy` 排除 `a`，只对 `b` 运算。

- 先改 `net_copy`，加减两式都执行了 1 次且未越界。两侧的两条保证都未执行，无法核对实际净额。随后恢复 `net_orders`，只能核对候选查到 `b=15`，不可补写原值。
- 先改 `net_orders`，两条保证恢复执行。`net_copy` 的同一条保证下，`a` 缺行，`b` 应为 15 分、实际为 25 分。此时再改 `net_copy`，两侧都能按键查找，才可确认 `b` 从 25 分恢复为 15 分，`a` 仍缺行。

另用[同一程序换输入](order-inputs.md#同一程序换输入后的逐目标观察)反查。固定两处加法和 `b`，让 `a` 的小计、折扣同为 10 分，再同为 60000 分，最后恢复到 10 分。三次本机违反项为 2、4、2。两条保证均从结果为假转到 `program-fault` 再回到假。故障期间不沿用逐行值。每次各列 18 份观察，首尾各目标的观察摘要相同，共 36 份不同观察。重复输入没有增加覆盖。

**两个端口共用映射时按节点计数。** 另取仅含 `b` 的输入，两份输出都用原来的已结算筛选。两条保证最初引用同一处越界。只改一个端口，两个端口就引用不同映射。二者都改好后再次共用映射。此时同一映射减法到达 1 次，两条保证各自执行 1 次减法。

| 本机图 | 结构材料 + 具体观察 | 越界映射数 | 本机违反项 | [三类覆盖](#ax-b01-验证结果解释) |
| --- | --- | --- | --- | --- |
| 两个筛选，各自映射，仅 `b` 且小计 99996 | 6 + 18 | 2、1、0 | 6、4、0 | 0/18、0/23、0/23 |
| 同一筛选，共用加法 | 6 + 11 | 1 | 4 | 0/11、0/16、0/16 |
| 同一筛选，分别加减 | 6 + 15 | 1 | 4 | 0/15、0/20、0/20 |
| 同一筛选，共用减法 | 6 + 11 | 0 | 0 | 0/11、0/16、0/16 |

[目标绑定](../src/verification/explanation/change/arithmetic.rs)从各侧完整 P2 集合读取节点、契约和表达式路径。[报告](../src/verification/explanation/change/arithmetic/outputs.rs)每侧只展开一次每个映射，再按契约 ID 列出前后引用的映射、保证目标和观察。首个故障须由两条保证各自的 `cause.location` 指向同一范围见证，不能从输出名、行键或目标次序推断。反向变更会区分某个输出改用越界映射和全图新增故障。改动筛选来源、混入分支或改写保证时，不据此认定直接算术修正。每侧仍缺与具体观察等量的实际后端结果。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::guarantees::faults:: -- --nocapture --test-threads=1
```

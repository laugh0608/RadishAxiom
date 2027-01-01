---
maintenance: frozen
status: done
---

# 同槽查找的新版本设计审查

2027-01-01 · 设计已确认 · 基线 `9544eb7` · [第三阶段第一项](../language-engineering-phase-three.md#review) · [当前停止线](../status/current.md#当前停止线与待决策)

**建议另立显式版本，只在活动输入行保护的两处查找中排除异槽命中。** 对 [select.rax](../../crates/axiom-ir/examples/rax/review/select.rax)，这会影响一个保证和两个范围目标。其余八个动态目标仍做常规构造，五个结构目标不生成查询。收益来自减少最终断言要引用的项，仍要构造和计费全部槽位对。

项目所有者已确认[三项建议](#decision)，决策见 [ADR 0039](../adr/0039-same-slot-lookup.md)。下文的“现行”和“拟议”保留审查时的口径。P3 实施另见[冻结规则](map-filter-query-v0.6.md)和[独立对照](../records/language-engineering/phase-three-02-same-slot.md)。

[准入](#admission) · [完整目标](#guard) · [反例](#cases) · [16 项分流](#targets) · [计费](#cost) · [配对](#versions) · [入口](#impact) · [复核](#audit) · [确认范围](#decision)

<a id="admission"></a>

## 怎样认出可改写的查找

先显式选定新 profile。整个计划只选一次，单目标调用也须明选。以下顺序对首次构造和严格重建相同。

1. **先验原件。** 按 [P3 入口](../../crates/axiom-ir/src/query.rs)依次核对 IR v0.2、文档与原字节对完整 [P2](../evidence/ir-derived-obligations-v0.2.md) 的绑定、目标存在、`prove`、五类支持目标、预算形状及 JSON。保留 [Plan::new](../../crates/axiom-ir/src/query/planning.rs) 的整图节点与契约检查、容量和表达式预收、目标比较费、布局与原构造初始化。未选中的契约也要检查。join、group、聚合、存在量化和双世界目标的支持范围不变。不得借裁剪越过首错。
2. **再判结构。** 在开始生成自由项前，从规范 IR 和本次目标定义按下表依次核对。要求全部满足，两个查找一起选定。仅对保证本身或其两个减法的精确 `contract-path` 启用。节点内的同形减法、前提中的表达式、别的契约和其他目标均走常规构造。
3. **最后核对实际来源。** 构造时把已选定的两个表达式位置与该次输入量化的槽号一起传递。核实每个活动位的构造、筛选和映射的同位传递，以及投影键和探测键分别来自预期输入槽的同一主键分量。用类型化节点、规范路径和原始自由项身份核对，禁止按源码行列、样例摘要、变量拼写、运行值相等或紧凑名称猜测。

| 核对对象 | 首轮拟议条件 |
|---|---|
| 表链 | 只有一个输入、一个输出和三个节点。沿输出的节点 ID 逆查恰为 `map ← filter ← input`。筛选的来源、量化指向的输入端口和输出链起点相同。三表声明容量相同，表示槽数继承输入，无压紧、重排或截断 |
| 主键 | 用表类型和记录声明解析唯一的 Text 主键 K，输入和输出键名相同。筛选透传记录，映射的键表达式恰为 `field(bound(0), K)`。按解析出的 K 比较，不要求名为 `bucket`。其他映射字段与筛选谓词按实际实现求值 |
| 契约 | 唯一公式保证为输入上的 `forall_rows`，体为 `if C then … else …`。两支直接为 `match_option`，两个 `subject` 都在当前环境以唯一实参 `field(bound(0), K)` 查同一输出。全图只有这两次查找。保证中无其他量化和匹配，前提仍可单独量化输入 |
| 分支与绑定 | 真支缺席为假，命中后严格合取两个等式。各等式比较命中行的整数字段与输入行两个整数字段的 `int_sub`，按规范树识别两侧。假支为 [must_miss 的展开](../../crates/axiom-ir/src/surface/parser.rs)，缺席为真、命中为假。查找键处 `bound(0)` 是输入行，进入 `some` 后 `bound(0)` 是命中行，`bound(1)` 才是输入行 |
| 目标 | 保证主体 ID 必须对应上述契约。范围主体还要逐段匹配从 `expression` 到相应减法的完整路径。验证两处减法各自的操作数、结果类型及绑定，不要求实现与保证的谓词、字段赋值或减数顺序相同 |

**三种结果要分开。** 已知合法但不匹配，或静态上无法建立唯一来源时，整个目标在新 profile 内按 [v0.5](map-filter-query-v0.5.md) 的全表规则构造，保留新身份和已收费用。结构匹配后若实际槽位、自由项、绑定或预期位置矛盾，按构造不变量错误停止。无效 IR、错绑、未支持特性、溢出与资源不足按各自原阶段拒绝。不存在先渲染旧版、遇错换版、局部重试或只优化一支的路径。

[试算筛选器](../../scripts/review-select-slots.py)验证了表链和两个直接查找，但只数查找次数，未验证全部分支、量化结构和范围路径。上述限制有意收窄首轮范围。即使 [P1](../../crates/axiom-ir/src/nodes/typing.rs) 允许筛选降低声明容量、主键一一改名，也留在常规路径。此处的槽位是编码器内部位置，[表语义](../semantics/keyed-finite-table-semantics-v0.2.md)没有行序承诺。

<a id="guard"></a>

## 为什么完整目标保持等价

记输入槽 i 的活动位和键为 Aᵢ、Kᵢ，实际筛选谓词为 F，保证条件为 C。由[槽位构造](../../crates/axiom-ir/src/query/encode.rs)，输出 j 的活动位为 Aⱼ ∧ Fⱼ.value，键为 Kⱼ。筛选另检查所有活动行的 F.ok，映射另检查所有入选行的全部字段。两节点各保留来源成功和实际行数的容量检查。不能把 F 换成 C，或把映射值换成保证中的期望。

原命中 Mᵢⱼ 为输出 j 活动且 Kⱼ = Kᵢ。若 WF ∧ Aᵢ ∧ Mᵢⱼ，则 Aⱼ 成立。WF 约束任意两个不同的活动输入槽键不等，故 i = j。这里只用输入 WF 和实际投影，不引用输出唯一性、覆盖、总性或其他待证目标。不同 Text 自由项仍可取相同的值。

**只改两处局部使用。** 按[原查找循环](../../crates/axiom-ir/src/query/expressions.rs)逐对构造键比较和 Mᵢⱼ。令 mᵢⱼ 在 i = j 时取 Mᵢⱼ，否则取已有的 false。只将 m 交给该查找的命中析取和各载荷分量的 `ite`。保留原折叠顺序与缺席默认值，同槽仍须真的入选且键相等。查找的 `ok` 仍为输出表成功与键求值成功的合取，键的 `reach` 含表成功。禁止改写共享的等式、活动位或其他使用者。随后照旧规范化、共享、裁剪、命名和渲染。

### 第 10 项保证

令 P 为所有节点成功的合取，Bᵢ 为该行保证体，G 为全称保证。按[原目标规则](map-filter-query-v0.1.md)，Pre 合取每个假设的成功与真值。

```text
G.value = ∧ᵢ (Aᵢ ⇒ Bᵢ.value)
G.ok    = input.ok ∧ ∧ᵢ (Aᵢ ⇒ Bᵢ.ok)
目标    = WF ∧ Pre ∧ ¬(P ∧ G.ok ∧ G.value)
```

在 WF 内，活动行的整组命中位逐项相同，因而标签、载荷和查找成功标记相同。`if` 要求 C 成功并只观察所选分支，`match` 要求查找成功并按标签取支。真支命中时两个等式都要求求值成功，即使第一个已为假。假支意外命中仍违反 `must_miss`。未活动行的局部标签甚至故障可以不同，两条蕴含分别屏蔽其值和成功标记。空输入的全称值为真。WF 或 Pre 为假时整项为假。在域内 P 为假或保证求值失败时，保证违例仍为真。

### 第 9、11 项范围

两处减法都在真支的 `some` 中。令 L 为真支查找，D 为该路径的数学差。对**每一个目标分别**使用下式。

```text
reachᵢ = P ∧ input.ok ∧ Aᵢ ∧ Cᵢ.ok ∧ Cᵢ.value ∧ Lᵢ.ok ∧ Lᵢ.hit
目标   = WF ∧ Pre ∧ ∨ᵢ (reachᵢ ∧ leftᵢ.ok ∧ rightᵢ.ok ∧ ¬Within(Dᵢ))
```

| P2 顺位 | 本例规范路径和差值 | 哪种错误能区分它 |
|---|---|---|
| 9 | `expression/body/then/some/values/0/right`，`calls − normal` | 仅反转保证中这次减法，B 上必做数范围和保证违例，重复数范围不违例 |
| 11 | `expression/body/then/some/values/1/right`，`normal − first` | 仅反转保证中这次减法，A 上重复数范围和保证违例，必做数范围不违例。先让另一等式为假仍须求值 |

本例两处 `Within` 都是 0 到 100 闭区间。A 取 `calls,normal,first,minimum = 3,3,1,2`，B 取 `3,2,1,2`。路径按规范化后的合取和等式顺序，变体必须重新解析。未活动、条件故障、未选真支、查找失败或缺席时均不可达。活动且 WF 成立时命中不变，操作数仍取原输入。只反转实现减法使 A 上 P 为假，会触发保证违例，两项保证内范围都不可达。不得附加整个保证成功、兄弟等式成立或本次差值已在界内的前提。

<a id="cases"></a>

## 两槽反例和准入负例

**未活动槽同键。** 槽 0 未活动，键为 X。槽 1 活动且入选，键也为 X。WF 允许。探测槽 0 时全表命中向量为 `[假, 真]`，同槽为 `[假, 假]`。脱离活动守卫，`Some` 会变成 `None`。若两槽都活动，重复键由 WF 排除。不能用这个排除理由处理前一种情况。

**合法的非键查找可以改变整个保证。** 给输入加一列 `probe`，仅把真支的探测改为 `g.probe`。槽 0、1 的键分别为 A、B，均活动、入选且 `probe=B`。两行计数均取上节 B 的值。槽 0 要求的两项结果均为 1，全表命中槽 1，两个等式都真。盲目删去异槽命中会使槽 0 查无此键，保证从成立变为违反。若再把 A 行的 `normal` 改成 3，原保证就因 B 的结果与 A 的要求不同而违反。

以下是本轮用[仓内原型](../../crates/axiom-ir/guides/rax.md)复跑的四份临时源码。在原 `select.rax` 的 `calls: public Count` 前插入 `probe: public Text, ` 得到对照版。每行改动都从对照版重新开始。用 `./scripts/rax check SOURCE`，成功后对两份输入分别运行 `./scripts/rax run SOURCE --rows ROWS`。输入为只含 `summary` 数组的 JSON 对象，行按 A、B 排列，所有字段值用字符串。退出码只反映原型在指定输入上的结果。

| 变体 | check | 两次 run | 新规则应如何处理 |
|---|---|---|---|
| 对照，仍按主键查 | 0 | 0、0 | 两处均可改写 |
| `lookup(g.bucket)` 改为 `lookup(g.probe)` | 0 | 0、1 | 全表查找，保留跨行命中 |
| 输出键声明和字段改名为 `code`，映射写 `code: g.bucket` | 0 | 0、0 | 合法保键改名，首轮不改写 |
| 映射改为 `bucket: g.probe` | 2 | 不运行 | 原型拒绝。IR v0.2 也要求直接投影源键，不能当作合法反例 |

另须区分三类负例。复合键、多个来源、合法的嵌套 `forall_rows`、探测另一张同型表和可解析但非指定层的绑定，若整图受支持就作常规构造。单层输入却用 `bound(1)`、未知接口、键元数或类型不符、常量改键由类型检查拒绝。试算的六份字典扰动只检查 Python 筛选器，未经过 P1。新增准入的正反测试仍须从合法原件和明确无效原件分开构造。

<a id="targets"></a>

## 同次计划怎样处理 16 项

按[正确版完整 P2 顺序](../records/language-engineering/04-verification-alignment.md#targets)列出。前缀供检索。常规与同槽两类均须重新生成同一新版本的查询和请求。表中旧查询长度来自本次**逐项**复跑，不能当成已成功的整批计划。

| 顺位 | 目标 ID 前缀 | 主体与义务 | v0.5 字节或结构原件 | 拟议处理 |
|---|---|---|---|---|
| 1 | `06b2bba720d3` | map · `numeric-range`，必做数 | 288,587 | 常规 |
| 2 | `0b6b637b5124` | map · `totality` | 293,968 | 常规 |
| 3 | `17d30fb38e46` | filter · `row-coverage` | 746,649 | 常规 |
| 4 | `23e89fddd903` | `ir-structure` | 规范 IR | 结构复用 |
| 5 | `390f4ad30a42` | filter · `key-cardinality` | 513,429 | 常规 |
| 6 | `4794aa1e5149` | `effect-empty` | 空效果 | 结构推导 |
| 7 | `5b34bd56d4d9` | map · `numeric-range`，重复数 | 288,587 | 常规 |
| 8 | `697f91844867` | `field-origin`，必做数 | 来源 | 结构推导 |
| 9 | `8f2c5514a4b2` | 保证 · `numeric-range`，必做数 | 557,363 | 同槽 |
| 10 | `94d6d00aa176` | `contract-guarantee` | 渲染超限，无完整查询 | 同槽 |
| 11 | `9e2547c0e102` | 保证 · `numeric-range`，重复数 | 557,363 | 同槽 |
| 12 | `9fb6484e5be2` | filter · `totality` | 278,201 | 常规 |
| 13 | `ba092ec0bbd7` | `field-origin`，键 | 来源 | 结构推导 |
| 14 | `dc154a065cc6` | `field-origin`，重复数 | 来源 | 结构推导 |
| 15 | `e325f5ea796b` | map · `row-coverage` | 762,247 | 常规 |
| 16 | `ea0ca8e1b366` | map · `key-cardinality` | 526,705 | 常规 |

常规构造也遍历未选中的契约。总性仍检查目标节点成功，键与覆盖仍检查原 `Ready` 和实际槽位关系。不得从同槽引理倒推这些目标成立。正确版之外重建全集，例如本轮复读 `strict` 的 IR 与 P2，映射少一次减法，共 15 项，两个保证内范围与保证分别排在第 6、13 和 12 项。

<a id="cost"></a>

## 原预算能否容纳新增工作

**建议沿用原六项和七项紧凑预算，把准入也计入构造阶段。** 下表是[原 PLAN](../../crates/axiom-ir/examples/offline_review/limits.rs)和[隔离试算](../records/language-engineering/phase-two-03-lookup-slots.md#cost)逐目标用量。范围列依次为第 9、11 项，相同值只列一次。这三个目标的原始构造费用未扣减。IR 和目标定义分别受 `ir_json` 的 1 MiB、100,000 值和 128 层限制。

| 资源 | 原上限 | 保证试算 | 两项范围试算 |
|---|---:|---:|---:|
| `max_input_slots` | 100 | 100 | 100 |
| `max_value_cells` | 100,000 | 72,661 | 72,661 |
| `max_expression_instances` | 10,000 | 7,402 | 7,402 |
| `max_slot_comparisons` | 50,000 | 24,950 | 24,950 |
| `max_smt_nodes`，含边 | 1,000,000 | 616,397 | 617,096 |
| `max_output_bytes` | 1,048,576 | 329,093 | 306,624 |
| `max_normalized_nodes` | 100,000 | 41,366 | 41,566 |
| `max_normalized_edges` | 250,000 | 78,261 | 78,660 |
| `max_scratch_cells` | 5,000,000 | 2,390,456 | 2,391,812 |
| `max_work_steps` | 40,000,000 | 17,052,097 | 16,919,505 / 16,919,609 |
| `max_temporary_bytes` | 4,194,304 | 1,483,557 | 1,417,375 |
| `max_integer_digits` | 1,000 | 3 | 3 |
| `max_dag_depth` | 128 | 118 | 116 |

### 建议的逐次计费

沿用 [Meter](../../crates/axiom-ir/src/query/compact_budget.rs)。新增开销单独列出计数，合入同一目标原有的累计账本。按规范数组顺序和固定子项顺序遍历，不依赖哈希表迭代。每次检查在执行前扣费，匹配失败保留已经发生的开销。

| 时点 | 收费事件 |
|---|---|
| `Construction`，识别目标和表链 | 每次访问节点、类型、字段、表达式或目标记一步，扫描每条边、查表、比较标量或判定分支各一步。比较 ID、端口、键名和路径时，另按实际访问的字节逐字节收费。包括失败比较、重复查找和确定不适用的检查。不能一次免费扫描任意长的字符串或容器 |
| 解析绑定、记录位置与槽来源 | 用有界显式栈。每个栈项、位置记录、索引条目、槽来源记录及其复制先收一格 `scratch_cells`。可借用原始字节，若复制名称或路径，按实际长度预收 `temporary_bytes`。每格初始化和每字节复制分别由 `cells`、`bytes` 再收一步，释放不返还。核对层号、活动位来源、输入接口和分量同上逐次收费 |
| 两处已选查找 | 保留原比较、条件、析取、全部载荷选择及节点和操作数边的收费。每对另预收八步，分别读取两槽号和两原始键项、比较槽号、比较项身份、核对两种判断一致、选择局部命中。固定八步只覆盖这八个标量动作，额外访问和检查另计 |
| `Normalization`、`Rendering` | 按实际新图重计规范节点与边、共享查找、可达引用、内联、名字、缓冲及最终复制。包括原图中变得不可达的构造。位数、依赖深度取各自最大值。分配前检查长度，累计输出逐块检查，最终正文仅计一次 `OutputBytes` |

令 V 为上述新增的访问、扫描、查找、比较和判断步数，B 为额外读取的字节数，S、T 为新增暂存格和复制字节，M 为实际进入八步检查的槽位对数。互斥分项计数，新增工作为 `V + B + S + T + 8M`。例如新增 100 个键来源记录，单是初始化就要先收 100 格和 100 步，后续逐项核对另收。没有改写时 M 为零，准入仍计费。

本例每个选中目标的比较费为输入键 4,950 加两处查找 2 × 100²，无额外字面量对。20,000 对中保留 200 对原命中，**试算已含 160,000 步**，未含 Python 准入。不得再加一次八步，也不得把 24,950 次比较减到 5,150 次。保证可达整数载荷选择从 20,000 减到 200，范围原本就为零，范围节省来自命中汇总。

若其余图和开销保持试算结果，三项目标中最少还余 **22,947,903 步、2,608,188 格、2,710,747 临时字节**，分别取各列最小余量。它们足以提出沿用现有资源类别的方案。实际 Rust 准入须同时满足三个上限，格和字节还消耗步数。未测新版本实耗、峰值内存或求解时长。

### 首错和重复工作

长度、容量乘积、累计、数组大小和剩余额度一律先做 checked 运算。紧凑资源溢出或超过上限在当时阶段返回 `CompactResourceLimit`，基础资源在构造或输出时返回 `ResourceLimitAtStage`，保留目标和资源。按账本顺序先收格或字节，再收其工作步，均成功才分配。不返回部分制品。对每种资源测实耗 U、U−1（U 正时）、零、溢出和多项同时不足，核对首错及充足预算下的确定性。

P3 初次编码、P4-A 严格重建以及另一次请求复验，每次都以同一显式上限从头计量，分次报告，不因已有缓存而少计。P4-A 另外检查 stdin ≤ 1,048,576，单份请求 ≤ 100,000，符号和布局各 ≤ 2 MiB。[整份计划](../../crates/axiom-ir/src/verification.rs)按 16 MiB 逐件扣除 IR、完整 P2、空效果、三份字段来源，以及各目标的查询、请求、符号、布局。结构 IR 与 stdin 分别复用已计的 IR 和查询。首错即停。即使按八份旧常规正文和三份试算全文估得 4,640,714 字节，也只是查询小计，尚无同次计划总量。

<a id="versions"></a>

## 哪些版本可以配对

依据 [ADR 0003](../adr/0003-version-identities-and-compatibility-layers.md) 与 [ADR 0027](../adr/0027-compact-query-and-p4-binding.md)，首域语义、IR v0.2、P2 v0.2、工具发布和 Evidence 各自独立。已有目标的规范 SMT 会变，因此查询 profile 和制品都需新身份。请求即使沿用紧凑字段结构，也须区分新的合法配对、计费和规则摘要。建议新协议与请求同时升版，保留方言 `SMT-LIB-2.6/QF_UFLIA` 和模型文法。

表内 map/filter 前缀为 `axiom-p3-map-filter-query-`，制品前缀为 `axiom-smtlib2-qf-uflia-`。按完整字符串枚举，禁止版本范围推断。

| 状态 | 查询 profile 后缀 / 制品后缀 | 唯一 solver profile | 请求 / 协议 |
|---|---|---|---|
| 已接受 | v0.1、v0.2、v0.3、v0.4 / query0.2 | `axiom-p4-cvc5-1.3.4-query0.2-model-v0.1` | 0.1 / [v0.1](p4-request-response-model-v0.1.md) |
| 已接受 | v0.5 / query0.3 | `axiom-p4-cvc5-1.3.4-query0.3-model-v0.1` | 0.2 / [v0.2](p4-request-response-model-v0.2.md) |
| 已有 P3，P4-A 拒绝 | [`axiom-p3-map-filter-join-query-v0.1`](map-filter-join-query-v0.1.md) / query0.3 | 无，不能仅看制品后缀 | 无 |
| **拟议，未接受** | v0.6 / query0.4 | `axiom-p4-cvc5-1.3.4-query0.4-model-v0.1` | 0.3 / 拟议 v0.3 |

### 请求如何锁定新来源

新查询规则和新协议各自冻结完整 UTF-8 原文后，分别取 raw SHA-256，带 `sha256:` 前缀。前者写入不可变 `QueryBinding` 和请求的 `query.query_rules`，后者写入 `protocol_rules`。两份原文尚不存在，禁止拿本稿、旧规则或版本标签填充。原件若有任何字节变化，先停止并重审。已接受的三个原文摘要本轮实核如下。

| 原文 | SHA-256 |
|---|---|
| [查询 v0.5](map-filter-query-v0.5.md) | `9a766e5b3e29b6cf5e2a6ac6f54b7d07e1c422e7be0cd5a4eabeb0ab89030aa3` |
| [协议 v0.1](p4-request-response-model-v0.1.md) | `78e3c5a2ff7ee4f0fef59248a965a7cd9bd433cdc2e4d377610856f32e892e4b` |
| [协议 v0.2](p4-request-response-model-v0.2.md) | `f34d5a57434d9783ebff7aba0153c47c14c93a9317bb083409445be5dbf5cf9b` |

拟议 `axiom-p4-solver-request` 0.3 复用[现行规范序列化](../../crates/axiom-ir/src/solver/request.rs)。顶层只含 `format, version, profile, protocol_rules, query, binding, symbols, layout, tool, adapter, limits`。按规范 JSON 精确字节取摘要，无缺省、额外成员或 null。

| 位置 | 闭合内容及来源 |
|---|---|
| `query` | `artifact_type, dialect, encoding_profile, raw_digest, byte_length, query_rules`。摘要和长度按整个 stdin。旧 0.1 不含 `query_rules` |
| `binding` | `ir_artifact, ir_document_digest, obligation_set_artifact, obligation, semantics_digest, generator_source`。原字节、文档域和全集摘要分别核对。生成器声明不能认证构建 |
| `limits` | `component, tool_internal, process_outer`。其中 `component.query` 只含 `base, compact`。base 为 `ir_json`（`max_input_bytes, max_values, max_nesting`）及计费表前六项，compact 为后七项。限值使用规范非负十进制字符串。旧 0.1 直接放 base 内容。其余组件和执行限额逐项沿用 v0.2 |
| `tool`、`adapter` | 工具固定 `cvc5-cli` 1.3.4，绑定平台、载荷与接受记录摘要。适配器仍为 `planned-not-calibrated`，沿用原执行 profile、原文摘要、参数顺序及精确查询后 EOF。保留 stdout 4 MiB、stderr 64 KiB、128 MiB / 6 s 和内部 1,000,000 步 / 5 s |
| `symbols`、`layout` | 各为实际重建制品的 raw digest。不能从调用者传入的摘要或紧凑名倒推 |

未知版本拒绝。新入口先核对精确配对，再检查 stdin、严格重建查询、核对绑定与符号、重建布局和请求。检查外来请求原件时，先按[现行检查顺序](../../crates/axiom-ir/src/solver.rs)限请求字节，末尾逐字节比较。单独的 `check_query` 也先限传入正文。新旧双向错配均拒绝，预算、工具或生成器的合法变更产生新请求，不能借旧请求通过。

### 哪些字节可以相同

建议保留下列 v0.1 结构与值解释，用新协议限定新增来源。若发现成员、文法或值语义必须改变，先停止并重新审查相应制品版本。

| 制品 | 重新核对的身份和内容 |
|---|---|
| `axiom-p4-query-symbols` | 绑定查询 raw digest。全部自由名、sort、origin 按规则重建，派生表只列实际输出的零参数定义，分别按名称排序。试算的 601 项自由清单摘要不代表整个符号制品摘要 |
| `axiom-p4-input-layout` | 绑定 IR raw 和查询 raw。从真实接口、类型、记录与 Option 展开，保留原容量、零容量接口、未活动槽和适用的 None 叶 |
| `axiom-p4-solver-response-observation` 与内存中的 `SatModel` | 观察绑定请求及本次流与终止事实，模型保留响应记录。只用同一请求解析，完整合法的 sat 模型才可解码。unknown 即使带模型也不解码，unsat 无世界。超时、截断、非零退出按原优先级处理 |
| `axiom-p4-model-world-candidate` | 从同一请求和模型重新解码，核对请求、响应及候选原字节。按全部自由 Text 名恢复等价类和字面量锚点。同赋值可得相同 world，仍分别绑定来源 |
| `axiom-p4-target-replay-observation` | 沿用 [map/filter 重放 v0.1](p4-concrete-target-replay-v0.1.md) 的精确目标与求值。模型来源保留请求、响应、候选、查询、查询 profile 和查询生成器，另记重放生成器。直接 world 只声明 `provided-world` |

常规路径可能生成与旧版逐字节相同的 SMT，符号和布局也可能相同。相等字节不携带额外出处，必须从原件和请求绑定判定可用性。裸 stdout 在另一请求下也可能解析成功，纯解析不能认证执行来源。已绑定的旧响应、模型、候选和观察不得换签复用。

<a id="impact"></a>

## 哪些入口可以接收新件

| 入口 | 建议边界及必须防止的误接 |
|---|---|
| [查询与绑定](../../crates/axiom-ir/src/query.rs) | 第二项增设显式编码与检查分支。当前 `artifact_type()` 由 `is_compact()` 二分，须改为按完整 profile 精确映射。不能使所有紧凑查询都获得新制品身份。旧四版、v0.5、join 及其预算与拒绝保持 |
| [P4-A 请求](../../crates/axiom-ir/src/solver/request.rs)、[解析](../../crates/axiom-ir/src/solver/protocol.rs)与[候选](../../crates/axiom-ir/src/solver/world.rs) | 第三项即用独立的不可变请求类型承载新配对和严格重建，不暴露可传给旧入口的 `SolverRequest`。现有解析、解码只核对各自的请求绑定，不能指望它们另验 profile。第四项才开放显式新入口，限合成响应和候选，沿用请求内限制 |
| [整份计划与交接](../../crates/axiom-ir/src/verification.rs) | 第三项使用单独的新计划入口和结果类型，复用结构推导。旧 `plan_compact_verification` 固定 v0.5。按原顺序先验份数与请求正文，再验每项目标与 stdin。符号及布局另逐字节核对，现有 `check_request_artifacts` 不接收这两件 |
| [具体重放](../../crates/axiom-ir/src/replay.rs) | 第四项用显式新来源入口限定新配对，复用原 IR 求值。旧入口保持原来源集合。`matches_target` 仅核对原件和目标，未核查询 profile 或生成器。须额外核对请求来源、预期查询生成器和同次模型候选，防止共享请求类型把新件带入旧入口 |
| [带计划预览](../../crates/axiom-ir/src/verification/preview.rs)、[离线批次](../../crates/axiom-ir/src/verification/batch.rs)、[双世界预览](../../crates/axiom-ir/src/verification/dual_world.rs) | 保留各自旧路径。带计划预览仍限定 v0.5 / query0.3 solver、生成器和精确目标。新计划不传给这些消费者。无计划预览、订单批次、原诊断与 CLI 不变 |
| [后端 Evidence 复核](../../crates/axiom-ir/src/evidence_review/backend/solve.rs)、[宿主启动](../../crates/solver-diagnostic-host/src/bootstrap_start.rs) | 仍只认既有配对。后端仍要求旧查询制品、请求 0.2 及对应的符号和布局。宿主不接新件。不更新 registry、旧批次或 Checker 分仓 |

每次新增制品都要在当批验收隔离，不能等下游接入后补验。类型隔离处验证旧调用无法取得兼容对象，字节入口验证跨版本重建被拒。解析、解码和重放可共享内部算法，不能提供解包新件绕过旧白名单的公开转换。

<a id="audit"></a>

## 独立复核需要哪些原件

**本轮已复跑。** 在 macOS arm64、Rust 1.97.1、Python 3.14.5 上按[计划命令](../language-engineering-phase-three.md#run)核对基线。两份绑定原文与 `5be0e5c` 逐字节一致，25 项测试通过。v0.5 只收下保证的 1,048,528 字节，剩余 48 字节放不下 160 字节的 `d12650`，无该项旧请求。[试算](../../scripts/review-select-slots.py)复用 12 组赋值，8 个版本 × 12 组 × 3 项共 288 次相符。[诊断复验](../../scripts/test-rax-diagnosis.py)核对 13 份原件、两份计划首错、两份请求和双向错配、10 次指定输入重放与旧目标拒绝。另做了[两行源码对照](#cases)。这些结果没有验证拟议实现。

本轮正确版的复跑基准如下。文档域 ID 从 `./scripts/rax check SOURCE` 读取，与直接散列 IR 字节得到的身份分别核对。三项完整目标 ID 和旧范围查询摘要在[试算入口](../../scripts/review-select-slots.py)中逐一固定。

| 原件或身份 | SHA-256 |
|---|---|
| `select.rax` | `6b86662e975c1e2c652cc6744944e3a77f0d63fb237313a52ac5eac6c40b95bc` |
| 规范 IR，5,836 字节 | `2c064b8498e330ddacef84cd57c79c594b19318e89d409a9f0acea5415342bfe` |
| IR 文档域 | `eadbfb14073b796cd9ee1a88fb1c33a423e94551c81215278aa8cd07ccc6f72e` |
| 完整 P2，5,987 字节 | `0f98913f7e547dcb80fcbe1af55518091e8507ccc37dddd799f8b2f5bb1281bd` |
| 语义 v0.2 | `a40ec7c4eecfde23a340fb61b67727b5393f01b7288d151a34168ec88a87dac7` |
| 生成器声明所用源码 | `962feb65b1d0f8907b7ed95ef2c5feb4854c0febbc152cab132135c3ff1dcbb6` |

**后续按下列顺序独立取证。** 生产严格重建只用于检验一致性。复核者先从原件写下准入和断言预期，再读新查询。不得把生产选择结果、短名或 `ok` 项当作预期。

1. 从本次源码用 `./scripts/rax ir SOURCE` 和 `./scripts/rax obligations SOURCE` 取得规范字节，分别核对原件与文档域。按[管线测试](../../crates/axiom-ir/src/surface/tests/review/pipeline.rs)取 [generator 原件](../../crates/axiom-ir/examples/offline_review/main.rs)和合成工具身份。目标按完整 P2 的 ID、主体、类型、路径定位，不能移用正确版顺位。对照[八个源码变体](../../scripts/review-select-slots.py)及本稿的准入负例。
2. 独立从类型、端口、投影和绑定栈重建两个位置及活动守卫。按输入槽和字段规范次序枚举 `100 × (1 活动位 + 5 字段) + 1 空串` 个自由项，核对旧名称 ASCII 排名到 `s000`–`s600` 的双射。逐项对照类型和来源，含未被引用的输入。按实际定义核对派生清单。对照逐阶段账本、失败前缀和原容量 AX-B01 回归。
3. 用[按行扫描的 IR 解释](../../scripts/p3_query_semantics.py)与[独立 SMT 解释](../../scripts/check-p3-query-semantics.py)分别读取原件和实际新全文。逐项记录 WF、Pre、程序与保证故障、分支、命中、算术可达性和最终断言。复跑 288 次，另覆盖合法但不适用、空表、稀疏末槽、未活动同键、重复活动键和满容量。保留首次不同的赋值与路径。
4. 核对新旧双向错配和同版两份等长范围查询。交换目标、规则摘要、工具、限制、请求、查询、符号、布局及 origin，分别核对首拒。新计划另测漏项、重排、重复和总额不足。检查模型缺项、错类型、非法派生名与传输故障均按原规则拒绝。交换已绑定的模型、候选和观察也须拒绝。直接 world 与模型候选在原 IR 上分别重放，不从派生定义读取答案。

独立 Checker 仍需另行支持新规则与协议原件、从 IR / P2 复建准入和断言、验证模型来源及对应的证据或证书。没有独立证明或五态变更。真实工具打印、时间、内存、宿主资格及完整 Evidence 均未验证。

<a id="decision"></a>

## 项目所有者已确认的范围

三项建议一并采纳。先处理三个有直接依据的目标，保留二次构造成本和两套版本的回归责任。

1. **规则与计费。** 采用上述窄结构、局部命中改写、同版本常规路径及逐事件收费。维持原容量和全部限额，禁止预算驱动的版本切换。
2. **兼容与复核。** 采用候选 v0.6 / query0.4 / 请求 0.3 的独占配对，分别冻结新原文。保留旧入口、旧原件与拒绝，按原件独立解释、核对资源和合成来源。暂不扩大到 Evidence、宿主或独立 Checker。
3. **实施范围。** 确认后先记录新决策与规则，按[第二至四项](../language-engineering-phase-three.md#query)依次实施仓内 P3、显式 P4-A 与整份计划、P4-B 合成重放。每项达到其验收条件后再进入下一项。无真实求解、公共接口或默认版本变更。

继续保留 v0.5 及原拒绝。若出现守卫反例、来源或费用不可重建、任一上限不足、旧字节漂移或必须放宽旧消费者，停止新路径，保留首差原件。调用方显式重选原配对并从原 IR 与完整 P2 重建，不能给新件换标签。重开须补齐最小反例、逐步来源和计费对照、旧版复验及修订方案，再确认受影响的边界。

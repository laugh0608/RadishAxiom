# Axiom IR、验证管线与 Evidence 内部组件

本 crate 承载 [ADR 0025](../../docs/adr/0025-p4-request-response-model-decoding.md) 的 P4-A 请求 / 响应 / 模型解码、[ADR 0026](../../docs/adr/0026-p4-concrete-target-replay.md)、[ADR 0035](../../docs/adr/0035-p4-lookup-join-concrete-replay.md)、[ADR 0036](../../docs/adr/0036-p4-group-concrete-replay.md) 与 [ADR 0037](../../docs/adr/0037-p4-noninterference-concrete-replay.md) 的 P4-B 具体目标重放（单世界 v0.1 / v0.2 / v0.3 与双世界 `noninterference` v0.1），以及 [ADR 0027](../../docs/adr/0027-compact-query-and-p4-binding.md) 的 v0.5 紧凑查询 / P4-A v0.2 与 [ADR 0038](../../docs/adr/0038-p3-lookup-join-query-encoding.md) 的 P3 `lookup_join` 紧凑查询 v0.1（[验收记录](../../docs/records/2026-12-20-p3-lookup-join-query-validation.md)，P4-A 暂保持隔离）。下述模块均为内部组件，不提供真实 solver 执行入口。

本 crate 同时承载 [ADR 0024](../../docs/adr/0024-core-field-origin-derivation.md) 的 P3-F 字段来源 / 标签结构推导、[ADR 0023](../../docs/adr/0023-core-empty-effect-derivation.md) 的 P3-E 空效果结构推导、[ADR 0022](../../docs/adr/0022-map-filter-row-coverage.md) 的 P3-D 双向 row-coverage、[ADR 0021](../../docs/adr/0021-map-filter-key-cardinality.md) 的 P3-C 局部 key-cardinality、[ADR 0020](../../docs/adr/0020-map-filter-node-totality.md) 的 P3-B 节点 totality 与显式 query profile、[ADR 0019](../../docs/adr/0019-map-filter-query-encoding.md) 的 P3-A map / filter 限定查询组件、[ADR 0018](../../docs/adr/0018-ir-derived-obligation-profile.md) 的 P2 IR 派生义务组件，以及 [ADR 0016](../../docs/adr/0016-core-semantic-slice-entry.md) 与 [ADR 0017](../../docs/adr/0017-ir-v0.2-support-boundaries-and-migration.md) 的 P1 内部组件。精确读取 [IR v0.1](../../docs/ir/axiom-ir-v0.md) 的既有支持子集与 [IR v0.2](../../docs/ir/axiom-ir-v0.2.md)，检查 JSON、类型、图、契约及内容身份，重建保守标签，生成完整规范文档和 strict 结果，并显式迁移共同子集。v0.2 的四项支持边界已有本机组件验收，完整 P1 生产阶段、独立 checker、跨平台和证明分别验收。P5 与 Evidence 的本地入口见下文。

## 输入与输出

`json::canonicalize_json(bytes, limits)` 接受有界 UTF-8 JSON，禁止 number / null，拒绝重复解码成员名、非法语法和未配对 surrogate。输出按 UTF-16 code unit 排序对象成员，采用最小字符串转义，无 BOM、额外空白或末尾换行。数组顺序与字符串内容保持原样，不做 NFC、大小写折叠或十进制字符串改写。

该函数返回 `Ok` 仅表示 JSON 子集的解析与编码成功。例如 `true`、`{}`、名称中的转义控制字符、`"-0"` 和未知 IR 字段都可以通过 JSON 层；领域约束由后续步骤检查。不能将此函数输出标成已经验收的 canonical IR 或 Evidence。

`declarations::decode_type_declarations(bytes, limits)` 从同一 candidate 输入解码类型声明，检查：

- 顶层精确成员、IR `0.1` / `0.2` 各自对应的语义名称 / 摘要、`sha-256`、空效果及顶层数组形状。
- enum / record / table 声明与全部七种内联值类型的闭合结构、标签，以及字段 / 枚举成员 / 主键名称唯一性。名称按规范拒绝空串、C0 `U+0000..001F` 和 C1 `U+0080..009F`，不扩展为其他 Unicode 类别过滤。
- 整数规范词法、非负 scale / capacity 和 `lower <= upper`。`integer::Integer` 保留完整十进制文本并精确比较，不转换为固定宽度整数或浮点数；尚不提供算术运算。
- ID 的词法与同类声明重复 ID、按类别解析引用、包括 `Option` 内部引用的记录无环性，以及存在、公开、非可选标量主键。

返回 `UnverifiedTypeDeclarations`：**尚未重算内容 ID，也不验收整个 IR**。`nodes` / `contracts` / `outputs` 只检查数组形状，不检查元素、基数、引用或语义；无 input / output 的材料也可能完成声明解码。其后须经过下述声明规范化 / 身份核对，并继续完成表达式 / 节点类型与效果、转换 DAG / 可达性、契约与输出接口检查。所有解码数组暂保留原序；enum 成员和主键顺序始终有语义，不能排序或去重。没有第二种声明文件格式或独立成功码。

`normalization::normalize_type_declarations(bytes, limits)` 复用声明解码，继续规范记录字段的 Unicode scalar 顺序，为每项 definition 生成 JCS 字节，按精确 IR 版本的对应类型域、NUL、definition 重算 SHA-256，并核对输入 ID。错误 ID 会返回 `ContentIdMismatch`，带原数组位置、输入 ID 和重算 ID；不会替换错误 ID、重写引用或静默去重。枚举成员和主键保留有语义的顺序，三类声明最终各自按 ID 排列。

成功返回只读的 `NormalizedTypeDeclarations`，分别保留规范类型化定义、规范 definition 字节与已核对的 ID。它只覆盖类型声明，不包含规范完整文档、文档摘要、节点 / 契约身份或完整 P1 成功信号；未检查范围与声明解码相同。这里没有 strict canonical 完整文档模式；可安全重排的数组、空白及转义差异仍可接受。

`expressions::RowTypeChecker` 只从 `NormalizedTypeDeclarations` 构造，`infer(expression_bytes, limits, scope)` 推导一个既有逐行表达式的 `ValueType`。`RowScope` 为无绑定、单行或双行；记录 ID 须解析到已核验声明，双行初始顺序为 `[left_row, right_row]`，`match_option.some` 在索引 0 插入内部值。此内部 API 不定义新文件格式，也不接受调用方缓存的推导类型或标签。

支持字面 bool / int / fixed / text / enum、`none` / `some`、`bound` / `field`、布尔组合、受限相等与数值比较、加减、`if` 和 `match_option`。检查闭合成员、数学字面值范围、绑定边界、声明引用、操作数 / 分支类型和 fixed scale；两个分支、全部布尔操作数均须检查，不按常量结果跳过。`Int` 有序比较允许不同上下界，保留各自类型和左右顺序，不引入转换或范围合并；相等和 `Int` 加减仍要求两操作数类型相同。`Fixed` 有序比较要求同 scale，加减还要求结果 scale 相同，允许显式声明独立结果范围。**即使 `1 + 1` 的结果类型写为 `Int[0,0]`，本层也只推导该类型；不能代替后续范围义务。**

失败区分 JSON / 结构错误、明确的类型错误、调用上下文缺少记录，以及 `Unsupported`。版本由已核验声明的 `version()` 决定：

- `forall_rows` / `exists_rows` / `lookup` / `count_where` / `sum_where` 是契约专用操作，逐行上下文明确拒绝。
- v0.1 的 `record` / `is_some` 继续返回 `UnspecifiedForm`。v0.2 的 record 每项闭合为 name / expression，完整、唯一、完全同型；所有字段共用外层环境且全部检查。v0.2 的 is_some 为 `UnknownOperator`，存在性须显式写成 match_option。
- 记录及任意 Option 包装记录的相等，在 v0.1 仍为 Unsupported，在 v0.2 为 `NonEquatableType`。标量与递归 Option 标量的完全同型相等可接受。

类型成功不代表总性、算术范围、敏感性 / 控制依赖或非干扰成立。`infer` 不求值、不做表达式规范化 / 摘要、不验证节点图、键保持、容量关系或契约接口。

`RowTypeChecker::normalize(expression_bytes, limits, scope)` 先复用上述类型检查，保留对原始所有分支 / 操作数的拒绝，再对已支持表达式执行 IR 明确要求的规范化：递归展平同类 and / or，按子表达式 JCS 字节排序 / 去重，单项折叠；排序 eq 两侧以及二元 int_add / fixed_add 的操作数；v0.2 记录构造按 Unicode scalar 名称排序字段。加法不去重或重结合，比较 / 减法 / 分支 / 绑定顺序保持不变，不做常量求值、不扩大结果范围。成功返回只读 `NormalizedRowExpression` 的类型与规范字节；没有独立表达式摘要，也不处理契约表达式。支持集合与 `infer` 相同，规范化不能抹去非法或未支持的子式。

`RowTypeChecker::analyze_labels(expression_bytes, limits, scope)` 先完成相同的类型 / 支持范围检查，再返回只读 `RowLabelAnalysis` 的类型与保守标签。字面值与 none 不读取字段；字段访问累计父值的选择依赖和字段声明标签；布尔、算术、比较、分支和 Option 操作合并全部已读依赖。`match_option.some` 的绑定移位与类型检查一致，不能因条件恒定、两分支相同或 `x - x` 而删去依赖。直接读取行的公开字段不包含敏感兄弟字段；整体记录值、条件产生的复合值会使用内容摘要，允许比最小语义依赖更保守。

`nodes::analyze_node_graph(bytes, limits)` 从完整 candidate bytes 复用同一次有界 JSON 解析、声明规范化 / 身份核对和 `RowTypeChecker`，检查：

- input / filter / map / lookup_join / group 的闭合节点结构、节点 ID 词法与唯一性、已核验表类型、全部前驱引用，以及 input port 和 output 名称唯一性。至少一个输入与命名输出；输出只能引用节点。
- filter 谓词为 Bool，输出记录与主键不变、容量不增；map / lookup_join 投影恰好覆盖输出字段，逐项推导类型与输出声明完全一致。map 单行环境为 `[source_row]`，join 为 `[left_row, right_row]`，容量等于源表 / 左表容量。
- map / join 主键投影支持直接读取源行 / 左行键字段的保留与一一重命名，拒绝非键、右行键和重复 / 遗漏源键。复杂键表达式在 v0.1 返回 `UnsupportedKeyExpression`，在 v0.2 返回 `InvalidKeyProjection`；即使条件两支均读取同一键，也不作直接读取。
- join pairs 非空、闭合、无重复，字段存在且类型完全相同；与表达式 `eq` 共用支持集合，记录及任意 Option 包装记录在 v0.1 返回 `UnsupportedRecordComparison`、v0.2 返回 `NonEquatablePair`。不要求连接字段是右主键，不宣称恰好一次匹配。
- group keys 按输出主键顺序解析，源字段必须公开、非可选、可作为键，且与输出字段同类型。键与 aggregate 名称不冲突、共同恰好覆盖输出记录；count 遵循现行语义的 `Int[0, N]` 声明类型，sum 只接受非可选 Int 或同 scale Fixed，允许独立结果范围。容量不得大于源表，实际计数、求和与输出容量能否满足仍留给后续义务。
- 迭代检查 DAG 与可达性：拒绝循环及不能到达命名输出的非 input 死节点，允许未使用的 input、共享前驱与多个命名输出引用同一节点。环错误定位真实成环边，不把环的下游误报为环边。

成功返回只读 `NodeGraphAnalysis`，包含已核验声明、原输入顺序的节点分析摘要、输出引用及拓扑索引。索引始终指向原 `nodes` 数组，join 前驱顺序保留 `[left, right]`；它不返回 canonical 节点 definition。**该分析入口不重算节点内容 ID，契约仍只检查数组形状**；表达式规范化 / 节点身份另由下述入口处理，保守标签摘要见下文；完整效果、契约及文档身份仍未验收，不能据此开放完整 IR 成功入口。

`nodes::normalize_node_graph(bytes, limits)` 在同一次解析中先完成全部节点图分析，然后按拓扑顺序规范逐行表达式、map / join 的 fields、join 的 pairs 和 group 的 aggregates；group keys 保留有语义的顺序。按当前版本的 `axiom-ir-v0.1:node` 或 `axiom-ir-v0.2:node`、NUL、definition JCS 字节重算各节点 ID，错误返回 `NodeError::ContentIdMismatch`，携带原数组位置、输入 ID 与重算 ID；不改写错误 ID 或下游引用，不静默共享重复节点或删除死节点。结构非法 / 类型错误 / 未支持仍在规范化前按原位置报告。

成功返回 `NormalizedNodeGraph`，`nodes()` 按 ID 排列并只读提供已核对 ID 和规范 definition 字节；`analysis()` 保留原输入顺序的图分析，索引不指向前者的规范数组。此入口完成现有表达式支持范围内的节点内容身份，**不返回完整规范文档 / 文档摘要，不验收契约、非干扰或完整效果**。版本化拒绝边界与原分析入口相同。

两个节点入口都在全部结构 / 类型检查后按拓扑顺序重建 `NodeGraphAnalysis::node_flows()`，结果与原 `nodes` 数组一一对应：

- `row_control()` 表示决定行存在性 / 成员集合的保守标签。input 行存在性按首版模型为 public；filter 合并谓词标签，map 保留前驱控制标签，join 合并两侧控制及 pairs 字段标签，group 继承源控制并计入分组键依赖。
- `field_labels()` 按 Unicode scalar 字段序给出声明与推导标签的上确界。map 从表达式重算，join 额外计入匹配依赖；group 的 count 包含成员控制，sum 还包含源字段标签。声明为 public 不能抹去上游推导的 sensitive，声明为 sensitive 也不会因表达式是常量而被降密。filter 只改变控制摘要，保留字段值摘要。
- `label_gaps()` 给出输出声明低于推导标签的字段及原输入 JSON Pointer。它是后续义务的分析提示，不是正式义务、反例或 `failed`；不会据此把 AX-B04 wrong 候选改判为结构非法。filter 导致的敏感行存在性可以没有字段标签缺口，调用方必须同时查看控制摘要。

复合字段跨节点取整体内容摘要，join 匹配控制保守影响全部投影字段；因此可能产生待后续验证消解的额外依赖。标签为 public 或缺口为空均不能证明非干扰：契约选择的输入 / 输出、前置条件、故障与正常结束的可观察性、总性和范围义务尚未接入。本层不执行外部能力、不生成证明，也不扩大现有表达式支持范围或新增公共 IR 字段。

`contracts::analyze_contracts(bytes, limits)` 使用同一次有界解析，先完成上述节点结构 / 类型 / 标签分析，再检查全部契约。它不调用节点内容身份入口，节点与契约 ID 仍只核验词法和唯一性；结果不能作为完整 IR 验收凭证。

- formula 只接受 assume / guarantee，顶层公式必须为 Bool、初始绑定为空。assume 只可引用 input，guarantee 可引用 input 与命名 output；不存在内部节点引用语法。接口从已检查图构造，不能由调用方提供缓存或额外隐式表。
- `forall_rows` / `exists_rows` 为 body 插入目标行，body 必须为 Bool。`lookup` 不插入行，按目标主键顺序和完全相同类型检查全部 keys，返回目标 `Option<Record>`；可继续由 `match_option` 显式处理。查找是否存在不由类型层判定。
- `count_where` / `sum_where` 在 predicate 与 value 中插入目标行，predicate 必须为 Bool。count 结果须为 Int；sum 的 value 须为非可选 Int / Fixed，结果分别为 Int / 同 scale Fixed。声明范围独立保留，不因容量或空集合扩大范围；计数与数学和（包括零）能否落入声明范围仍是后续义务。
- 所有标量类型规则与逐行入口共用，嵌套量词 / Option 绑定统一移位并在分支结束后恢复。即使表容量为零、条件恒定或某个布尔操作数已决定结果，也不跳过子式检查。逐行入口继续拒绝这五种契约表操作。
- noninterference 的 inputs / outputs 必须分别非空、唯一并解析到对应接口。这里只检查策略结构；它不是普通 Bool 公式，不按字段白名单或节点标签判定其成立。
- 契约 definition、接口引用和表操作均为闭合结构。拒绝重复契约 ID、未知 kind / role / 成员、非空顶层 effects，以及文件、网络、随机或环境等未知操作。支持范围内的图和契约仅包含已定义的纯核心操作；未支持形式继续返回 Unsupported，不能据此外推为完整效果或 P1 验收。

成功返回只读 `ContractAnalysis`，保留 `graph()` 与原 contracts 顺序的 `contracts()`；每项给出 supplied ID、契约种类及按接口类别 / 名称排序、去除重复读取的 `interfaces()`。接口中的 node 索引指向原 nodes 数组。名称按 Unicode scalar 精确比较，不合并 NFC / NFD 或相同拼写的 input / output；接口数组的分析排序不构成契约 definition 规范化。

`ContractError` 分开保存 JSON / 声明、节点、表达式、契约结构和契约内容 ID 错误，保留原字节位置或 JSON Pointer。空契约数组与恒为 false 的 Bool 公式可以结构合法；分析不判断契约可满足性、公式真值或非干扰，不求值、不生成义务、不输出 canonical 契约 / 文档，也不核验契约内容 ID。

`contracts::normalize_contracts(bytes, limits)` 在同一次有界解析中先完成全部原始节点与契约分析，再复用节点规范化 / 身份路径，并规范契约 definition、按当前版本的 `axiom-ir-v0.1:contract` 或 `axiom-ir-v0.2:contract` 域、NUL 和 JCS 字节重算 ID。formula 递归复用现有布尔 / 相等 / 加法规范重写；量词、查找键顺序、绑定索引、分支位置、结果类型与角色均保留。noninterference 的 inputs / outputs 分别按 Unicode scalar 名称序排列。原始坏成员、越界 / 不可见子式与 Unsupported 必须先拒绝，不能被布尔去重隐藏；重复契约 ID / 接口名也不会静默去重。

成功返回只读 `NormalizedContracts`：`analysis()` 保留原节点 / 契约数组索引，`nodes()` 与 `contracts()` 各按已核对的 ID 排序、包含规范 definition 字节，声明身份可从分析图读取。内容 ID 不匹配报告原 `/contracts/<index>/id`、输入 ID 与重算 ID，不改 ID、不重写引用、不合并仅逻辑等价的公式。节点身份错误同样拒绝，空契约数组也不绕过节点身份核对。该局部入口不生成完整 canonical IR、strict canonical 检查或文档摘要；文档组合由下一入口完成，现有表达式未支持边界继续适用。

`document::normalize_document(bytes, limits)` 在同一次有界解析中执行全部现有组件检查与身份核对，然后直接组合已核对的类型、节点和契约 definition 字节。五类内容数组各按 ID 排序，outputs 按 Unicode scalar 名称排序；对象 / 字符串复用同一个 JCS 编码器。没有第二套 definition 序列化规则，也不重新解析组件字节。成功返回只读 `CanonicalDocument`，包含 `version()`、`canonical_bytes()`、`document_id()` 与 `components()`；分析索引仍指向原始输入，不随规范数组重排。原输入表示不同可以得到同样规范字节，但原位置分析不必相等。

文档 ID 对当前版本的 `axiom-ir-v0.1:document` 或 `axiom-ir-v0.2:document`、NUL 与完整规范字节计算，区别于文件原始 SHA-256，不内嵌到 IR 自身。规范机器字节无 BOM、额外空白或末尾换行。`document::check_canonical_document(bytes, limits)` 完成相同检查后严格比较原输入；有表示差异时返回 `DocumentError::NonCanonical { offset }`，定位首个不同 UTF-8 字节或共同前缀结束处。JSON、结构、身份、Unsupported 和资源错误保留为 `DocumentError::Ir` 内的原组件诊断，优先于格式差异；严格模式不会把修复后的字节作为成功结果返回。

两个文档入口只处理已有支持范围，所有未支持项继续明确拒绝，不产生文档成功结果。恒 false 契约、wrong 候选或范围未证明仍可能结构合法；规范字节与摘要不证明公式、非干扰、任务意图或安全执行。v0.1 的历史未支持项仍明确拒绝，v0.2 按新规范区分合法构造与确定的类型 / 结构错误；没有凭这些函数绕过后续义务生成、证明或 target gate 的入口。

## 版本与显式迁移

`version::IrVersion` 只列 `V0_1` / `V0_2`，每项绑定唯一语义摘要与六类内容身份域。`0.3`、`1.0`、错配语义或只换 header 而保留旧 ID 均拒绝。旧 `declarations::SEMANTICS_SHA256` 名称仅保留为 v0.1 常量别名，不代表默认或当前版本。

`migration::migrate_v0_1_to_v0_2(bytes, limits)` 先 strict 检查精确 v0.1 源，再按依赖顺序重算全部类型 / 节点 / 契约身份、仅重绑结构化引用，并重新规范化表达式；输出再次经过真实目标 normalizer 与 strict 检查。规则不接受 pretty 源、旧版 Unsupported 或 v0.2 源，不猜字段、不提供降级或默认成功。名称与 Text 值即使同拼写于 ID，也不替换。

返回 `MigratedDocument` 的只读 `target()` 和 `record()`；记录保留工具 / 规则名称与版本、两端版本和文档 ID、五类 definition 映射，语义摘要可由版本查询。规则为 `axiom-ir-0.1-to-0.2` / `1`；工具 crate 版本为 `0.0.0`，不能唯一标识开发构建，实际留存仍须附构建 / 仓库修订和源字节。`MigrationError` 区分 Source、WrongSourceVersion、Target，不转移 Evidence、证明、缓存或执行能力；细则见[迁移规范](../../docs/ir/ir-v0.1-to-v0.2-migration.md)。

记录构造标签逐字段合并声明与表达式依赖，读取公开字段不自动包含敏感兄弟字段；嵌套 / 整体记录仍保守汇总。全部字段均先检查，坏兄弟表达式不能被投影隐藏；故障与总性的可观察性仍是后续义务。

## 资源与诊断

调用方必须显式提供 `JsonLimits`，没有无限预算的默认入口：

- `max_input_bytes` 在 UTF-8 解码前检查，约束输入、解码字符串总量和规范输出字节量；本子集输出不长于合法输入。
- `max_values` 计数所有值及对象成员名，限制树分配与宽对象排序规模。
- `max_nesting` 限制同时打开的数组 / 对象层数，实际不超过实现上限 128；标量不消耗层数。解析、编码和树销毁均受此上限约束。

错误包含类别及原输入的零基字节位置。非法输入与 `ResourceLimit` 分开；先遇到预算限制时只报告未完成处理，不推断输入是否合法。对象重复键指向第二次出现的成员名。此内部诊断尚未映射为 pipeline stage result。

声明层复用同一有界 JSON parser；JSON 错误及资源错误原样保留，领域错误给出类别和指向原输入的 JSON Pointer。类型引用图使用迭代队列检测循环，不沿声明引用递归；多表共享记录时复用字段索引，避免反复扫描宽记录。名称、整数和类型不读取环境或外部工具。

这些是组件规模限制，不是 OS 硬内存 / 时限隔离，也不保证宿主分配失败可恢复。UTF-8 检查、字符串处理和编码按输入规模进行；对象排序按成员数量及键长度消耗资源。

规范化继续使用同一输入预算，逐项编码 definition 和域分离摘要，不递归展开引用。结果保留类型化定义和规范字节，内存会高于仅解码；总量受原输入规模约束，但不把 `max_input_bytes` 解释为硬内存配额。

表达式复用有界 JSON 解析，按运算职责拆分递归局部状态，并以 128 层 JSON 对象（127 层 Option）、最深算术 / 布尔 / 分支路径回归栈边界；未提高测试线程栈。绑定整数先校验规范词法，超过机器索引范围时必然也超过有限绑定环境，报告绑定越界。声明查询使用有序 ID / 字段索引，枚举成员集合索引在 checker 构造时生成一次。输入预算不包含已装入的声明和索引所占内存；仍不提供 OS 硬配额或可恢复分配失败保证。

节点入口对整个 candidate 使用一份输入 / 值数 / 嵌套预算，嵌入表达式不重新编码或独立放宽深度预算。`NodeError` 保留 JSON 原字节位置、声明错误、表达式错误 / 未支持原因及原数组位置的 JSON Pointer。节点引用使用有序索引，拓扑与反向可达性遍历使用迭代队列 / 栈，每个节点至多两个前驱；图深度不消耗 Rust 调用栈。解析树、声明、图与辅助索引会同时占用内存，输入预算仍不是 OS 硬内存保证。

表达式规范化沿已受 128 层 JSON 上限约束的树递归，不沿节点引用递归；排序使用规范字节作比较键，布尔展平移动子项。规范化不增加表达式的规范字节量，但排序临时字节、规范 definition 与输入树会共同占用内存；预算耗尽必须在去重 / 折叠前报告，不能靠结果较小绕过原输入限制。

标签分析复用原始有界表达式树，先完整检查再推导，不在规范化后跳过原分支。记录内容标签通过反向引用队列迭代汇总，不递归展开类型 DAG；Option 形状递归仍受声明 / 表达式 JSON 深度约束。input 共享同一记录声明的不可变字段摘要，filter 与源节点共享字段摘要，只独立保存控制标签；map / join / group 的字段数由显式定义约束。摘要、绑定栈和原树的内存仍在解析预算之外累计，不提供硬资源隔离。

契约入口不重新解析嵌入公式或放宽其 JSON 预算；接口索引只从同一次分析的图构造一次，量词和 Option 共用有界绑定栈，引用集合按公式实际读取去重。没有按容量遍历表或展开全称公式，超机器范围的数学容量仍作为规范文本保留。新增回归覆盖 122 层量词、120 层 sum 和 40 层 lookup / match 嵌套，以及原始字节 / 值数 / 深度预算拒绝。

契约规范化在同一已检查树上进行，不再次解析图或向表达式分配独立预算；沿用节点 / 表达式规范器，额外保存契约 definition 字节与身份。61 层嵌套布尔组合及 10,000 个重复操作数的契约回归确认先约束原始深宽，再执行去重；规范结果较小不绕过资源拒绝。

文档组合沿用整份输入预算，输出只由已规范 definition 与已检查的其余成员组成，规范字节量不增长；完整输出、文档摘要输入和组件分析会同时占用内存，仍不是硬内存配额。strict 比较按字节扫描，不把 Unicode 字符位置当作字节偏移。122 层量词和 10,000 个重复契约操作数经完整入口回归，较小预算仍先拒绝原始深宽。

## P2：IR 派生义务

[正式规则](../../docs/evidence/ir-derived-obligations-v0.2.md)固定 `keyed-finite-table-verification` / `0.2`、`scope: ir-derived` 和整份 IR 文档绑定。内部入口：

- `obligations::generate_obligations(&CanonicalDocument, ObligationProfile::VerificationV0_2, ObligationLimits)` 只接受 P1 已核验的 IR v0.2，不隐式迁移 v0.1。生成十类全部适用位置、definition、域分离 ID、按 ID 排序的规范集合及 raw artifact digest。
- `obligations::check_obligation_set(bytes, &CanonicalDocument, profile, limits, candidate_limits)` 从 IR 重建全集，检查闭合 header、条目成员、ID、唯一性、顺序、完整性与原始规范字节。返回同一种只读集合，不修复输入。它属于生产组件内部核对，不是独立 Evidence checker。
- `ObligationSet` / `Obligation` 的字段私有，只读访问规范字节、定义、ID、kind、绑定与固定 scope / profile；没有 execution、trust、result、conclusion、receipt 或 target gate。

生成器一次性有界解析文档的规范字节，沿规范 definition 构造 path；不使用原输入数组位置。六种算术 / 表聚合表达式覆盖 node、assume、guarantee 和 record.fields。每个 group 单独保留 coverage、conservation 和各聚合字段的 numeric-range；空聚合也有 conservation。每个命名输出按顶层字段生成来源义务，不按共享节点去重或拆成复合叶字段。常量分支、零容量、Pre 为 false、标签 public 与 wrong 候选都不会省略结构位置或产生结果。

`ObligationLimits` 显式限制规范 IR 的 JSON、义务数量、累计 definition 字节、累计 path JSON 数组字节和完整输出字节；strict 候选另有 `JsonLimits`。编码的计数 / 输出使用同一路径及现有 JCS 字符串编码，先核对累计长度再分配 definition，最终集合预分配前核对总量。加法溢出视为资源错误。图 / 类型不递归展开，表达式遍历受 128 层 JSON 上限约束；路径暂存借用规范树，整数索引仅生成有界机器十进制文本。多份树、定义及集合同时占用内存，这不是 OS 硬配额。

`GenerationError` 分开报告 UnsupportedIrVersion、JSON 错误、带义务生成序号的 ResourceLimit、DuplicateDefinition 与内部不变量错误；不会返回部分集合。`SetError` 保留生成 / JSON 原因，并定位 header、条目、身份、顺序、遗漏 / 多余或首个非规范字节差异。generation 序号是内部生成顺序，不是最终按 ID 排序的集合位置；这些均不是公共 pipeline status。

[独立材料](../../contracts/ir-derived-obligations-v0.2/README.md)有 26 份 IR、482 项定义及完整集合 / 摘要、29 份导出负例。12 项 Rust 回归实际消费材料，另覆盖表示变换、Pre / Unicode 身份、group 分离、同源输出、累计预算的精确边界与差一拒绝、严格 JSON、5,000 层图和 257 字段 × 16 输出。Python 独立期望不调用生产 P2；旧 pipeline 的拒绝另由旧验证入口重跑。有限 group 区分例只说明目标的区别，不是真实求解或反例重放。

本机组件完成不等于完整 P2 生产阶段。实际 trust / benchmark checks、完整 query 范围、Evidence v0.2、迁移演练、独立 Go checker 与跨平台继续后置；旧 Evidence 结果不能随新 ID 沿用。

## P3-A / B / C / D：map / filter 查询

[ADR 0019](../../docs/adr/0019-map-filter-query-encoding.md) / [正式规则](../../docs/query/map-filter-query-v0.1.md)接受 IR v0.2、完整只读 P2 集合及一个目标 ID 的内部 `query::encode_query`。当前调用显式提供 `QueryProfile`、文档、完整集合、目标 ID、生成器身份和资源预算；`check_query` 同样显式选择 profile。整份图只支持 input / filter / map，公式支持核心表达式、forall_rows 与 lookup；v0.1 只编码 numeric-range / contract-guarantee；[ADR 0020 / v0.2](../../docs/query/map-filter-query-v0.2.md)增加 totality；[ADR 0021 / v0.3](../../docs/query/map-filter-query-v0.3.md)增加 key-cardinality；[ADR 0022 / v0.4](../../docs/query/map-filter-query-v0.4.md)增加 row-coverage。其余义务、join / group / 聚合与双世界目标显式拒绝，不删除 P2 位置或返回 Evidence unknown。

数值与 ok 分开传播；算术范围目标保留可达溢出，契约保证要求实际程序及公式成功。输入容量完整展开，filter 不截断来源槽位；Bool / MathInt / Fixed 系数 / Enum / Text / Option / Record 使用类型化 SMT DAG 和平坦复合值。节点 / 类型引用迭代处理，未活动载荷和 None 内值受守卫，Text 不归一化。

产物 `EncodedQuery` 只读保留 SMT 字节、raw 摘要、IR / 集合 / 目标 / 语义 / profile / 方言 / 显式生成器摘要绑定、符号映射和六类累计用量。`query::check_query` 从相同输入重建并严格比较，不修复差异。六类预算及 JSON 预算必须显式给出；每项上限包含等号，超限不返回部分查询。生成器摘要是调用方来源声明，不能由 crate 版本或本函数替代工具验收。

[独立材料](../../contracts/map-filter-query-v0.1/README.md)覆盖 40 个文档、全部 26 个支持 op、68 条实际查询 / 2,394 个赋值，使用独立 Python 具体 IR 与 SMT 文本解释路径比对；另有手算字节、语义篡改、绑定 / 确定性、六种预算精确边界、嵌套展开拒绝及 5,000 层类型 / 图回归。既有 482 项 P2 清单在测试预算下生成 115 条查询，另 1 项静态候选因容量超限拒绝，其余保持明确未支持 / check。

P3-B 的节点目标为 `WF ∧ Pre ∧ ¬OK(target)`，包含来源、活动表达式与容量故障；无关节点、下游及 guarantee 自身故障不归入目标。[v0.2 独立材料](../../contracts/map-filter-query-v0.2/README.md)包含 50 个文档、143 个查询目标 / 5,185 个赋值和 8 类语义变异。v0.1 保持原支持 / 拒绝，原 68 查询在两个 profile 对照改动前字节摘要；新旧 profile 的原目标 SMT 相同、绑定不同。

P3-C 使用 `WF ∧ Pre ∧ Ready ∧ (¬Unique ∨ ¬Capacity)`，Ready 包含来源及活动局部表达式成功、排除自身容量。只对目标增加完整继承槽位的全键比较，提前累计 N(N−1)/2 × K 比较预算；旧三类字节、符号和用量保持。合法 map / filter 不能从 WF 输入制造重复键，合成 O* 的唯一键谓词注入与完整程序有限比较分别验收，见 [v0.3 材料](../../contracts/map-filter-query-v0.3/README.md)。

P3-D 使用 `WF ∧ Pre ∧ Ready ∧ ¬Coverage`，对所选直接来源与实际容量前候选作双向恰好一次全键匹配，允许重命名、键序变化与输出行换序。只为目标预收 Ns × No × K 比较成本，流式累计两方向计数；原四类查询字节、符号和预算保持。测试额外导出已有 term 引用核对选择、期望键与完整活动输出；该诊断不进入生产 API 或制品。局部关系 / 守卫变异与完整程序有限观察分别报告，见 [v0.4 材料](../../contracts/map-filter-query-v0.4/README.md)。

[ADR 0027 / v0.5](../../docs/query/map-filter-query-v0.5.md)保持 v0.4 的五类支持集合，以有类型恒等化简、共享、保序短名称和有界代入生成 query0.3，并绑定查询规则摘要。v0.5 的 `QueryBudgets` 必须显式提供七项 `CompactQueryLimits`；旧 profile 携带 compact 预算或 v0.5 缺失该预算均拒绝。原六项账本保留，其中输出字节按新表示实际计入；新增 compact 开销另计，失败不自动切换表示。旧四版的字节与预算行为不变。

[生产验收](../../docs/records/2026-10-17-compact-query-production-validation.md)实际核对 27 条 AX-B01 原容量查询为 265,107–962,850 字节，均保留 100 槽位与 501 个自由符号；最大值距 1 MiB 上限有 85,726 字节余量。790 条 corpus 记录按原查询绑定进行 12,553 次有限比较，另有 324 次原容量观察。有限检查不证明完整域等价，也不说明任意输入或真实 solver 资源可行。

query 模块只负责编码，模型解码与具体重放见下文 P4 组件；没有真实 solver、Evidence 或执行许可，完整 P3 / P4 / P7 / P9 与公共集成继续后置。

## 空效果结构推导

`effects::derive_empty_effects(profile, document, obligations, obligation_id, generator, limits)` 对唯一 `EffectProfile::CoreV0_1` 生成 `EffectDerivation`；`check_empty_effects` 在相同输入下重建并逐字节核对外来记录。输入复用不可变 P1 / P2 与现有 `query::GeneratorIdentity` 摘要值，不复用 `EncodedQuery` 或运行 solver。仅支持原 effect-empty 目标，旧 IR 先显式迁移。

[正式规则](../../docs/query/core-empty-effects-v0.1.md)逐构造记录规范路径与前提，覆盖全部 P1 v0.2 节点和表达式，包括 join / group / 契约量化。输出为独立版本化的 `axiom-core-effect-derivation` / `0.1`，绑定完整 IR / P2 / 目标 / 语义 / 规则 / 生成器。Steps、PremiseEdges、PathBytes、OutputBytes 与 IR JSON 预算显式提供；不展开容量或输入世界。

只读记录提供 `canonical_bytes()`、`artifact_digest()` 与 `usage()`。完整 P1 类型与身份正确性是明确输入前提；独立 Python 重建 88 份完整记录、46 个规则 ID，并与生产路径分别拒绝 28 类记录篡改和七类合成效果坏树，见[材料](../../contracts/core-empty-effects-v0.1/README.md)。没有五态或公共 kernel support，不能从纯性推断业务正确、总性、非干扰或外围进程无副作用。

## P3-F：字段来源与保守标签内部组件

`origins::derive_field_origin` / `check_field_origin` 以显式 `OriginProfile::CoreFieldOriginV0_1`、不可变完整 P1 / P2、原 field-origin 目标、GeneratorIdentity 和 OriginLimits 重建版本化记录。只读 `OriginDerivation` 暴露规范字节、raw 摘要和五项累计用量，不返回五态或证明许可。

[正式规则](../../docs/query/core-field-origin-v0.1.md)区分 value、selection、evaluation、declaration 前提；来源、声明 / 推导 / 传播标签和复合类型摘要可重建，保留目标值 / 行控制 / 求值上下文三根的闭包。全部五种节点和逐行表达式支持，复合字段不增加叶义务；Steps、PremiseEdges、Descriptors、PathBytes、OutputBytes 与 IR JSON 均有显式预算。图与类型共享，不展开表容量或所有来源路径。

[独立材料](../../contracts/core-field-origin-v0.1/README.md)包含 130 份 IR、758 个目标记录、46 个规则、42 个手算区分例与 43 类篡改。82 份记录包含静态缺口；记录核对通过不等于标签规则满足，无缺口也不等于非干扰证明。P1 完整类型 / 身份仍是前提，P1 标签比较只作兼容性回归；独立期望直接从 IR / P2 重建。旧 IR / P2 / query / effect / Evidence 保持，P4 与公共 support 另行审阅。

## 实现与验收边界

Rust 2024，`publish = false`，仅自有代码与标准库、禁止 unsafe，无第三方依赖、build script、过程宏或 native / FFI。唯一直接依赖为本地 `radishaxiom-digest 0.0.0`，其 [SHA-256 实现](../digest/README.md)由既有 runtime 提取，共享算法而不依赖 runtime 的产品能力。与 runtime 的 ASCII 闭合文档 parser 分开；不改变旧 runtime 协议，不让独立 Go checker 复用生产实现。

测试期望来自人工推导的规范向量、Unicode 标量与转义的数学对应关系，以及仓库既有的四题 12 个 candidate；不调用生产 helper 生成期望。`correct` / `wrong` 候选同样参与 JSON / 声明层回归，不据标签判定算法。负例覆盖语法、无效 UTF-8、代理对、解码重名、截断、规模、版本、声明闭合结构、数值范围、引用和键约束。数学整数比较还与小范围机器整数逐对对照，并使用人工排列的大整数检验精度边界；5,000 层合成记录引用分别验证无环和成环路径。声明测试中的合成 ID 仅满足词法，明确不当作真实内容摘要。

规范化测试另外使用 [Python 独立身份向量](tests/fixtures/type-identities/README.md)，逐字节比较 definition 和 ID；改变对象 / 声明 / 字段排序与转义仍得到同一结果，改变有语义的顺序或内容则拒绝旧 ID。遗漏域名、遗漏 NUL、错误域名、末尾换行与把 ID 包进摘要均有独立负例；仓库检查会重算生成一致性。SHA-256 的通用已知向量在共享包保留，不能把共享生产摘要实现当作独立 checker。

表达式测试包含人工构造的类型期望、深度 / 字面值 / 分支 / 绑定 / 未支持负例，以及四题 12 个候选中的全部 31 个逐行表达式；其期望来自既有输出字段声明和 filter 的 Bool 要求。用于提取表达式与上下文的 fixture 代码仅在测试中存在，不是生产节点解析器，不能把 31 个表达式通过外推为节点图通过。错误算法候选的表达式同样可以类型正确。

节点测试通过真实 `analyze_node_graph` 入口回归四题 12 个候选的 pretty / JCS 输入，不读取 expected outcome。新增同域合成输入的名称、类型、错误类别和定位期望由规范人工推导，覆盖改名、乱序、投影错配、引用 / 环 / 死节点、连接、分组、容量、预算和未支持传播；5,000 层链验证无环 / 成环行为，448 个小图组合以独立布尔传递闭包核对生产图算法。测试 builder 的摘要 helper 仅为合成输入构造类型 ID，不产生测试期望；声明身份正确性仍由独立 Python 向量验收。合成节点 ID 仅满足词法，明确不作为内容身份或完整 P1 通过证据。

[表达式 / 节点独立向量](tests/fixtures/node-identities/README.md) 逐例指定规范表达式结构，并以 Python `json` / `hashlib` 生成节点 definition 与身份期望，纳入仓库生成一致性检查。测试覆盖五类节点、JCS 字节顺序与 Unicode scalar 数组顺序、布尔规范化及幂等性、错误摘要域 / NUL / 换行 / wrapper、原位置诊断、深宽边界与不允许的重写；四题 12 个候选另通过真实节点规范化核对现有 ID，不以类型通过或重新生成 fixture 替代身份核对。

标签切片新增 11 项人工期望回归，覆盖所有已支持运算类别、常量 / 相同分支仍保留读取依赖、Option 绑定移位、嵌套记录、声明不足的跨节点传播、两侧 join 匹配控制、filter → map → group 的 count / sum、分组键的上游依赖，以及 5,000 层记录引用。最深表达式回归也执行标签分析；现有四题 12 个候选继续经过节点入口，AX-B04 三个候选另外核对控制摘要、priority 字段和原位置缺口。这里只验收保守分析，没有运行非干扰求解或独立 checker。

契约切片新增 17 项人工期望回归：四题 12 个候选的 21 条契约均经实际入口检查，pretty / JCS 得到相同分析；同域材料覆盖接口可见性、Unicode 名称与原数组索引、复合主键顺序、嵌套绑定及其恢复、聚合类型 / scale、零容量表和不含零的结果范围、闭合成员、外部操作拒绝、未支持与资源错误。字段、类型和错误路径期望不由生产推导器生成；这些测试不代表公式成立、非干扰证明或契约身份验收。

契约身份切片另增 9 项回归：[11 项独立契约向量](tests/fixtures/contract-identities/README.md) 逐字节核对 definition 与 ID，覆盖五类表操作中的规范化、绑定 / 键 / 角色保留、Unicode 名称、幂等性和摘要域负例。四题 12 个候选的 21 条契约通过真实身份入口，并确认同题候选的实现变化不改变接口契约 ID。坏子式、重复成员 / ID / 接口、节点身份错误与资源失败仍定位到原输入。身份正确与恒 false 公式、未证明范围或错误算法并不矛盾，这些测试不生成证明或完整 IR 凭证。

文档切片最初新增 10 项回归：[完整文档独立向量](tests/fixtures/document-identities/README.md) 核对类型 / 节点 / 契约组合、顶层排序、规范字节及文档身份。四题 12 个候选逐字节匹配已有 `.ir.jcs`，摘要匹配既有 `task.json` 的文档域摘要，pretty 输入通过规范化而被 strict 拒绝。覆盖仅 JSON 规范化仍不满足 IR 规范、转义 / 空白 / 换行、首个字节差异、输出名称 / 主键顺序变化、禁止内嵌文档摘要、原数组分析位置、结构 / 身份 / 未支持错误，以及原始字节 / 深宽预算。

支持边界审阅再增五项回归，独立完整文档向量由六个增至九个：不同范围 Int 的四种有序比较经过表达式、节点、契约、标签与文档身份路径，eq / 加法错型继续拒绝；记录 / Option<Record> 连接与表达式统一保持未支持，标量 / Option 标量连接继续通过；视觉相同的 NFC / NFD 输出名保持不同字节与文档身份。当时的两个文档入口和声明入口还拒绝未接受的 `0.2` / `1.0`；ADR 0017 实施后版本负例改为未知 `0.3` / `1.0` 并增加两版本摘要混搭。实现修复先由失败回归复现；支持问题、失败处理及完整矩阵对照见 [P1 审阅](../../docs/ir/p1-support-boundary-review.md)。

v0.2 切片新增 12 项回归，见[兼容材料](tests/fixtures/v0.2/README.md)：20 份迁移源逐字节 / 逐 ID 核对独立期望，18 份导出负例精确核对类别和路径，记录构造经过类型、规范化、标签、契约与文档入口；另覆盖旧版诊断、42 层记录构造及 5,000 层记录 / 节点引用迁移。源、目标共用明确资源限制，声明 / 节点依赖迁移不递归展开调用栈。

已安装并验收的宿主工具可按仓库约定离线执行：

```bash
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --locked --offline
```

完整 workspace 验证见[当前状态](../../docs/status/current.md#验证入口与本次审阅)。测试不是形式证明；未运行平台不能据此声称字节一致性已验收。

## P4-A 请求与模型解码

[ADR 0025](../../docs/adr/0025-p4-request-response-model-decoding.md)接受的 `solver` 模块提供 `plan_solver_request`、`parse_solver_response`、`decode_model_world`，以及请求 / 候选的严格重建比较入口。它从真实 IR / P2 / query 重建完整绑定与类型布局，以显式预算解析固定模型子集，再物化全部活动输入接口的世界候选；不启动 solver、不认证 stdout 来源、不重放 WF / Pre / 目标或产生 Evidence 状态。

[P4-A v0.2](../../docs/query/p4-request-response-model-v0.2.md)新增 `Cvc5Query0_3ModelV0_1`，只接受 v0.5 / query0.3；原 `Cvc5Query0_2ModelV0_1` 只接受旧四版。请求新版本绑定 query 规则与显式 compact 预算，混配拒绝；模型文法、世界候选格式、十二项参数及进程限值保持。新内部 adapter 为 `planned-not-calibrated`，旧 query 字节和 registry 保留。unknown 附带模型仍不能成为 SatModel；模型缺项、冲突、别名环、未知语法、活动范围 / Enum / 键错误与资源不足均拒绝。Text 只保持本域精确相等语义，None / inactive 载荷不外部化。类型 DAG、深字段路径、物化值与编码工作栈均显式有界；候选可能包含超过 IR 文档 JSON 深度的记录嵌套，严格候选复核通过重建字节，不将现有文档 parser 当作通用 world parser。

[合成材料与独立有限核对](../../contracts/solver-model-v0.1/README.md)区分手算值、协议解析、世界候选和真实反例。AX-B01 原容量旧四版查询仍受既有 1 MiB stdin 上限拒绝，新 v0.5 请求已通过字节门槛，不缩小容量或增限。运行 `cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir solver --lib --locked --offline` 可复核本组件；合成模型已接续下文 P4-B，真实执行与完整 Evidence 仍待验收。

[只读尺寸诊断](examples/inspect_ax_b01_queries.rs)实际生成 AX-B01 三候选 / 四 profile 的 72 份原查询，输出尺寸、DAG 可达项与相同项共享的字节估算；它不输出改写 SMT，不规划请求或运行工具。运行 / 复现与结果见[尺寸审阅](../../docs/query/ax-b01-query-size-review.md)。P4-B 的已接受范围见[规则](../../docs/query/p4-concrete-target-replay-v0.1.md)。

## 本地验证计划

[`verification::plan_compact_verification`](src/verification.rs) 接收规范 IR 原字节、生成器与求解器身份声明和显式 `VerificationLimits`。P1 严格读取，P2 从 IR v0.2 生成完整义务集。旧 IR 须先显式迁移。计划按 P2 的 ID 顺序返回只读的 `(Obligation, VerificationStep)`，不接收目标清单。

- `IrStructure` 使用计划中的严格规范文档。空效果和每个输出字段的来源分别保留 P3-E / F 推导原件。
- 其余目标交给 query v0.5 编码，P4-A v0.2 逐项重建绑定并生成请求。`requests()` 只枚举这些待求解请求。`check_requests` 按同一顺序核对整批请求正文的数量和规范字节，拒绝遗漏、重复、错序和身份错配。
- 查询单独传输时，用 `check_request_artifacts` 核对整批 `RequestArtifacts`。除请求正文外，每项还要匹配义务 ID 和 stdin 原字节。数量不符时报告预期和实际数量，单项错配时报告从零开始的请求序号和预期义务 ID。仅有结构义务时，空批次合法且没有可选的求解目标。
- 各组件预算照常生效。`max_total_artifact_bytes` 另计规范 IR、P2 全集、推导、请求正文、查询、符号与布局的累计字节，查询兼作 stdin 只计一次。该值不计临时分配或进程内存。超限、不支持或绑定错误都会中止整批，保留原因和适用的目标 ID。

[AX-B01 三候选测试](src/solver/tests/compact.rs)从各自 IR 准备计划后才对照[冻结测量](../../docs/query/compact-query-production-validation/ax-measurements.tsv)。每份计划的四项结构材料和九份请求来自实际义务集。测试使用合成身份，另有[整批拒绝用例](src/solver/tests/verification.rs)及[手算输入重放](src/solver/tests/compact_replay.rs)。[诊断宿主](../../docs/query/solver-execution-implementation-plan.md#验证计划与单目标启动声明)核完全部请求后，只为指定目标重建一份离线启动声明。该路径不认证工具来源、不执行求解器、不产生 Evidence 五态、不开放 P6。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --release --locked --offline -- \
  solver::tests::verification compact_ax_b01_original_capacity_all_supported_targets_fit_stdin \
  m1_prepares_exact_source_migration_and_nine_backend_requests \
  compact_candidates_preserve_full_capacity_pre_and_wrong_replay_distinctions
```

## P4-B 具体目标重放

`replay::replay_target` 接受已核验的 IR v0.2、完整 P2、目标 ID、声明的源码摘要、显式预算及直接 world / 绑定模型候选，返回四种内部观察之一：输入拒绝、Pre 拒绝、当前世界目标违反、当前世界未违反。`check_target_replay` 从同一输入重建规范字节；预算、格式、来源或功能拒绝没有部分成功制品。

实现复用 P1 的类型 / 图及规范表达式、P2 不可变义务对象、现有 `Integer` 比较与 JCS 字符串编码；只有模型来源路径调用 P4-A 候选重建。数学十进制加减、实际值、故障链与目标判定由 replay 模块承担，不调用 query 编码器、SMT 解释器或模型派生输出。world、值、故障链与观察编码采用平坦存储和显式工作栈；表达式递归受 P1 原 JSON 深度约束。容量按数学整数比较，不据声明容量预分配行。

总定义性记录目标自身及依赖失败；键 / 基数与覆盖使用局部 Ready 和容量前完整行；范围观察保存真实 Reach、操作数与数学结果；guarantee 区分程序故障、公式故障和 false。全部 assume 成立前不产生目标违反，其他 guarantee 的失败不会污染所选目标。

运行 `cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir replay --lib --locked --offline` 可重跑合成与本机验收。测试用既有 Python 具体解释器及新增动态位置观察独立核对完整有限见证；局部重复键 / 覆盖注入明确不是完整合法程序反例。费用由生产预算精确边界回归核对，独立 Python 只核对费用上限与输入绑定，不重建 Rust 分配费用。v0.1 详见[验收记录](../../docs/records/2026-10-13-p4b-validation.md)。

显式 `ReplayProfile::MapFilterJoinV0_2`（`axiom-p4-map-filter-join-replay-v0.2`）按 [ADR 0035](../../docs/adr/0035-p4-lookup-join-concrete-replay.md) 与 [P4-B v0.2](../../docs/query/p4-concrete-target-replay-v0.2.md) 扩展 `lookup_join` 节点，输出 `version: "0.2"` 的观察并新增闭合 `join-match` 原因（零匹配或多匹配均进入 `Ready = false`，不构造占位 `O*`），双上游失败固定先 `left` 后 `right`，`fields` 上下文记录 `[{left}, {right}]`。既有 `MapFilterV0_1` 字节、规则摘要及对 `lookup_join` 的拒绝保持不变；`group` 与聚合继续拒绝。本机逐行诊断另扩展识别嵌套 `match_option(lookup(...))` 保证（定位 `LookupEnumMismatch`、`MissingReferenceRow` 与 `MissingRow`，保持规范观察字节与用量不变，敏感字段声明下返回 `Unavailable`），`reduce_witness` 在 `MapFilterJoinV0_2` 上可将 `wrong-constant-tier` 基础 4 行输入经两轮缩减至 2 行（`C1` + `O1`），同时确认 `wrong-unique-match` 3 行均必要。运行 `cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib replay::tests::join --locked --offline` 可复跑上述 8 项回归，详见[v0.2 验收记录](../../docs/records/2026-12-20-p4b-lookup-join-validation.md)。

显式 `ReplayProfile::MapFilterJoinGroupV0_3`（`axiom-p4-map-filter-join-group-replay-v0.3`）按 [ADR 0036](../../docs/adr/0036-p4-group-concrete-replay.md) 与 [P4-B v0.3](../../docs/query/p4-concrete-target-replay-v0.3.md) 扩展 `group` 节点、`group-conservation` 义务及 `count_where` / `sum_where` 聚合表达式，输出 `version: "0.3"` 的观察。聚合位置 `numeric-range` 见证使用 `matched_rows` 而不填伪 `operands`；`group` 的 `row-coverage` 先对期望分组键去重再双向核对；`group-conservation` 先按组再按全局独立复算守恒；`sum_where` 仅在 `predicate == true` 时求值 `value`。本机逐行诊断另扩展识别分组汇总查找保证（`RowIssue::MissingGroupRow` 与 `RowIssue::AggregateMismatch`，保持规范观察字节与用量不变，含敏感声明时返回 `Unavailable`），`reduce_witness` 可将 `wrong-single-group` 3 行基础输入缩减至 1 行（`E1`），并将 `wrong-unit-sum` 3 行裁剪无关账户 `A2` 至同组 2 行（`E1` + `E2`）。既有 v0.1 / v0.2 冻结边界及 v0.3 对 `exists_rows`、`noninterference` 的拒绝均保持不变。运行 `cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib replay::tests::group --locked --offline` 可复跑上述 7 项回归，详见[v0.3 验收记录](../../docs/records/2026-12-20-p4b-group-validation.md)。

独立双世界入口 `replay::replay_noninterference` 与 `replay::check_noninterference_replay`（`NoninterferenceReplayProfile::PairV0_1`，`axiom-p4-noninterference-replay-v0.1`）按 [ADR 0037](../../docs/adr/0037-p4-noninterference-concrete-replay.md) 与 [P4-B 双世界 `noninterference` v0.1](../../docs/query/p4-noninterference-replay-v0.1.md) 消费一对规范输入世界，导出 `format: "axiom-p4-noninterference-replay-observation"`（`version: "0.1"`）。按固定次序核验整图支持集（复用 v0.3 节点/表达式集合，继续拒绝 `exists_rows`）、双侧 `WF`（带 `side`）、双侧 `Pre`（带 `side`）与公开等价 `I1 ~=public I2`（不满足时返回独立 `pair-not-public-equivalent`），再对两侧 DAG 求值并比较终止对称性（`termination-mismatch`；双侧均故障返回 `target-not-violated` + `program_ok: false`）、输出行存在性（`row-presence-mismatch`）与全字段值（`field-value-mismatch`）；敏感输入位置仅记录 `{interface, key, path}`，输出敏感字段或含敏感子字段的 `Option<Record>` 固定 `values_redacted: true` 绝不回显原文。配套 `replay::reduce_noninterference_witness` 按接口序与规范主键序同步试删左右行对，仅在严格保持同一 `result_bytes()` 时保留删除（AX-B04 两类泄漏从 2 行输入对缩减至 1 行 `T1`，非违例 0 尝试，不声称最小性且绝不回显敏感原文）。单世界 v0.1 / v0.2 / v0.3 冻结字节与拒绝 `noninterference` 保持不变。运行 `cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib replay::tests::noninterference --locked --offline` 可复跑 8 项回归（35 组独立 Python 交叉验收向量、脱敏、隔离、篡改、八项差一预算与双世界反例缩减），详见[双世界 `noninterference` 验收记录](../../docs/records/2026-12-20-p4b-noninterference-validation.md)。配套 [`verification::preview_dual_world_verification`](src/verification/dual_world.rs) 按 P2 全集顺序统一承接结构推导、左右单世界重放（可选叠加 `query v0.5` / P4-A v0.2 请求）与双世界 `noninterference` 重放；不改动既有 `plan_compact_verification` / `preview_verification` / `build_offline_batch` 的失败关闭边界。实测 AX-B04 原容量（`capacity = 100`）15 项单世界动态义务中 12 项（`totality` / `key-cardinality` / `row-coverage`）位于 1 MiB 内，3 项 `contract-guarantee`（~1.42 MiB）触发 1 MiB `StdinBytes` 失败关闭，详见[AX-B04 预览与尺寸审计](../../docs/records/2026-12-20-ax-b04-dual-world-preview-and-query-size.md)。

这些观察只针对给定输入，不填 Evidence 五态，不认证 solver 来源，也不构成普遍证明。[合成首题](../../docs/records/2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)已有独立复核记录。真实执行、完整实际 Evidence 和同一摘要的独立复核仍待验收。旧四版 AX-B01 stdin 尺寸拒绝保持不变，新 v0.5 请求的字节门槛由[验证计划](#本地验证计划)另行核对。真实求解资源仍待校准。

### AX-B01 本机逐行诊断

以下示例使用同一组[手算输入](../../scripts/generate-p4b-hand-vectors.py)。[本机验证记录](../../docs/records/2026-12-13-closeout.md#本机验证)列出了三个候选的结果和未覆盖范围。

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

调用 [`replay::diagnose_target`](src/replay.rs) 时，沿用 `replay_target` 的 profile、`ReplayInput` 和显式 `ReplayLimits`。直接重放传入规范 IR、对应的完整 P2、目标义务 ID、重放源码身份及 `ReplayWorldInput::Provided(world)`。返回的 `DiagnosedReplay.observation` 保留原规范字节、摘要和用量。契约为假时原观察仍指向公式根。另查 [`DiagnosedReplay.diagnosis`](src/replay/diagnosis.rs) 获取本机解释。

```rust
use radishaxiom_ir::replay::{diagnose_target, ReplayProfile, RowDiagnosis};

let result = diagnose_target(ReplayProfile::MapFilterV0_1, input, limits)?;
match &result.diagnosis {
    RowDiagnosis::Explained(row) => println!("{row}"),
    RowDiagnosis::Unavailable => println!("保证为假，无法定位到具体行"),
    RowDiagnosis::NotApplicable => println!("重放结果为 {:?}", result.observation.outcome()),
}
```

- `Explained` 给出义务、契约、所选分支路径、键和两端表名。`ValueMismatch` 保留减法两端的字段与值、契约要求值和输出实际值。`MissingRow` 报告输出缺行，`UnexpectedRow` 报告[不应出现的键](#未结算订单被错误列出)。`MissingInputKey` 报告[输出键查回输入失败](#双输入下的反例缩减)，键取自实际输出行。[库存值对照](#库存值与遗漏的业务约束)使用 `FieldMismatch` 保留直接比较的输入和输出字段名及各自整数值。可用 `Display` 显示，文本键会转义。
- `Unavailable` 表示保证为假但不能可靠定位。只解释根为 `forall_rows` 的有限形状。从输入按单个文本主键查输出时，支持 `if` 与 `match_option` 中的缺行返回假、仅允许缺席、输出整数字段等于输入整数字段或输入两字段之差。从输出查输入时，仅支持按同名单文本主键直接查找并要求命中。任一记录声明含敏感字段时不提供行详情。
- `NotApplicable` 表示未发生上述保证为假的情形。输入拒绝、前置拒绝、程序或公式故障、未违反及其他目标均以原观察为准。错绑、格式或资源错误沿用 `ReplayError`。

普通诊断只暂存首个失败行的现场，仍按原顺序检查后续行。[逐目标对照](#同一程序换输入后的逐目标观察)需要核对整张表时，另按该目标重放，记录成功与失败分支。若后续求值发生故障，保留故障原因。诊断只用剩余预算，`DiagnosedReplay.usage` 包含额外的字段检查、值与文本复制用量。`output_bytes` 仍限制规范观察。诊断阶段超限返回 `ReplayStage::Diagnosis` 资源错误，无部分结果。[Evidence 中止映射](src/evidence_review/backend/interruption.rs)拒绝把诊断或缩减阶段的本机资源错误记为 P4-B 重放中止。

诊断不写入规范制品，不增加 Evidence 或证明覆盖。[诊断回归](src/replay/tests_diagnosis.rs)另核对改键、分支、多个目标、拒绝路径、预算边界与改动前的三个观察摘要。

### AX-B01 反例缩减

[`replay::reduce_witness`](src/replay/reduction.rs) 保留 `original_input` 的原件引用以及 `original` 的完整重放和诊断。只有原诊断为 `Explained` 时才试删。输入拒绝、前置拒绝、故障、没有违反目标或无法定位到行时，沿用原观察，尝试次数为零。

按规范输入的接口序和主键序，每行试删一次。每次都将剩余行作为直接输入，用同一份 IR、完整 P2、义务 ID、生成器和重放预算重新检查输入、所有前置条件和所选目标。只有与原始诊断完全相同才保留删除，包括契约、分支路径、表、键、错误类型和已有金额。若原输入来自模型，原观察保留已核对的模型绑定，删行后的输入始终使用 `Provided`。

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

原输入和每个候选各使用一份 `replay` 预算。为缩减而解析原输入和构造全部候选合用另一份，沿用 P4-B 平坦编码。`max_attempts` 与 `max_candidate_bytes` 分别限制整轮试删次数和候选输入的累计规范字节，均包含被拒的尝试。超限、格式错误或错绑均返回 `ReductionError`，不交付中间结果。只有严格减少行数且重放确认的输入才返回 `Some`。一轮结束后无可保留的删除则返回 `None`。本机结果只称[已缩减见证](../../docs/evidence/axiom-evidence-v0.md#最小性)，不证明最小性，不写入 Evidence。

在[反例缩减测试](src/replay/tests_reduction.rs)中，两个错误候选依次尝试保留 `[b,c]`、`[a,c]`、`[a]`。第一组无法重现原错误，后两组都能重现。最终只需 `a` 即可重现净额不符或缺行。另加一条要求 `b` 存在的前置条件时，结果保留 `[a,b]`。[紧凑查询重放测试](src/solver/tests/compact_replay.rs)另用合成材料核对模型来源。两组测试都可离线运行。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --release --locked --offline -- \
  replay::tests::reduction compact_candidates_preserve_full_capacity_pre_and_wrong_replay_distinctions \
  --nocapture --test-threads=1
```

## AX-B01 本地验证预览

运行以下[预览测试](src/verification/tests.rs)，可查看三个候选在[手算输入](../../scripts/generate-p4b-hand-vectors.py)上的逐义务清单。直接预览只需要规范 IR v0.2、输入原字节、声明的生成器源码身份和显式预算。测试中的身份只用于本机回归。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --release --locked --offline \
  verification::tests::ax_b01_preview_covers_the_complete_set_without_requests -- --nocapture
```

| 候选 | 结构材料 | 本次输入上的九项后端目标 | 尚缺实际后端结果 |
| --- | --- | --- | --- |
| `correct` | 4 项 | 9 项均未违反 | 9 项 |
| `wrong-add` | 4 项 | 8 项未违反，业务保证要求订单 `a` 净额为 0 分，实际为 20 分 | 9 项 |
| `wrong-drop-zero` | 4 项 | 8 项未违反，业务保证要求的订单 `a` 缺行，`row-coverage` 未违反 | 9 项 |

[`verification::preview_verification`](src/verification/preview.rs) 与[验证计划](#本地验证计划)共用 P1 严格读取、完整 P2 和结构推导。每个后端目标以同一输入直接调用 `diagnose_target`。预览按 P2 顺序返回 `steps()`，也可用 `step(id)` 查单项。结构项可查看规范 IR、空效果推导和各输出字段的来源推导。`pending_targets()` 中每一项都缺实际后端结果，包含输入拒绝、前置拒绝或观察到违反的情形。仅含结构项时不执行输入重放。

```rust
use radishaxiom_ir::verification::{PreviewStep, preview_verification};

let preview = preview_verification(ir, world, generator, None, limits)?;
println!("{preview}");
if let Some((target, PreviewStep::Solve(pending))) = preview.step(id) {
    let observation = &pending.replay.observation;
    println!("义务 {}，输入 {}，观察 {}", target.id(), preview.world_digest(), observation.artifact_digest());
}
```

传入 `Some(&plan)` 时，预览先核对同一份 IR、P2 和步骤数，再逐项比对结构原件及请求的版本、源码身份与目标绑定。缺项、多项、重复、错序或跨候选错绑会中止整批，即使查询字节相同也不能替换请求。已有请求只供查看，预览不构造请求、不认证求解器、不产生 Evidence。外部交接仍须由 `check_request_artifacts` 核对请求正文及查询原字节，再由[诊断宿主](../../docs/query/solver-execution-implementation-plan.md#验证计划与单目标启动声明)按指定身份和预算重建单项目标声明。

`PreviewLimits` 分别指定义务、空效果、字段来源和每次重放的预算。`max_total_artifact_bytes` 累计 IR、P2、输入各一次，以及各项推导和规范观察的字节。借用的已有计划不重复计费。超限、格式错误或不支持的目标均不返回部分清单。用[已缩减见证](#ax-b01-反例缩减)再次预览时，按相同义务 ID 对照，保留各自的输入与观察摘要。

`verification::batch::build_offline_batch` 在同一 `VerificationPlan` 和 `VerificationPreview` 上生成单候选的 canonical 离线清单，`check_offline_batch` 从相同输入逐字节重建并拒绝清单变异。多候选批次由 `build_offline_batch_summary` 生成 `axiom-offline-verification-batch-summary` v0.1 汇总，记录各候选的清单摘要、结构材料数、待求解请求数、四类本机重放观察计数（`input-rejected` / `pre-rejected` / `target-not-violated` / `target-violated`）及缺失后端结果计数；`check_offline_batch_summary` 与 `check_offline_batch_handoff` 分别逐字节复核汇总和整批请求/查询原件、单候选清单与汇总绑定，拒绝空批、重复 `(ir_artifact, world_artifact)`、重排、缺漏、超限与任意字节变异。诊断宿主可通过 `StartupDeclarationPlan::from_offline_batch` 在规划单目标启动声明前同步核对单候选离线清单。所有清单和汇总均将 `backend_result` 固定为 `missing`，不产生后端结果、Evidence 状态或执行许可。当前完整清单与汇总只对 AX-B01 的 map / filter 支持集合开放，join、group 和双世界目标仍按既有 query / replay 支持边界拒绝，不生成占位请求或结果。

## AX-B01 验证结果解释

RadishAxiom 用一组虚构订单检查三个程序是否遵守同一条规则。已结算订单须按订单号列出，净额为小计减折扣。折扣允许等于小计，因此净额为 0 的订单也要保留。未结算订单不应列出。

在仓库根目录运行以下测试，查看[三候选报告](src/verification/tests/explanation.rs)。报告先给出规则与逐行对照，再附三份完整技术说明。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --release --locked --offline \
  verification::tests::explanation::claims_come_from_the_ir_and_findings_from_this_world_only -- --exact --nocapture
```

| 订单 | 状态 | 小计（分） | 折扣（分） | 规则要求 | `correct` | `wrong-add` | `wrong-drop-zero` |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `a` | 已结算 | 10 | 10 | 0 | 0 | **20** | **未列出** |
| `b` | 已结算 | 20 | 5 | 15 | 15 | **25** | 15 |
| `c` | 未结算 | 8 | 0 | 不列出 | 未列出 | 未列出 | 未列出 |

[订单表格](src/verification/tests/explanation/orders.rs)仅用于公开的合成样本。输入列直接读取本次原件，预期列按上述规则手算。输出列用同一 IR、义务集和输入[再执行一次](src/replay/tests_diagnosis.rs)，按订单号读取结果表。逐行诊断只定位首处错误，因此 `wrong-add` 对 `b` 算出的 25 来自这次额外执行。它没有增加规范观察或独立复核次数。

通用 [`preview.explain(max_output_bytes)?`](src/verification/explanation.rs) 生成下方的技术说明，不展开调用方的整张输入或输出表。输出预算按 UTF-8 字节计算。超限时返回 `ExplanationError::OutputLimit`，不返回部分文本。

先核对 [IR 中的命题](src/verification/explanation/claims.rs)。三候选的前提都允许折扣等于小计。保证要求按订单键查找输出，已结算订单即使净额为零也必须存在，净额为小计减折扣，未结算订单不得出现。候选的筛选条件和映射算式另列。契约和节点后的路径相对于对应的 `definition`。超出支持形状时保留定位和原因，含非公开字段时省略字段、表达式和行详情。

再核对实际输入。报告以 IR 文档及原件、P2、义务 ID 关联输入和观察摘要。对 `wrong-drop-zero`，订单 `a` 的缺行违反业务保证。[逐行诊断](src/replay/diagnosis.rs)从已求值的筛选节点确认该行未被选中。两处 `row-coverage` 按实际选择及键映射检查，双向匹配均成立。只留 `a` 仍缺行，只留 `b` 则未见缺行。每次重放都保留各自的观察。未选中、关系检查不适用、输入拒绝和前提不成立须分开读。

| 材料范围 | 具体输入或反例的独立复核 | 依赖后端声明 | 独立规则或证书验证 |
| --- | --- | --- | --- |
| 任一候选的直接输入，含附齐请求的情况 | 0/9，逐目标本机观察 | 0/12，无实际声明 | 0/12，无同摘要独立回执 |
| 合成 `attestation` 包，仅本仓读回 | 0/0，无输入重放 | 9/12，仍依赖后端 | 0/12，三份结构推导仍待独立复核 |
| 同一合成包，另核对已接受的回执 | 0/0 | 9/12，回执标为 `trusted` | 3/12，回执报告空效果及两个字段来源的规则重放 |

第一列按目标与输入计。直接输入按预览中每项观察计，合成包只计结果所选、已完成的 P4-B 重放，含仍为 `unknown` 的尝试。后两列分母均为同一 P2 的全部 `prove` 目标。结构读取为 `check`，不计入三列。零分母表示不适用。三行各自解释其材料，不能相加或跨行转移结论。

[`preview.explain_with_simulation(max_output_bytes, evidence_pin, bytes, resolve, limits, context)`](src/verification/explanation/simulation.rs) 用外部固定的原件和批次摘要执行 [Evidence v0.2 读回](#evidence-v02-候选读回)，比较重建的完整 P2 及 IR 绑定。缺件报告所缺摘要，错绑拒绝整份报告。合成区列出程序结论、消费策略、所选执行、工具声明和全部剩余信任。即使合成输入与直接输入摘要相同，来源也不合并。对 `satisfied` 的合成声明改用 `CertificateRequired` 时，消费结果为 `Incomplete`。

另有回执时，使用[离线整包检查](../../scripts/check-evidence-exchange-result.py)的内部选项。五个摘要都由调用方在包外核定，`--explain` 依次接收 IR、P2 和 Evidence 的原件摘要。

```sh
python3 -I -B scripts/check-evidence-exchange-result.py --bundle-root "$bundle" --result "$receipt" \
  --request-pin "$request_pin" --batch-pin "$batch_pin" --explain "$ir_pin" "$p2_pin" "$evidence_pin"
```

命令只读回模拟范围的报告和引用。只有已接受的回执才统计其报告的覆盖，具体重放须在同一条检查中绑定目标、输入和观察。缺件或拒绝时不推算覆盖。命令不运行 Checker，不认证其执行来源。回归见[合成包与消费策略](src/evidence_review/backend/tests/independent.rs)和[错绑及缺件](../../scripts/test-evidence-exchange-result.py)。本机解释不修改规范制品，不补实际后端结果，不开放 P6。

### AX-B01 订单修正前后对照

在仓库根目录运行[四组对照](src/verification/tests/explanation/orders.rs)。每组先列原程序和修正候选的逐行输出，再给出变更、归因和两侧各自的完整义务清单。金额单位为分。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::orders::order_repairs_on_the_same_input -- --exact --nocapture
```

| 原程序 → 修正候选 | 原始三行 | 只保留 `b` |
| --- | --- | --- |
| `wrong-add` → `correct` | `a` 从 20 恢复为 0，`b` 从 25 恢复为 15。原诊断定位到 `a` | 首处差异变为 `b`，25 恢复为 15 |
| `wrong-drop-zero` → `correct` | `a` 从缺行变为有行且净额为 0，`b` 仍为 15 | 两侧都是 15。原本未触发缺行，无法据此认定修正 |

三行输入中的 `c` 在两侧都未列出。原缺行违反业务保证。两侧各两项 `row-coverage` 都按本侧程序实际选择和映射的键检查，双向匹配均成立。

分别用 [`preview_verification`](src/verification/preview.rs) 从各自的规范 IR 重建 P2，再调用 [`original.explain_change(&candidate, max_output_bytes)`](src/verification/explanation/change.rs)。四组对照中前提、保证、输入输出接口、类型和字段标签均未变，变化在实现。直接输入字节或生成器声明不同会拒绝对照。相同契约不代表两侧义务 ID 相同，须按本侧的 IR、P2、目标和观察摘要追溯。

订单归因复用[保证的结构识别](src/verification/explanation/claims.rs)。订单保证按输入字段选择分支、按键查输出，要求命中时的字段等于两个输入字段之差。输入相同且只改实现时，原失败行的分支和期望值固定。原诊断定位到 `then/some` 的差值不符或 `then/none` 的缺行，且候选在该输入上满足同一保证时，可据此判断原键已恢复。两侧都违反时，还须[逐键核对行是否出现及实际比较值](#同一条保证下的部分修正)。逐行表另用本侧程序执行，能核对第二处错误及恢复行的实际值。通用解释不读取样例名，也不为缺行补值。

同一键从净额错误变成缺行，或补回行后净额仍错，该键仍违反保证。其他键单独核对。改变前提、保证集合或输出接口时保留归因未确定。把 `b` 的小计改为 100000 后，加法结果超出声明范围，候选分别违反数值范围、总性和业务保证。此时看[映射越界的修正对照](#同一输入下修正映射越界)，区分没有产出净额与保证查不到行。

四组对照每侧均有 4 项结构材料和 9 项本机观察，仍缺 9 项实际后端结果。按[直接输入的覆盖口径](#ax-b01-验证结果解释)，具体输入独立复核为 0/9，依赖后端声明、独立规则或证书验证各为 0/12。

### 多项保证的修正归因

[双输出回归](src/verification/tests/explanation/guarantees.rs)只在测试中组合 AX-B01 的规范 IR。两份输出都应保留已结算订单，净额为小计减折扣。基线的 `net_orders` 使用 `wrong-add`，`net_copy` 使用 `wrong-drop-zero`。同一张三行表上，两条保证的首个失败键都是 `a`。

| 实现 | `net_orders` 的保证 | `net_copy` 的保证 | 结构材料 + 本机观察 |
| --- | --- | --- | --- |
| 双错误基线 | `a` 净额为 20 分，应为 0 分 | `a` 缺行 | 6 + 18 |
| 只修正 `net_orders` | `a` 恢复为 0 分，本次未违反 | `a` 仍缺行 | 6 + 18 |
| 只修正 `net_copy` | `a` 仍算成 20 分 | `a` 恢复且符合等式，本次未违反 | 6 + 15 |

只修正 `net_copy` 后，两份输出共用筛选节点，少一组总性、键与容量、行覆盖义务。两条保证在 P2 中的排列顺序也发生了反转。[变更解释](src/verification/explanation/change.rs)在每侧只取 `contract-guarantee` 目标，用 `subject.id` 对应本侧的规范保证，再按契约 ID 关联两侧的目标和观察。测试另从 P4-B 观察正文核对契约 ID。两侧各自按完整义务集计数，仍缺与本机观察等量的实际后端结果。

多项保证只在两侧前提、保证集合、接口、类型和字段标签均未变且实现有变化时逐项归因。报告区分修正、仍违反、新增违反和原本未触发。仅剩相同数量的保证不能支持归因，把一项换成恒真也会报告保证变化。输入或前提拒绝、原程序求值故障均不足以认定某行恢复。全程使用直接输入，不改变原 AX-B01 题集和三候选的 13 项义务。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::guarantees::one_repaired_guarantee_does_not_clear_the_other -- --exact --nocapture
```

### 双输出越界的分步修正

[双输出算术回归](src/verification/tests/explanation/guarantees/faults.rs)在合成图上保留两条保证。`net_orders` 选择所有已结算订单，`net_copy` 还会筛掉零净额订单。两张映射起初都把小计与折扣相加。每次只换一处加法为减法，前提、保证、接口、类型、字段标签和各自的筛选来源不变。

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

另用[同一程序换输入](#同一程序换输入后的逐目标观察)反查。固定两处加法和 `b`，让 `a` 的小计、折扣同为 10 分，再同为 60000 分，最后恢复到 10 分。三次本机违反项为 2、4、2。两条保证均从结果为假转到 `program-fault` 再回到假。故障期间不沿用逐行值。每次各列 18 份观察，首尾各目标的观察摘要相同，共 36 份不同观察。重复输入没有增加覆盖。

**两个端口共用映射时按节点计数。** 另取仅含 `b` 的输入，两份输出都用原来的已结算筛选。两条保证最初引用同一处越界。只改一个端口，两个端口就引用不同映射。二者都改好后再次共用映射。此时同一映射减法到达 1 次，两条保证各自执行 1 次减法。

| 本机图 | 结构材料 + 具体观察 | 越界映射数 | 本机违反项 | [三类覆盖](#ax-b01-验证结果解释) |
| --- | --- | --- | --- | --- |
| 两个筛选，各自映射，仅 `b` 且小计 99996 | 6 + 18 | 2、1、0 | 6、4、0 | 0/18、0/23、0/23 |
| 同一筛选，共用加法 | 6 + 11 | 1 | 4 | 0/11、0/16、0/16 |
| 同一筛选，分别加减 | 6 + 15 | 1 | 4 | 0/15、0/20、0/20 |
| 同一筛选，共用减法 | 6 + 11 | 0 | 0 | 0/11、0/16、0/16 |

[目标绑定](src/verification/explanation/change/arithmetic.rs)从各侧完整 P2 集合读取节点、契约和表达式路径。[报告](src/verification/explanation/change/arithmetic/outputs.rs)每侧只展开一次每个映射，再按契约 ID 列出前后引用的映射、保证目标和观察。首个故障须由两条保证各自的 `cause.location` 指向同一范围见证，不能从输出名、行键或目标次序推断。反向变更会区分某个输出改用越界映射和全图新增故障。改动筛选来源、混入分支或改写保证时，不据此认定直接算术修正。每侧仍缺与具体观察等量的实际后端结果。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::guarantees::faults:: -- --nocapture --test-threads=1
```

### 同一条保证下的部分修正

[合成对照](src/verification/tests/explanation/partial.rs)保留原始三行和订单契约，只替换 `wrong-add` 映射净额的表达式。条件取自漏行候选对折扣和小计的相等检查。两个分支分别复用原减法和错误加法，互换分支即可改变修正范围。单位为分，未结算的 `c` 在三份输出中都未列出。

| 程序 | `a` 应为 0 | `b` 应为 15 | 首个失败键 | 同一保证的结论 |
| --- | ---: | ---: | --- | --- |
| `wrong-add` | 20 | 25 | `a` | 两行净额均错 |
| 仅相等时减 | 0 | 25 | `b` | `a` 已恢复，`b` 仍算错 |
| 仅不相等时减 | 20 | 15 | `a` | `b` 已恢复，`a` 仍算错 |

首个失败键不变也可能修好后一行。从只修好 `a` 的候选换回 `wrong-add` 时，首个失败键从 `b` 变成 `a`，实际是 `a` 新增错误，`b` 仍算错。只给订单 `b` 对照这两份程序，两侧都是 25，未观察到修正。另用改键、改金额、移除前提、加法越界及诊断和报告预算不足核对归因边界。替换保证后，即使两侧都违反各自的保证，也不能按同一保证归因。

[`explain_change`](src/verification/explanation/change.rs)在字段公开、只改实现且同一差值保证的违反能定位到数值不符（`then/some`）、缺行（`then/none`）或禁止出现的行（`else/some`）时，按各自预览的原件、目标和预算重放违反侧的保证。两侧都违反时，各重放一次，按输入顺序核对主键与分支。两侧都执行字段等式时，期望值也须相同。只有一侧违反时，逐键列出该侧的错误，另一侧的结论由同一输入上满足全称保证得出。

[本机诊断](src/replay/diagnosis.rs)保留实际查键结果和命中后等式比较的值。重放生成的规范观察须与本侧预览逐字节相同，首处诊断也须相同。诊断开销使用剩余预算，超限时整份解释失败。普通预览仍只报告首处，求值故障不作逐键修正归因。

三个程序各有一项保证违反。原程序有 13 项义务，合成候选因多一个算术范围目标各有 14 项。分别缺 9 和 10 项实际后端结果，具体输入独立复核为 0/9 和 0/10，后端声明与独立规则或证书覆盖均为 0/12 和 0/13。重放未增加观察数，合成候选不加入首题基准。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::partial::only_one_amount_is_repaired_under_the_same_guarantee -- --exact --nocapture
```

### 同一保证下缺行与净额错误并存

[混合错误回归](src/verification/tests/explanation/mixed.rs)在测试中组合 `wrong-drop-zero` 的筛选和 `wrong-add` 的加法。原始三行中，`a` 缺行，`b` 算成 25 分，`c` 按要求省略。两个错误落在同一项业务保证上。两项 `row-coverage` 仍按程序实际选择和映射的键双向匹配。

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

### 未结算订单被错误列出

[多余行回归](src/verification/tests/explanation/unexpected.rs)只在测试中将筛选谓词改为恒真，仍按小计减折扣计算。原始订单 `c` 未结算，原程序却列出该行，净额为 8 分。错误在该键出现。保证在 `expression/body/else/some` 直接返回假，没有执行净额等式。8 分取自另一次执行的结果表。两项 `row-coverage` 仍按实际筛选与映射的键匹配。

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

### 输出键来源与保证的查找范围

**原题的单张输入表不能凭空产生新键。** [合成回归](src/verification/tests/explanation/output_keys.rs)先放行全部订单，再尝试在 `map` 中保留已结算订单号、把未结算的 `c` 改为常量 `x`。[IR v0.2](../../docs/ir/axiom-ir-v0.2.md#map)要求输出主键直接读取源主键，允许一一改名，禁止用条件表达式计算键值。`filter` 只能删行。[P1](src/nodes/typing.rs) 在 `/nodes/0/definition/fields/1/expression` 返回 `InvalidKeyProjection`。即使去掉 `c` 也会拒绝。该候选没有义务集、输出或行覆盖观察。

**另一张表可以提供保证未查的键。** 另建两份独立的双输入程序，都声明 `orders` 和 `other`。两侧的前提、保证、接口、类型和标签一致。前提与保证沿用原题，只遍历 `orders`。同一次对照中输入原件相同，程序只改变筛选来源。两张表共有的 `a`、`b` 内容相同。`orders` 的 `c` 未结算，`other` 的 `x` 已结算，两笔都是小计 8 分、折扣 0 分。下表按手算期望核对另一次实际执行读回的完整输出，金额单位为分。

| `orders` | `other` | 从 `other` 取行 | 从 `orders` 取行 | 原保证查不到的输出键 |
| --- | --- | --- | --- | --- |
| `a,b,c` | `a,b,x` | `a=0,b=15,x=8` | `a=0,b=15` | 仅前者有 `x` |
| `c` | `x` | `x=8` | 空表 | 仅前者有 `x` |
| `a,b` | `a,b` | `a=0,b=15` | `a=0,b=15` | 均无 |

三组对照每侧各重建 13 项义务，9 项本机观察均未违反，仍缺 9 项实际后端结果。保证只按 `orders` 中的键查找 `net_orders`。两项 `row-coverage` 分别核对本侧实际筛选、映射的键，均双向匹配。`x` 有来源，但原保证未检查它。是否要求所有输出键都能在 `orders` 中找到，须另有业务依据。不能把它计作原保证违反或据此认定原题漏写了约束。

对支持的公开单文本主键差值保证，[`explain` 和 `explain_change`](src/verification/explanation/change.rs)在程序和保证均求值成功时按本侧目标[再次重放](src/replay/diagnosis.rs)。先固定规范观察，再沿 `filter`、`map` 追溯来源并读取实际行数。来源不同时按主键顺序核对输出表与保证遍历的表，逐项列出未查的键。重放须与预览的规范观察字节和诊断一致，使用本侧重放上限，诊断或报告超限时拒绝整份解释。该检查不增加观察、义务或独立复核次数。

另测原程序列出 `c`、候选只列出 `x`。报告指出候选不再违反原保证，保留未查的 `x`，整体修正未确定。只给 `orders` 留下 `b` 而输出只有 `a` 时，缺少 `b` 仍违反原保证。被遍历的表为空时，另一张表有行也不能据此声称原错误未触发。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::output_keys:: -- --nocapture
```

### 补充输出键保证与修正筛选来源

[双输入回归](src/verification/tests/explanation/output_keys/requirement.rs)另给一条合成要求，`net_orders` 的每个 `order_id` 都须存在于 `orders` 中。它只约束键是否存在。是否已结算、净额是否正确仍由原保证检查。这里沿用上节两张三行表，金额单位为分。每次只改变一项，重新生成全部义务，另一次执行读回完整输出。

| 实现与契约 | 实际输出 | 本次发现 | 义务数 | 本机观察中违反的项数 |
| --- | --- | --- | --- | --- |
| 从 `other` 取行，只有原保证 | `a=0,b=15,x=8` | 从 `orders` 查输出，未查 `x` | 13 | 0/9 |
| 只增加逐输出键查回 `orders` 的保证 | `a=0,b=15,x=8` | 查到两行，`x` 走 `expression/body/none`，只有补充保证为假 | 14 | 1/10 |
| 保留两条保证，只把筛选来源改为 `orders` | `a=0,b=15` | 不再列出 `x`，两行均查到 | 14 | 0/10 |

三份程序均有 4 项结构材料，两项 `row-coverage` 均双向匹配，仍分别缺 9、10、10 项实际后端结果。只给 `orders` 留下未结算的 `c`、`other` 留下已结算的 `x` 时，前两份都输出 `x=8`，修正后输出为空，补充保证没有执行逐行查找。若两张表都有 `c`，但只有 `other` 将它标为已结算，查回输入成功，原保证仍在 `else/some` 拒绝该行。

调用方须自己提供补充了保证的候选。[解释入口](src/verification/explanation/change/output_keys.rs)只识别公开的同名单文本主键，核对 `forall_rows` 的输出表、按当前行主键查找的输入表，以及 `some` 为真、`none` 为假的两臂。它将[重放](src/replay/diagnosis.rs)中每行实际执行的分支与原保证未查的键逐一核对。两侧输入、生成器、实现、前提、原保证、类型与接口均须一致，且原保证未违反、补充保证实际违反，才有区分见证。

用 `explain_change_with_output_key_requirement` 另给 `OutputKeyRequirement { input: "orders", output: "net_orders", key: "order_id" }` 后，报告才会据此指出原保证遗漏了约束。调用方的要求来源未经认证，不生成义务。改用 `explain_change` 保留相同观察，业务遗漏未确定。反向只删补充保证会使违反消失，但 `x` 仍在，属于保证削弱。保持两条保证修正实现时逐条归因，移除 `x` 后仍可能算错 `a`、`b`。

**换输入须重放。** 手选 `orders` 为空、`other` 只有 `x` 时仍可复现同一目标在 `x` 的失败。若保留 `other` 全表，则 `a`、`b` 也查不到。只留 `b` 时同一目标仍为假，失败键已经改变。两表都为空时不再违反。四种输入都拒绝复用原观察。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::output_keys::requirement:: -- --nocapture
```

### 双输入下的反例缩减

[缩减回归](src/verification/tests/explanation/output_keys/reduction.rs)选择上节补充保证的目标。`MissingInputKey` 的首个失败是输出 `net_orders` 的 `order_id="x"` 在 `orders` 中查找失败，实际走到 `expression/body/none/value` 的常量假。复用[单轮删行](#ax-b01-反例缩减)，每次调用均明确给出输入和预算。试删必须保留这条完整诊断。每轮有结果后另按该输入重建全部 14 项义务，重放 10 项观察，核对其余保证及行覆盖。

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

### 同一程序换输入后的逐目标观察

要判断删行改变了哪些检查，先对原输入、首轮结果和第二轮结果分别调用 `preview_verification`，再用 [`original.explain_input_changes(&[&first, &last], 64_000)`](src/verification/explanation/change/inputs.rs) 按给定顺序读回。只给一份输入时不判断变化。每份预览的规范 IR 字节、完整 P2 和生成器声明须相同，输入可以不同。若要判断代码修正，仍须用[`explain_change`](#ax-b01-订单修正前后对照)在**同一份输入**上对照两个程序。

[两轮删行](src/verification/tests/explanation/output_keys/reduction.rs)的三个输入分别绑定 10 份观察，按目标 ID 排列。下表的次数来自两个 `numeric-range` 目标各自的 [`instances`](../../docs/query/p4-concrete-target-replay-v0.1.md#内部观察身份与诊断)，表示到达该表达式的次数，不能据此断言操作数求值成功。越界见证、输入或前提拒绝均不补写次数。

| 输入 | 实现减法 | 原保证减法 | 从 `orders` 查输出 | 从输出查回 `orders` | 本机违反 |
| --- | ---: | ---: | --- | --- | ---: |
| 原始 | 3 | 2 | `a`、`b` 净额相符，`c` 按要求缺席，未查 `x` | 两个键命中，`x` 查不到 | 1/10 |
| 首轮后 | 1 | 0 | `a`、`b` 仍在输入中，均缺行，未进入比较净额的分支 | 只有 `x`，仍查不到 | 2/10 |
| 第二轮后 | 1 | 0 | `orders` 已空，`a`、`b` 不再接受检查 | 只有 `x`，仍查不到 | 1/10 |

后两份输入都没有执行保证里的减法。第二轮原保证未再违反，实际输出仍只有 `x=8`，没有补回任何订单。另给输入使 `x` 命中时，报告会区别于输出已不含 `x`、没有执行该键查找的情况。各轮两项 `row-coverage` 均按当轮实际选择和映射双向匹配。

[原题回归](src/verification/tests/explanation/inputs.rs)也按同一候选对照原始三行、只留 `a`、只留 `b` 和空表。`wrong-add` 只留 `b` 时仍把 15 算成 25。`wrong-drop-zero` 只留 `a` 时两处减法都未执行，缺行违反保证。只留 `b` 时两处各执行一次，未检查 `a`。若保留已结算的 `a`，只将折扣从 10 改为 0，两种错误实现都得到 10。换回原输入就会重现错误。切换同一订单的结算状态，还须区分本次要求有行还是缺席。

报告只对支持的公开单文本主键差值保证和反向查键保证展开整表对照。逐行信息来自该输入实际执行的分支，按该份预览的重放限额核对规范观察字节和首处诊断。拒绝或求值故障中断相邻两次的逐行比较，非公开字段不展开，超限不交付部分报告。输入顺序不证明缩减来源或最小性。单次重放、重复输入和附带请求均不增加独立复核或证明覆盖。原题仍各缺 9 项实际结果，双输入补充保证后仍缺 10 项。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::inputs::
```

### 从算术越界定位关联目标

[相差一分的输入](src/verification/tests/explanation/inputs.rs)只留已结算的 `b`，固定 `wrong-add` 和折扣 5 分。两次都满足输入前提，均有 13 项义务、9 项本机观察。

| 小计 | 映射处的加法 | 保证 | 其余目标 |
| ---: | --- | --- | --- |
| 99995 | 100000，恰好在上界 | 实际 100000，应为 99990，等式为假 | 只有保证违反，两项行覆盖都适用 |
| 99996 | 数学结果 100001，超过上界 | 程序故障 `program-fault`，没有输出净额可比较，保证内减法到达 0 次 | 映射处的范围目标、映射节点的总性和保证共 3 项违反。该节点的键与容量、行覆盖检查均不适用 |

[关联逻辑](src/verification/explanation/change/range.rs)逐份读取预览已有的 P4-B 结果。仅展开公开字段、单层上下文、单文本键的整数越界。范围见证提供有序操作数、数学结果和声明范围。其他观察里的故障原因可沿 `dependency` 追溯，以锚点、路径和带类型键的完整上下文逐字节对照位置。只在本次输入的位置完全相同时引用对应的范围观察摘要。五份观察指向同一处越界，仍分别保留原目标结论。读回受该预览的重放 JSON 限额和整份文本预算约束。

[公式故障对照](src/replay/tests_diagnosis.rs)交换保证内的减法操作数。`a` 先出现错误净额，随后 `b` 的 `5 - 20` 得到 −15，故障来自契约中的 `expression/body/then/some/right`。保证保留 `formula-fault`，不能把先前的等式为假当作整条保证的原因。[双输出对照](src/verification/tests/explanation/guarantees.rs)让两个映射都在 `fields/0/expression` 越界。即使行键也相同，节点不同就各有见证。两条保证按各自观察中的程序故障定位，不能按输出名分配根因。

### 同一输入下修正映射越界

[边界回归](src/verification/tests/explanation/range.rs)把上面两份输入分别交给 `wrong-add` 和 `correct`。每对程序在**相同输入**下调用 `explain_change`。两侧前提、保证、接口、类型和字段标签均未变，均满足前提。只保留已结算的 `b`，折扣 5 分。

| 小计（分） | `wrong-add` | `correct` | 本次能确认的变化 |
| ---: | --- | --- | --- |
| 99995 | 实际净额 100000，等式为假 | 99990 | 原输出在范围内，修正了错误净额。违反从 1 项降为 0 项 |
| 99996 | 数学结果 100001 越界，映射未产生输出值 | 99991 | 原程序求值失败，候选恢复计算且等式为真。违反从 3 项降为 0 项 |

第二组的 100001 只出现在范围见证中。映射的范围和总性均违反，业务保证报告 `program-fault`，保证内减法到达 0 次。原映射的键与容量、行覆盖两项观察为 `ready=false`，不能据此声称关系成立。候选这两项均适用，键唯一且未超容量，行双向匹配。映射减法和保证内减法各到达 1 次，保证查到 `b`，要求和实际净额均为 99991 分。反向改回加法，会分别新增净额错误和映射越界。

[归因实现](src/verification/explanation/change/arithmetic.rs)按本侧节点、契约和表达式路径找到对应的 P2 目标，再按职责对照。单输出、单条差值保证时，要求同一来源和直接投影的键，算式须是同一对字段相加与按契约顺序相减。故障侧须能把五份观察关联到唯一的映射越界，成功侧按原预算重放查找，核对同一键的实际值。改筛选来源、改操作数、分支运算或契约变化时，不从故障消失推断直接算术修正。多输出时另查[局部恢复与整图故障](#双输出越界的分步修正)。

**恢复求值后仍可能违反同一保证。** 取原始三行，只把 `b` 的小计改成 99996。`wrong-add` 因越界未执行保证的逐行查找。换成 `wrong-drop-zero`，`a` 缺行。换成[只修非零净额的分支实现](src/verification/tests/explanation/partial.rs)，`a` 应为 0 分却算成 20 分。两者都得到 `b=99991` 并省略 `c`，仍有 1 项违反。此时只列出能完成求值一侧的查找，不给另一侧补造旧值，也无法判断某一行是新增错误还是部分修正。

两组边界对照每侧均独立重建 13 项义务，4 项结构材料、9 项本机观察，仍缺 9 项实际后端结果。[三类覆盖](#ax-b01-验证结果解释)分别为 0/9、0/12、0/12。下列命令输出两份正向报告并检查反向及误归因用例。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline \
  verification::tests::explanation::range:: -- --nocapture
```

## 零库存见证与契约差异

[开发计划的原要求](../../docs/development-plan.md#规范质量与资源可行性)是每个在售商品都必须出现在结果中，允许库存为零。独立合成表 `items` 以公开文本字段 `sku` 为主键，含枚举 `status`（`listed` / `withdrawn`）和整数 `stock`（0 至 100），容量为 3。`catalog` 直接输出筛选结果。业务保证只要求在售键出现，对其他键的去留、其他字段是否逐值复制均未作要求。

输入表只有一行 `A / listed / 0`。下表是根据原要求和各次变更手算的期望。[生成脚本](../../scripts/generate-p4b-hand-vectors.py)只为这组审查写入 IR 和直接输入原件，[输出回归](src/replay/tests_diagnosis.rs)另行检查转换是否执行、实际行数和行身份。

| 候选 | 相对基线的唯一变更 | 本次应观察到的结果 | 对原要求的判断 |
| --- | --- | --- | --- |
| `baseline` | 无，筛选要求在售且库存为正 | 输入合法，输出为空，保证为假 | 缺少 `A` |
| `fixed` | 筛选只要求在售 | 保留原行，保证为真 | 在本次输入上修复缺行 |
| `narrow` | 新增每个输入行库存均为正的前提 | 前提为假，转换未执行 | 排除了原见证，原实现仍漏行 |
| `weak` | 仅要求正库存的在售键出现 | 输入合法，输出仍为空，新保证为真 | `A` 失去出现保证，是否允许须由所有者决定 |

四份 IR 各自重建 9 项义务。5 项结构材料包括 IR 读取、空效果与 3 项字段来源。4 项具体观察分别针对总性、键与容量、行覆盖和业务保证。基线只有业务保证被违反，筛选本身未选择 `A`。`narrow` 的 4 项观察均止于前提。各候选仍各缺 4 项实际后端结果。

[`original.explain_change(&candidate, max_output_bytes)`](src/verification/explanation/change.rs) 要求两份本地预览的直接输入字节和生成器声明相同。逐类比较规范化前提、保证、节点与输出绑定、输入输出接口和类型声明（含标签），保留两侧 IR、P2、保证目标和观察身份。单项归因要求可定位的缺行或[字段值不符](#库存值与遗漏的业务约束)、单一变更和相符的观察。遇非公开字段时两侧只列结构差异。输出超出字节预算时整份返回错误。

[对照回归](src/verification/tests/stock.rs)还检查了空表、正库存、下架、重复键、改键、输出改名、前提运算越界及混合变更。输入是否有行直接来自 P4-B 读取，不再使用 IR 大小限制解析输入。空表满足前提不能充当合法非空见证。前提求值失败不支持收窄判断。同时修正筛选和削弱保证时，保留 `A` 也符合新保证，但无法把结果归给单项变更。缺少区分依据时保留“归因未确定”。

在仓库根目录复现三份对照报告可运行

```sh
cargo test -p radishaxiom-ir --lib --release --locked --offline verification::tests::stock::zero_stock_changes_are_attributed_to_the_right_layer -- --nocapture
```

这些本机诊断不加入正式题集，不产生新的义务或 Evidence 状态，不能推出全输入正确性、契约等价或不存在合法输入。

## 逐行前提冲突与非空见证

沿用[零库存案例](#零库存见证与契约差异)的 `narrow`。两份审查候选都保留逐行前提 `stock > 0`，分别增加 `stock <= 0` 和 `stock <= 7`。这两条上限仅用于合成对照。原业务要求仍允许零库存。这些输入限制是否合理，需要所有者另行判断。

下表是[测试](src/verification/tests/stock/preconditions.rs)独立给出的手算期望。非空样例只有一行，商品 `A` 为在售状态。两份候选各自重建 9 项义务，保持原筛选和业务保证。

| 输入 | `conflict` 要求大于 0 且不超过 0 | `bounded` 要求大于 0 且不超过 7 |
| --- | --- | --- |
| 空表 | 通过，两个逐行全称条件均为真 | 通过，两个逐行全称条件均为真 |
| 库存 0 | 下限为假 | 下限为假 |
| 库存 7 | 上限为假 | 通过，见证合法非空输入 |
| 库存 8 | 上限为假 | 上限为假 |

仅凭库存 0 和 8 被拒绝，无法判断 `bounded` 是否存在合法输入。补入空表后能确认前提可满足，非空性仍未确定。再补入库存 7 才有非空见证。`conflict` 的“仅空表可满足”来自单输入表、同字段的互斥上下界和空表实际通过全部前提这三项依据。

[`preview.explain_preconditions(&[&other_preview], max_output_bytes)`](src/verification/explanation/preconditions.rs) 合并同一规范 IR、完整 P2 和生成器声明下的直接输入观察。传入空切片只审阅当前输入。`preview.explain(...)` 也包含单次诊断。报告按调用顺序列出输入摘要、首个拒绝前提及原因，引用该输入首个重放目标和观察摘要。输入检查与前提先于目标求值，同一份输入的四项目标只提供一次输入观察。预算按 UTF-8 字节计算，超限或错绑时不返回部分报告。

- 结构检查仅识别输入表的顶层 `forall_rows` 前提，左侧是当前行的直接整数字段，右侧是整数常量。按表和字段取最严格的 `>` 下限与 `<=` 上限，用数学整数比较。下限大于或等于上限时，该表不能有行。多表契约不能由一张表的冲突推出所有输入表都必须为空。
- 非空指至少一张输入表有行，且模式与全部前提检查通过。业务保证被违反仍可提供合法非空见证。重复键、前提为假和求值失败分别保留原因。只有结构材料时不推断见证，含非公开字段时省略前提和输入详情。
- 空表可能因查键等其他前提被拒绝。未识别出冲突也不能据此声称前提可满足。遵循 [P4-B 的输入与前提规则](../../docs/query/p4-concrete-target-replay-v0.1.md)，仅在本机引用原观察，不修改其规范字节，不增加正式义务或改变 Evidence 状态。

在仓库根目录可复现完整对照和只提供部分样例时的报告。

```sh
cargo test -p radishaxiom-ir --lib --release --locked --offline verification::tests::stock::preconditions -- --nocapture --test-threads=1
```

## 输入字段标签审查

在读取业务输入之前，可将已检查的 `CanonicalDocument` 和独立给定的字段要求交给 [`verification::review_input_labels`](src/verification/explanation/labels.rs)。每项 `InputLabelRequirement` 由输入端口 `input`、顶层字段 `field` 和要求的显式标签 `expected` 组成。入口只需要这两份材料和报告字节上限，无需输入行、验证计划或后端结果。

[合成回归](src/verification/tests/labels.rs)只在本组审查中要求 `items.sku` 和 `items.status` 公开、`items.stock` 敏感。要求按此顺序手写，独立于[候选生成脚本](../../scripts/generate-p4b-hand-vectors.py)。`stock-sensitive` 相对 `stock-baseline` 只修改库存字段标签并重建引用身份。筛选输出与输入共用记录类型，审查只计输入字段。上一节的业务保证和筛选逻辑均保持不变。

| 候选 | 对库存字段的外部要求 | IR 声明 | 本机审查结果 |
| --- | --- | --- | --- |
| `stock-sensitive` | `sensitive` | `sensitive` | 三项声明一致 |
| `stock-baseline` | `sensitive` | `public` | 第 3 项漏标，定位到 `/record_types/0/definition/fields/2/label` |
| 同一份 `stock-baseline` | 未给出 | `public` | 两项一致，库存字段未确定 |
| `stock-sensitive` | `public` | `sensitive` | 声明更严格，保留标签并交由所有者确认 |

缺少必填 `label` 成员会在 IR 读取时被拒绝。这里的漏标指显式声明为 `public`，同时独立要求为 `sensitive`。两个候选的图分析都没有字段赋值缺口。筛选读取库存，因而行存在性的保守控制标签随库存声明改变。已有来源与标签推导基于给定声明，无法自行补出遗漏的外部要求。

- 按输入端口和字段原文精确匹配。同型表各自核对，名称不折叠大小写或 Unicode 组合形式。只看直接声明，嵌套记录的子字段不在本入口的审查范围内。
- 报告引用规范 IR 身份、规范字节摘要、输入节点 ID、规范字段位置和从 1 开始的要求序号。未覆盖的字段逐项保留未确定。重复要求、未知输入、找不到的字段或 UTF-8 输出超限会拒绝整份报告。报告和错误均不回显调用方提供的名称。
- 本入口不接收业务输入，不展示行、表达式或输入摘要，不修改标签，也不认证外部要求的来源与完整性。其他预览入口继续依据 IR 自身的声明展示信息，不能用逐行报告代替漏标审查。声明一致不能推出真实数据的敏感性、非干扰或数据披露许可。

在仓库根目录复现三组对照报告和边界测试可运行

```sh
cargo test -p radishaxiom-ir --lib --release --locked --offline verification::tests::labels -- --nocapture --test-threads=1
```

## 库存值与遗漏的业务约束

本组独立合成要求是，当 `items.status = listed` 时，`catalog` 必须按相同的 `sku` 返回该商品，并保留原 `stock` 值。要求在[测试中单独给出](src/verification/tests/stock/values.rs)，仅适用于本组。[零库存案例](#零库存见证与契约差异)仍只要求在售键出现。

输入为 `A / listed / 7`、`B / listed / 0`、`C / withdrawn / 9`。三份候选都只筛选在售行，保留商品键和状态。下表给出手算期望，[输出回归](src/replay/tests_diagnosis.rs)逐行核对实际计算的输入与输出。

| 候选 | 查到在售键后的保证 | 库存映射 | 输出的键与库存 | 本次业务保证 |
| --- | --- | --- | --- | --- |
| `stock-value-presence` | 直接返回真 | 常量 0 | A 为 0，B 为 0 | 未违反，改写未被发现 |
| `stock-value-equality` | 输出库存等于输入库存 | 常量 0 | A 为 0，B 为 0 | 违反，A 应为 7，实际为 0 |
| `stock-value-fixed` | 输出库存等于输入库存 | 复制原值 | A 为 7，B 为 0 | 未违反，原差异不再重现 |

每份 IR 单独重建 12 项义务。5 项结构材料与前述案例同类，7 项本机观察包括筛选和映射各自的总性、键与容量、行覆盖，以及业务保证。前六项在三份候选上均未违反。行覆盖核对键映射，库存值约束来自保证的 `expression/body/then/some`。诊断按实际求值时的行绑定区分输入与输出。[删行回归](src/replay/tests_reduction.rs)只保留 A 后仍得到同一义务、键、字段和两个值，观察摘要随输入改变。

- `explain_change` 可以说明增加等式后同一输入违反保证。缺少独立要求时，是否遗漏业务约束仍未确定。
- [`original.explain_change_with_requirement(&candidate, &requirement, max_output_bytes)`](src/verification/explanation/change.rs) 接收一项 `FieldPreservationRequirement`。公开候选的唯一保证须按所给输入端口、枚举条件、输出端口、同名单主键与同名字段精确匹配。只有原保证单独增加该等式，且同一输入从未违反变为可定位的字段值不符，才能按所给要求指出遗漏。要求的来源和完整性由调用方负责。
- 额外增加正库存条件或错绑要求会拒绝匹配。同时更换实现和保证、空表、仅有 B 或 C、重复键均不作单项归因。含敏感字段时省略两侧表达式、行与外部要求详情。只改标签也会改变输入记录类型，须使用对应类型的输入原件。

本机观察不改变正式题集、义务种类、P4-B 观察格式或 Evidence 状态。三份候选仍各缺 7 项实际后端结果。在仓库根目录复现对照报告、输出核对和删行回归可运行

```sh
cargo test -p radishaxiom-ir --lib --release --locked --offline -- verification::tests::stock::values stock_value_guarantee field_mismatch_keeps --nocapture --test-threads=1
```

## 库存案例离线审阅

RadishAxiom 在开发给 AI 编写程序用的语言和检查工具。这组例子演示程序照常输出了商品，却把库存数字改错时，工具能否发现问题。[审阅入口](src/verification/tests/stock/review.rs)由 Rust 测试生成，只使用上一节的虚构商品。独立的 Go 检查器未参与本次重放。

打开 `review.md` 可了解三种结果、修正内容和结论范围。左栏链接到逐项报告，如「1 · 商品编号重复」。每份报告开头都按输入顺序展示商品编号、销售状态和库存。表格行号从 1 开始，观察原件的行下标从 0 开始。

商品清单直接读取本次 `items` 的输入字节，保留重复行和已下架商品。表中的“在售”和“已下架”分别对应 `listed` 和 `withdrawn`。库存不符时，表下单列本机逐行诊断给出的期望值与实际输出。输入表只展示原值。

如需核对原件，在表下打开规范 IR、P2 全集或直接输入的链接。输入原件保留单行 JSON。按 P2 顺序查找义务 ID，点击同一行的摘要即可打开结构材料或 P4-B 观察原件。`change.txt` 是后两份预览的 `explain_change` 原文。试读过程与依据见[库存案例审阅记录](../../docs/records/2026-12-19-stock-review.md)。

| 报告 | 可核对的变化 | 本机观察 |
| --- | --- | --- |
| `input.md` | 从 `stock-value-equality` 选两次原第 1 行，主键 A 重复 | 7 个目标都止于输入检查，未执行转换，未判定保证 |
| `mismatch.md` | 保留同一 IR 和 P2，换回原三行输入 | 6 项未违反。业务保证在 `expression/body/then/some` 被违反，A 的库存应为 7，实际为 0 |
| `fixed.md` | 保留合法输入和保证，换成 `stock-value-fixed` 的库存映射 | 重新生成 P2，7 项均未见违反 |

每份报告引用 12 项义务的材料。35 份不重复的原件包括 2 份 IR、2 份 P2、2 份输入、2 份空效果推导、6 份字段来源推导和 21 份具体观察。IR 结构义务引用规范 IR 本身。加上总览、三份逐项报告和一份修正对照，共 40 个文件。原件以完整原始字节摘要的十六进制部分命名，扩展名为 `.jcs`。表中缩写只用于显示，文档 ID、义务 ID 与文件摘要各有用途。

### 导出与复核

在仓库根目录运行。示例创建 `.tmp/stock-review-first`。换批次时把两处 `first` 换成相同的新名称，只用英文字母、数字和连字符，最多 64 个字符。目录存在时导出会停止。第二条 Cargo 命令只读核对指定的审阅目录。

```sh
mkdir -p .tmp
RADISHAXIOM_STOCK_REVIEW=export:first cargo test -p radishaxiom-ir --lib --release --locked --offline verification::tests::stock::review::files::offline_stock_review -- --ignored --exact --nocapture
RADISHAXIOM_STOCK_REVIEW=check:first cargo test -p radishaxiom-ir --lib --release --locked --offline verification::tests::stock::review::files::offline_stock_review -- --ignored --exact --nocapture
```

[文件核对](src/verification/tests/stock/review/files.rs)从当前代码、合成输入和测试身份重建预期目录。[关联检查](src/verification/tests/stock/review/tests.rs)在新生成的报告中逐项核对链接、原件摘要和目标绑定，并对全部观察调用 `check_target_replay`。随后按预期文件名和字节核对磁盘内容，不跟随外来报告中的链接。缺件、多件、链接替换、内容变化、符号链接和非普通文件都会被拒绝。旧版报告的文字发生变化也会导致不匹配，历史材料应使用对应代码版本核对。

常规回归使用临时目录测试拒绝路径，不保留导出目录。显式导出与核对不接收外部业务输入。该入口复用本机实现和合成生成器声明，不能认证来源或代替独立 Checker。三案均缺实际后端结果，也没有产生新的 Evidence 或实验评分。实际可读性按[维护者审阅目标](../../docs/development-plan.md#agent-装置与人类反馈)单独验收。

## P5 夹具、宿主封套与回执

`fixtures::check_fixture` 按实际规范 IR 检查 AX-B01 夹具的接口、值类型、键、容量和适用前置。 `host_data::convert_fixture` 使用固定清单、槽位与夹具原字节生成 `axiom-host-data` v0.2，`check_host_data` 从原材料重建并比较字节。输入和黄金使用不同角色，`execute_fixture_case` 保留输入先于黄金的实际尝试顺序，只有两槽均通过才返回同案封套对。 [ADR 0032](../../docs/adr/0032-ax-b01-p5-component-entry.md) · [ADR 0033](../../docs/adr/0033-p5-host-data-ir-v02-pairing.md)

`record_p5_receipt` 与 `check_p5_receipt` 提供观察入口。显式的 `_with_acceptance` 入口按外部受信摘要核对接受记录、实际工具及构建来源，并重建同案回执。接受范围是单个 Darwin arm64 release 制品及审阅指定的本机宿主，由受保护启动和独立复跑提供运行事实。 [回执契约](../../contracts/pipeline-artifacts-v0.2/README.md) · [受保护启动与七案接受](../../docs/records/2026-11-07-ax-b01-p5-darwin-release-review.md#本机生产接受)

## Evidence v0.2 候选读回

[`evidence_review`](src/evidence_review.rs) 的[本仓读回](../../docs/evidence/evidence-v0.2-machine-contract/README.md#rust-本地读回)要求调用方提供原件解析器和显式预算。返回的 `Readback` 含 Evidence 原始摘要、文档域摘要及可选的 `BackendReadback`。后者只报告作用域、批次和契约摘要、消费策略判定与剩余信任，没有逐义务独立复核结果。

| 入口 | 核对范围 |
| --- | --- |
| `readback_v02` | 检查规范字节、制品与执行身份、工具角色。对合法 IR 重建 P2 全集，核对 S1 结构结果和 S2、S3 推导。此入口不启用后端批次。 |
| `readback_v02_with_backend` | 显式接收 `BackendReviewContext` 和包外核定的批次摘要，按[原后端候选](../../docs/evidence/evidence-v0.2-machine-contract/README.md#完整文档的本地候选读回2026-11-13)核对执行历史、支持材料和信任。 |
| `readback_v02_with_backend_v02` | 显式选择[批次及结构化中止 v0.2](../../docs/records/2026-11-14-evidence-structured-backend.md)，复用原语义检查，保留旧版入口和字节。 |

两个后端入口都只接受 `simulation`。消费策略返回 `TrustAllowed` 或 `Incomplete`，与程序结论和独立 Checker 的四态分开。核对已有合成回执的原件、目标、支持与信任见[本仓离线命令](../../docs/records/2026-11-07-ax-b01-evidence-m1-preflight.md#后端回执逐义务覆盖复核)。实际来源认证、完整 [M1 迁移](../../docs/records/2026-11-07-ax-b01-evidence-m1-preflight.md#阻断与恢复顺序)和独立复核仍待验收。

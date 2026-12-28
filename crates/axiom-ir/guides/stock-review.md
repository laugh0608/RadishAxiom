---
maintenance: living
---

# 库存契约审查与离线报告

[组件导航](../README.md) · [当前状态](../../../docs/status/current.md)

本页供记录者使用。首次试读只交付[单行案例的首份材料](#first-read)。从文件复跑见[零库存操作步骤](offline-review.md#stock)。[三行库存值案例](#库存案例离线审阅)有[独立的导出步骤](#导出与复核)，两组要求不同。

<a id="first-read"></a>

## 单行库存案例的无提示首读

**只把 `01` 目录单独交给读者，从该目录的 `review.md` 开始。** 其中已说明项目用途、店方要求和本轮动作。不要先展示本指南、候选名、其他目录、命令输出或验收记录。此前已看过解答的读者可以复查材料，记录为回看。

### 准备材料

在仓根执行以下命令。沿用测试内的合成生成器和离线示例的生成器声明及预览限额。使用未占用的批次名，仅含英文字母、数字和连字符，最多 64 字符。例中导出至 `.tmp/stock-review-reader1`，目录已存在时拒绝写入。核对原目录只需运行 `check` 一条。

```sh
mkdir -p .tmp
test_name=verification::tests::stock::review::first_read::stock_first_read
RADISHAXIOM_STOCK_FIRST_READ=export:reader1 cargo test -p radishaxiom-ir --lib --locked --offline "$test_name" -- --ignored --exact --nocapture
RADISHAXIOM_STOCK_FIRST_READ=check:reader1 cargo test -p radishaxiom-ir --lib --locked --offline "$test_name" -- --ignored --exact --nocapture
```

[导出入口](../src/verification/tests/stock/review/first_read.rs)只使用固定的公开合成表。每份单独预览都能从 `review.md` 打开 `detail.md`，再查规范 IR、完整 P2、输入、结构推导和四项观察。请把记录放在交付目录之外，复核会拒绝额外文件、替换、遗漏和符号链接。

### 记录顺序

1. 先给 `01`，原样记下首次判断和最先使用的依据。不要预告问题所在的字段、行、报告位置或应有的判断。
2. 分别给 `02`、`03`、`04`，每次只给一份，让读者与 `01` 对照。保留每次初判，暂不告知对错。
3. 初判全部记录后，再给 `05` 中对应编号的主报告，每次只看一个编号。随后用 `06` 的同编号报告单独记录开启原保证复核后的新依据。两份正文可能相同，没有附加段不代表通过。
4. 先记录读者主动使用的材料。若随后请读者沿引用找到原件，把这一轮单列为有提示。遇到困难就记录停止位置，分清任务不明、打不开文件、看过仍无法判断。缺背景可补背景，保留补充前的回答。

每轮可在目录外抄录下表。未打开原件时如实填写。报告中的“未违反”仅涉及本次输入，不自动产生新的验证状态。

| 编号与阶段 | 原回答与首次依据 | 首次打开的原件或未打开 | 自述结论范围与未决点 | 停止位置、提示或新增依据 |
| --- | --- | --- | --- | --- |
| 01 首读 | | | | |

[本机核对与 Agent 试读记录](../../../docs/records/2026-12-28-stock-first-read.md)包含答案，留给记录者在初判后核对。

## 零库存见证与契约差异

[开发计划的原要求](../../../docs/development-plan.md#规范质量与资源可行性)是每个在售商品都必须出现在结果中，允许库存为零。独立合成表 `items` 以公开文本字段 `sku` 为主键，含枚举 `status`（`listed` / `withdrawn`）和整数 `stock`（0 至 100），容量为 3。`catalog` 直接输出筛选结果。业务保证只要求在售键出现，对其他键的去留、其他字段是否逐值复制均未作要求。

输入表只有一行 `A / listed / 0`。下表是根据原要求和各次变更手算的期望。[生成脚本](../../../scripts/generate-p4b-hand-vectors.py)只为这组审查写入 IR 和直接输入原件，[输出回归](../src/replay/tests_diagnosis.rs)另行检查转换是否执行、实际行数和行身份。

| 候选 | 相对基线的唯一变更 | 本次应观察到的结果 | 对原要求的判断 |
| --- | --- | --- | --- |
| `baseline` | 无，筛选要求在售且库存为正 | 输入合法，输出为空，保证为假 | 缺少 `A` |
| `fixed` | 筛选只要求在售 | 保留原行，保证为真 | 在本次输入上修复缺行 |
| `narrow` | 新增每个输入行库存均为正的前提 | 前提为假，转换未执行 | 排除了原见证，原实现仍漏行 |
| `weak` | 仅要求正库存的在售键出现 | 输入合法，输出仍为空，新保证为真 | `A` 失去出现保证，是否允许须由所有者决定 |

四份 IR 各自重建 9 项义务。5 项结构材料包括 IR 读取、空效果与 3 项字段来源。4 项具体观察分别针对总性、键与容量、行覆盖和业务保证。基线只有业务保证被违反，筛选本身未选择 `A`。`narrow` 的 4 项观察均止于前提。各候选仍各缺 4 项实际后端结果。

[`original.explain_change(&candidate, max_output_bytes)`](../src/verification/explanation/change.rs) 要求两份本地预览的直接输入字节和生成器声明相同。逐类比较规范化前提、保证、节点与输出绑定、输入输出接口和类型声明（含标签），保留两侧 IR、P2、保证目标和观察身份。单项归因要求可定位的缺行或[字段值不符](#库存值与遗漏的业务约束)、单一变更和相符的观察。遇非公开字段时两侧只列结构差异。输出超出字节预算时整份返回错误。

[对照回归](../src/verification/tests/stock.rs)还检查了空表、正库存、下架、重复键、改键、输出改名、前提运算越界及混合变更。输入是否有行直接来自 P4-B 读取，不再使用 IR 大小限制解析输入。空表满足前提不能充当合法非空见证。前提求值失败不支持收窄判断。同时修正筛选和削弱保证时，保留 `A` 也符合新保证，但无法把结果归给单项变更。缺少区分依据时保留“归因未确定”。

在仓库根目录复现三份对照报告可运行

```sh
cargo test -p radishaxiom-ir --lib --release --locked --offline verification::tests::stock::zero_stock_changes_are_attributed_to_the_right_layer -- --nocapture
```

这些本机诊断不加入正式题集，不产生新的义务或 Evidence 状态，不能推出全输入正确性、契约等价或不存在合法输入。

## 逐行前提冲突与非空见证

沿用[零库存案例](#零库存见证与契约差异)的 `narrow`。两份审查候选都保留逐行前提 `stock > 0`，分别增加 `stock <= 0` 和 `stock <= 7`。这两条上限仅用于合成对照。原业务要求仍允许零库存。这些输入限制是否合理，需要所有者另行判断。

下表是[测试](../src/verification/tests/stock/preconditions.rs)独立给出的手算期望。非空样例只有一行，商品 `A` 为在售状态。两份候选各自重建 9 项义务，保持原筛选和业务保证。

| 输入 | `conflict` 要求大于 0 且不超过 0 | `bounded` 要求大于 0 且不超过 7 |
| --- | --- | --- |
| 空表 | 通过，两个逐行全称条件均为真 | 通过，两个逐行全称条件均为真 |
| 库存 0 | 下限为假 | 下限为假 |
| 库存 7 | 上限为假 | 通过，见证合法非空输入 |
| 库存 8 | 上限为假 | 上限为假 |

仅凭库存 0 和 8 被拒绝，无法判断 `bounded` 是否存在合法输入。补入空表后能确认前提可满足，非空性仍未确定。再补入库存 7 才有非空见证。`conflict` 的“仅空表可满足”来自单输入表、同字段的互斥上下界和空表实际通过全部前提这三项依据。

[`preview.explain_preconditions(&[&other_preview], max_output_bytes)`](../src/verification/explanation/preconditions.rs) 合并同一规范 IR、完整 P2 和生成器声明下的直接输入观察。传入空切片只审阅当前输入。`preview.explain(...)` 也包含单次诊断。报告按调用顺序列出输入摘要、首个拒绝前提及原因，引用该输入首个重放目标和观察摘要。输入检查与前提先于目标求值，同一份输入的四项目标只提供一次输入观察。预算按 UTF-8 字节计算，超限或错绑时不返回部分报告。

- 结构检查仅识别输入表的顶层 `forall_rows` 前提，左侧是当前行的直接整数字段，右侧是整数常量。按表和字段取最严格的 `>` 下限与 `<=` 上限，用数学整数比较。下限大于或等于上限时，该表不能有行。多表契约不能由一张表的冲突推出所有输入表都必须为空。
- 非空指至少一张输入表有行，且模式与全部前提检查通过。业务保证被违反仍可提供合法非空见证。重复键、前提为假和求值失败分别保留原因。只有结构材料时不推断见证，含非公开字段时省略前提和输入详情。
- 空表可能因查键等其他前提被拒绝。未识别出冲突也不能据此声称前提可满足。遵循 [P4-B 的输入与前提规则](../../../docs/query/p4-concrete-target-replay-v0.1.md)，仅在本机引用原观察，不修改其规范字节，不增加正式义务或改变 Evidence 状态。

在仓库根目录可复现完整对照和只提供部分样例时的报告。

```sh
cargo test -p radishaxiom-ir --lib --release --locked --offline verification::tests::stock::preconditions -- --nocapture --test-threads=1
```

## 输入字段标签审查

在读取业务输入之前，可将已检查的 `CanonicalDocument` 和独立给定的字段要求交给 [`verification::review_input_labels`](../src/verification/explanation/labels.rs)。每项 `InputLabelRequirement` 由输入端口 `input`、顶层字段 `field` 和要求的显式标签 `expected` 组成。入口只需要这两份材料和报告字节上限，无需输入行、验证计划或后端结果。

[合成回归](../src/verification/tests/labels.rs)只在本组审查中要求 `items.sku` 和 `items.status` 公开、`items.stock` 敏感。要求按此顺序手写，独立于[候选生成脚本](../../../scripts/generate-p4b-hand-vectors.py)。`stock-sensitive` 相对 `stock-baseline` 只修改库存字段标签并重建引用身份。筛选输出与输入共用记录类型，审查只计输入字段。[零库存基线](#零库存见证与契约差异)的业务保证和筛选逻辑均保持不变。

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

本组独立合成要求是，当 `items.status = listed` 时，`catalog` 必须按相同的 `sku` 返回该商品，并保留原 `stock` 值。要求在[测试中单独给出](../src/verification/tests/stock/values.rs)，仅适用于本组。[零库存案例](#零库存见证与契约差异)仍只要求在售键出现。

输入为 `A / listed / 7`、`B / listed / 0`、`C / withdrawn / 9`。三份候选都只筛选在售行，保留商品键和状态。下表给出手算期望，[输出回归](../src/replay/tests_diagnosis.rs)逐行核对实际计算的输入与输出。

| 候选 | 查到在售键后的保证 | 库存映射 | 输出的键与库存 | 本次业务保证 |
| --- | --- | --- | --- | --- |
| `stock-value-presence` | 直接返回真 | 常量 0 | A 为 0，B 为 0 | 未违反，改写未被发现 |
| `stock-value-equality` | 输出库存等于输入库存 | 常量 0 | A 为 0，B 为 0 | 违反，A 应为 7，实际为 0 |
| `stock-value-fixed` | 输出库存等于输入库存 | 复制原值 | A 为 7，B 为 0 | 未违反，原差异不再重现 |

每份 IR 单独重建 12 项义务。5 项结构材料与前述案例同类，7 项本机观察包括筛选和映射各自的总性、键与容量、行覆盖，以及业务保证。前六项在三份候选上均未违反。行覆盖核对键映射，库存值约束来自保证的 `expression/body/then/some`。诊断按实际求值时的行绑定区分输入与输出。[删行回归](../src/replay/tests_reduction.rs)只保留 A 后仍得到同一义务、键、字段和两个值，观察摘要随输入改变。

- `explain_change` 可以说明增加等式后同一输入违反保证。缺少独立要求时，是否遗漏业务约束仍未确定。
- [`original.explain_change_with_requirement(&candidate, &requirement, max_output_bytes)`](../src/verification/explanation/change.rs) 接收一项 `FieldPreservationRequirement`。公开候选的唯一保证须按所给输入端口、枚举条件、输出端口、同名单主键与同名字段精确匹配。只有原保证单独增加该等式，且同一输入从未违反变为可定位的字段值不符，才能按所给要求指出遗漏。要求的来源和完整性由调用方负责。
- 额外增加正库存条件或错绑要求会拒绝匹配。同时更换实现和保证、空表、仅有 B 或 C、重复键均不作单项归因。含敏感字段时省略两侧表达式、行与外部要求详情。只改标签也会改变输入记录类型，须使用对应类型的输入原件。

本机观察不改变正式题集、义务种类、P4-B 观察格式或 Evidence 状态。三份候选仍各缺 7 项实际后端结果。在仓库根目录复现对照报告、输出核对和删行回归可运行

```sh
cargo test -p radishaxiom-ir --lib --release --locked --offline -- verification::tests::stock::values stock_value_guarantee field_mismatch_keeps --nocapture --test-threads=1
```

## 库存案例离线审阅

RadishAxiom 在开发给 AI 编写程序用的语言和检查工具。这组例子演示程序照常输出了商品，却把库存数字改错时，工具能否发现问题。[审阅入口](../src/verification/tests/stock/review.rs)由 Rust 测试生成，只使用上一节的虚构商品。独立的 Go 检查器未参与本次重放。

打开 `review.md` 可了解三种结果、修正内容和结论范围。左栏链接到逐项报告，如「1 · 商品编号重复」。每份报告开头都按输入顺序展示商品编号、销售状态和库存。表格行号从 1 开始，观察原件的行下标从 0 开始。

商品清单直接读取本次 `items` 的输入字节，保留重复行和已下架商品。表中的“在售”和“已下架”分别对应 `listed` 和 `withdrawn`。库存不符时，表下单列本机逐行诊断给出的期望值与实际输出。输入表只展示原值。

如需核对原件，在表下打开规范 IR、P2 全集或直接输入的链接。输入原件保留单行 JSON。按 P2 顺序查找义务 ID，点击同一行的摘要即可打开结构材料或 P4-B 观察原件。`change.txt` 是后两份预览的 `explain_change` 原文。试读过程与依据见[库存案例审阅记录](../../../docs/records/2026-12-19-stock-review.md)。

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

[文件核对](../src/verification/tests/stock/review/files.rs)从当前代码、合成输入和测试身份重建预期目录。[关联检查](../src/verification/tests/stock/review/tests.rs)在新生成的报告中逐项核对链接、原件摘要和目标绑定，并对全部观察调用 `check_target_replay`。随后按预期文件名和字节核对磁盘内容，不跟随外来报告中的链接。缺件、多件、链接替换、内容变化、符号链接和非普通文件都会被拒绝。旧版报告的文字发生变化也会导致不匹配，历史材料应使用对应代码版本核对。

常规回归使用临时目录测试拒绝路径，不保留导出目录。显式导出与核对不接收外部业务输入。该入口复用本机实现和合成生成器声明，不能认证来源或代替独立 Checker。三案均缺实际后端结果，也没有产生新的 Evidence 或实验评分。实际可读性按[维护者审阅目标](../../../docs/development-plan.md#agent-装置与人类反馈)单独验收。

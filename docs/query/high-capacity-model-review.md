---
maintenance: living
status: blocked
statusNote: 已复现现有 P4-A 的拒绝路径。UF 符号清单、模型文法与真实工具输出尚未验收。
---

# 高容量查询的 P4-A 模型兼容性审阅

**当前两个 P4-A profile 均不能接收带参数的未解释函数（UF）索引。** `QF_UFLIA` 只说明所用逻辑。[六份单世界保证和三份总性查询的隔离正文](high-capacity-index-review.md#完整查询试验)已在原容量下小于 1 MiB，仍须分别解决请求身份、响应文法和完整输入恢复。以下是设计审阅与合成反例，未接受新 profile。

后续[新配对审阅](uf-pairing-review.md)给出了候选文法与重放来源限制。[原容量标量核对](../records/2026-12-21-p4-scalar-worlds.md)使用现有组件，[带参函数试验](../records/2026-12-21-p4-uf-pairing.md)仅在隔离脚本中解析。

适用范围限于 [AX-B02 连接与 AX-B04 单世界契约的原容量问题](../records/2026-12-21-query-validation-errata.md#capacity)。[四题覆盖表](verification-coverage.md)区分 B01 离线请求、B02 连接、B03 分组和 B04 双世界，几条路径不能互换。

## 拒绝发生在哪里

| 入口 | 现有检查 | 对 UF 方案的影响 |
| --- | --- | --- |
| [请求配对](../../crates/axiom-ir/src/solver/request.rs) | [v0.1](p4-request-response-model-v0.1.md)只配 map/filter v0.1–v0.4 与 query0.2。[v0.2](p4-request-response-model-v0.2.md#精确支持矩阵)只配 v0.5 与 query0.3 | `MapFilterJoinV0_1` 先报 `ProfileMismatch`，尚未检查 `StdinBytes`。B04 既有 v0.5 的合法配对仍须过尺寸检查 |
| [查询重建](../../crates/axiom-ir/src/query.rs) | `check_query` 从 IR、P2 全集、目标、生成器、profile 与预算重算精确字节。请求再核对绑定、符号与摘要 | 在 v0.5 内插入 `(declare-fun idx (Int) Int)`，即使不使用函数也会破坏规范字节 |
| [请求符号表](p4-request-response-model-v0.2.md#规划symbols-与-layout) | 自由项只有输入叶与 Text literal。派生项只从重建查询的零参 `define-fun` 取名称和 sort | `declare-fun` 没有函数签名登记入口。扫描派生定义时另有 `query arity` 内部不变量，不能指望外部篡改请求绕过前两步进入该分支 |
| [响应解析](../../crates/axiom-ir/src/solver/protocol.rs) | `model` 先查名称、重复项，再要求空参数列表；`value` 仅接受[限定常量与同 sort 别名](p4-request-response-model-v0.1.md#模型文法与完整性) | 新名字、已知名字带参数、已知零参名字带 `ite` 分别在不同位置失败。拒绝发生在产生 `SatModel` 之前，世界解码器没有结果可读 |

### 最小改动与实测结果

用[离线探针](../../scripts/review-p4-uf-model.rs)对[容量 2 的 identity 输入](../../contracts/map-filter-query-v0.1/inputs/identity.jcs)生成 P2 的 `contract-guarantee` 请求。v0.5 的完整合成 stdout 为 `sat\n(\n`、25 行自由定义、`)\n`，共 729 字节。每行是 `(define-fun sNN () Sort value)\n`，编号 00–24。Bool 为 false，Int 为 0，Text 为 `@Text_0`。每个反例只在第一行定义前插入下列一行并保留所有自由定义。偏移按 stdout 从 0 起算。

| 插入行 | 状态 | 首个协议错误 | 错误位置 |
| --- | --- | --- | --- |
| `(define-fun idx ((k Int)) Int 0)` | sat | `unknown-definition` | 18，`idx` |
| `(define-fun d0 ((k Int)) Bool true)` | sat | `unexpected-token` | 22，`(k Int)` 的左括号 |
| `(define-fun d0 () Bool (ite true true false))` | sat | `unknown-or-wrong-sort-value` | 29，`(ite …)` 的左括号 |
| `(define-fun idx ((k Int)) Int 0)` | unknown | `unknown-definition` | 22，保留原始 unknown 状态 |

这里的 `d0` 是当前请求中的派生 Bool。首例把函数体压到一个整数常量就会失败，第二例隔离了参数个数的影响。对照帧能解出 `in` 空表；将 `s06` 设为 true 后也能解出活动行。分别删去未活动槽的 `s02`、空 Text literal `s05`、活动位 `s06`，或活动行中 `s01=false` 遮蔽的 `s02`，四例均报 `missing-free-symbol`。`unknown\n()\n` 无 `SatModel`，完整内容但标为截断的 stdout 先报传输错误。用查询摘要替换请求摘要则报 `BindingMismatch`。

同一输入另用 join v0.1 编码得到 1,390 字节，两个 solver profile 都拒绝配对。该输入本身不含连接。[现有 J4 测试](../../crates/axiom-ir/src/query/tests/join.rs)另以 B02 容量 2 的真实连接节点检查紧凑分支拒绝。探针还在 v0.5 的 `check-sat` 前插入上述声明，`check_query` 实报 `NonCanonicalQuery`，首个差异在字节 1,379。

## 新 profile 的接入条件

建议只审阅**保留全部标量自由输入、UF 仅承担辅助索引**这一条路径。函数返回的索引、猜测的命中行和派生故障位均不得填入输入世界。以下条件须分别给出可复核材料。

1. **版本与绑定。** 单独接受查询与请求 profile、规则摘要及配对矩阵。重建时从同一 IR、P2 全集、目标、生成器与预算导出完整声明。逐个绑定 UF 名称、参数顺序与 sort、返回 sort、所属表和用途，拒绝与自由名、派生名或其他表混用。旧字节、旧摘要和旧拒绝顺序必须回归。仅改 dialect、复用旧 query0.3 或给旧 parser 加通配名单都不能满足要求。
2. **模型文法。** 在新规则中固定函数定义是否必现、形参作用域、允许的函数体及默认分支、引用和类型检查。对缺项、重名、错元数、错 sort、循环、未知符号、额外命令、过深分支和超大整数给出负例。出现的辅助定义必须完整校验，不能跳过一段未知 S 表达式；从未登记的项或不支持的打印形式直接拒绝。单独验证 malformed unknown 的诊断和 unsat 的无模型边界。
3. **完整世界。** 按[布局](../../crates/axiom-ir/src/solver/layout.rs)逐接口、原容量、槽位和组件核对所有活动位、Option 标签、被遮蔽叶、未读列、零容量接口及所有 Text literal。禁止用函数默认值补项。按[世界构造](../../crates/axiom-ir/src/solver/world.rs)复核 Text 等价类和 literal 冲突、活动值范围、主键排序与重复键。手写期望和独立实现应对同一自由赋值给出相同世界，改变辅助函数的打印顺序或等价表示不应改变世界；原始响应与候选摘要仍随字节变化。
4. **语义与交接。** 令 `X` 为全部原自由赋值，`Q(X)` 为原 P3 对精确目标的违反查询，`F` 为新增索引解释。对每组 `X` 分别证明 `Q(X)` 为真时存在使新公式为真的 `F`，以及任意满足新公式的 `(X, F)` 投影后仍使 `Q(X)` 为真。覆盖无匹配、重复匹配、未活动行、复合键、None、跨表同键及上游故障，不能把待证唯一性当作前提。对 sat 候选由 P4-B 重新核对来源并直接解释原 IR 的 WF、Pre 与精确目标；B02 仍须独立审阅 [join 重放的模型来源](p4-concrete-target-replay-v0.2.md)。[验证计划](../../crates/axiom-ir/src/verification.rs)当前固定 v0.5 与 P4-A v0.2，不自动纳入 B01 离线批次。
5. **资源与来源。** 在原容量测量完整 stdin、stdout 和每个解析阶段的峰值。函数体、形参、分支、引用和栈均须先收费并测试恰限及超一。保留 stdin 1 MiB、stdout 4 MiB、stderr 64 KiB、128 MiB、外层 6 s、内部 5 s / 1,000,000 steps。真实输出形态须在[工具与宿主资格](solver-execution-implementation-plan.md)具备后另行校准，不能补发命令、修改参数或丢弃输出再沿用原摘要。

**停止线。** 当前只有静态核对和纯组件观察。工具身份为合成值，两流完整、空 stderr、退出码 0 及无外层终止均由测试提供。没有实际 solver 输出、OS 限额执行、P4-B 反例、attempt、Evidence 五态或独立证明。任一接入条件未闭合，保持现有拒绝，不能由合成 sat 推断查询可满足，也不能据此放行 G0、C3 或 P6。

## 离线复验

在主仓根目录使用本机已有的 Rust 1.97.1 和 Python 3。构建、探针与测试临时目录均在工作区外。探针只调用已有公开 Rust API，无需改写生产模块或测试。

```sh
out=$(mktemp -d /private/tmp/radishaxiom-p4-uf-review.XXXXXXXX)
tc=+1.97.1-aarch64-apple-darwin
cargo "$tc" build --locked --offline -p radishaxiom-ir --lib --target-dir "$out"
rustc "$tc" --edition=2024 -Dwarnings scripts/review-p4-uf-model.rs \
  --extern "radishaxiom_ir=$out/debug/libradishaxiom_ir.rlib" \
  -L "dependency=$out/debug/deps" -o "$out/review"
"$out/review"
TMPDIR="$out" PYTHONDONTWRITEBYTECODE=1 cargo "$tc" test -p radishaxiom-ir \
  --locked --offline --target-dir "$out" --lib \
  query::tests::join::version_isolation_unsupported_features_and_p4a_rejection -- --exact
```

2026-12-21 在主仓 `57cc7b6` 的 macOS arm64 上复验，探针断言及 J4 所在的单项测试通过。探针 v0.5 请求摘要为 `sha256:01b1acbed5e73be0eaf7b76f177f0eb6034133b816e9d11385c1231569240d30`，用于排查复验时输入或预算变化。

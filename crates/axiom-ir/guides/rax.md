---
maintenance: living
---

# 用 .rax 写出第一个 Hello World

在仓库根目录运行。已在 macOS arm64 使用 rustup 和仓内锁定的 Rust 1.97.1 验证。[快捷脚本](../../../scripts/rax)用已安装的工具链离线构建并启动 [Rust 示例](../examples/rax/main.rs)。没有求解器或虚拟机依赖。所有示例仅使用公开合成材料。

## 先看见结果

```sh
./scripts/rax demo hello-main
```

标准输出为一行 `Hello World`。打开[带注释的程序](../examples/rax/hello-main.rax)，它只做两件事，写明要求，给出实际值。

```text
// fn 声明函数。入口 main 无参数，返回公开文本，effects [] 表示没有副作用。
fn main() -> Text effects []
// ensures 要求本次返回值 result 符合约定。
ensures result == "Hello World"
// return 给出实际值，终端显示由驱动负责。
{ return "Hello World" }
```

可以直接指定源文件，不需要 JSON、输入表或标准输入。

```sh
src=crates/axiom-ir/examples/rax/hello-main.rax
./scripts/rax check "$src"
./scripts/rax run "$src"
```

`check` 列出入口与绑定、效果为空、唯一返回与来源、后置条件四个目标和行列。它不执行等式比较。复制一份源码，只把 `return` 中的问候改成 `"Hello"`。静态检查仍通过，`run` 退出 1，标准输出为空，标准错误指出保证和实现两处位置。两处一起改会换掉原要求。

只有实际返回值满足保证，驱动才写出一行并刷新，成功退出 0。返回空串会写一个换行。文本中的反斜杠和控制字符按[单行展示规则](../../../docs/semantics/pure-text-entry-design.md#驱动与失败)转义。输入、语法、用法或交付错误退出 2。写出失败时接收方可能已收到部分字节。

## 用纯函数生成问候

这里的 `.rax` 是人可以直接读写的源码。教学示例带有手写的中文注释，`view` 从内部结构重新生成同一种语法并去掉注释。Agent 也可以写这种源码。[Agent 结构化输入](../../../docs/research/agent-program-representation.md)只在仓内 Rust 测试中验证，`./scripts/rax` 不接受该输入。

打开[带注释的 greet.rax](../examples/rax/greet.rax)。`greet(name: Text)` 接收文本参数，`let prefix` 保存前缀，`+` 按顺序拼接。`main` 调用 `greet(who)`。保证仍是独立写出的 `"Hello World"`，驱动负责终端显示。

```sh
samples=crates/axiom-ir/examples/rax
./scripts/rax demo greet
./scripts/rax check "$samples/greet.rax"
./scripts/rax compare "$samples/hello-main.rax" "$samples/greet.rax"
./scripts/rax view "$samples/greet.rax"
```

- `check` 为这份程序列出 11 项目标。沿“参数与调用”找到实参和函数定义。所有参数、局部值与结果都是公开文本，函数只能调用先前定义的辅助函数。禁止递归、非空效果和核心打印。
- `compare` 报告保证不变、实现变化，两种实现都满足原保证。把两份源码的顺序交换即可反向检查。若新要求也有变化，单独看“新实现对原保证”。退出 0 表示比较完成，违反保证的程序也能参与对照。
- `view` 从内部绑定和名称生成可读的 `.rax`，重新解析并核对完整结构后才写到标准输出，原文件不变。它保留程序与保证，整理空白、转义控制字符、去掉注释。输出含字面量，只使用公开合成文本。查看失败的保证也不会触发求值。

`compare` 和 `view` 仅限[纯文本程序](../../../docs/semantics/pure-functions.md)。纯文本程序不接受 `--rows`、世界文件、表义务 ID、`ir` 或 `obligations`，不产生 Evidence。下文的表操作只适用于 `transform`。

## 再看表转换的问候

```sh
./scripts/rax demo hello-short
```

标准输出为一行 `Hello World`。标准错误另列本次保证的源码位置、完整义务 ID 和重放结果。先读[短版问候](../examples/rax/hello-short.rax)中的两句。

```text
// 保证。每个输入键都必须查到问候，消息必须与这里的约定相同。
forall s in seeds { greetings.must_find(s.id).message == "Hello World" }

// 实现。保留 id 列并写入消息。投影里的 s.id 等价于 id: s.id。
return seeds.map(s => { s.id, message: "Hello World" })
```

上面是两个片段。完整程序仍需要表声明、转换签名、效果与契约。如果想知道没查到会怎样，运行 `./scripts/rax demo hello` 并打开[完整写法](../examples/rax/hello.rax)。两种写法的规范 IR 与义务相同。

1. `table` 声明输入和输出的形状。`key(id)` 表示同一张表中每个 id 只能出现一次。`capacity(1)` 限制最多一行。[输入](../examples/rax/hello.json)里有一行，id 为 `one`。
2. `transform` 接收 `seeds`，产生 `greetings`。`effects []` 表示转换没有副作用。终端显示由驱动负责。
3. `ensures` 写下怎样才算正确。`forall` 逐行检查输入，`lookup` 按键查输出。`match` 区分找不到的 `none` 和找到一行的 `some(g)`。找不到或消息不对都会违反保证。
4. `return` 返回 `map` 逐行生成的表。第一处 `"Hello World"` 是保证要求的值，第二处是程序实际写入的值。输入为空时没有问候。

## 自己动手改一次

```sh
src=crates/axiom-ir/examples/rax
./scripts/rax run "$src/hello-short.rax" --rows "$src/hello.json"
printf '%s\n' '{"seeds":[{"id":"你好，世界"}]}' | ./scripts/rax run "$src/echo.rax" --rows -
```

先试[回显](../examples/rax/echo.rax)。把输入中的文字换成自己的合成文本，输出随输入变化。再复制一份问候源码，将 `run` 的第一个路径换成副本。

- 只把 `map` 中的问候改成 `你好，世界`。保证仍要求英文，退出码为 1，标准输出为空。
- 把保证也改成相同的中文。现在输出 `你好，世界`。这一步改变了规范，无法据此宣布原英文任务已修好。
- 把 `s.id` 写成 `s.missing`。翻译失败，退出码为 2。终端用 `^` 标出不存在的字段。

`--rows` 接受以输入端口名为键的 JSON 对象，每个值是一组行。每个端口和字段都必须恰好出现一次。文本、枚举成员名、规范十进制整数用双引号，布尔值写 `true` 或 `false`。按主键升序提供各表行，不能重复。工具根据本次翻译的表和记录类型生成世界，不补字段，不重新排列行。保留原有的规范世界入口，例如 `./scripts/rax run "$src/hello.rax" "$src/hello.world.jcs"`。

<a id="repair"></a>

## 交给另一位维护者修一次表程序

从仓根准备隔离的公开合成副本。使用 Python 3.14.5 和本机已锁定的 Rust。下面的工具链名适用于 macOS arm64。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --example offline_review --example agent_review_handoff --locked --offline
rax="${CARGO_TARGET_DIR:-target}/debug/examples/rax"
work=$(mktemp -d) && python3 -B scripts/test-rax-repair.py "$rax" --prepare "$work/task"
printf '%s\n' "$work/task"
```

验收者只交出新建的 `task` 目录。请维护者先看里面的 [README](rax-repair.md)，只改 `select.rax` 的实现，交回同一目录。别把验收脚本、正确版本或解题记录一起交出。目录已存在时准备命令会停止。

遇到只标出 `forall` 的诊断，先查保证，再按输出字段查它的赋值。在 `check` 列表里用 `numeric-range` 找算术表达式，用 `field-origin` 找输出字段的来源。一个坐标可能对应多种义务。按种类和完整 ID 分别运行 `check SOURCE --target ID`，把片段与手算对上。定位到某个表达式只说明它在源码中的位置。

交回后，在原终端用验收方的工具复核。

```sh
python3 -B scripts/test-rax-repair.py "$rax" --returned "$work/task"
```

脚本核对目录、原要求与本题固定的 IR 和完整 P2，并在同一输入上用 [`offline_review compare --check-original-guarantees`](offline-review.md#original-guarantees) 检查候选输出。缺少复核段或只通过改过的保证都不能验收。再用[现行复盘单](../examples/rax/review/README.md)跑两窗。辅助进程只供验收方使用。若只想复跑[已有对照](../../../docs/records/language-engineering/03-source-repair.md#run)，省略 `--returned` 和目录，此时使用仓内正确版。

## 再读五个有注释的小程序

`demo` 只选择仓内的源码和 JSON 输入。翻译和运行不依赖文件名。下面每一行都可以单独运行。

| 命令 | 源码与输入 | 观察重点 |
| --- | --- | --- |
| `./scripts/rax demo echo` | [回显](../examples/rax/echo.rax) · [种子](../examples/rax/hello.json) | `s.id` 的值是 `one` |
| `./scripts/rax demo pending` | [待结算](../examples/rax/pending.rax) · [订单](../examples/rax/orders.json) | `filter` 留下订单 c，`map` 改名并算出 `fully_discounted=false` |
| `./scripts/rax demo orders` | [结算](../examples/rax/orders.rax) · [订单](../examples/rax/orders.json) | `requires` 限制折扣。a 净额为 0 仍保留，b 为 15 分，c 未结算 |
| `./scripts/rax demo tiers` | [客户等级](../examples/rax/tiers.rax) · [两张输入表](../examples/rax/tiers.json) | `lookup_join` 按客户号找到唯一客户。O1 是 gold，O2 是 silver |
| `./scripts/rax demo usage` | [用量汇总](../examples/rax/usage.rax) · [事件](../examples/rax/usage.json) | `group` 按账户分组。A1 两笔合计 10，A2 一笔合计 3。保证从原事件独立计数和求和 |

## 用订单理解必须存在和必须缺席

执行 `./scripts/rax demo orders-short`。对照[简写](../examples/rax/orders-short.rax)和[完整订单](../examples/rax/orders.rax)，找出保证中的两条分支。

- 已结算时，`net_orders.must_find(o.order_id).net_cents == o.subtotal_cents - o.discount_cents` 先要求同键行存在，再比较净额。a 的净额为 0，缺行仍会失败。
- 待结算时，`net_orders.must_miss(o.order_id)` 要求同键行缺席。即使填入 0，保留 c 也会失败。

查找简写须独占 `forall` 的主体、`if` 的结果分支或 `some` 分支。需要多个条件、反向比较或不同的缺行行为时，请用完整 `match`。同名投影可用于 `map` 和连接的输出字段，左、右行都要指明来源。改名或计算时写出目标字段。参见[简写展开和标量入口评审](../../../docs/research/concise-rax.md)。

## 看懂失败

执行 `./scripts/rax demo orders-wrong-add`。先看失败键和实际差值，再看标出的实现。保证要求减法，实际映射用了加法。下表六个示例在自带输入上均退出 1，无标准输出。

| 在 `./scripts/rax demo` 后填写 | 终端线索 |
| --- | --- |
| [orders-wrong-add](../examples/rax/orders-wrong-add.rax) | a 应为 0，实际为 20。检查 `net_cents` 赋值 |
| [orders-wrong-drop-zero](../examples/rax/orders-wrong-drop-zero.rax) | a 缺行。筛选条件排除了零净额订单 |
| [tiers-wrong-region-join](../examples/rax/tiers-wrong-region-join.rax) | 同地区有两位客户，连接要求恰好匹配一次，转换求值失败 |
| [tiers-wrong-constant-tier](../examples/rax/tiers-wrong-constant-tier.rax) | O1 应为 gold，实际为 silver。检查等级投影 |
| [usage-wrong-single-group](../examples/rax/usage-wrong-single-group.rax) | 按 A1 查找时缺行。核对分组前的账户赋值 |
| [usage-wrong-unit-sum](../examples/rax/usage-wrong-unit-sum.rax) | A1 应为 10，实际为 2。核对 `sum(units)` 和前一步写入的 1 |

在仓库根目录重放[灯光排练单](../tests/fixtures/lighting/original.rax)，查看两条时长等式中先失败的一条。

```sh
lit=crates/axiom-ir/tests/fixtures/lighting
./scripts/rax run "$lit/original.rax" --rows "$lit/mixed.json"
```

命令退出 1，标准错误显示键 `L2` 的 `fall` 应为 3，实际为 4。先看 `失败等式 16:21` 的 `f.fall == c.last - c.peak`，再看 `相关实现 24:15` 的 `c.last - c.first`。保证要求减去峰值时刻，实现却减去了起始时刻。这类合取命中后的行详情限公开输入输出、同名单文本主键、按本行主键查直接保键 `map` 的输出。每项须比较输出整数字段与当前行两个整数字段之差。报告列出期望和实际值，不单列操作数和原文左右值。

`失败等式` 指向当前源码中的完整比较。换边、重排后按原文标注。若该等式或外层查找合并了多个来源，位置只标 `保证`，同时隐藏 `相关实现` 和 `分组前映射`。对于上面的多条减法合取，已核实的键、期望和实际值仍会显示。只重复其他子句不影响这条等式。见[失败等式定位对照](../../../docs/records/2026-12-26-source-equality.md)。

## 保证中的输出查找

把[排练单](../tests/fixtures/lighting/original.rax)中整个 `match` 换成 `fades.must_find(c.cue_id).fall == c.last - c.peak`，再用 `mixed.json` 运行副本。`保证查找` 标出 `fades.must_find(c.cue_id)`。键 `L2` 实际输出 4，输入的 `last=5` 减 `peak=2` 得到 3。`失败等式` 标出整条比较，左值 4，右值 3。显式 `match` 中写成 `c.last - c.peak == f.fall` 时，左值 3，右值 4。

下列说明适用于缺行、意外命中和单条减法等式失败。限公开输入输出、同名单文本主键，且输出由同一输入保键 `map` 或 `filter → map` 生成。查询可用[当前行主键](../../../docs/records/2026-12-26-output-lookup.md)或[当前行的其他直接文本字段](../../../docs/records/2026-12-26-output-reference.md)。

例如 `bills.must_find(o.ref).amount == o.price - o.discount`。当订单 A 的 `ref` 是 B，报告会同时列出行键 A、查询字段 `ref` 和查找键 B。按以下顺序读结果。

- 输入里没有 B 时，只标查找调用和行详情。若 B 存在且被筛掉，另标排除 B 的筛选条件。A 自己是否被筛掉不决定 B 的去留。
- 命中 B 后，`must_miss` 会报告意外命中。只有实际比较失败才标出等式、A 的两个操作数、两侧值和 B 的字段实现。
- 若查找、所选分支、失败等式或用于解释缺行的筛选条件无法唯一定位，只标保证，隐藏行详情和相关实现。

若要检查同一次引用的两个金额，使用显式分支。完整可复跑的[订单示例](../../../docs/records/2026-12-26-closeout.md#multi)沿用原输入，当前输出见[首错与缩减对照](../../../docs/records/2026-12-27-reference-repair.md)。

```rax
match bills.lookup(o.ref) {
    none => false,
    some(r) => r.amount == o.price - o.discount
        and r.amount == o.price - o.rebate
}
```

命中后，每条比较都须用命中行的整数字段与本行两个直接整数字段之差判等。示例中 A 查 B，先报告减 `discount` 的比较，左值 13，右值 5。调换原文两侧后，左值 5，右值 13。首错按规范顺序选择，源码次序不决定首错。

重复首错或外层调用时只标保证，不显示行详情和相关实现。只重复其他子句仍可定位。去重后仅剩一条按单式处理。多式未命中、混合比较或嵌套查找不提供这种逐行提示。缩减后用原源码复核，并用原输入再查修正，避免遗漏[被删行上的另一处错误](../../../docs/records/2026-12-27-reference-repair.md#trips)。

相关位置仅用于查阅。缺少可靠解释时不推断错误行。片段只展示一行，指针按字符对齐，字符串内容用星号遮盖，行尾注释隐藏。显式的 `check --target` 会显示对应源码原文。请只使用公开合成数据。

<a id="show-conflict"></a>

## 同一字段被要求取两个值时

表转换的 `run` 默认只报执行结果。把 `--show-conflict` 放在源码路径之后、世界文件或 `--rows` 之前，可以在原诊断后查看本次输入的首对规范冲突。

```sh
trips=crates/axiom-ir/tests/fixtures/trips
./scripts/rax run "$trips/repair.rax" --show-conflict --rows "$trips/conflict.json"
```

[班次保证](../tests/fixtures/trips/repair.rax)要求每一行按 `service` 查输出。[这组三行](../tests/fixtures/trips/conflict.json)都查 C。命令退出 1，标准输出为空。按顺序读标准错误。

1. 原执行首错在第 19 行。A 要求 C 的 `gate` 为 67，实际为 65。原查找、操作数、等式与实现位置均保留。
2. “规范冲突”指向另一字段。A 和 B 都引用第 20 行的 `warn` 等式，A 要求 `72 − 5 = 67`，B 要求 `70 − 5 = 65`。改 C 的提醒时刻无法同时满足两条要求。两行都标子句 1，规范子句从 0 计数，结合行键区分来源。

也可用 `run SOURCE --show-conflict WORLD` 或 `run SOURCE --show-conflict --rows -`。仅给 `run SOURCE --show-conflict` 时，最后一项仍是世界文件名。`run SOURCE --rows --show-conflict` 也照常读取同名行文件。纯文本入口不接受此选项。

[检查范围](../../../docs/records/2026-12-27-rax-show-conflict.md)限字段全公开、同名单列文本主键、直接保键映射，从非主键文本字段显式查输出，缺行分支为假，命中后恰有两条规范化的整数减法等式。缺行时只列规范要求，不补实际值。某侧来源重复时仅在该侧标“无唯一位置”。预算不足时整段省略。没有提示不能推断规范相容或程序正确。

[只删掉提醒等式](../../../docs/records/2026-12-27-reference-changes.md#single)也会让提示消失。此时 A 要求 C 的 `gate` 为 67，C 要求自己的 `gate` 为 65，仍然矛盾。判断修改是否解决原问题，先确认原输入仍被接受、原要求仍被检查。

## 排练单为什么被排除

把峰值时刻设为 4，结束时刻设为 3。

```sh
lit=crates/axiom-ir/tests/fixtures/lighting
printf '%s\n' '{"cues":[{"cue_id":"A","first":"1","peak":"4","last":"3"}]}' |
  ./scripts/rax run "$lit/original.rax" --rows -
```

命令退出 2，标准输出为空。先看 `前提 10:12`，再看 `失败条件 10:53` 的 `c.peak <= c.last`。键 A 的左值 4、右值 3 都来自本次输入。整份输入被排除，转换没有执行，保证也没有检查。不能据此判断实现有误或已经修好。

公开输入表的单层 `forall` 支持[直接比较](../../../docs/records/2026-12-26-precondition-location.md)（`<=`、`==` 或其正向合取）和[单次查找](../../../docs/records/2026-12-26-short-precondition.md)。多处失败时按规范行序、规范子句顺序取首个，等式换边后按原文排列左右值。

[tiers.rax](../examples/rax/tiers.rax) 的原前提只要求客户存在。要试下面两种规则，请分别在副本中替换 `requires` 内的整条 `match`。`前提查找` 指向原始调用，同时给出订单行键和实际查找键。前提和实现连接可以使用不同的字段。

- `customers.must_find(o.customer_id).tier == CustomerTier.gold` 缺客户时报 `关联记录缺失`。查到银级客户时报 `命中后条件不成立`，并标出整条 `失败条件`、左值 `silver` 和右值 `gold`。显式 `match` 要求 `none => false`，命中分支限 `true` 或比较命中行字段的直接等式及其正向合取。
- `customers.must_miss(o.customer_id)` 和分支为 `none => true, some(c) => false` 的显式 `match` 在找到客户时报告 `不应命中却命中`。这时与缺行一样，都没有执行等式比较。

首错来源重复、多个查找、其他分支、否定或涉及字符串字面量时，只标前提，不显示键和值。前提拒绝不标连接条件，不生成保证违例诊断，也不试删行。

## 查看表义务和规范原件

```sh
src=crates/axiom-ir/examples/rax
./scripts/rax check "$src/orders.rax"
./scripts/rax check "$src/orders.rax" --target sha256:b4ad73cf180f6a36803686d8b04f1449131f8650314d0d8fb23f0362cb94c759
./scripts/rax ir "$src/orders.rax" | cmp - crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b01-correct.jcs
./scripts/rax obligations "$src/orders.rax" | cmp - contracts/ir-derived-obligations/v0.2/sets/ax-b01-correct.jcs
python3 -B scripts/test-rax-example.py "${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B scripts/test-reference-terminal.py "${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B scripts/test-pure-text-design.py "${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B scripts/test-rax-compare.py "${CARGO_TARGET_DIR:-target}/debug/examples/rax"
python3 -B scripts/test-rax-functions.py "${CARGO_TARGET_DIR:-target}/debug/examples/rax"
```

`check` 展示源码摘要、IR 文档 ID、完整 P2 原件摘要和义务清单。行、列从 1 起计，列按 Unicode 标量计，字节区间从 0 起、右端不含。只认本候选完整义务 ID。源码位置随本次翻译保留在内存中，源码或 IR 身份不匹配时拒用。位置不写入 IR，仍可用 [offline_review](offline-review.md) 独立查阅原件。

`ir`、`obligations` 各自只输出一份规范字节，不添加换行。`run` 重放一个保证，退出 0 仅表示该输入未违反该保证，1 表示违反，2 表示输入或前提拒绝、用法、读取、翻译或资源等错误。前提拒绝时未检查保证。空表上的全称命题可以成立。未逐项执行其余义务，未生成 Evidence，无全域结论。

## 表转换接受范围

- 源码为 UTF-8，LF 或 CRLF，支持 `//` 注释与 ASCII 标识符。至多 64 KiB、8192 个标记、20 层表达式。文本采用 JSON 双引号转义。数界、整数字面量和容量使用至多 32 位规范非负整数，容量须为正。
- 一个 `transform`，显式单键、`public` 字段和空效果。类型限 `Text`、`Bool`、具名整数闭区间及枚举。输出表容量等于第一张输入表容量。各输出字段必须且只能定义一次。
- 单输入可选一次 `filter` 再 `map`，或可选一次同表类型的 `map` 再 `group`。分组键与输出主键同名同类型。`count()` 的范围为 0 到输入容量，`sum` 读取整数字段。双输入仅支持一次 `lookup_join`，条件限一对同类型的左、右字段相等。映射与连接直接投影第一张表的键，允许改名。
- 可选一条 `requires`，必需一条 `ensures`。最外层 `forall` 遍历第一张输入表。契约可查找连接右表，保证还可查找输出。完整 `match` 先写 `none` 再写 `some`，命中行只在对应分支可用。`if` 必须有 `else`。分组保证使用 `count_where` 和 `sum_where` 读取原输入，须与查到的输出整数字段直接比较。
- 运算优先级从高到低为 `not`、`+ -`、`== != <=`、`and` 或 `&&`。拒绝链式比较和名字遮蔽。整数常量与加减法的范围须来自直接映射的目标字段或保证中直接比较的输出行字段。加减操作数范围须一致。
- 行输入和规范世界各至多 1 MiB。具体重放沿用 P4-B 的 map/filter、连接及分组规则，观察、结果表展示与可选冲突提示共用 2 MiB 输出预算。标题、转义后的正文和换行均计入提示。结果仅一行且恰有一个非键列、值为普通文本时单独显示该文本。其他结果按行列出字段，控制字符转义。

[首批翻译记录](../../../docs/records/2026-12-25-rax-prototype.md) · [三题回归记录](../../../docs/records/2026-12-25-rax-examples.md) · [前端](../src/surface.rs) · [跨进程回归](../../../scripts/test-rax-example.py)

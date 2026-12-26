---
maintenance: living
---

# 同一个程序的三种写法

更新日期：2026-12-25

本页是[表面语法研究](surface-syntax.md)的纸面样例，供语言设计者、维护者和实验设计者核对。所有输入均为项目已有的合成题目。下列记法尚未定稿。A 类的[订单](../../crates/axiom-ir/examples/rax/orders.rax)、[连接](../../crates/axiom-ir/examples/rax/tiers.rax)与[分组](../../crates/axiom-ir/examples/rax/usage.rax)已有带注释源码及[原件对照](../records/2026-12-25-rax-examples.md)。这里包含参考答案，正式实验须隔离本页。

[订单净额](#ax-b01) · [客户等级](#ax-b02) · [账户汇总](#ax-b03) · [工单导出](#ax-b04) · [错误对照](#negative-cases) · [从义务复跑定位](obligation-location.md)

## 读法

每题独立。先看一份共用的声明，再任选一个程序块与它合读。三种写法共用输入、目标输出、契约和空效果。比较时不因某个方案更短就省略保证。

- 声明中的 `table` 同时描述行字段、主键和容量。范围两端均包含。每个字段都写出标签。表别名、转换名和局部变量只用于指代，输入端口名、输出名、字段名与枚举声明须保留。
- A 把契约放在转换签名与实现之间。`some(x)` 明确引入局部绑定，`none` 不绑定。`match` 只执行选中的分支。
- B 分行命名转换步骤。`each` 遍历指定表的所有行。`must find` 展开为查找失败时返回假，成功时检查缩进的条件，无附加条件则返回真。`must miss` 在缺行时为真、命中时为假。两者都经 `lookup` 和 `match_option` 表达。
- C 用 JSON 展示结构。数组首项标识操作，点号指向具名行的字段，枚举值用 `enum` 标明。`steps` 的每项将名字绑定到操作，最后的输出名指向该步。`requires`、`ensures` 的空列表表示没有对应公式。结构中不填写内容 ID 或验证结果。
- 三种写法都把输入前提、输出保证分别对应到 `assume`、`guarantee`。空效果写成 `effects []` 或 `"effects": []`。非干扰另列。类型、连接、范围、行覆盖等内建义务由既有规则派生。

<a id="ax-b01"></a>

## AX-B01 · 结算订单净额

**要检查什么？** 已结算订单按原订单号出现，小计减折扣得到净额。即使两者相等，仍应查到这笔订单。未结算订单不应出现。金额单位为分。

```text
type Money = Int<0..=100000>
enum OrderState { pending, settled }
table Orders key(order_id) capacity(100) {
    discount_cents: public Money, order_id: public Text,
    state: public OrderState, subtotal_cents: public Money
}
table NetOrders key(order_id) capacity(100) {
    net_cents: public Money, order_id: public Text
}
```

### A · 契约与实现

```text
transform settle(orders: Orders) -> net_orders: NetOrders
effects []
requires {
    forall o in orders { o.discount_cents <= o.subtotal_cents }
}
ensures {
    forall o in orders {
        if o.state == OrderState.settled {
            match net_orders.lookup(o.order_id) {
                none => false,
                some(n) => n.net_cents == o.subtotal_cents - o.discount_cents
            }
        } else {
            match net_orders.lookup(o.order_id) { none => true, some(n) => false }
        }
    }
}
{
    let kept = orders.filter(o => o.state == OrderState.settled)
    return kept.map(o => {
        order_id: o.order_id,
        net_cents: o.subtotal_cents - o.discount_cents
    })
}
```

### B · 声明式数据流

```text
input orders: Orders
output net_orders: NetOrders
effects []

require each o in orders
    o.discount_cents <= o.subtotal_cents
ensure each o in orders
    if o.state == OrderState.settled
        must find net_orders[o.order_id] as n
            n.net_cents == o.subtotal_cents - o.discount_cents
    else
        must miss net_orders[o.order_id]

kept = filter orders as o where o.state == OrderState.settled
net_orders = map kept as o
    order_id = o.order_id
    net_cents = o.subtotal_cents - o.discount_cents
```

### C · 结构化表达

```json
{
  "inputs": {"orders": "Orders"},
  "outputs": {"net_orders": "NetOrders"},
  "effects": [],
  "requires": [
    ["forall", "orders", "o", ["le", "o.discount_cents", "o.subtotal_cents"]]
  ],
  "ensures": [
    ["forall", "orders", "o",
      ["if", ["eq", "o.state", ["enum", "OrderState", "settled"]],
        ["match", ["lookup", "net_orders", "o.order_id"],
          ["none", false],
          ["some", "n", ["eq", "n.net_cents",
            ["sub", "Money", "o.subtotal_cents", "o.discount_cents"]]]],
        ["match", ["lookup", "net_orders", "o.order_id"],
          ["none", true], ["some", "n", false]]]]
  ],
  "steps": [
    ["kept", ["filter", "orders", "o", ["eq", "o.state", ["enum", "OrderState", "settled"]]]],
    ["net_orders", ["map", "kept", "o", {
      "order_id": "o.order_id",
      "net_cents": ["sub", "Money", "o.subtotal_cents", "o.discount_cents"]
    }]]
  ]
}
```

<a id="order-lookup"></a>

### 同样是查不到订单，什么时候算错？

三种写法都要遍历原始 `orders`，用当前订单号去结果表查找。A、C 显式写出查到行和缺行两个分支，B 用 `must find` 和 `must miss` 简写。下表路径相对于[目标 IR](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b01-correct.jcs) 中保证的 `expression/body`。

| 输入状态 | 查找结果 | IR 路径 | 这笔订单的判断 |
| --- | --- | --- | --- |
| 已结算 | 查到 | `then/some` | 还须比较净额，0 分也是一个实际的值 |
| 已结算 | 缺行 | `then/none` | 违反保证，没有实际净额可填 |
| 未结算 | 查到 | `else/some` | 违反保证，清单多了一行 |
| 未结算 | 缺行 | `else/none` | 符合要求 |

在 `then/some`，绑定 0 指向输出行 `n`，绑定 1 指向原始订单 `o`。实现中 `map` 的绑定 0 则指向筛选后的订单。两处减法都用 `Money` 的范围，但前者规定应得净额，后者负责计算。把减法改成加法的错误样本只改了后者。

| 原始订单 | 规则要求 | 加法错误 | 额外排除零净额 |
| --- | --- | --- | --- |
| 已结算，10 减 10 | 查到 0 分 | 查到 20 分 | 查不到行 |
| 已结算，20 减 5 | 查到 15 分 | 查到 25 分 | 查到 15 分 |
| 未结算，8 减 0 | 查不到行 | 查不到行 | 查不到行 |

上表来自[已有订单报告](../../crates/axiom-ir/README.md#ax-b01-验证结果解释)。只检查第二行无法发现第一笔订单被漏掉。原保证从输入查输出，不自动增加从输出查回输入的新保证。

<a id="order-bindings"></a>

### 从订单草案定位到 IR

先找**谁在遍历哪张表**，再找查键成功后能读哪些字段。下表对照现有 [v0.2 原件](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b01-correct.jcs)。A、B 用原文定位，C 的数组下标从 0 开始。IR 路径从相应契约或节点的 `definition` 起算。本表列预期对应关系。A 类订单已按完整义务 ID 核对源码区间。

| A 的位置 | B 的位置 | C 的位置 | 预期绑定和 IR 位置 |
| --- | --- | --- | --- |
| `requires` 内的 `forall` | `require each` | `requires/0` | `assume` 的 `expression` 遍历输入 `orders`。`body` 的 `le` 两端都取绑定 0 的字段，允许折扣等于小计 |
| `ensures` 内的 `forall` 与 `if` | `ensure each` 与 `if` | `ensures/0/3/1` | `guarantee` 另从 `orders` 绑定 `o`。`expression/body/condition` 比较绑定 0 的 `state` 与枚举常量 `settled`，不能改成遍历 `kept` |
| 第一个 `match` | `must find … as n` | `ensures/0/3/2` | `expression/body/then/subject` 查命名输出 `net_orders`，`keys/0` 取 `o.order_id`。`none` 为假。`some` 内环境为 `[n, o]`，等式左侧读 0 的 `net_cents`，右侧 `int_sub` 依次读 1 的小计和折扣 |
| 第二个 `match` | `must miss` | `ensures/0/3/3` | `expression/body/else/subject` 同样用绑定 0 的订单号查输出。`none` 为真，`some` 为假。命中时虽引入输出行，常量假不读取它。两次 `match` 的局部名字互不相通 |
| `orders.filter` | `filter orders as o` | `steps/0/1/3` | `filter.predicate` 中绑定 0 是当前输入行。这里的状态比较与保证中的条件结构相同，来源位置各自保留 |
| `kept.map` | `map kept as o` | `steps/1/1/3` | `map` 中绑定 0 是筛选后的源行。按字段名规范排序后，`fields/0/expression` 计算净额，`fields/1/expression` 直接投影订单号。输出 `net_orders` 指向该节点 |

两处减法的范围分别取自等式中的 `n.net_cents` 和映射目标字段 `net_cents`。两者都声明为 `Money`，对应 `int` 闭区间 0 至 100000。C 的两处 `["sub", "Money", …]` 都须与相应声明一致。查找尚未命中时，`n` 不在作用域内，不能在 `subject` 或 `none` 中读它。参见 [IR 绑定环境](../ir/axiom-ir-v0.2.md#绑定环境)。

#### 只改筛选条件

在 A 的 `orders.filter` 或 B 的 `where` 中，把原来的状态判断替换为以下条件。其余声明、前提、保证和映射表达式不动。

```text
(o.state == OrderState.settled) and not (o.discount_cents == o.subtotal_cents)
```

C 只替换 `steps/0/1/3`。

```json
["and",
  ["eq", "o.state", ["enum", "OrderState", "settled"]],
  ["not", ["eq", "o.discount_cents", "o.subtotal_cents"]]]
```

在 [`wrong-drop-zero`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b01-wrong-drop-zero.jcs) 中，`predicate/values/1/value` 是两个金额字段的相等比较，外层 `not` 把零净额订单排除。`map.source` 随筛选节点改变，`map` 和输出引用也须重新定位。只留 `a`，保证仍按输入状态进入 `then/none`，两处减法都未执行。只留 `b`，两处各算一次，都得到 15。两次的行覆盖只检查各自实际选中的键。见[逐目标观察](../../crates/axiom-ir/README.md#同一程序换输入后的逐目标观察)。

另一个 [`wrong-add`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b01-wrong-add.jcs) 保留原筛选，只把 `map` 的净额表达式换成 `int_add`。三份原件的保证契约 ID 均以 `91ff1d1c` 开头。下表为各自 13 项义务中的三个目标，分别绑定整份 IR。八位前缀只供找行，完整身份见各集合和[清单](../../contracts/ir-derived-obligations-v0.2/cases.tsv)。

| P2 集合 | 整条保证 | 保证内 `expression/body/then/some/right` 的范围 | 映射内 `fields/0/expression` 的范围 |
| --- | --- | --- | --- |
| [`correct`](../../contracts/ir-derived-obligations-v0.2/sets/ax-b01-correct.jcs) | `b4ad73cf` | `4b054af7` | `34666d2d` |
| [`wrong-add`](../../contracts/ir-derived-obligations-v0.2/sets/ax-b01-wrong-add.jcs) | `4916b2ef` | `64c36594` | `ec715795` |
| [`wrong-drop-zero`](../../contracts/ir-derived-obligations-v0.2/sets/ax-b01-wrong-drop-zero.jcs) | `45a27925` | `2cde7cc5` | `cc4ad579` |

#### 哪些读法会改变判断？

| 原文或改动 | 可能的误读 | 区分用例与预期处理 |
| --- | --- | --- |
| `ensure each o in orders` | 只检查经过 `filter` 的行 | 仅给 `wrong-drop-zero` 输入 `a`。按原文要检查这一行，误读会让违反消失。若草案直接写实现局部名 `kept`，应在契约名字解析时拒绝 |
| `must find … as n` | 查不到时把 `n.net_cents` 填作 0 | 同一输入会让错误的补值恰好等于期望值。必须在 `none` 返回假，不能进入等式。把 `n` 写进缺行分支应在绑定时拒绝 |
| `must miss net_orders[o.order_id]` | 未结算行可有可无 | 只给[放行全部订单的合成实现](../../crates/axiom-ir/src/verification/tests/explanation/unexpected.rs)输入 `c`。输出包含 `c`，`else/some` 必须为假 |
| `o.subtotal_cents - o.discount_cents` | 外层订单仍指绑定 0，或减法两端可交换 | 在 `then/some` 中绑定 0 的输出行没有这两个字段，错绑应拒绝。交换操作数仍能通过类型检查，但 `b` 会算成 −15，触发[公式求值故障](../../crates/axiom-ir/src/replay/tests_diagnosis.rs) |
| `o.discount_cents <= o.subtotal_cents` | 用严格小于排除零净额，或把前提当筛选条件 | `a` 在原前提下合法。小计 4、折扣 5 时前提拒绝整份输入，不产生转换结果。改成严格小于须报告前提变更 |

<a id="ax-b02"></a>

## AX-B02 · 客户等级连接

**要检查什么？** 每笔订单必须能按客户编号找到客户。结果保留订单号，等级取自该客户。两个客户可能住在同一地区。

```text
enum CustomerTier { gold, silver }
table Orders key(order_id) capacity(100) {
    customer_id: public Text, order_id: public Text, region: public Text
}
table Customers key(customer_id) capacity(100) {
    customer_id: public Text, region: public Text, tier: public CustomerTier
}
table OrderTiers key(order_id) capacity(100) {
    order_id: public Text, tier: public CustomerTier
}
```

### A · 契约与实现

```text
transform enrich(orders: Orders, customers: Customers) -> order_tiers: OrderTiers
effects []
requires {
    forall o in orders {
        match customers.lookup(o.customer_id) { none => false, some(c) => true }
    }
}
ensures {
    forall o in orders {
        match customers.lookup(o.customer_id) {
            none => false,
            some(c) => match order_tiers.lookup(o.order_id) {
                none => false,
                some(r) => r.tier == c.tier
            }
        }
    }
}
{
    return orders.lookup_join(customers,
        (o, c) => o.customer_id == c.customer_id,
        (o, c) => { order_id: o.order_id, tier: c.tier })
}
```

### B · 声明式数据流

```text
input orders: Orders
input customers: Customers
output order_tiers: OrderTiers
effects []

require each o in orders
    must find customers[o.customer_id] as c
ensure each o in orders
    must find customers[o.customer_id] as c
        must find order_tiers[o.order_id] as r
            r.tier == c.tier

order_tiers = lookup_join orders as o with customers as c
    on o.customer_id == c.customer_id
    order_id = o.order_id
    tier = c.tier
```

### C · 结构化表达

```json
{
  "inputs": {"orders": "Orders", "customers": "Customers"},
  "outputs": {"order_tiers": "OrderTiers"},
  "effects": [],
  "requires": [
    ["forall", "orders", "o", ["match", ["lookup", "customers", "o.customer_id"],
      ["none", false], ["some", "c", true]]]
  ],
  "ensures": [
    ["forall", "orders", "o", ["match", ["lookup", "customers", "o.customer_id"],
      ["none", false],
      ["some", "c", ["match", ["lookup", "order_tiers", "o.order_id"],
        ["none", false], ["some", "r", ["eq", "r.tier", "c.tier"]]]]]]
  ],
  "steps": [
    ["order_tiers", ["lookup_join", "orders", "o", "customers", "c",
      [["o.customer_id", "c.customer_id"]],
      {"order_id": "o.order_id", "tier": "c.tier"}]]
  ]
}
```

**回读重点。** [目标 IR](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-correct.jcs) 中，前提和保证分别查客户。保证再按订单号查输出。实现的连接字段对与输出映射是两个检查点。改按 `region` 连接可能出现多匹配，不能静默挑第一行。

<a id="customer-bindings"></a>

### 嵌套查找与连接投影

**先确定每次查找绑定了哪一行。** 契约内每进入一个 `some`，新行插到[绑定环境](../ir/axiom-ir-v0.2.md#绑定环境)最前面。实现的 `lookup_join` 单独从左右行起算。下表从各自的 `definition` 读回，C 的下标从 0 开始。

| A 的位置 | B 的位置 | C 的位置 | 预期绑定和 IR 位置 |
| --- | --- | --- | --- |
| `requires` 中的 `match` | `require each` 下的 `must find` | `requires/0/3` | `assume` 从 `orders` 绑定 `[o]`。`expression/body/subject` 查 `customers`，`keys/0` 取 0 的 `customer_id`。缺失为假，命中为真 |
| `ensures` 的外层 `match` | `ensure each` 下第一次 `must find` | `ensures/0/3` | `guarantee` 重新遍历 `orders`，独立按 0 的 `customer_id` 查输入客户。`body/none` 为假，`body/some` 得到 `[c, o]` |
| `some(c)` 中的 `match` | 缩进一级的 `must find order_tiers` | `ensures/0/3/3/2` | `expression/body/some/subject` 查输出 `order_tiers`，`keys/0` 取 **1** 的 `order_id`。缺失为假，命中才绑定 `r` |
| `some(r)` 的等式 | 两次查找之下的等式 | `ensures/0/3/3/2/3/2` | `expression/body/some/some` 中为 `[r, c, o]`，`left` 读 0 的输出等级，`right` 读 1 的客户等级 |
| 第一个 `(o, c)` | `on` | `steps/0/1/5/0` | `left` 指向 `orders`，`right` 指向 `customers`。`pairs/0` 记录左右字段名 `customer_id`，不引入契约中的查找绑定 |
| 第二个 `(o, c)` | `order_id = …`、`tier = …` | `steps/0/1/6` | 投影环境是 `[o, c]`。`fields/0/expression` 从 0 直接取订单主键，`fields/1/expression` 从 1 读客户等级 |

#### 两处只改一项的错误实现

| 变体 | A、B 替换处 | C 替换处 | 规范 IR 的差异 |
| --- | --- | --- | --- |
| [同地区连接](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-wrong-region-join.jcs) | 只将连接条件改成 `o.region == c.region` | `steps/0/1/5/0` 改为 `["o.region", "c.region"]` | `pairs/0` 两端都变成 `region`。字段同为文本，可以表达，仍须对每笔订单[恰好匹配一次](../semantics/keyed-finite-table-semantics-v0.2.md#恰好一次等值连接) |
| [固定等级](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b02-wrong-constant-tier.jcs) | 只将输出投影的 `c.tier` 改成 `CustomerTier.silver` | `steps/0/1/6/tier` 改为 `["enum", "CustomerTier", "silver"]` | `fields/1/expression` 改为 `literal_enum`。保证中的 `c.tier` 不变，仍须与按编号找到的客户比较 |

两个变体都保持原输入、输出类型与接口、前提、保证和空效果。连接节点和输出引用改变。三份原件的前提 ID 前缀均为 `79085e46`，保证均为 `9e901693`。下表列出每份 8 项义务中的 4 项，按本侧的节点与契约定位，完整身份见[清单](../../contracts/ir-derived-obligations-v0.2/cases.tsv)。

| P2 集合 | 连接总性 | 键与容量 | 行覆盖 | 业务保证 |
| --- | --- | --- | --- | --- |
| [`correct`](../../contracts/ir-derived-obligations-v0.2/sets/ax-b02-correct.jcs) | `5970af13` | `b0820761` | `a26aa9f0` | `ad668830` |
| [`wrong-region-join`](../../contracts/ir-derived-obligations-v0.2/sets/ax-b02-wrong-region-join.jcs) | `c8d2f8f5` | `cbc60732` | `80e6e33e` | `6f8efbda` |
| [`wrong-constant-tier`](../../contracts/ir-derived-obligations-v0.2/sets/ax-b02-wrong-constant-tier.jcs) | `fa856a22` | `adf93a95` | `30c01775` | `3387a67c` |

其余四项为结构、空效果和两个输出字段的来源。[P2 v0.2](../evidence/ir-derived-obligations-v0.2.md#精确生成位置与目标)按左键检查连接覆盖，按 `contract-guarantee` 检查等级等式。旧基准对[错误连接](../../benchmarks/keyed-finite-table-v0.1/ax-b02/expected/wrong-region-join.json)和[固定等级](../../benchmarks/keyed-finite-table-v0.1/ax-b02/expected/wrong-constant-tier.json)分别有 `key-cardinality` 和 `field-origin` 的预期失败。它们只描述旧验收场景，不给上表任何目标填结果。

#### 哪些输入能区分这些读法？

[基础输入](../../benchmarks/keyed-finite-table-v0.1/ax-b02/fixtures/base.input.json)中，`O1` 引用 `C1`，`O2` 引用 `C2`。两位客户都在 `north`，等级分别为 `gold`、`silver`。[参考输出](../../benchmarks/keyed-finite-table-v0.1/ax-b02/fixtures/base.golden.json)按订单号保留两行。下表前两行只取基础输入的一笔订单，保留两个客户。第三、四行是纸面变体，均不修改基准。

| 输入 | 按编号连接 | 按地区连接 | 按编号连接但固定 `silver` |
| --- | --- | --- | --- |
| 只取 `O1` | `C1`，应得 `gold` | 匹配 `C1`、`C2`，不能取第一行 | 给出 `silver`，等级不符 |
| 只取 `O2` | `C2`，应得 `silver` | 仍有两个匹配 | 恰好相符，这笔订单没有触发等级错误 |
| 只取 `O1`，将订单地区改为 `south` | 仍为 `C1`，应得 `gold` | 零匹配，不能补一条默认等级 | 等级不符 |
| 只取 `O1`，仅将 `C1` 地区改为 `south` | 仍为 `C1`，应得 `gold` | 唯一匹配 `C2`，得到 `silver`，等级不符 | 等级不符 |

最后一行说明即使每个左键都恰好出现一次，也可能关联了错误的客户。反过来，[边界输入](../../benchmarks/keyed-finite-table-v0.1/ax-b02/fixtures/boundary.input.json)只有同地区的 `O3`、`C3`，两种连接都会给出 [`gold`](../../benchmarks/keyed-finite-table-v0.1/ax-b02/fixtures/boundary.golden.json)，无法区分连接字段。

| 原文或改动 | 另一种读法 | 区分依据与预期处理 |
| --- | --- | --- |
| `must find customers[o.customer_id]` | 按地区挑一位客户，或把找不到的订单滤掉 | [无效输入](../../benchmarks/keyed-finite-table-v0.1/ax-b02/fixtures/invalid.input.json)中 `OX` 引用不存在的 `C404`。即使有同区客户，前提仍拒绝整份输入，不检查转换结果 |
| `order_tiers[o.order_id]` | 在 `some(c)` 中用绑定 0 取订单号，或用同为文本的 `c.customer_id` 查输出 | 客户行没有 `order_id`，前一种应拒绝。后一种可表达，但改变保证。在基础输入与参考输出中，查 `O1` 命中，查 `C1` 缺失 |
| `r.tier == c.tier` | 输出与自身比较，或把等式移到第二次查找之外 | 固定等级时 `O1` 的 `silver` 与自身相等，与 `C1` 的 `gold` 不等。离开内层 `some` 后 `r` 无绑定，应拒绝 |
| `on o.customer_id == c.customer_id` | 省略两端限定名，写成 `customer_id == customer_id` | 两表都有该字段。不得默认为左右各取一列或两次读同一行，应要求显式限定。投影主键改用 `c.customer_id` 也违反左键直接投影要求 |

以上是纸面推演。仓内 `compare` 使用的[单世界 v0.1](../query/p4-concrete-target-replay-v0.1.md)拒绝 `lookup_join`。[连接 v0.2 组件](../../crates/axiom-ir/src/replay/tests_join.rs)已能区分多匹配、零匹配、唯一错连和前提拒绝。用[定位命令](obligation-location.md#复跑定位)读回左右绑定与连接字段，源码与 IR 的对应仍靠人工核对。

<a id="ax-b03"></a>

## AX-B03 · 账户用量汇总

**要检查什么？** 每个有事件的账户都要有汇总行。事件数和用量总和是两个不同的量，必须分别从原输入核对。

```text
type Units = Int<0..=1000>
type Count = Int<0..=100>
type Total = Int<0..=100000>
table Events key(event_id) capacity(100) {
    account_id: public Text, event_id: public Text, units: public Units
}
table Usage key(account_id) capacity(100) {
    account_id: public Text, event_count: public Count, total_units: public Total
}
```

### A · 契约与实现

```text
transform summarize(usage_events: Events) -> account_usage: Usage
effects []
ensures {
    forall e in usage_events {
        match account_usage.lookup(e.account_id) {
            none => false,
            some(g) =>
                g.event_count == usage_events.count_where(u => u.account_id == e.account_id)
                and g.total_units == usage_events.sum_where(
                    u => u.account_id == e.account_id, u => u.units)
        }
    }
}
{
    return usage_events.group(by: account_id, aggregates: {
        event_count: count(), total_units: sum(units)
    })
}
```

### B · 声明式数据流

```text
input usage_events: Events
output account_usage: Usage
effects []

ensure each e in usage_events
    must find account_usage[e.account_id] as g
        g.event_count == count u in usage_events where u.account_id == e.account_id
        and g.total_units == sum u.units for u in usage_events where u.account_id == e.account_id

account_usage = group usage_events by account_id
    event_count = count()
    total_units = sum(units)
```

### C · 结构化表达

```json
{
  "inputs": {"usage_events": "Events"},
  "outputs": {"account_usage": "Usage"},
  "effects": [],
  "requires": [],
  "ensures": [
    ["forall", "usage_events", "e",
      ["match", ["lookup", "account_usage", "e.account_id"],
        ["none", false],
        ["some", "g", ["and",
          ["eq", "g.event_count", ["count_where", "Count", "usage_events", "u",
            ["eq", "u.account_id", "e.account_id"]]],
          ["eq", "g.total_units", ["sum_where", "Total", "usage_events", "u",
            ["eq", "u.account_id", "e.account_id"], "u.units"]]]]]]
  ],
  "steps": [
    ["account_usage", ["group", "usage_events", ["account_id"],
      {"event_count": ["count"], "total_units": ["sum", "units"]}]]
  ]
}
```

**回读重点。** [目标 IR](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b03-correct.jcs) 的一条保证从每个输入事件 `e` 查汇总行 `g`。进入计数和求和的谓词时，当前事件 `u`、汇总行 `g`、外层事件 `e` 分别在绑定 0、1、2。把量词改成只遍历输出，就无法单靠这条保证发现某个账户整组消失。分组覆盖与守恒仍有各自的内建义务。

<a id="usage-bindings"></a>

### 分组、计数与求和的绑定

**从输入事件出发。** [四题映射概述](../ir/axiom-ir-v0.2.md#四个基准的-ir-映射)要求各组的计数与总量正确，每笔事件都能找到所属组。核对[迁移清单](../../crates/axiom-ir/tests/fixtures/v0.2/migrations.tsv)中的三份 AX-B03 原件，迁移前后各只有一条保证。它量化输入 `usage_events`，查到输出组才比较两个值。没有第二条遍历输出的公式，不能给草案补上一条，也不能仅凭这条保证排除未被输入查到的额外组。另查[分组覆盖和守恒](../evidence/ir-derived-obligations-v0.2.md#group-覆盖守恒与归因区分)。

下表从 `definition` 起算。C 的 `ensures/0/3/3/2` 是查找成功后的 `and`，第 1、2 个参数依次为两个等式。规范 IR 按表达式字节排序，表中 `values` 的下标以原件为准。

| A 的位置 | B 的位置 | C 的位置 | 预期绑定和 IR 位置 |
| --- | --- | --- | --- |
| `forall e` 与 `match` | `ensure each e` 与 `must find` | `ensures/0/3` | `expression/body/subject` 用 `[e]` 中 0 的 `account_id` 查 `account_usage`。`none` 为假，`some` 进入 `[g, e]` |
| `g.event_count`、`g.total_units` | 两个等式左侧 | `ensures/0/3/3/2/1/1`、`ensures/0/3/3/2/2/1` | `expression/body/some/values/0/left` 和 `…/1/left` 都读 0 的汇总行。此处没有绑定 `u` |
| `count_where` | `count u in usage_events where …` | `ensures/0/3/3/2/1/2` | `…/values/0/right` 从原输入计数。`predicate` 中为 `[u, g, e]`，比较 0 与 2 的账户。`Count` 为 0 至 100 |
| `sum_where` | `sum u.units for u in usage_events where …` | `ensures/0/3/3/2/2/2` | `…/values/1/right` 重新绑定当前事件。`predicate` 仍比较 0 与 2，`value` 读取 0 的 `units`。`Total` 为 0 至 100000 |
| `group(by: account_id, …)` | `group usage_events by account_id` | `steps/0/1/2` | `keys/0/source_field` 为 `account_id`，输出主键为 `account_id`。输入事件主键是 `event_id`，允许同一账户有多笔事件 |
| `count()` 与 `sum(units)` | 两个聚合赋值 | `steps/0/1/3` | `aggregates/0` 按组计行，`aggregates/1` 对直接来源的 `units` 求和。范围分别从输出的 `event_count`、`total_units` 取得 |

A 的 `sum_where` 有两个局部参数，都代表同一轮遍历的当前事件。第二个参数即使改名，也须改掉相应的字段引用。B 先写 `u.units`，它由本句的 `for u` 绑定，不能从前一句 `count` 借用 `u`。C 只声明一次求和变量，作用域同时覆盖谓词和取值。参见[绑定环境](../ir/axiom-ir-v0.2.md#绑定环境)。

#### 两种错误都发生在分组之前

对照 [`correct`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b03-correct.jcs) 时，A 在 `return` 前增加 `let prepared = usage_events.map(v => …)`，B 增加 `prepared = map usage_events as v`，C 在 `steps` 开头增加 `["prepared", ["map", "usage_events", "v", …]]`。这里指定 `prepared` 的行类型、键、容量和字段标签与 `Events` 相同。两种变体都保留 `event_id = v.event_id`，其余字段只替换一处，未改字段直接取自 `v`。将后续 `group` 的直接来源换成 `prepared`，其他声明、契约、分组键和两个聚合保持不变。

| 变体 | A 的投影 | B 的赋值 | C 插入步骤的投影字段 | 规范 IR 的最早差异 |
| --- | --- | --- | --- | --- |
| [合并全部账户](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b03-wrong-single-group.jcs) | `account_id: "ALL"` | `account_id = "ALL"` | `steps/0/1/3/account_id` 取 `["text", "ALL"]` | `map.fields/0/expression` 变成 `literal_text`。分组收到的账户名全是 `ALL` |
| [把用量改为 1](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b03-wrong-unit-sum.jcs) | `units: 1` | `units = 1` | `steps/0/1/3/units` 取 `["int", "Units", "1"]` | `map.fields/2/expression` 变成 `literal_int`，范围为 0 至 1000。`sum` 仍读取 `units` |

表中 `text`、`int` 只在 C 的纸面变体中标明字面量。A、B 的 1 从 `Events.units` 取得范围，无法确定范围时不能自行挑选。C 的分组移至 `steps/1`。三份 IR 的保证 ID 前缀都是 `a32cb2ae`。两份错误实现在原来的 14 项义务之外，各增加上游 `map` 的总性、键与容量和行覆盖，合计 17 项。

| P2 集合 | 业务保证 | 保证内计数 / 求和范围 | 分组计数 / 求和范围 | 分组覆盖 / 守恒 |
| --- | --- | --- | --- | --- |
| [`correct`](../../contracts/ir-derived-obligations-v0.2/sets/ax-b03-correct.jcs) | `ff7a2353` | `1843b340` / `f3fa67fc` | `5d3edd0e` / `3a5cf79d` | `6c331b23` / `42b663a0` |
| [`wrong-single-group`](../../contracts/ir-derived-obligations-v0.2/sets/ax-b03-wrong-single-group.jcs) | `0def59e4` | `0bb841b7` / `5c816716` | `295c073e` / `ddce9c6a` | `eac61213` / `fddc387a` |
| [`wrong-unit-sum`](../../contracts/ir-derived-obligations-v0.2/sets/ax-b03-wrong-unit-sum.jcs) | `68eaf44c` | `21b2384f` / `adc2c14c` | `33e2ff19` / `d7ed61b4` | `63817ef5` / `db6c286b` |

定位时用本集合的完整 ID。四个 `numeric-range` 分别绑定保证的两个 `right` 和分组的两个 `aggregates` 位置。错误候选还有上游映射的 `row-coverage`，不能只按同名义务找分组覆盖。

#### 用原输入区分分组与保证

[基础输入](../../benchmarks/keyed-finite-table-v0.1/ax-b03/fixtures/base.input.json)有三笔事件。`A1` 的 `E1`、`E2` 分别用 4 和 6 单位，`A2` 的 `E3` 用 3 单位。以下用 `账户(事件数, 总用量)` 手算。

| 实现 | 按分组直接来源推算的输出 | 按保证从原始事件查回 |
| --- | --- | --- |
| 原实现 | `A1(2,10)`、`A2(1,3)`，与[参考输出](../../benchmarks/keyed-finite-table-v0.1/ax-b03/fixtures/base.golden.json)相同 | `E1`、`E2` 查同一组，`E3` 查另一组。三次查找都须核对两个等式 |
| 合并全部账户 | `ALL(3,13)` | 按 `A1` 或 `A2` 均查不到组，`none` 为假。各组事件数之和仍为 3，用量之和仍为 13，不能只核对全局总量 |
| 用量改为 1 | `A1(2,2)`、`A2(1,1)` | 按账户都能命中，计数相符。两组用量分别应为 10、3，求和等式均不符 |

按各自直接来源，两个错误变体的分组都可能覆盖全部键并正确守恒。[旧合并场景](../../benchmarks/keyed-finite-table-v0.1/ax-b03/expected/wrong-single-group.json)指定 `group-conservation` 失败，[旧求和场景](../../benchmarks/keyed-finite-table-v0.1/ax-b03/expected/wrong-unit-sum.json)指定 `contract-guarantee` 失败。这些旧预期不能移给 v0.2 的新目标。上表列手算差异。[分组 v0.3 组件](../../crates/axiom-ir/src/replay/tests_group.rs)在 `base` 上观察到两个变体各自守恒且均违反保证。仓内 `compare` 仍限单世界 v0.1。

| 原文或改动 | 另一种读法 | 区分用例与预期处理 |
| --- | --- | --- |
| `u.account_id == e.account_id` | 误写成 `u.account_id == u.account_id` | 对 `E1` 会计入全部 3 笔并求得 13。若写成 `u.account_id == g.account_id`，命中时两个账户值恰好相同，样例分不出，仍须从 IR 检查右端是 2 还是 1 |
| `sum u.units` | 反复加外层的 `e.units` | `E1` 得 8，`E2` 得 12，原式都应得到 10。若写成 `g.units`，汇总表没有该字段，应在绑定与类型检查时拒绝 |
| `must find account_usage[e.account_id]` | 只遍历输出，或者查不到就跳过 | 从参考输出中去掉 `A2`。仅检查现有输出会漏掉这一处，原保证在 `E3` 查找失败。此为区分公式的假设输出 |
| `sum(units)` | 组内求和可用计数代替 | 同一账户的用量为 0、2 时，两项恰好都等于 2。改为 0、3 可分辨。单笔用量为 0 的事件也应产生一组，计数 1、总量 0 |
| `group … by account_id` | 空表也生成一条零值汇总，或先按事件号去重 | [空输入](../../benchmarks/keyed-finite-table-v0.1/ax-b03/fixtures/boundary.input.json)应得到[空输出](../../benchmarks/keyed-finite-table-v0.1/ax-b03/fixtures/boundary.golden.json)。[重复事件号](../../benchmarks/keyed-finite-table-v0.1/ax-b03/fixtures/invalid.input.json)中两个账户都有 `EX`，输入主键冲突须在分组前拒绝 |

<a id="ax-b04"></a>

## AX-B04 · 工单最小化导出

**要检查什么？** 保留所有工单，只输出编号、分类和优先级。只改变邮箱或内部备注时，公开结果连同哪些行出现都应保持不变。

```text
enum TicketCategory { billing, support }
enum TicketPriority { high, low }
table Tickets key(ticket_id) capacity(100) {
    category: public TicketCategory, contact_email: sensitive Text,
    internal_note: sensitive Text, priority: public TicketPriority, ticket_id: public Text
}
table Export key(ticket_id) capacity(100) {
    category: public TicketCategory, priority: public TicketPriority, ticket_id: public Text
}
```

### A · 契约与实现

```text
transform publish(tickets: Tickets) -> export: Export
effects []
ensures {
    forall t in tickets {
        match export.lookup(t.ticket_id) {
            none => false,
            some(r) => r.ticket_id == t.ticket_id
                       and r.category == t.category
                       and r.priority == t.priority
        }
    }
}
noninterference(tickets -> export)
{
    return tickets.map(t => {
        ticket_id: t.ticket_id, category: t.category, priority: t.priority
    })
}
```

### B · 声明式数据流

```text
input tickets: Tickets
output export: Export
effects []

ensure each t in tickets
    must find export[t.ticket_id] as r
        r.ticket_id == t.ticket_id
        and r.category == t.category
        and r.priority == t.priority
noninterference tickets -> export

export = map tickets as t
    ticket_id = t.ticket_id
    category = t.category
    priority = t.priority
```

### C · 结构化表达

```json
{
  "inputs": {"tickets": "Tickets"},
  "outputs": {"export": "Export"},
  "effects": [],
  "requires": [],
  "ensures": [
    ["forall", "tickets", "t", ["match", ["lookup", "export", "t.ticket_id"],
      ["none", false],
      ["some", "r", ["and", ["eq", "r.ticket_id", "t.ticket_id"],
        ["eq", "r.category", "t.category"], ["eq", "r.priority", "t.priority"]]]]]
  ],
  "noninterference": [{"inputs": ["tickets"], "outputs": ["export"]}],
  "steps": [
    ["export", ["map", "tickets", "t", {
      "ticket_id": "t.ticket_id", "category": "t.category", "priority": "t.priority"
    }]]
  ]
}
```

**回读重点。** [目标 IR](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-correct.jcs) 中，逐行相等与非干扰是两条独立契约。即使邮箱没有出现在输出字段中，用邮箱决定是否导出某行，仍可能泄露信息。只检查一次输出无法确定[非干扰](../semantics/keyed-finite-table-semantics-v0.2.md#非干扰语义)。

<a id="ticket-bindings"></a>

### AX-B04 离线审阅记录

先按[迁移表](../../crates/axiom-ir/tests/fixtures/v0.2/mappings.tsv)区分[旧任务契约](../../benchmarks/keyed-finite-table-v0.1/ax-b04/task.json)的 `3a0ecbc8`、`72644002` 与以下 v0.2 契约。三份规范 IR 共享下列两条契约，但每条 P2 义务还绑定整份候选。

| 契约 | 完整 ID | 语义 |
| --- | --- | --- |
| `noninterference` | `sha256:47b4dbffed1e557ece4fdfff7a8e260e74fb1a084e31ed095c5ff04364697d37` | `tickets` 的敏感字段变化不能改变 `export` 的公开观察 |
| `formula` 的 `guarantee` | `sha256:c06ff66a9f001bc1e176b1b63b5b207e93a3e2fd5bd51495e249903f7fc4c388` | 每个输入工单都能按 `ticket_id` 找到公开字段相等的输出行 |

| A 的位置 | B 的位置 | C 的位置 | 规范 IR 中的绑定 |
| --- | --- | --- | --- |
| `forall t` 中的 `match` | `must find … as r` | `ensures/0/3/1` | `/contracts/1/definition/expression/body/subject/keys/0` 取 0 的工单号。查找失败时 `none` 为假 |
| `some(r)` 的三项相等 | `must find` 下的三项相等 | `ensures/0/3/3/2` | `some` 中为 `[r,t]`。`and` 的 `values` 按规范字节排序，0、1、2 依次比较分类、优先级、工单号。三种草案中列在首位的工单号在规范数组中排第三 |
| `noninterference(…)` | `noninterference …` | `noninterference/0` | `/contracts/0/definition` 单独列输入与输出，不在逐行量词中 |
| `tickets.map` | `map tickets as t` | `steps/0/1/3` | 正确实现从绑定 0 读取三个公开字段。错误筛选改变直接来源，错误优先级改变 `fields/1/expression` |

下表按[完整 P2 集合](../../contracts/ir-derived-obligations-v0.2/sets/)中的前八位定位。草案到表达式的路径由人工核对。含非公开声明时，定位工具不展开字段或字面量。

| 候选 | 关键数据流 | 义务数 | 非干扰 / 逐行保证 |
| --- | --- | ---: | --- |
| [`correct`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-correct.jcs) | `tickets -> map(category, priority, ticket_id)` | 10 | `4b6427ff` / `6375731d` |
| [`wrong-sensitive-filter`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-wrong-sensitive-filter.jcs) | `/nodes/2/definition/predicate` 按邮箱决定去留 | 13 | `5962ab75` / `94ddccc9` |
| [`wrong-sensitive-priority`](../../crates/axiom-ir/tests/fixtures/v0.2/migrated/ax-b04-wrong-sensitive-priority.jcs) | `/nodes/0/definition/fields/1/expression/condition` 按邮箱选择优先级 | 10 | `c394cfd1` / `c4e46829` |

[双世界重放回归](../../crates/axiom-ir/src/replay/tests_noninterference.rs)在 `base-boundary` 仅改变 T1 的邮箱和内部备注。正确候选的公开观察相同。筛选变体使 T1 在一侧消失，优先级变体保持行数却使 T1 从 `high` 变为 `low`。仅改备注的 `base-note-only` 三者均未违反。若改变公开优先级，则先拒绝公开不等价的输入对。

跨世界的行存在性差异不能直接记作单世界 `row-coverage` 违反。后者按各自谓词选中的源键核对。旧任务的 expected 文件也不能给当前 P2 目标赋予五态。

<a id="negative-cases"></a>

## 错误对照与核对顺序

对每种写法，先保留上面的声明和契约，逐一替换实现。对照[四题语料](../benchmarks/keyed-finite-table-corpus-v0.md)、[迁移清单](../../crates/axiom-ir/tests/fixtures/v0.2/migrations.tsv)和[义务清单](../../contracts/ir-derived-obligations-v0.2/cases.tsv)。下表数字为已有 v0.2 原件的义务数，只用于快速排查。它们不表示证明通过数。仅 A 类订单已从源码重新生成并逐字节核对。

| 题目 | 原实现 | 错误实现一 | 错误实现二 | 输入拒绝对照 |
| --- | ---: | --- | --- | --- |
| AX-B01 | 13 | `wrong-add` 加回折扣，13 | `wrong-drop-zero` 漏掉零净额，13 | 折扣大于小计 |
| AX-B02 | 8 | `wrong-region-join` 按地区连接，8 | `wrong-constant-tier` 固定为 `silver`，8 | 找不到客户 |
| AX-B03 | 14 | `wrong-single-group` 先把账户改成 `ALL`，17 | `wrong-unit-sum` 先把用量改成 1，17 | 事件主键重复 |
| AX-B04 | 10 | `wrong-sensitive-filter` 按邮箱筛选，13 | `wrong-sensitive-priority` 从邮箱推导优先级，10 | 工单主键重复 |

1. 对同一实现的三份写法，逐项核对端口、标签、操作、绑定与契约。A 和 B 的算术或聚合范围从具名输出字段取得，C 的显式范围必须与它一致。不能唯一确定时记录缺口。
2. 对错误实现保留有意义的错误。以 AX-B01 为例，错误加法和正确减法均有 13 项义务。须查实际 IR、义务 ID 和表达式路径，数量相同不足以复用结果。
3. 保持实现不变，再单独收窄前提或删除保证。记录失去约束的输入和行为。此类研究变体与原题分开，不写回语料。
4. 对输入拒绝另查停止位置。前两项违反输入前提，后两项违反主键唯一性。都不应被写成程序成功修复或输出值不符。

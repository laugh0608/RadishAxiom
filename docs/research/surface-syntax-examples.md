# 同一个程序的三种写法

更新日期：2026-12-19

本页是[表面语法研究](surface-syntax.md)的纸面样例，供语言设计者、维护者和实验设计者核对。所有输入均为项目已有的合成题目。下列记法尚未定稿，不能作为 `.rax` 源码编译，也没有用前端重建 IR。这里包含参考答案，正式实验须隔离本页。

[订单净额](#ax-b01) · [客户等级](#ax-b02) · [账户汇总](#ax-b03) · [工单导出](#ax-b04) · [错误对照](#negative-cases)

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

<a id="negative-cases"></a>

## 错误对照与核对顺序

对每种写法，先保留上面的声明和契约，逐一替换实现。对照[四题语料](../benchmarks/keyed-finite-table-corpus-v0.md)、[迁移清单](../../crates/axiom-ir/tests/fixtures/v0.2/migrations.tsv)和[义务清单](../../contracts/ir-derived-obligations-v0.2/cases.tsv)。下表数字为已有 v0.2 原件的义务数，只用于快速排查。它们不表示证明通过数，也没有从这些草案重新生成。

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

---
maintenance: living
status: done
---

# 让第一份 .rax 程序更短

2026-12-25 · 本文评审仓内 [A 类原型](../../crates/axiom-ir/guides/rax.md)的局部简写。两种查找简写和同名投影已能运行。[无参纯文本入口](../semantics/pure-text-entry-design.md)已单独实现。[纯文本函数调用与投影](../semantics/pure-functions.md)已接通。核心 IO 仍在设计范围外。正式语法、公共兼容性和宿主能力仍须单独决策。

## P0 从第一次阅读开始

[完整问候](../../crates/axiom-ir/examples/rax/hello.rax)有 32 行。除去 9 行注释和 1 行空白，22 行代码中，6 行声明表，2 行声明转换和效果，8 行描述保证，6 行给出实现。单靠合并换行也能压缩这些代码。评审简写时还要比较词法标记数量、能否读出失败条件和能否找回原始位置。标记数只衡量本解析器的输入规模，不代表模型 token 成本或真人学习时间。

第一次读程序应能回答三个问题。输入可以为空吗？问候写错会怎样？谁负责打印？本例的 `capacity(1)` 允许零行。量词逐行检查，空表没有问候也能通过。修改实现里的字符串不会改掉原保证。实际写终端的是示例驱动。

| 参考材料 | 对本项目的启发 | 需要防止的误读 |
| --- | --- | --- |
| [Rattle 的契约指南](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/GUIDE.md#contracts)与 [cat 源码](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/tests/programs/cat/src/main.rt) | 简单打印和受契约约束的 IO 可以分开讲。前者使用 `unconfined`，后者需要描述实际的 IO 行为与失败 | 直接用 `println!` 的入口不能同时声称有该函数的 `ensures`。不能把普通打印的短例当成已验证输出 |
| [Blood 的问候示例](https://github.com/anomalyco/blood/blob/ace65a3d88fa65017cdff9783bb3189b9ce610e8/skills/blood/examples/hello.blood) | 生成字符串与写标准输出分开。入口列明所需服务和 IO 错误，另有独立的问候测试 | 测试覆盖一次取值，不能据此判断每次写出都成功 |

以上为固定版本的静态对照。未引入或运行上游代码。详见 [Rattle](rattle-tracking.md) 和 [Blood](blood-tracking.md) 的跟踪范围。

## P1 只省略可以唯一还原的部分

保留两张表的键、容量、字段标签和类型，保留端口、空效果、量化方向、保证和实现。两处问候文本分别表达独立的要求与实际计算，禁止从其中一处生成另一处。

| 简写 | 展开规则 | 拒绝边界 |
| --- | --- | --- |
| `t.must_find(k).f == v` | `match t.lookup(k) { none => false, some(r) => r.f == v }`。命中变量由前端内部绑定，不能捕获用户变量 | 限完整的布尔断言，拒绝裸取值、作为默认值、链式比较及直接串接 `and`。更复杂的分支写完整 `match` |
| `t.must_miss(k)` | `match t.lookup(k) { none => true, some(r) => false }`。命中任意行即失败 | 限完整断言。不能从缺席的行取值，也不能把零金额视作缺行 |
| 投影中的 `s.id` | `id: s.id`，字段名来自已经明确指定的行 | 限 `map` 和连接投影中的直接行字段。改名仍写 `name: s.id`。不推断省略的来源，不补齐缺失列 |

两种查找简写只在方法调用处识别。字段仍可名为 `must_find` 或 `must_miss`。查找键在外层解析，等式右侧保留原绑定。`must_find` 缺行必须走假分支，不能用零、空串或跳过本行代替。展开后的表达式仍受深度上限约束。

[本机前提诊断](../records/2026-12-26-short-precondition.md)保留简写和显式查找各自的完整调用区间。缺行或意外命中时只需检查查找要求。命中后比较失败时，简写回指整条字段等式，显式写法回指 `some` 内实际失败的等式。

保证中用[同键](../records/2026-12-26-output-lookup.md)或[另一文本字段](../records/2026-12-26-output-reference.md)查输出时沿用这套调用区间。`bills.must_find(o.ref)` 与显式 `bills.lookup(o.ref)` 都按本行的 `ref` 解释查询，即使其值恰好等于本行主键。简写只接受单条等式。调用在右括号结束，失败等式还包括字段选择及右侧表达式。显式 `match` 另支持[引用命中后的减法合取](table-diagnostic-feedback.md#output-lookup)，只标出实际失败且来源唯一的首个比较。

不采用自动复制输入表字段的写法。输入增加一列时，输出接口及其字段来源应由作者决定。保持列显式也能防止无意带出额外数据。

## 准入检查

1. 同时对照完整源码、简写和已有基准原件的规范 IR、完整 P2。修改注释或格式后，拒用旧源码位置。
2. 在单行、空表、错误问候、零净额缺行和前提不满足时逐项比较结果。不能用两次相同的成功输出替代契约核对。
3. 核对错误仍能定位到当前源码的原词、算术子表达式和相关投影。复用现有作用域、类型和主键检查。
4. 若错绑、漏契约或未通过完整原件对照，停止扩大简写范围。保留完整写法和 IR 入口。

### 本机验收

2026-12-25 在 macOS arm64、Rust 1.97.1 上从 `1d7346b` 的示例继续。每一对使用相同输入和相同声明。总行数含注释与空行，代码行排除两者。两份短版保留入门注释。

| 示例 | 总行数 | 代码行 | 词法标记 | 规范字节与定位 |
| --- | --- | --- | --- | --- |
| [问候](../../crates/axiom-ir/examples/rax/hello.rax) → [短版](../../crates/axiom-ir/examples/rax/hello-short.rax) | 32 → 12 | 22 → 7 | 106 → 91 | 完整与简写的 IR 和 8 项义务逐字节一致。空表无输出，两者都接受 |
| [订单](../../crates/axiom-ir/examples/rax/orders.rax) → [短版](../../crates/axiom-ir/examples/rax/orders-short.rax) | 49 → 32 | 33 → 24 | 216 → 188 | 正确、错加、漏零均与各自的迁移 IR 和完整 P2 一致，每份 13 项都可回查 |

[跨进程回归](../../scripts/test-rax-example.py)分别修改了问候的保证和实现。前者只改变契约，后者只改变计算节点，两者在一行输入上都失败。订单 a 的零净额行被漏掉、待结算订单 c 被错误保留时都返回 1，前提拒绝返回 2。两种失败均无成功结果输出。

[解析与绑定回归](../../crates/axiom-ir/src/surface/parser/tests_short.rs)还在客户等级连接的内层查找使用简写，投影分别读取左右行，核对原件与全部位置。拒绝同名重复投影、枚举冒充行名、右表主键替换左键、缺少比较、直接连接第二个条件与超深表达式。可在仓根复跑。

```sh
./scripts/rax demo hello-short
./scripts/rax demo orders-short
rustup run 1.97.1 cargo test --locked --offline -p radishaxiom-ir --lib surface::parser::tests_short -- --nocapture
python3 -B scripts/test-rax-example.py "${CARGO_TARGET_DIR:-target}/debug/examples/rax"
```

缩短行数也受排版影响。字节对照只涵盖所列程序，不能推出一般翻译等价性，未做真人试读、正式 Agent 实验或独立证明。

<a id="entry-review"></a>

## P2 普通函数、标量入口与 IO 评审

**仓内入口只返回文本，显示由驱动负责。** 运行 `./scripts/rax demo hello-main` 无需种子表。下面的[程序](../../crates/axiom-ir/examples/rax/hello-main.rax)已能运行，既有表转换和完整契约仍保留。

```text
// 无参数，显式返回一份公开文本。函数内部不访问终端。
fn main() -> Text effects []
ensures result == "Hello World"
{
    return "Hello World"
}
```

这条保证约束返回值。[候选语义](../semantics/pure-text-entry-design.md)另要求每次调用返回唯一文本，并区分比较、写出和刷新失败。入口保证只接受返回值与字面量的等式，不开放递归、重载、动态派发、模块或隐式能力。

| 问题 | 当前事实 | 建议和需要的决定 |
| --- | --- | --- |
| 普通函数能否作为简写 | 表 IR 仍没有普通调用节点。独立的纯文本原型按函数编号、参数位置和局部绑定表示调用 | 先求实参，每个实参只求一次。保留调用与定义两处定位，不靠文字展开。非文本类型和表内调用另审 |
| 无参入口返回一份文本 | [IR v0.2 顶层](../ir/axiom-ir-v0.2.md#顶层文档)要求至少一个输入节点和一个命名输出，当前表允许为空 | 需要明确新程序的语义身份、结果类型、总性与资源上限、输出保证、义务生成、重放和独立检查范围。仓内用独立的标量表示，不造种子行，也不从返回值生成保证 |
| 输出由谁完成 | [核心效果](../semantics/keyed-finite-table-semantics-v0.2.md#核心效果)为空。[外围驱动](../semantics/keyed-finite-table-semantics-v0.2.md#外围效果)负责解码与写出。当前结果表还按形状选择展示方式 | 推荐把终端展示保留在驱动中。若产品需要语言内 `println`，另行明确所需能力、权限提供方、换行、编码、部分写入、刷新失败及错误传播。不能沿用空效果为写入成功背书 |

### 必须能区分的观察

| 输入或事件 | 验收要求 |
| --- | --- |
| 原有问候传入空表 | 仍允许零行、零输出，原程序的 IR、P2 及结果不变 |
| 新入口没有参数 | 调用一次应产生一份结果或明确失败，不能靠空表上的全称命题通过 |
| 实现改为另一条消息 | 原保证保持原文，检查失败时不向标准输出交付成功结果 |
| 只改保证 | 任务身份随之改变。工具能指出约束变化，不将其报告为修复 |
| 纯函数返回空串、含换行或控制字符的文本 | 区分空串与缺少结果，独立规定安全展示、原值与换行编码，不根据字符串内容猜测模式 |
| 宿主只写出部分内容或刷新失败 | 明确交付失败以及可能已写出的前缀，不能把失败写成契约违反，也不承诺能撤回已经写出的字节 |

### 决策与停止线

本轮已分别批准语义设计与仓内原型。见[兼容矩阵与本机验收](../semantics/pure-text-entry-design.md#成本与兼容性)。若改变首域或放宽核心纯效果，按 [ADR 0002](../adr/0002-first-target-domain-and-benchmarks.md#变更要求)走替代决策，并按 [ADR 0003](../adr/0003-version-identities-and-compatibility-layers.md#版本身份分层)分别管理语义、格式与工具版本。仅开放仓内纯文本函数。递归、非空效果和核心 IO 继续拒绝。

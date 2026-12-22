# 四题义务族边界回归记录

更新日期：2026-12-20

## 目标

在不改变 Axiom IR、Evidence 或实验注册的前提下，为四题基准的正确候选和错误候选补充一条基础工具链回归。回归检查义务生成器是否保持规范定义的义务族数量，并保留错误候选因结构变化而增加义务的差异。

## 覆盖范围

测试位于 [`crates/axiom-ir/tests/obligations.rs`](../../crates/axiom-ir/tests/obligations.rs)，覆盖 AX-B01 至 AX-B04 的 12 个公开候选。每个候选同时核对以下义务族

- `ir-structure`
- `effect-empty`
- `contract-guarantee`
- `numeric-range`
- `field-origin`
- `row-coverage`
- `key-cardinality`
- `totality`
- `noninterference`
- `group-conservation`

回归只断言规范 IR 生成的结构和数量。它不根据候选名称推断结果，也不判断算法是否满足业务意图。AX-B03 的分组守恒和 AX-B04 的非干扰分别保持独立目标，错误筛选或错误分组候选的额外行覆盖、键基数和总性义务继续保留。

## 验证结果

在仓库固定 Rust `1.97.1` 工具链下执行

```text
cargo +1.97.1-aarch64-apple-darwin fmt --all
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --test obligations --locked --offline
cargo +1.97.1-aarch64-apple-darwin clippy -p radishaxiom-ir --test obligations --locked --offline -- -D warnings
```

结果为 `14 passed`，Clippy 在 `-D warnings` 下通过。已有完整黄金字节回归仍保留，本次新增断言只增加义务族边界的可读性和直接失败定位。

随后执行 `cargo +1.97.1-aarch64-apple-darwin test --workspace --locked --offline`，工作区测试全部通过，没有失败项。

实现和文档已在提交 `408e59b`（`test(ir): 固定四题义务族边界`）中交付。提交只包含义务回归、状态页、架构图和本记录，没有包含实验模型调用或远程操作。

## 证据边界

本次结果是本机 Rust 测试和静态检查证据，级别为限定本机验证。它没有运行 solver，没有生成或消费真实 Evidence，没有取得独立 Checker 复核，也没有改变 `proved`、`checked`、`unknown`、`failed` 或 `trusted` 的状态。正式 Agent 实验和真实模型调用继续停止。

## 后续

继续优先完善语言、IR、义务生成和离线重放的基础回归。只有在基础工具链的输入边界、版本绑定和独立检查路径具备新的可核对材料后，才重新评估 execution lock 是否具备进入正式验收的条件。

# Agent 实验 execution lock 材料准备记录

更新日期：2026-12-20

## 目的

本记录说明在不进行正式模型调用的前提下，准备了哪些可复用的 execution lock 材料。材料包位于 [`experiments/agent-representation-v0.1/materials-v0.1/`](../../experiments/agent-representation-v0.1/materials-v0.1/)。它是离线准备包，不是 `execution-lock.json`，不改变预注册版本，也不授权模型调用。

## 已准备材料

| 材料 | 入口 | 复核结果 |
| --- | --- | --- |
| 共同 system prompt | `common-system-prompt-v0.1.txt` | 固定单候选输出、无工具上下文和禁止自报状态 |
| 三份表示卡 | `representation-cards/` | 分别固定 SQL、Neutral plan JSON 和 Axiom projection 的输出边界 |
| P1 少样例演示 | `few-shot-demonstrations-v0.1.md` | 两份演示覆盖 filter、map、lookup_join、group、count、sum、有界算术、字段来源和非干扰 |
| 公开任务卡 | `task-cards/ax-b01.json` 至 `ax-b04.json` | 只包含 public base input、public golden output、schema、契约 ID 和输出规则 |
| 请求装配规则 | `request-assembly-rules-v0.1.json` | 固定材料顺序、P0/P1 条件、反馈分支和禁止材料 |
| bundle 规范索引 | `bundle-index-v0.1.json` | 生成 72 个组合的规范索引，未选择未登记的随机排列 |
| 摘要清单 | `materials-manifest.json` | 记录材料原始字节 SHA-256 和待核定项目 |
| 组件矩阵 | `component-matrix.md` | 区分可复用源码、已准备材料和缺失执行组件 |

## 安全边界

对材料包进行了离线扫描。任务卡没有复制候选 IR、Expected Evidence、boundary fixture 或 invalid fixture。演示没有复用四题的正式表名、字段名、键和值。材料包没有模型响应、隐藏结果、凭据或真实数据。

## 仍未形成 execution lock 的项目

- 两个模型的精确 revision 和能力探针回执；
- 三个表示 adapter 的可执行入口及独立复核；
- host executor 及资源、身份和回执边界；
- Evidence generator、independent checker 和 scorer 的精确版本与摘要；
- Fisher–Yates 排列实现字节和最终 schedule 摘要。

这些缺口保持正式实验停止线。没有创建 `execution-lock.json`，没有请求 AX-B01 至 AX-B04 的模型回答，也没有启动 smoke task。

## 下一步

在取得上述执行组件后，先做材料间的摘要重建和装配审阅，再单独决定是否生成正式 execution lock。任何模型 revision、提示、表示卡、演示、适配器、评分规则或预算变化都必须提升实验版本。

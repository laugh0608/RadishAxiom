# Agent 实验执行材料 v0.1

状态：离线准备中

本目录保存可在 execution lock 中复用的实验材料。它不等于 `execution-lock.json`，不授权模型调用，也不包含模型响应、隐藏 fixture、正确候选、Expected Evidence 或实验成绩。

## 已准备

- 共同 system prompt
- 三份表示卡
- 两份不复用四题字段、常量和键的少样例演示
- 四份公开任务卡，包含公开基础输入和黄金输出
- 请求装配规则
- 离线 request assembler 和 48 组合泄漏检查
- 72 个 bundle 的规范索引
- 现有仓内义务生成、验证和 Evidence 组件的复用登记

逐项状态见 [execution lock 材料矩阵](component-matrix.md)。

## 仍待锁定

- 两个模型的精确 revision 和能力探针回执
- 正式 execution lock 的原始摘要集合
- 三个表示 adapter 的可执行入口和独立复核
- host executor、Evidence generator、independent checker 和 scorer 的精确版本
- 确定性 Fisher–Yates 排列的实现字节和 schedule 摘要

在这些材料齐备前，不能创建可执行的 `execution-lock.json`，也不能请求 AX-B01 至 AX-B04 的模型回答。材料中的公开基础输入仅用于装配核对，不能用于模型调用 smoke。

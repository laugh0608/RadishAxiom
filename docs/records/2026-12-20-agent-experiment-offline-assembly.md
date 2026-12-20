# Agent 实验离线请求装配记录

更新日期：2026-12-20

## 目标

在不访问模型服务的前提下，将已准备的 execution lock 材料组合成可审计的请求对象，并验证模型上下文与仓库路径、隐藏材料和 execution lock 元数据隔离。

## 交付

实现位于 [`assemble-public-request.py`](../../experiments/agent-representation-v0.1/materials-v0.1/assemble-public-request.py)。它接收模型条件、表示、任务和 P0/P1 条件，生成包含两个区域的离线请求

- `audit` 保存 bundle 条件、材料相对路径、材料摘要和 `formal_model_call: false`；
- `model_context` 只保存模型应看到的 prompt、表示卡、公开任务卡和 P1 演示。

任务卡的摘要、源文件路径、隐藏材料列表和执行锁信息不进入 `model_context`。公开基础输入和公开黄金输出仍按注册协议进入任务卡上下文。

## 复核结果

[`check-offline-assembly.py`](../../experiments/agent-representation-v0.1/materials-v0.1/check-offline-assembly.py) 穷举 2 个模型条件、3 种表示、4 个任务和 P0/P1 两种条件，共 48 个组合，全部通过。

复核确认以下事实

- P0 使用三项材料，P1 使用四项材料；
- 任务卡和 bundle 条件保持一致；
- `model_revision` 保持空值；
- `formal_model_call` 始终为 `false`；
- 模型上下文不包含候选、Expected Evidence、boundary、invalid、`.git` 或 `execution-lock.json` 路径。

这项装配测试只验证材料边界和请求结构。它没有解析模型响应，没有生成 IR、Evidence 或评分，也没有创建 execution lock。

## 下一步

在真实 adapter、host executor、Evidence generator、independent checker 和 scorer 具备精确身份后，使用相同装配入口重新核对摘要，并把最终装配规则提升到正式 execution lock。材料、模型 revision、预算或评分规则变化时，必须提升实验版本。

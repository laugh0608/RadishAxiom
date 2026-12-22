# Agent Representation Experiment v0.1

本目录保存首轮 Agent 表示与验证反馈对比实验的机器注册和未来执行锁。正式协议见 [Agent 表示与验证反馈对比实验预注册 v0.1](../../docs/experiments/agent-representation-preregistration-v0.md)。

已登记协议与[公开材料](materials-v0.1/README.md)，并核对[48 组离线请求装配](../../docs/records/2026-12-20-agent-experiment-offline-assembly.md)。这些组合供检查请求字节，不能计入预注册的 72 个 trial。尚无模型响应或实验成绩。

[机器注册](registration.json)由[原始摘要](registration.sha256)绑定。在任何 AX-B01 至 AX-B04 模型调用前，还必须按[执行锁预检](../../docs/records/2026-12-20-agent-experiment-execution-lock-preflight.md)补齐并提交协议规定的 `execution-lock.json` 和全部提示材料摘要。

## 公开材料定位

- [演示](materials-v0.1/few-shot-demonstrations-v0.1.md) · [Axiom 投影](materials-v0.1/representation-cards/axiom-projection-v0.1.md) · [中性 JSON 计划](materials-v0.1/representation-cards/neutral-plan-json-v0.1.md) · [SQL SELECT](materials-v0.1/representation-cards/sql-select-v0.1.md)
- [组件矩阵](materials-v0.1/component-matrix.md) · [材料清单](materials-v0.1/materials-manifest.json) · [离线装配检查](materials-v0.1/check-offline-assembly.py)

接受本目录不授权调用外部模型、安装 runner 依赖、启动服务或写入远程状态。

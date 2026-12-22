# Agent 实验 execution lock 离线预检

更新日期：2026-12-20

## 目的

本次预检承接 AX-B04 纸面审阅，检查 Agent 表示实验在正式模型调用前是否具备可核对的注册材料。预检只读仓内文件，不创建 `execution-lock.json`，不调用模型，不安装 runner，不启动服务，也不改变实验注册。

## 检查范围

- [实验预注册](../experiments/agent-representation-preregistration-v0.md)
- [机器注册](../../experiments/agent-representation-v0.1/registration.json)
- [注册摘要](../../experiments/agent-representation-v0.1/registration.sha256)
- 注册中绑定的 corpus、IR、Evidence、语义和协议文件
- [四题语料](../../benchmarks/keyed-finite-table-v0.1/corpus.json)

## 已核对结果

| 项目 | 结果 | 依据 |
| --- | --- | --- |
| `registration.json` 原始摘要 | 通过 | 与 `registration.sha256` 的 `c756a1f5e883c0d2b0cdbb2a3a98b2fc0e444d3cbacd5d98356383b800ff4354` 一致 |
| corpus 绑定 | 通过 | 注册摘要与 `benchmarks/keyed-finite-table-v0.1/corpus.json` 原始字节摘要一致 |
| IR 规范绑定 | 通过 | 注册摘要与 `docs/ir/axiom-ir-v0.md` 原始字节摘要一致 |
| Evidence 规范绑定 | 通过 | 注册摘要与 `docs/evidence/axiom-evidence-v0.md` 原始字节摘要一致 |
| 语义与协议绑定 | 通过 | 两份注册摘要均与当前文件原始字节一致 |
| 任务集合 | 通过 | 注册和 corpus 都列出 `AX-B01`、`AX-B02`、`AX-B03`、`AX-B04` |
| `execution-lock.json` | 未具备 | 注册要求的路径当前不存在 |

注册文件仍要求在正式调用前固定以下十四类摘要

1. 精确模型 revision
2. 共同 system prompt
3. 三份 representation card
4. 两份少样例演示
5. 四题任务卡
6. 请求装配规则
7. 三个 representation adapter
8. obligation generator
9. verification backend
10. host executor
11. Evidence generator
12. independent Evidence checker
13. scorer
14. 确定性 schedule

## 判定

当前注册材料完整且摘要一致，协议层可以继续保留。执行层仍未就绪，因为 `execution-lock.json` 和上述十四类原始材料摘要尚未齐备。这个缺口保持实验的停止线，不把预注册状态写成可运行状态。

下一步应先在不触碰四题正式调用的前提下装配并独立核对 execution lock 材料。模型 revision、提示、表示卡、适配器、评分器或预算发生变化时，必须提升实验版本，不能在 v0.1 注册下悄悄运行。

## 未覆盖边界

- 没有核定两个模型的实时 revision、额度、服务可用性或平台回执能力。
- 没有验证适配器、隐藏任务卡、评分器和 independent checker 的实际装配。
- 没有进行 smoke task，因为本轮没有现成的、与 AX-B01 至 AX-B04 不重叠的执行装置入口。
- 没有获得任何模型响应、实验成绩或 H1 / H4 结论。

# Execution lock 材料矩阵

本表区分已准备的原始材料、仓内可复用源码和仍需独立核定的执行组件。`prepared` 不代表实验可运行。

| execution lock 项 | 当前材料或入口 | 状态 | 仍需核对 |
| --- | --- | --- | --- |
| 精确模型 revision | 注册中的 `M-LUNA` 与 `M-SOL` 别名 | 待核定 | 无任务能力探针、无精确 revision 回执 |
| 共同 system prompt | `common-system-prompt-v0.1.txt` | 已准备 | 首次锁定后摘要不可漂移 |
| representation cards | `representation-cards/` 下三份卡 | 已准备 | 三种卡需经过 adapter 装配审阅 |
| few-shot demonstrations | `few-shot-demonstrations-v0.1.md` | 已准备 | 需锁定三表示的等价展开和摘要 |
| benchmark task cards | `task-cards/` 下四份公开卡 | 已准备 | 需核对任务卡没有隐藏材料和额外提示 |
| request assembly rules | `request-assembly-rules-v0.1.json`、`assemble-public-request.py` | 离线已验 | 需由实际装配器和 execution lock 按原始字节复核 |
| representation adapters | 当前仅有 IR 规范化与检查源码 | 待实现 / 核定 | SQL、JSON plan、Axiom projection 三条严格适配入口 |
| obligation generator | `crates/axiom-ir/src/obligations.rs` 的 `generate_obligations` | 可复用源码 | 需绑定正式 adapter、profile 和构建身份 |
| verification backend | `crates/axiom-ir/src/verification.rs` 的 `preview_verification` | 可复用源码 | 需绑定真实 host executor 和 backend 结果来源 |
| host executor | 当前没有实验专用锁定入口 | 缺失 | 宿主身份、资源边界、请求和回执保存方式 |
| Evidence generator | `crates/axiom-ir/src/evidence_review.rs` 及 Evidence 文档 | 部分可复用 | 需明确生成入口、版本和生产结果边界 |
| independent Evidence checker | `../RadishAxiomChecker` 源码 | 待跨仓核定 | 精确提交、构建身份、CLI 入口和摘要 |
| scorer | 注册定义了评分层和阈值 | 缺少执行实现 | 七层评分、人工反例质量评分、揭盲记录和审计输出 |
| deterministic schedule | `bundle-index-v0.1.json` 规范索引 | 部分准备 | Fisher–Yates 排列实现字节和 schedule 摘要 |

## 复用边界

- 现有 Rust 组件可以作为候选解析、义务生成和验证准备的源码入口，不能凭源码存在宣称实验 adapter 或 host executor 已锁定。
- `RadishAxiomChecker` 只能在精确提交和构建身份核定后进入 execution lock。工作区路径本身不构成跨仓身份。
- bundle 索引只固定 72 个组合和字段顺序。它没有选择随机排列，避免把未登记的随机算法写进协议。
- 公开任务卡可以进入模型上下文。候选 IR、boundary、invalid、Expected Evidence、历史响应和隐藏评分不能进入模型上下文。

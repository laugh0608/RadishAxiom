# 实现就绪契约

`contracts/` 保存由已接受规范和 ADR 物化出的版本化机器契约、canonical fixture、负向样例与黄金摘要。这里的文件用于跨实现交换和进入实现前验收，不是生产编译器或独立 checker 源码。

按领域和版本查找契约，例如 `map-filter-query/v0.4/`。同一份材料只保存一次。旧规范和生成器依赖的路径由[固定的仓内相对链接](../docs/governance/repository-governance.md#目录与契约路径)保留。

当前契约：

- [复盘单私有管道 0.1](agent-review-handoff/v0.1/README.md) · ADR 0040 的两次放行、程序登记和合成帧向量。[复盘单跨进程验收](../docs/records/language-engineering/phase-four-03-application.md)。

- [IR 派生义务 v0.2](ir-derived-obligations/v0.2/README.md)：ADR 0018 的限定 P2 集合、26 份独立正例和 29 份拒绝材料；不启用完整 Evidence v0.2。
- [map / filter 查询 v0.1](map-filter-query/v0.1/README.md)：ADR 0019 的 P3-A 合成 IR、具体世界、手算 SMT 字节与独立语义比较；不执行 solver 或生成证明。
- [map / filter 查询 v0.2](map-filter-query/v0.2/README.md)：ADR 0020 的 P3-B 节点总定义性、独立归因区分、旧版字节回归和 profile / 预算拒绝材料。
- [map / filter 查询 v0.3](map-filter-query/v0.3/README.md)：ADR 0021 的 P3-C 键 / 基数归因、独立容量前行观察、局部唯一键谓词与旧三类预算回归。
- [map / filter 查询 v0.4](map-filter-query/v0.4/README.md)：ADR 0022 的 P3-D 双向行覆盖、中间观察、局部关系变异与旧四类兼容基线。
- [纯核心空效果推导 v0.1](core-empty-effects/v0.1/README.md)：ADR 0023 的 P3-E 版本化结构记录、独立规则重建与篡改拒绝，不是 SMT 或证明 support。
- [纯核心字段来源推导 v0.1](core-field-origin/v0.1/README.md)：ADR 0024 的 P3-F 来源 / 标签 / 控制 / 求值上下文记录、独立核对与缺口保留，不是反例或公共证明。
- [P4-A 请求与模型解码 v0.1](solver-model/v0.1/README.md)：ADR 0025 的合成模型、独立布局 / 世界核对和手算值；不代表真实后端、反例重放或 Evidence。

- [Independent Check Contract v0.1](independent-check/v0.1/README.md)：ADR 0008 的 request、bundle manifest、独立 result、摘要和结构拒绝样例。
- [Execution Profile Contract v0.1](execution-profiles/v0.1/README.md)：cvc5 / Node / Go checker 的允许 invocation、职责分离 limits、进程结果边界和空 certificate 能力矩阵。
- [Toolchain & Adapter Identity Registry v0.1](toolchain-adapters/v0.1/README.md)：ADR 0004–0008 的精确工具版本、六平台候选制品、官方元数据、供应链停止线与 profile 身份。
- [Toolchain Payload Acceptance v0.1](toolchain-payload-acceptance/v0.1/README.md)：逐 payload 绑定 publisher / 项目摘要、只读 archive 观察、依赖 / 许可证库存、签名状态与受限最终 acceptance；当前接受 Go `go1.26.7` macOS arm64 host/source 与 Rust `1.97.1` rustup component/source。
- [Checker Runtime Payload Registration v0.1](checker-runtime-payloads/v0.1/README.md)：绑定 checker source、target、artifact / provenance / acceptance、候选 / durable provider、字节 retention / fetch、登记状态机与 launcher policy；当前精确 distribution 已不可变发布并登记为 `registered-inactive`，Rust 已有 Unix 临时根 store 最小事务，但生产 installation / launcher / qualification 尚未实现，active runtime 为 0。
- [Pipeline Artifact Contract v0.1](pipeline-artifacts/v0.1/README.md)：ADR 0007 的 obligation set、host data、SMT query、target module、pipeline receipt、gate / cache / partial failure 结构与负例。
- [Pipeline Receipt v0.2 的 P5 范围](pipeline-artifacts/v0.2/README.md)：IR v0.2 下的同案实际执行、制品绑定、版本域及阻断结果。
- [Implementation Readiness Contract v0.1](implementation-readiness/v0.1/README.md)：统一四题 benchmark、P0–P9、gate / cache / receipt、Evidence、独立检查与实现停止线的版本化场景矩阵。
- [Keyed Finite Table Checker Bundle Contract v0.1](keyed-finite-table-checker-bundles/v0.1/README.md)：把 readiness 稳定场景 ID 物化为 20 个完整 benchmark bundle、5 个跨契约 bundle、3 个缺失 / 篡改 / 省略负例及独立预期结果。

每个版本目录必须说明规范来源、生成入口、手工维护边界和仍未覆盖的语义。生成文件不得手工修改，也不得因 schema 校验通过就声称完整 Evidence 已被独立复核。

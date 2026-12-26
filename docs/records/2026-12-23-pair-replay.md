---
maintenance: frozen
---

# 横向第三批 · AX-B04 工单双世界非干扰重放

2026-12-23，macOS arm64，Rust 1.97.1。主仓 `dev` 的本地提交 `a9d0b71` 已接入[连接与汇总](2026-12-23-direct-replay.md)。本记录覆盖此后工作区的双世界文件入口。复跑见[仓根操作指南](../../crates/axiom-ir/guides/offline-review.md#pair)。

## 同一输入对上的两个问题

先问在公开输入相同的条件下，两次导出有什么差异。再分别问每次导出是否满足原始业务保证。下表只记录对应合成输入上的观察。

| 候选和输入 | 指定非干扰目标 | 左、右单世界业务保证 |
| --- | --- | --- |
| `correct`，改邮箱与备注 | 受保护输出一致 | 两侧均未违反 |
| `wrong-sensitive-filter`，改邮箱与备注 | 行仅在左侧出现。交换左右文件后方向相反 | 两侧均违反 |
| `wrong-sensitive-priority`，改邮箱与备注 | 同键输出字段值不同 | 左侧未违反，右侧违反 |
| `wrong-sensitive-filter`，只改备注 | 受保护输出一致 | 两侧均违反。两次都漏行也可能得到相同的导出 |
| 三候选，改公开优先级 | 公开不等价，未进入输出比较 | 本次命令未运行左右目标 |

错误筛选与错误优先级的两个违例均从两对行缩到一对。按合成原件手算，保留 T1，删除 T2。测试另存仅含 T1 的两份规范世界，输入摘要与缩减报告逐一对应。重新运行后观察摘要也一致，未找到可继续删除的行对。该过程保留原件，不声明全局最小。

## 版本、来源与显示边界

- [示例入口](../../crates/axiom-ir/examples/offline_review/main.rs)先重建该候选的完整 P2，要求精确 ID。两份文件只配 `axiom-p4-noninterference-replay-v0.1`。指定的顶层敏感声明在读世界前检查。入口源文件 SHA-256 为 `471033b489d449ccc79e05004f729f6a163662da5202a014c47200967e44dd9d`，只标识该文件。
- [双世界重放器](../../crates/axiom-ir/src/replay/noninterference.rs)沿用 [ADR 0037](../adr/0037-p4-noninterference-concrete-replay.md) 和[规则原件](../query/p4-noninterference-replay-v0.1.md)。良构性、前提、公开等价依次检查，拒绝时不代入非干扰结论。单侧故障报告终止差异。双侧均故障仍标 `program_ok=false`，无成功输出可比。
- [指定目标说明](../../crates/axiom-ir/src/verification/explanation/pair.rs)只展示摘要、固定原因、方向和计数，不打印输入对、观察 JSON、键、字段名或值。原件的 `values_redacted` 规则保持不变。公开等价通过后复用[整份预览](../../crates/axiom-ir/src/verification/dual_world.rs)的双侧重放逻辑，按 P2 顺序另列原输入上的单世界 v0.3 观察。仅重放所选非干扰义务，不代办其他非干扰目标或结构推导。
- [同步缩减](../../crates/axiom-ir/src/replay/reduction.rs)在规范顺序下扫描一轮。仅保留仍违反同一目标且 `result_bytes()` 完全相同的删除。再用相同 IR、P2、义务、生成器、规则、预算和缩减后的有序输入对，调用 `check_noninterference_replay` 重建并逐字节核对缩减观察。

## 本机验证

[进程回归](../../scripts/test-offline-review.py)使用[独立生成器](../../scripts/generate-p4b-noninterference-vectors.py)的 35 组输入对。10 组违反（行存在性 2、字段值 5、终止 3），8 组未违反，9 组公开不等价，6 组输入拒绝，2 组前提拒绝。按三个候选各六组输入核对冻结 IR 与非干扰义务。对改邮箱与备注、只改备注两组，逐项核对 30 个单世界目标的左右结果。另验错版本、错候选、漏标、损坏输入、累计超限、非公开标记和重复运行。正常输出和错误输出均核对合成标记，错误时无部分报告。

[预览及报告测试](../../crates/axiom-ir/src/verification/tests/dual_world.rs)与[双世界组件测试](../../crates/axiom-ir/src/replay/tests_noninterference.rs)共 13 项通过。两组测试共用一次性生成的向量，避免并发写同一目录。新增回归核对原始及缩减观察摘要、IR 与 P2 错配、左右互换，并按实际用量检查各项预算恰好够用和少一个单位的行为。示例限制双文件合计 1 MiB、128 次尝试、8 MiB 候选、16 MiB 材料和 1 MiB 报告。进程回归另验两个文件各自合规、合计超过 1 MiB 时在解析前拒绝。

按[验证入口](../status/current.md#验证入口)执行格式、全目标 Clippy、离线工作区测试，759 项通过、0 失败，2 项按原设置忽略。Rust 文档测试 3 项通过。另行构建示例并复跑指南的九组工单操作。

文档回归 7 项通过，仓库基线检查覆盖 3,471 个文件。对照 `a9d0b71`，[架构图](../architecture/architecture-map.html)更新 8 个节点的阶段说明、事实或来源。129 个节点的 ID、210 条直接依赖均保持不变，依赖无环。仅静态核对图数据，未做页面交互验收。

本机合成验收未取得普遍非干扰证明，未实现 P3 双世界查询、未运行真实求解器、虚拟机或分仓 Checker，未生成 Evidence。无远端 CI、真人试读或正式实验。B04 八项单世界索引试验继续暂停，B01 第一出口、G0、C3 和 P6 状态不变。

---
maintenance: living
---

# P5 回执与 Evidence v0.2 读回

[组件导航](../README.md) · [当前状态](../../../docs/status/current.md)

按材料选择[夹具与回执](#p5-夹具宿主封套与回执)或[候选 Evidence](#evidence-v02-候选读回)。本机宿主的接受范围、合成后端材料的消费策略与[独立 Checker](../../../docs/topics.md#independent-checker) 的结论分别核对。

## P5 夹具、宿主封套与回执

`fixtures::check_fixture` 按实际规范 IR 检查 AX-B01 夹具的接口、值类型、键、容量和适用前置。 `host_data::convert_fixture` 使用固定清单、槽位与夹具原字节生成 `axiom-host-data` v0.2，`check_host_data` 从原材料重建并比较字节。输入和黄金使用不同角色，`execute_fixture_case` 保留输入先于黄金的实际尝试顺序，只有两槽均通过才返回同案封套对。 [ADR 0032](../../../docs/adr/0032-ax-b01-p5-component-entry.md) · [ADR 0033](../../../docs/adr/0033-p5-host-data-ir-v02-pairing.md)

`record_p5_receipt` 与 `check_p5_receipt` 提供观察入口。显式的 `_with_acceptance` 入口按外部受信摘要核对接受记录、实际工具及构建来源，并重建同案回执。接受范围是单个 Darwin arm64 release 制品及审阅指定的本机宿主，由受保护启动和独立复跑提供运行事实。 [回执契约](../../../contracts/pipeline-artifacts-v0.2/README.md) · [受保护启动与七案接受](../../../docs/records/2026-11-07-ax-b01-p5-darwin-release-review.md#本机生产接受)

## Evidence v0.2 候选读回

[`evidence_review`](../src/evidence_review.rs) 的[本仓读回](../../../docs/evidence/evidence-v0.2-machine-contract/README.md#rust-本地读回)要求调用方提供原件解析器和显式预算。返回的 `Readback` 含 Evidence 原始摘要、文档域摘要及可选的 `BackendReadback`。后者只报告作用域、批次和契约摘要、消费策略判定与剩余信任，没有逐义务独立复核结果。

| 入口 | 核对范围 |
| --- | --- |
| `readback_v02` | 检查规范字节、制品与执行身份、工具角色。对合法 IR 重建 P2 全集，核对 S1 结构结果和 S2、S3 推导。此入口不启用后端批次。 |
| `readback_v02_with_backend` | 显式接收 `BackendReviewContext` 和包外核定的批次摘要，按[原后端候选](../../../docs/evidence/evidence-v0.2-machine-contract/README.md#完整文档的本地候选读回2026-11-13)核对执行历史、支持材料和信任。 |
| `readback_v02_with_backend_v02` | 显式选择[批次及结构化中止 v0.2](../../../docs/records/2026-11-14-evidence-structured-backend.md)，复用原语义检查，保留旧版入口和字节。 |

[查询发送中止](../../../docs/evidence/ax-b01-stdin-v0.2.md)只补充 `readback_v02_with_backend_v02` 与分仓 `check-v0.2`。请求始终绑定完整查询。已启动后，实测写入零字节或短写时保留原始流前缀。写完但未确认关闭时复用完整查询并标 `prefix`，确认关闭后才标 `complete`。前缀不能支持正常响应。未启动时须有调度失败事实并标 `absent`。

[跨仓回归](../../../docs/records/2026-12-23-stdin-contract.md)分别验证已知矛盾和原件缺失。分仓能从剩余材料判定矛盾时仍拒绝，并保留缺件事实。若只有已声明的原件缺失，主仓给出 `MissingArtifact`，分仓报告 `incomplete`。当前分仓可独立核实的求解外层中止首因仅有 `deadline`，对应目标保持 `unknown / timeout`。

[启动身份回归](../../../docs/records/2026-12-25-ax-b01-launch.md)按本次 capture 核对三个引用。CLI 对照 execution 选定的工具，归档与接受记录对照 P4 请求。即使请求或可执行文件缺失，同格式的监督器错当 CLI 仍可由两处声明识别。缺 capture 时不推断启动身份。引用一致不授予真实制品资格。

[输出缺件回归](../../../docs/records/2026-12-24-ax-b01-stderr.md)使用同一 v0.2 入口。先核对 capture 中的流声明和终态，再核对可取得的 observation。声明 stderr 超限时，必须留下恰好 65,536 字节的 `prefix`。缺少观察或流文件也能发现短一字节的声明。观察量、事件顺序和首因只有在观察记录可达时才能核对。完整合成材料通过本地读回，仍不能独立确认真实超限。

[stdout 对照](../../../docs/records/2026-12-24-ax-b01-stdout.md)区分交换与求解限额。1 MiB 前缀可随 deadline 交付，但不足以支持 `stdout-limit`，后者须留满 4 MiB，当前交换入口无法接收。完成执行还直接引用 response。若登记 6 字节，响应声称 `5` 或 `06`，即使缺原件或 capture 也可判定矛盾。等长换流须取得 capture 才能比较两边摘要。缺 response 时保留缺件，不从其他尝试推定本次声明。

[同请求重试](../../../docs/records/2026-12-24-ax-b01-stdout-ownership.md)时，先从批次中的 execution 找到本次 capture，再核对 invocation 和 observation。可以复用相同的 stdout 字节，不能复用另一调用的捕获或观察记录。若两份 capture 指向同一缺失的 observation，仍可确定冲突。若只有本次 capture 缺失，不能用前次的同摘要输出补齐。流兼作 stderr 时还须满足 stderr 的限额。

[结构化读回](../../../docs/evidence/ax-b01-delivery-plan.md#preflight)先检查 Evidence 内全部描述符，再按摘要顺序每件调用一次解析器。缺件仍占声明额度。若调用方已预读目录或正文，解析器调用次数无法反映这些开销。交换包另含 Evidence、批次和后端契约，须在包入口独立验限。

消费分仓 `check-v0.2` 的输出前先检查退出码。Evidence 超出单件可测范围或硬解析限额阻止建立文档身份时，进程退出 1，stdout 为空。保留 stderr 诊断，不补造缺件回执。已有身份而来源解析超限时，回执保留不足，已知拒绝优先。收到回执后仍须独立核对整包。件数超限时不能改用直接输入绕过整包检查。见[调用边界与复跑命令](../../../docs/records/2026-12-24-ax-b01-receipt.md#验证与复跑)。

两个后端入口都只接受 `simulation`。消费策略返回 `TrustAllowed` 或 `Incomplete`，与程序结论和独立 Checker 的四态分开。核对已有合成回执的原件、目标、支持与信任见[本仓离线命令](../../../docs/records/2026-11-07-ax-b01-evidence-m1-preflight.md#后端回执逐义务覆盖复核)。实际来源认证、完整 [M1 迁移](../../../docs/records/2026-11-07-ax-b01-evidence-m1-preflight.md#阻断与恢复顺序)和独立复核仍待验收。

# 复盘单私有管道 0.1

[ADR 0040](../../../docs/adr/0040-typed-application-handoff.md) · [设计审查](../../../docs/agent-review-typed-handoff-review.md#exchange) · [第三项验收](../../../docs/language-engineering-phase-four.md#cases)

本版仅供一次 Python 宿主与一个 Rust 辅助进程处理一个公开合成窗口。第二项冻结通信契约并核对离线向量。[第三项](../../../docs/records/language-engineering/phase-four-03-application.md)已验收收发、时限、回收及应用迁移。辅助进程清单和登记见[生成器身份](../../../docs/records/language-engineering/phase-four-03-application.md#identity)。本版不提供通用 CLI、Evidence、来源凭证或执行授权。

## 字节与身份

[profile.json](profile.json) 和本页共同规定精确键集及含义。每帧正文是 `common` 与对应 `steps` 所列键的并集，全部必填，不嵌套在额外的信封内。拒绝未知版本、额外、缺失或重复键。两端使用本地批准的常量，不能接受对端改写参数。

- `C(x)` 为紧凑 UTF-8 JSON。只接受对象、数组和字符串。键按 ASCII 字节升序，数组保持原序，字符串内容只允许本页枚举、登记的 ASCII 标识、数字或摘要。禁止空白、转义别名、BOM、尾换行。整数为无前导零的非负十进制字符串，零用 `"0"`。正文至多八层容器，根为第一层，每对象最多 32 键，每数组最多 100 项。拒绝非规范字节。
- `P(b)` 为四字节大端无符号长度再接原字节 b。帧为 `P(C(正文))`，头不计入长度字段，但计入流额度。`H(b)` 为原字节 SHA-256 的 `sha256:` 加 64 位小写十六进制。下列字符串转 UTF-8，域标记末尾的 `\0` 表示单个零字节。
- `version` 固定 `0.1`，`step` 是区分大小写的帧名。`call` 由宿主为每次调用新取 128 位随机值，编码成 32 位小写十六进制字符串。两端固定 `call` 和 `context`。首帧 `previous` 为 `start`，以后取紧邻前一完整帧含头的 H，双向共用一条顺序。
- `context` 为 `H("radishaxiom-agent-review-context-v0.1\0" || P(x1) || … || P(x8))`。八项依次为 call、两份原文件 `source.json` 与 `events.json` 各自的 H、task、window、actor、scope 和 Open.rows_digest。使用本次核对过的原文件字节，摘要以带前缀的文本参与。宿主重算，辅助进程只绑定原值，不能由投影重建来源。
- `generator` 为 `H("radishaxiom-agent-review-generator-v0.1\0" || P(path1) || P(bytes1) || … || P(pathN) || P(bytesN))`。清单按仓根相对路径 UTF-8 字节升序，无重复、空段、点段或反斜杠，分隔符为 `/`。收入口及全部随附 Rust 源模块原字节，排除纯测试文件。每个入口分别登记清单及结果，再与实际构建的声明核对。第三项进程入口不能沿用第二项验收示例或旧 rax 的登记值。摘要不证明构建可信。
- `limits` 为 `H(C(profile.json 中的 limits 对象))`。各处 `rows_digest` 取所指行对象完整原字节的 H。行对象只有一个以端口名命名的数组，按文本主键严格升序。每行恰含该形状的全部字段，类型和范围依登记，整数仍用字符串。短号沿用[样例](../../../crates/axiom-ir/examples/rax/review/README.md)的事件号和组号。空表保留端口和空数组。

## 两次放行

每帧完整送出即刷新。只接受下表顺序。检查失败停止放行，不能用独立预期填充实收表。

| 帧 | 发送方 | 专用字段和接收条件 |
|---|---|---|
| Open | Python | `generator / limits` 对照登记，`source` 为本次 tally 源文件 H，`rows / rows_digest` 为按两份原件核过的 events 投影及摘要。Rust 逐字核对投影摘要和自己读取的源码身份 |
| Summary | Rust | `binding / record` 属于 tally。`rows / rows_digest` 为实收三列 summary 和摘要。宿主复核可比键集、两列总和与逐组总数 N 和普通数 O。只暂存 |
| Prepare | Python | `source` 为本次 select 源文件 H。确认前一帧才可读入并编译接收程序，不能启动第二段重放 |
| Bound | Rust | `binding` 属于 select，`rows / rows_digest` 为已绑定五列 summary 及摘要，必须与展开世界所用切片逐字相同。`mapping` 从实际绑定导出并与登记逐列比，`first_total` 为第一段含绑定的最终用量。宿主还要从原件独立核对五列和两项常量 |
| Go | Python | 仅含 `purpose`，必须与 Bound 一致。写完关输入，Rust 验完本帧及 EOF 才能消费封存的同一世界。完整发出后取消不能假定第二段零次 |
| Result | Rust | `binding` 与 Bound 完全相同，`record` 属于 select。`rows / rows_digest` 为完整 review 与摘要。宿主核对恰含 O ≥ 2 的组，重复 O−1、必做 N−O。两路 EOF、退出 0 及独立核对全部成立才交付 |

### 绑定和观察

`binding` 键集见 profile。`stage` 取 `tally` 或 `select`。`actual` 与对应 `stages` 项同键，从本次编译取得源码 H、IR 文档 ID、规范 IR 字节 H、完整 P2 字节 H、具体重放 profile 和唯一保证 ID。`approved` 固定为对应登记目标。`input / output` 从实际端口、主键、容量与字段类型取得，必须与对应 `shapes` 项相同，仅支持全体声明公开。`generator / limits` 与 Open 相同。`rows_digest` 固定为该段**输入**行摘要，`world` 为实际展开的规范世界 H。Summary 和 Result 顶层行摘要对应各自**输出**。

`purpose` 通常为 `deliver`，除源码摘要可随注释变化外，所有编译身份匹配登记。两份文件各以宿主和 Rust 本次所读摘要相等为前提。仅当该段源码与目标相对登记都已变更且其余输入、形状、profile 和策略仍合规，才允许 `diagnose`。该分支以实际目标只重放一次，不取表，只能返回 Error。不得接受外部目标。第一段若仅诊断，不发 Summary。第二段若仅诊断，须在 Bound 中明示并单独获准。原复盘单不接受字段改名。

`record` 键集见 profile。`observation` 为同次规范观察 H，`outcome` 在两个成功回复中只取 `TargetNotViolated`。`usage` 为规范用量，`total` 为含额外工作的当时用量。两者及 `first_total` 均采用 limits 去掉 `ir_json` 后的全部 13 键。逐项要求 usage ≤ total ≤ 上限，Summary.total ≤ first_total ≤ 上限。不得用中间值代替最终用量。

## 错误和资源

Rust 在应回答 Summary、Bound 或 Result 的位置可以改发一帧 Error 后退出。前三种位置的 `at` 分别限 `open / tally`、`prepare / bind`、`go / select`。不能在终帧后追加错误。无法关联的错误直接异常退出。宿主本地拒绝不发额外帧。缺回执、截断、错序、尾字节、子进程状态不符或意外 stderr 都作阻断，丢弃两表。

| reason | detail 允许值 | 条件 |
|---|---|---|
| `source` | `read / size / encoding / compile` | 读取或翻译失败 |
| `binding` | `identity / schema / mapping / rows / world / target` | 缺少合法绑定，或仅诊断得到未违反 |
| `replay` | `input / pre / noncanonical / internal` | 输入、前提拒绝、非规范世界或其他重放失败 |
| `limit` | `replay / rows` | 重放资源或行输入输出过大 |
| `violated` | `false / program-fault` | 实际目标违反，未返回表 |

`resource` 仅在 `limit/replay` 时为 `{stage,dimension}` 对象。stage 取 `Binding / World / Input / Pre / Evaluation / Output / Diagnosis`，dimension 取 13 项用量键之一。其他情况为 `{}`。`trace` 在绑定未完成时为 `{}`，绑定已完成但无观察时只含 `binding`，有完整观察时恰含 `binding / record`，只报实际取得的身份和用量。拒绝事件与已有帧或当前步骤矛盾的组合。

只有 `violated` 加完整 trace、`TargetViolated`、实际程序对应保证、子进程退出 1 及正常收尾才报告 1。其他 Error 要求退出 2。`InputRejected / PreRejected` 分别对应 `replay/input` 和 `replay/pre`，仅诊断未违反对应 `binding/target`。不得回显原文或路径。部分覆盖的退出 3 仅由宿主在所选路径完成后决定。

两段分别限单调时钟 10 秒。第一段从宿主读取 tally 前至核完 Summary，第二段紧接着从读 select 前至终帧核对、双路 EOF 和退出。错误收尾使用所在段剩余时间，终止和回收另记。每份文件和每个行对象各限 65,536 字节。每段 stdin 和 stdout 分别累计限 65,536 字节，含头和错误帧。第二段合并计算 Prepare 与 Go、Bound 与其终帧。stderr 全程必须为空。读头后先核剩额再分配，写入前检查累计，分片不重置。超限、超时或拒绝即终止和回收，详见[宿主与重放分账](../../../docs/agent-review-typed-handoff-review.md#budget)。

## 复现和接入对照

profile 人工登记自 `54faa40` 的两份样例、`rax check`、`rax ir`、`rax obligations` 与[原限额](../../../crates/axiom-ir/examples/rax/main.rs)。[向量脚本](vectors.py)手写 W02 的逐事件用途与预期两表。运行 `python3 -B contracts/agent-review-handoff/v0.1/vectors.py`，生成内存中的六帧及另一个接在 Prepare 后的读文件失败帧，核对顺序拼接摘要。固定 call、虚构的生成器源码、世界与观察摘要和用量仅测编码，不能作为登记或运行证据。

| 验收侧 | 正例 | 从向量作单处修改，重算受影响摘要后仍应拒绝 |
|---|---|---|
| Rust | 分片收到 Open、Prepare、Go，最后正常 EOF | 投影摘要不符，Prepare 串用另一窗口确认，Go 改用途、附加替代行或尾字节。全部不得执行 select |
| Python | 同次 Summary、Bound、Result，通过后可见 J、K 两组。另测 Error 读失败中止 | 汇总漏 K，映射互换两列，常量改成 3，候选漏隐藏组 K，Error 非法退出 1。前三种不得发 Go |
| 两端 | 完整帧按段累计，不跨次复用 | 重复键、旧版、前帧摘要不对、身份漂移、帧长溢出、提前 EOF、阶段累计多一字节 |

校验摘要本身时保留被破坏的摘要。[宿主按实收行复核交接增量](../../../docs/records/language-engineering/phase-four-03-application.md#budget)，另由[两端实测](../../../scripts/test-agent-review-handoff.py)与[宿主边界测试](../../../scripts/test-agent-review-transport.py)分别检查拒绝及进程收尾。向量脚本只验合成编码。

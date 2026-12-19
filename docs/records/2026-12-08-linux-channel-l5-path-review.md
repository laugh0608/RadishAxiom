# L5 真实诊断路径复核（2026-12-08）

本轮以 `c9c428e` 为基线，供维护者决定 AX-B01 的真实诊断准备何时恢复。**裁决为等待。** 所有者 12 月 5 日选择的镜像“保留待接受”继续生效，`execution_ready=false`。本轮只读复核公开发布资料、本机留存原件及源码差异。 [前次镜像决定](linux-channel-l5-runtime-2026-12-05/README.md#镜像输入决定) · [投入边界](../development-plan.md#首题收口与运行投入边界)

## 镜像签署依据

固定对象为 `docker.io/library/alpine@sha256:d858bb5442632a31bd4bca6c5e601dbe6b536fd7942092ea6a08a0a95805693c`，Linux arm64/v8。已有发布索引、已签 minirootfs、16 个已签 APK、514 条镜像路径和 Rekor 收录复核可继续引用。待补的是发布者授权身份，以及该身份签署的原始正文或封装，覆盖固定平台摘要或能逐字节追到该平台的父索引。 [原始对象与签署记录](linux-channel-l5-runtime-2026-12-05/oci-signing.md)

Docker 官方页仍将 Official Images 的构建与发布归于 Docker 团队。12 月 4 日公告说明 Docker 在盘点包括 Official Images 在内的签署密钥，并计划在更换前公开通知。公告未给出本候选的授权密钥、证书身份或签署正文。DCT 迁移公告将旧 Notary 服务的全面停用排在 12 月 8 日。DHI 的公开校验文档适用于 Hardened Images 和 charts。本次核对的公开入口没有给出覆盖固定对象的新增签署材料，沿用前次摘要查询和日志原件。 [Official Images 发布流程](https://docs.docker.com/docker-hub/repos/manage/trusted-content/official-images/) · [12 月 4 日签署密钥公告](https://www.docker.com/blog/docker-and-the-move-to-post-quantum-cryptography/) · [DCT 迁移公告](https://www.docker.com/blog/docker-content-trust-retirement-and-migration-guidance/) · [DHI 验证范围](https://docs.docker.com/dhi/how-to/verify/)

## 修订版重建与宿主资格的剩余工作

重算旧安装回执、安装观察、v0.2 输入根、构建 manifest、L4 离线验收回执和 ELF 的六份 SHA-256，全部与 11 月 22 日记录一致。以旧 `inputs.json` 的 53 条 `sources` 为清单，从 `c9c428e` 的 Git blob 重算每条长度和摘要。其中两项有变化。

| 绑定输入 | 旧字节数 → 当前字节数 | 当前 SHA-256 |
| --- | --- | --- |
| `scripts/cvc5-build-support/inspect_linux_host.sh` | 9,717 → 9,732 | `a8c2f127c8f068f5d309c2da4c47ade3e62b944588e76b4117de6f795f870ed0` |
| `scripts/test-linux-channel.py` | 15,770 → 17,194 | `9c0e2407b9bbd1605294f4f42684883e20ecd005c006d586393a821ee7ccd827` |

日终以 `3ba93d1` 重算同一旧输入根绑定的 53 项 Git blob。除上述两项外，F2 两笔修复引入了八项 `solver-bootstrap-linux` 源码与测试差异，合计十项。Mac 端的日志恢复与交付源修复后仍为十项。L5 恢复时须以届时的干净提交重核精确输入。 [F2 差异与回归](2026-11-07-linux-channel-l3-input-acceptance-review.md#f2-暂存描述符的失败记录)

`c9c428e` 有 3,237 个受跟踪普通文件，共 100,322,359 字节，低于既有快照上限 4,096 文件 / 128 MiB。本机版本查询见到 macOS `27.0.1`（`26A434`）、Apple Git-157、Python `3.14.5`、Rust / Cargo `1.97.1` 和已安装的 `aarch64-unknown-linux-musl` target。重建前仍需按精确候选复核工具字节和 `xcrun` 选择链。旧批次有两次失败和一次成功，成功包装器约 156 秒，任务峰值观测 120,829,772 字节。以下人时按现有材料可复用估算，历史人时与剩余预算仍待核实。 [旧回执与实测](2026-11-22-closeout.md#l3--l4-留存回执) · [构建边界](../query/solver-linux-channel-l3.md#来源许可和验收出口)

| 剩余工作 | 估算与退出条件 |
| --- | --- |
| 修订版 L3、L4 和 Mac 绑定回归 | 约 2–4 人时，前提是现有工具与宿主输入可复用。以届时的干净提交重生成 v0.2 root 和五份 sidecar，取得新的外部审阅摘要。取得单次构建授权后，仍按 600 秒 / 512 MiB 的原上限运行一次。独立核对新 ELF、内嵌正文、实际链接和许可后登记新 L4，再将 Mac 配置和模拟端点回归绑定到新的交付路径、输入根和正文摘要。遇到工具或来源漂移便按原停止线留证。 [L3 与 L4 验收](../query/solver-linux-channel-build-and-delivery-plan.md#实施顺序验收与停止线) · [旧 L4 的 Mac 绑定](../../scripts/cvc5-build-support/linux_host_config.py) |
| 宿主创建前复核与实例验收准备 | 约 1–2 人时，前提是可从现有宿主和固定制品取得创建设定所需资料。核对目标 daemon、内核与默认 seccomp 来源，新交付路径及同 UID 任务独占。先由所有者裁决 daemon 元数据和 inode 缺少单 CID 硬限的范围。实际过滤模式、UID 65532 读 `children`、实际绑定和清理结果须在获准的单 CID 批次取得。运行仍受原 90 秒批次上限约束。若单次存储硬限为必需，现宿主路径停在创建前。 [宿主观察矩阵](2026-12-05-linux-channel-l5-execution-review.md#单次执行需要哪些观察) · [存储停止条件](linux-channel-l5-runtime-2026-12-05/storage-accounting.md#单次诊断的停止条件) |

## 恢复触发条件

取得固定对象的原始签名包及可独立核定的发布授权后，先复核签署字节与摘要，再请所有者裁决镜像接受。若以后选择按已验签源归档、官方登记及树匹配限定信任这一批次，须另行明确精确对象、用途和剩余缺口。镜像决定之后才进入上述重建与宿主批次。G0 的存储硬限和 solver C3 仍按各自恢复条件处理。 [当前状态](../status/current.md#接下来的事项)

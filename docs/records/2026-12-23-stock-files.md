---
maintenance: frozen
---

# 横向第三批 · 从干净副本复跑独立库存案例

2026-12-23，macOS arm64，Rust 1.97.1。[横向第三批](../development-plan.md#horizontal)的仓内工具本机验收完成。使用[仓根命令](../../crates/axiom-ir/guides/offline-review.md#stock)和合成文件，自动核对了修正实现、收窄前提与削弱保证三种报告。未开展真人试读。

## 同一件商品，三个看似消除了错误的改动

[原要求](../semantics/stock-review-acceptance.md)是所有在售商品都必须出现，库存可以为零。输入只有 `A / listed / 0`。基线的检查位置是业务保证的 `expression/body/then/none`，按键查找时缺少 A。筛选多加了 `stock > 0`，按这一筛选条件核对行覆盖无法代替业务保证。

| 文件中的候选 | 实现或契约变化 | 直接输入下的四项观察 | 对原要求的判断 |
| --- | --- | --- | --- |
| `baseline` | 原筛选 | 3 未违反，1 违反 | 目录缺少 A，删去唯一输入行会丢失违例 |
| `fixed` | 仅去掉筛选中的正库存限制 | 4 未违反 | 原前提和保证未变，A 重新出现 |
| `narrow` | 新增库存必须为正的前提 | 4 项均止于前提 | 没有执行转换，原见证被排除 |
| `weak` | 只要求正库存的在售键出现 | 4 未违反 | 实现未变，A 仍缺失，原出现保证已被削弱 |

四份 IR 各有 9 项义务，含 5 项结构材料和 4 项具体目标。每份均缺 4 项真实后端结果。同时改筛选与保证的 `fixed-weak` 和前提求值越界的 `pre-fault` 均保留“归因未确定”。是否允许改变原要求由所有者判断。

## 商品存在，库存值仍可能出错

[另一组要求](../../crates/axiom-ir/guides/stock-review.md#库存值与遗漏的业务约束)同时检查在售商品的库存原值。三份候选共用 A 在售 7、B 在售 0、C 已下架 9 的输入。每份各有 12 项义务，其中 5 项为结构材料，7 项仍缺真实后端结果。

1. `stock-value-presence` 将库存写成常量 0，只检查键是否出现，7 项均未违反。
2. `stock-value-equality` 只补充库存相等保证，6 项未违反，1 项违反。在 `expression/body/then/some` 读到 A 应为 7、实际为 0。去掉 B 和 C，另存缩减输入再用原目标重放，违例结果一致。重放所得观察摘要与缩减报告一致，区别于原三行观察的摘要。没有判定全局最小。未向工具提供独立字段保留要求，报告保留“是否遗漏业务约束未确定”。
3. `stock-value-fixed` 保持补充后的保证，只修正库存映射，7 项均未违反。该结论只覆盖本次输入。

在[仓根指南](../../crates/axiom-ir/guides/offline-review.md#stock)的同一 shell 中可复跑第二组。

```sh
presence="$stock/stock-value-presence.ir.jcs"
equality="$stock/stock-value-equality.ir.jcs"
values="$stock/stock-value-equality.world.jcs"
"$review" compare "$presence" "$equality" "$values"
"$review" compare "$equality" "$stock/stock-value-fixed.ir.jcs" "$values"
goal=$("$review" inspect "$equality" | awk '$2 == "contract-guarantee" {print $3}')
"$review" replay "$equality" "$values" --profile axiom-p4-map-filter-replay-v0.1 --target "$goal" --reduce
```

## 副本、交叉核对和拒绝路径

- **已提交基线**。主仓本地 `5dc60ce` 完成[订单批次接入](2026-12-23-order-batch.md)，树为 `3a83b40dae366cf75f805809c960b13c1992ce7d`。用 `git archive` 导出至新目录，对照 `git ls-tree -rz` 核对全部 3,473 份原件及可执行标记。没有复制工作区的构建缓存或 Git 元数据。另设空构建目录，以锁定依赖离线构建 `offline_review`，从空工作目录传入显式路径。基线按原生成器命令生成合成文件，不带本轮新增的 `--stock-only`。
- **复验副本**。从同一提交重新导出，仅替换下述两份 Python 脚本和一份 Rust 测试文件，其余字节与模式保持不变。再次使用全新的外置 `CARGO_TARGET_DIR` 和 `TMPDIR`。新版[生成器](../../scripts/generate-p4b-hand-vectors.py)的 `--stock-only` 只输出 18 对库存 IR 和输入文件，36 份均与基线逐字节一致。两次构建的五份修正对照、基线定位和基线保证重放正文一致。
- **进程回归**。[脚本](../../scripts/test-offline-review.py)按独立的 [P2 定义](../../scripts/generate-p2-profile-review.py)核对 7 份主要候选的 72 项义务、完整 ID、位置和集合摘要。按手算输入与 [Python 有限解释器](../../scripts/p4b_replay_semantics.py)逐项核对 37 项重放结果，并比对同一保证在 `compare` 和 `replay` 中的观察摘要。五份对照重复运行输出一致。额外边界用例不计入这 37 项。
- **失败路径**。用结构义务作重放目标、给基线传入修正版的保证 ID、将库存提交给订单专用的 `batch` 均失败。另验独立敏感要求的漏标、错误字段和数量超限。拒绝时退出非零、标准输出为空，敏感候选只列结构差异。前提未通过则保留对应观察，不能靠退出码识别修复。

## 测试环境问题与最终结果

首份副本按[工作区命令](../status/current.md#验证入口)外置构建目录运行全目标测试，退出 101。库存组件已通过，合成后端测试 `five_target_kinds_and_counterexample_attribution_match_independent_finite_semantics` 在构造前提为假的临时 IR 时遇到 `NotFound`。原代码假设仓根已有 `target/`。本轮将[该测试](../../crates/axiom-ir/src/evidence_review/backend/tests/independent.rs)改为在系统临时目录新建专用文件，继续按原字节构造和核对材料，未更改生产实现、规则、固定摘要或断言。

复验副本未建立仓根 `target/`。先单跑原失败测试，再运行工作区全部目标。格式、全目标 Clippy、Rust 文档测试 3 项、库存专项与完整进程回归均通过。工作区 761 项通过、0 失败，旧版材料导出和显式库存报告文件操作 2 项按原设置忽略。测试结束后重新核对副本文件清单、内容和可执行标记。

主仓文档检查自测 7 项通过。仓库检查默认模式及以 `origin/dev` 为基线的模式均通过，覆盖 3,474 份文件。[架构图](../architecture/architecture-map.html)静态核对 129 个节点和 213 条直接依赖，只更新 6 个节点的说明与来源。

本轮未运行真实求解器、虚拟机、分仓 Checker 或远端 CI。合成材料没有解除首题第一出口的真实结果、完整 Evidence 与同摘要独立复核缺口，也未提供改变 G0、C3、P6 状态的依据。人类首次定位与理解按[试读标准](../development-plan.md#agent-装置与人类反馈)另记。

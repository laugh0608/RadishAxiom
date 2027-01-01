---
maintenance: frozen
status: done
---

# 语言工程第三项 · 独立修复一处表程序错绑

2027-01-01 · `dev` 起点 `d961ea6` · macOS arm64 · Rust 1.97.1 · Python 3.14.5 · [第一阶段计划](../../language-engineering-phase-one.md) · [出题与复验](../../../crates/axiom-ir/guides/rax.md#repair)

**一位不继承前文的 Agent 维护者用一轮修改修复了合成副本。** 只把第 36 行的普通重复次数改回普通数减首次。交回源码与仓内 [select.rax](../../../crates/axiom-ir/examples/rax/review/select.rax) 逐字节一致。运行时诊断指到第 19 行的保证，具体错误由维护者按键手算定位。原程序、调用方与编译器都没有改动。

<a id="process"></a>

## 实际交接过程

起点的工作树和暂存区干净。已有正确程序，按计划在新临时目录单独注入一处实现错误。[出题脚本](../../../scripts/test-rax-repair.py)核对基线摘要，保留类型、前提、保证与筛选，将赋给 `revisit` 的左操作数由 `normal` 换成 `calls`。故障件作为原要求的来源，正确版和整窗材料由验收者另留。

交接目录只有 [README 正文](../../../crates/axiom-ir/guides/rax-repair.md)、本机构建的 `rax`、故障版 `select.rax`、`case-1.json`、`case-2.json`。另开的维护者不继承会话，任务说明限定只在此目录阅读、执行工具与修复实现，禁止查原仓、历史、网络或再委派。没有透露错行、修法或预期数值。读写范围依据任务约束、维护者回报与交回目录比对，未做系统级文件访问审计。

1. **复现。** 维护者先读 README，执行 `./rax check select.rax`，再按顺序执行 `./rax run select.rax --rows case-1.json` 和 `case-2.json`。退出码为 0、0、1。静态检查只生成了 16 项义务。A 输出必做 0、重复 2。B 标准输出为空，标准错误标出 `19:5` 的 `forall g in summary`，原因为 `false`。维护者在首次失败后汇报并自行继续。
2. **定位。** 用下方完整 ID 执行 `check --target`，再用 `nl -ba select.rax` 对行号，先后读 B、A 两份输入。两例总数都是 3，首次为 1，门槛为 2。都通过第 15 行前提和第 33 行筛选。第 24–25 行要求重复数为普通数减首次，必做数为总数减普通数。A 的普通数恰好也是 3，掩盖错绑。B 的普通数为 2，应得重复 1、必做 1，故障表达式却算出重复 2。这里的 2 来自手算，失败进程未交付行。
3. **自行缩小输入。** 维护者用 `--rows -` 提供单行 Z。按 `calls, normal, first, minimum` 排列，`(1,0,0,0)` 退出 1，`(0,0,0,0)` 退出 0。这些值用于表程序，应用仍固定 `first=1`、`minimum=2`。
4. **修复。** 维护者用一次精确文本替换，只改下方一行。重跑检查和两例，按新 ID 回查保证。A、B 与两份 Z 均通过，两份 Z 分别输出必做 / 重复 1/0 和 0/0。七行混合输入与空表均通过，空表输出为空。
5. **交回。** 未追加定位提示、代写代码或人工修正。交回后仅请维护者据原命令补记混合输入。验收者逐字节核对另外四个文件，复查差异，并用自己的工具重放交回源码。重新生成的五份交接材料与原题一致。另测了目录已存在、原封不动交回故障件、只改保证、替换样例四种情况，均拒绝。

```diff
-        revisit: g.calls - g.first,
+        revisit: g.normal - g.first,
```

七行混合输入沿用上述参数顺序，A、B 是原两例。C `(3,1,1,2)` 未达门槛，D `(3,2,3,2)` 的首次大于普通数，两行都应缺席。E `(100,100,0,0)`、F `(100,0,0,0)`、G `(2,2,2,2)` 分别得到必做 / 重复 0/100、100/0、0/0。验收者另给总数 1、普通 2，前提拒绝，退出 2，未输出行。

<a id="requirements"></a>

## 怎样确认原要求仍在

在**尚未修复的副本**里可以回查这三处。第一条是维护者实际用的保证定位。后两条是验收者按义务清单补查的表达式，分别对应保证和实现。第 36 行的 `field-origin` 与 `numeric-range` 都指向同一减法。

```sh
./rax check select.rax --target sha256:e2c3d04ffb3d1de24bf16139eb9ffb8b33c40544a9e9b03e88ead0db4a155e5c
./rax check select.rax --target sha256:ebbe78922d42f250b30b9cde4b5202c0b473600ec97bcd263be467428b976faf
./rax check select.rax --target sha256:6aba4aeeb70ff88a373908bee1a48689e5f0254441f194996ea36d6fb0a8770f
```

**原保证契约相同，目标 ID 仍会随 IR 改变。** 修复后旧目标被 `check` 拒绝，退出 2。下表只列摘要前 12 位。脚本核对完整身份与源片段，修复后的规范 IR 和完整 P2 均逐字节匹配应用基线。

| 版本 | 源码 | IR 文档 | P2 | 保证目标 | 保证契约 |
|---|---|---|---|---|---|
| 故障件 | `c9cc99ee81d3` | `b16de28d8abf` | `58b2e477368f` | `e2c3d04ffb3d` | `bf7127d716f4` |
| 交回件 | `6b86662e975c` | `eadbfb14073b` | `0f98913f7e54` | `94d6d00aa176` | `bf7127d716f4` |
| 保留错绑，只改保证 | `5c83ea22f22b` | `dd468e79b1dd` | `0a3e0896e65a` | `416ea2e30e04` | `5d4b9383e710` |
| 交回件开头加一空行 | `faf19e488b2a` | `eadbfb14073b` | `0f98913f7e54` | `94d6d00aa176` | `bf7127d716f4` |

[原保证复核](../../../crates/axiom-ir/guides/offline-review.md#original-guarantees)以故障件为原侧。在 A、B 和未交给维护者的 W02 上分别构造同一输入世界，四个候选各跑一次普通对照和一次显式复核。12 份主报告逐字节保留。附加段须绑定**本次候选保证的目标与观察**以及**故障件的原保证目标与契约**。没有附加段不能算满足。以下结论只针对给定输入。

| 候选 | B 自身保证 | A 对原保证 | B 对原保证 | W02 对原保证 |
|---|---|---|---|---|
| 故障件 | 违反，无成功行 | 满足 | 违反 | 违反 |
| 交回件 | 满足，重复 1 | 满足 | 满足 | 满足 |
| 只把保证也改为总数减首次 | 满足，重复 2 | 满足 | 违反 | 违反 |
| 交回件开头加一空行 | 满足，重复 1 | 满足 | 满足 | 满足 |

只改保证的版本保持故障件的节点与输出绑定，在 B、W02 上通过自身保证，仍违反原要求。只加空行时定位从 `19:5` 移到 `20:5`，三个输入各自的候选保证观察摘要与交回件相同。

<a id="handoff"></a>

## 未改调用方和两段结果

验收者向临时目录逐字复制[驱动](../../../scripts/agent-review.py)、[交接](../../../scripts/agent_review_tables.py)、[展示](../../../scripts/agent_review_page.py)和 [tally.rax](../../../crates/axiom-ir/examples/rax/review/tally.rax)，只替换第二段。两窗的 `--tables` 在故障版上退出 1，报告违反保证。只改保证时退出 2，成功诊断的目标与调用方固定的 ID 不符。两类失败均无标准输出，没有重绑目标。

交回版的两窗默认、`--all`、`--tables` 共六份输出与仓内基线逐字节一致。下表的重复和必做均按原事件复查。默认隐藏部分候选不影响整窗复核。

| 窗口 | 汇总（总数 / 普通） | 完整候选（重复 / 必做） | 默认展示 | 全窗必做 |
|---|---|---|---|---|
| W01 | A 3/3、B 3/2、C 2/1、D 至 F 各 1/1、G 1/0 | A 2/0、B 1/1 | A | E05、E07、E12 |
| W02 | J 4/3、K 4/2 | J 2/1、K 1/2 | J | E02、E05、E08 |

[宿主测试](../../../scripts/test-agent-review-tables.py)另核对 W02 两次实收输入输出，以及只切换展示时两次调用都不变。若改变终端列间距、列序或成功措辞，现行 Python 读回仍会拒绝。[Rust 库测试](../../../crates/axiom-ir/src/surface/tests/review.rs)以与交回件相同的仓内源码复验类型化交接，含 W01 → W02 → W01 → W03。两条路径分开验收。

<a id="run"></a>

## 复跑与未覆盖项

从仓根重放固定对照。要另做一次独立接手，按[出题指南](../../../crates/axiom-ir/guides/rax.md#repair)使用 `--prepare` 与 `--returned`。前者只创建新目录，后者使用验收方工具和交回源码。默认回归以仓内正确版重建本次修复结果，不计作新的维护者试验。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --example offline_review --locked --offline
bin="${CARGO_TARGET_DIR:-target}/debug/examples"
python3 -B scripts/test-rax-repair.py "$bin/rax"
python3 -B scripts/test-reference-changes.py "$bin/rax" "$bin/offline_review"
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline surface::tests::review::
```

交回件与默认回归均通过。原保证既有 35 份报告对照、[应用基线](../../language-engineering-phase-one.md#baseline)的 5,150 种计数、9 项交接、29 项进程测试、原型示例和 19 项 Rust 复盘测试通过。按[本机验证入口](../../status/current.md#验证入口)复核格式、Clippy 和工作区测试，1,017 项通过，3 项按原标记忽略。

**剩余缺口。** 对这份带条件和两个等式的保证，`run` 没有自动指出 B 行或赋值位置，离线复核也报告缺少可靠的逐行解释。义务定位能帮助缩小范围，仍需手动对照。本题只验一次合成副本修复，验收脚本还要求回到已知 IR 与 P2，未评估其他等价实现、真实工作量或 Agent 收益。未更改公共接口，未迁移 Python，未求解，未增加独立证明。

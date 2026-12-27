---
maintenance: frozen
---

# 前提拒绝的本机定位

2026-12-26，基线 `6dec304`，macOS arm64，Rust 1.97.1，公开合成表。接续[失败等式回指](2026-12-26-source-equality.md)。

**前提拒绝表示这份输入没有进入转换。** 即使另一行单独执行会违反保证，本次也没有检查保证。排练单中，候选 R 只收紧前提，就能排除原件全部 35 组失败输入。审阅实现修正时仍须用原要求检查。

## 读一次现场

在仓根运行[排练单](../../crates/axiom-ir/tests/fixtures/lighting/original.rax)。第一行单独运行会报渐暗时长错误。第二行在峰值之前就结束了。

```sh
lit=crates/axiom-ir/tests/fixtures/lighting
./scripts/rax run "$lit/original.rax" --rows - <<'JSON'
{"cues":[
  {"cue_id":"A","first":"1","peak":"2","last":"5"},
  {"cue_id":"B","first":"1","peak":"4","last":"3"}
]}
JSON
```

退出 2，标准输出为空。标准错误报告前提拒绝、未执行转换、未检查保证。`前提 10:12` 指向整条公式，`失败条件 10:53` 指向 `c.peak <= c.last`，键 B 的左值 4、右值 3 均为输入观测。没有保证、实现或分组前映射的位置。

| 情形 | 显示边界 |
| --- | --- |
| 重复主键、越界、超容量 | 输入拒绝，尚未检查前提 |
| 直接比较为假且来源唯一 | 前提、原始比较、首个失败键及源码顺序下的左右值 |
| 首错重复、否定、分支、查找或受遮盖的字符串字面量 | 只标前提，不显示键和值，不改选其他失败比较 |
| 前提求值故障 | 保留 `fault` 和规范根因，不按条件为假归因 |
| 前提通过后连接零匹配 | 转换求值故障，按实际连接报告，不再称前提拒绝 |

## 位置、执行与观察

- [源码翻译](../../crates/axiom-ir/src/surface/locations.rs)只选单层输入 `forall`。主体须为 `<=`、`==` 或这些比较的正向合取。每条至少一侧直接读取当前行，另一侧可读同行字段、枚举成员或布尔值。字符串字面量沿用遮盖规则。按规范子句找到原位置后，用操作数区间恢复左右值顺序。去重前的重复标记随规范表达式保留，兄弟子句各自判断。
- [本机预览](../../crates/axiom-ir/src/replay/preview/precondition.rs)按规范行序和子句顺序只记录首个失败比较的索引，不重新求值或提前退出。严格求值结束后，须为选中前提的 `false`、所有字段公开且来源唯一，才能复制展示值。检查源码和本次观察摘要，不能把一份观察的键值套到另一份上。
- [P4-B 规则](../query/p4-concrete-target-replay-v0.1.md)保持原样。`false` 仍指公式根，`fault` 指根因。规范观察及其用量固定后才计本机诊断开销，超限不返回部分结果。前提拒绝的 `RowDiagnosis` 仍为 `NotApplicable`，零预算复核没有尝试删行。没有新增 IR、P2 或 Evidence 字段。示例从 `main.rs` 计算生成器声明，驱动变化会改变该摘要，规范字节对照使用同一生成器。
- [离线审阅](../../crates/axiom-ir/guides/offline-review.md)不从 IR 猜测源码区间。公开候选对照分侧列出首个拒绝前提 ID、原因及停止位置，空表也可因独立查找被拒。静态节点标作“转换定义”。非公开输入沿用隐藏规则。

## 复核

[Rust 回归](../../crates/axiom-ir/src/replay/diagnosis/lighting/preconditions.rs)将两条比较反序书写，对键 A、B 的三列分别枚举 0、2、5。729 组输入中 629 组被拒，逐组对照手算结果。另在隔离副本将测试的 `ticks` 扩展为 `[0, 1, 2, 3, 4, 5]`，不改生产路径。46,656 组中 43,520 组拒绝，键、条件及左右值均一致，其余 3,136 组无前提误报。另验身份错配、诊断预算、非公开字段和转义。

[排练单进程回归](../../scripts/test-lighting-review.py)覆盖六版各 216 组单行输入及 19 组定位对照。等价改写逐字节核对 IR 和完整 P2，同一输入下另核对 P4-B 观察摘要和 Python 参考结果。R 在一份原本违反保证的输入上，8 个动态目标都被前提拒绝，未违反与违反均为 0，归因未确定。[订单与连接回归](../../scripts/test-rax-example.py)另验枚举换边、外键查找退回和九份基准原件。

```sh
cargo test -p radishaxiom-ir --lib --locked --offline -- precondition
cargo build -p radishaxiom-ir --locked --offline --example rax --example offline_review
bin="${CARGO_TARGET_DIR:-target}/debug/examples"
python3 -B scripts/test-lighting-review.py "$bin/rax" "$bin/offline_review"
python3 -B scripts/test-rax-example.py "$bin/rax"
```

以上只核对本机合成重放与报告，不涉及真实求解器、独立 Checker、证明或真人体验验收。

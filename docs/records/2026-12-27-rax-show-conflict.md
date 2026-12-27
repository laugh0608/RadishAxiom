---
maintenance: frozen
---

# 仓内表转换的显式规范冲突提示

2026-12-27，macOS arm64，Rust 1.97.1，Python 3.14.5。仓内 [`rax run`](../../crates/axiom-ir/guides/rax.md#show-conflict) 已接入 [上轮试验](2026-12-27-reference-terminal.md)中的显式提示，默认关闭。限公开合成表输入，不扩展纯文本入口、离线 IR 重放、缩减、Evidence 或 Checker。

## 使用与兼容

```sh
trips=crates/axiom-ir/tests/fixtures/trips
./scripts/rax run "$trips/repair.rax" --rows "$trips/conflict.json"
./scripts/rax run "$trips/repair.rax" --show-conflict --rows "$trips/conflict.json"
```

以上两条均已从仓库根目录运行，退出 1，标准输出为空。首错是 [第 19 行检票等式](../../crates/axiom-ir/tests/fixtures/trips/repair.rax)要求 67、实际 65。显式运行保留默认标准错误的全部 814 字节，再追加 388 字节。[输入](../../crates/axiom-ir/tests/fixtures/trips/conflict.json)中 A、B 对 C 的提醒时刻分别要求 67、65。两侧同指第 20 行，通过行键和规范子句分别识别。

| 源码路径之后的参数 | 当次输入与提示 |
| --- | --- |
| `WORLD` 或 `--rows FILE` | 默认运行。行文件传 `-` 可读标准输入 |
| `--show-conflict WORLD` 或 `--show-conflict --rows FILE` | 显式请求提示，标准输入同样适用 |
| `--show-conflict` 或 `--rows --show-conflict` | 按原语法读取同名世界或行文件 |
| `--show-conflict --show-conflict` 或 `--show-conflict --rows --show-conflict` | 显式请求提示并读取同名文件 |

[入口](../../crates/axiom-ir/examples/rax/main.rs)先读取源码并分派入口，仅表转换的 `run` 在输入之前识别一次选项。另验同名源码、错位、多余参数、缺少行文件、主键逆序、纯文本及其他操作。帮助文本同步更新。退出码继续由原执行结果决定，输入、用法、读取和交付错误沿用原错误路径。

## 来源与预算

[终端视图](../../crates/axiom-ir/src/surface/locations/conflict/terminal.rs)调用一次带源码预览。只有显式请求且[内部检查](2026-12-27-reference-internal.md)交付完整行对时，才从同次诊断的剩余额度中计入标题。标题与已计费的正文一起借用，没有独立接收报告、替换观察或追加预算的入口。命令在原错误定位全部输出后才依次写标题和正文。

- 保留原执行首错。缺行时只列规范要求，不虚构已执行的比较。来源歧义只省去对应侧的位置。前提拒绝、求值故障、结构不支持、非公开声明、要求越界或没有冲突时不追加。没有提示不足以认定规范相容。
- 标题含换行共 62 字节，另计一个求值步和 62 个值单元。[库内核验](../../crates/axiom-ir/src/replay/tests/preview_conflict/terminal.rs)覆盖命中、缺行、三项恰限及少一。任一项不足就撤回整段提示，原预览自身超限仍报错。预算核验先于输出，宿主写入失败仍可能留下部分字节。
- 正式程序保持原限额。[进程回归](../../scripts/test-reference-terminal.py)仅在临时副本下调输出限额，使用同一套参数解析和展示实现。五组边界与[试验表](2026-12-27-reference-terminal.md#budget)相同。普通命中从 1843 字节起保留原观察，2230 字节仍只给首错，2231 字节交付完整提示。缺行对应 1842、2229、2230 字节。另验单侧重复、重复查找、长键与转义。
- 生成器身份来自实际入口源码。跨构建按进程输出核对，同一生成器下才比较规范观察字节。提示不参与原诊断身份和删行决定。

## 验收与复跑

本次先保存接入前的示例程序，再以 `--before` 传给进程回归。68 组[独立期望](../../scripts/reference_terminal_cases.py)各走规范世界文件、行文件和标准输入。204 次默认退出码和两条输出流与接入前逐字节一致。显式模式 177 次追加完整提示，27 次保持原样。退出码、标准输出和原标准错误前缀全部一致。常规复跑保留原程序默认输出的汇总摘要，并逐项核对三种输入及预期提示字节，无需旧程序。

```sh
export RUSTUP_TOOLCHAIN=1.97.1-aarch64-apple-darwin
cargo build -p radishaxiom-ir --example rax --example offline_review --locked --offline
bin=${CARGO_TARGET_DIR:-target}/debug/examples
python3 -B scripts/test-reference-terminal.py "$bin/rax"
python3 -B scripts/test-reference-repair.py "$bin/rax" "$bin/offline_review"
python3 -B scripts/test-offline-review.py "$bin/offline_review"
cargo test -p radishaxiom-ir --example rax --locked --offline
cargo test -p radishaxiom-ir --lib --locked --offline -- replay::tests::preview_conflict surface::locations::output_references
```

13 项示例测试、44 项定向测试、既有命令行和纯文本回归均通过。[班次修正回归](../../scripts/test-reference-repair.py)核对六份完整义务集、100 项动态观察、试删与末轮。[离线回归](../../scripts/test-offline-review.py)覆盖十二个候选、144 项义务定位和原缩减路径。按[仓库参数](../status/current.md#验证入口)跑 Rust 全工作区测试，971 项通过、2 项按既有配置忽略。以上是本机合成回归，未执行真实求解或独立证明。

---
maintenance: frozen
status: done
---

# 第四阶段第二项 · 普通构建中的类型化交接与差异

2027-01-01 · 起点 `54faa40` · macOS arm64 · Rust 1.97.1 · Python 3.14.5 · [计划](../../language-engineering-phase-four.md#build) · [ADR 0040](../../adr/0040-typed-application-handoff.md) · [进程内约定](../../typed-table-composition.md)

**普通构建的进程内交接通过合成验收。** [独立示例](../../../crates/axiom-ir/examples/typed_handoff/main.rs)无参数运行，六次双段、一次单段成功，另有四次在第二段执行前拒绝。原 `rax` 命令和 Python 复盘单调用不变。[跨进程放行](../../language-engineering-phase-four.md#application)、宿主保护与页面差异留给第三项。

## 如何取得和核对两张表

1. [普通入口](../../../crates/axiom-ir/src/surface/composition.rs)持有每段自己的编译实例、请求和世界。先固定规范观察，再从同一引擎取表。[原测试入口](../../../crates/axiom-ir/src/surface/tests/review.rs)和普通入口共用[请求核对](../../../crates/axiom-ir/src/surface/handoff.rs)与[取表实现](../../../crates/axiom-ir/src/replay/handoff.rs)。探针、故障注入和测试台账仍限测试构建。
2. [复盘示例](../../../crates/axiom-ir/examples/typed_handoff/windows.rs)按手写的逐事件用途另算各组总数 N 和普通数 O。先比实收三列，成功才提供接收程序和映射。再比实际来源和五列行，接受后才运行第二段。最终逐字核对 O ≥ 2 的全部组、重复 O−1、必做 N−O。独立预期从未用来填充下游。
3. [库测试探针](../../../crates/axiom-ir/src/surface/composition/metering.rs)在汇总和放行时各读到一次引擎进入，终端回调时累计两次。准备、绑定或放行拒绝时止于一次。普通制品没有计数探针。每段成功后在交接之外另编译并各运行两份预览，只用于对照原件和观察，不能为交接供表。
4. [账户用量](../../../crates/axiom-ir/examples/rax/usage.rax)走同一入口的单段分支，核对另一组字段、主键、范围及迁移原件的 IR 和完整 P2。A1 两次合计 10，A2 一次合计 3。

| 普通制品用例 | 实收结果或首个拒绝点 |
|---|---|
| W01 → W02 → W01 → W03 → 空 | A/B → J/K → A/B → K → 空。W02 的 J、K 汇总分别为 4/3、4/2，候选分别为 2/1、1/2 |
| W01 上游改列名，明示 `calls_total → calls` | 上游原件重建，下游仍收到原五列，结果和下游观察均与 W01 相同 |
| 同值交换 calls 和 normal，或改名后沿用旧绑定 | 两例均停在 `Bind`。同型同值不能替代同名或显式改名 |
| 将 minimum 改为 3 | 类型和范围合法，实际策略不同，停在 `Approve` |
| 单事件 A，给 calls 常量 1，将 calls_total 改送 first | 五列字节逐字相同，来源不同，仍停在 `Approve`。只验值会漏掉这次错误 |

[登记模式与失败用例](../../../crates/axiom-ir/src/surface/composition/tests.rs)另验注释改动、身份漂移、拒绝后重跑和改版诊断。对[第一项改版程序的 A、B 两组输入](phase-four-01-application-handoff.md)，只能按实际目标诊断。未违反也不交付，违反时保留实际身份和原因。原请求替换、错接收实例、未用非公开声明、特殊文本、空表错形、不支持的列类型、[范围与改名限制](../../../crates/axiom-ir/src/surface/handoff/mapping/tests.rs)均由库测试覆盖。

## 身份差异

[登记表](../../../contracts/agent-review-handoff/v0.1/profile.json)保留两份程序的完整身份。用原 `rax` 重取字节比登记。下列摘要只列前 12 位，程序核对完整值。P2 取完整义务集，IR 取规范字节，均与 IR 文档 ID 分列。

| 程序 | 源码 | 文档 ID | IR | P2 | 保证 |
|---|---|---|---|---|---|
| tally | d7d4c8d1dad1 | 03b8f51ce1ec | f965468c8185 | 35f55a70f315 | ae38adc2c2c9 |
| select | 6b86662e975c | eadbfb14073b | 2c064b8498e3 | 0f98913f7e54 | 94d6d00aa176 |
| 改名 tally | 9f5c4059407b | 22078b54805f | b418c54ac232 | f37490527f15 | 46ba0a62be43 |
| 账户用量 | 41247c082074 | 1ef9446471f8 | dd7c95e3b1ba | d8da55ae20b2 | ff7a2353f94b |

原预览沿用 `examples/rax/main.rs` 原字节摘要。本次示例按[通信契约的生成器规则](../../../contracts/agent-review-handoff/v0.1/README.md)登记仓根相对路径 `crates/axiom-ir/examples/typed_handoff/` 下的 `main.rs` 和 `windows.rs`，独立重算得到 `sha256:b52b53da134f03304d4ba03255250a9cf45129a62bd83092b0397c05db29d362`。将来辅助进程另行登记。

13 份交接观察与同身份预览逐字相同，用量逐项相同。换回原生成器重新预览，结果字节和规范用量均不变，观察制品摘要变化。重复项合并列出，改名的第二段同 W01。

| 样例 | 世界 | 原预览观察 | 本次观察 |
|---|---|---|---|
| W01 汇总 | 4aa32f33613e | 5e5e54e2984c | deae1b8a9939 |
| W01 候选 | 8280e740f74e | 6d5d7262259a | b4220bcca481 |
| W02 汇总 | 07f9790e52d3 | 9734c8028ac8 | 5933d2569a72 |
| W02 候选 | cc61db96ae4f | c2c71dbf8867 | d46232113d63 |
| W03 汇总 | ddfe3c748c71 | d7c89ebfbed4 | 6e8af2067905 |
| W03 候选 | 489b57cee808 | 8394cca583c4 | 3364ee71843c |
| 空汇总 | bb4d96402c9a | a4d9a32d0210 | 03a0a7d2c1d7 |
| 空候选 | 3e49a7f4ac83 | ca90ee6979ca | 96e28cdcd90a |
| 改名汇总 | 4aa32f33613e | 3147f08fb439 | 862c3e74d8f5 |
| 账户用量 | 78df3bb897b1 | 4e7066b1fd92 | fb974e690815 |

<a id="budget"></a>

## W02 计费差异

下表各列为累计值。[第一阶段](01-typed-handoff.md#budget)在测试内直接读取类型化行，本次另导出两段的紧凑行对象，首段还要计入输入声明与接收方两端检查。编译、调用方自行保留的副本、独立对照、进程和管道流量另计。

| 段 | 资源 | 规范观察 | 原测试含交接 | 普通构建含交接 |
|---|---|---:|---:|---:|
| tally | ValueCells / EvaluationSteps | 13,735 / 2,515 | 13,793 / 2,549 | 13,799 / 2,564 |
| tally | Rows / TypeItems / OutputBytes | 10 / 18 / 1,771 | 14 / 55 / 1,956 | 16 / 84 / 2,049 |
| select | ValueCells / EvaluationSteps | 5,617 / 1,372 | 5,690 / 1,380 | 5,696 / 1,395 |
| select | Rows / TypeItems / OutputBytes | 6 / 22 / 1,755 | 8 / 48 / 1,817 | 10 / 48 / 1,931 |

- 首段取表 40 字节，导出 93，准备时累计 1,904。绑定五列再加 145，从首段剩余预算扣除。第二段取表 62，导出 114。两次导出各另访两行六格，各加 15 步。账户用量单段从 5,783 格、1,268 步、1,767 输出字节增至 5,873 格、1,291 步、1,972 字节。
- [计费测试](../../../crates/axiom-ir/src/surface/composition/metering.rs)在限额位数稳定后重测，按段复验类型项、行、值格、步数、比较、数字工作量、文本和输出字节恰足与少一。另测零预算及整数位数为零。声明预检先限量，规范观察固定后才从剩额扣回。首段类型项 30 与行数 10 同时不足时，先报 `Diagnosis/TypeItems`，只限行数则报 `Diagnosis/Rows`。失败后原限额重跑成功。
- 行输入、导出与接收行分别验 65,536 和 65,537 字节，含转义及多字节文本。100 条事件中普通事件后置 66 条得到重复 65、必做 34。交错 66 条首段止于 `Output/ValueCells`，前置 66 条和全普通止于 `Evaluation/ValueCells`。不能以相同计数推断相同可执行性。

<a id="run"></a>

## 复跑

在仓根使用上述工具链及现有离线依赖。先运行普通制品，再单独跑原宿主和库测试。

```sh
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example typed_handoff --example rax --locked --offline
examples="${CARGO_TARGET_DIR:-target}/debug/examples"
"$examples/typed_handoff"
python3 -B contracts/agent-review-handoff/v0.1/vectors.py
python3 -B scripts/test-agent-review-programs.py "$examples/rax"
python3 -B scripts/test-agent-review-tables.py
python3 -B scripts/test-agent-review.py
python3 -B scripts/test-rax-example.py "$examples/rax"
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- \
  surface::tests::review replay::handoff:: surface::composition:: surface::handoff::mapping::
```

以下核对独立于示例内部的身份计算。

```sh
python3 -B - <<'PY'
from hashlib import sha256
import json, os, subprocess
from pathlib import Path

def digest(data):
    return "sha256:" + sha256(data).hexdigest()

def part(data):
    return len(data).to_bytes(4, "big") + data

root = Path("crates/axiom-ir/examples")
binary = Path(os.environ.get("CARGO_TARGET_DIR") or "target") / "debug/examples"
paths = sorted((root / "typed_handoff").rglob("*.rs"))
assert [p.name for p in paths] == ["main.rs", "windows.rs"]
source = b"".join(part(p.as_posix().encode()) + part(p.read_bytes()) for p in paths)
identity = digest(b"radishaxiom-agent-review-generator-v0.1\0" + source)
log = subprocess.check_output([binary / "typed_handoff"]).decode()
assert log.startswith("本次示例生成器 " + identity + "\n")
assert log.count("同身份预览与本次交接") == 13
profile = json.loads(Path("contracts/agent-review-handoff/v0.1/profile.json").read_bytes())
for name, stage in profile["stages"].items():
    src = root / "rax/review" / (name + ".rax")
    def run(mode):
        return subprocess.check_output([binary / "rax", mode, src])
    assert digest(src.read_bytes()) == stage["source"]
    assert digest(run("ir")) == stage["ir"]
    assert digest(run("obligations")) == stage["p2"]
    manifest = run("check").decode()
    assert stage["document"] in manifest and "contract-guarantee " + stage["target"] in manifest
PY
```

定向 Rust 44 项通过，其中本轮新增 17 项。原程序与 `rax` 回归、9 项宿主表测试和 29 项应用进程测试通过。私有契约的六帧与另一个错误帧只验合成编码。工作区全目标测试在测试配置优化级 1、保留调试断言与溢出检查下通过 1,077 项，原标记忽略 3 项。格式检查与全目标全特性 Clippy 通过。结论限公开合成资料及本次具体运行，不涉及真实数据、外部求解或形式证明。

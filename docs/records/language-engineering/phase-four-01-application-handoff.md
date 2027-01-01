---
maintenance: frozen
status: done
---

# 第四阶段第一项 · 应用级交接的现有路径与反例

2027-01-01 · `8014a21` · macOS arm64 · Rust 1.97.1 · Python 3.14.5 · [设计审查](../../agent-review-typed-handoff-review.md) · [阶段计划](../../language-engineering-phase-four.md#review)

**本次只测迁移前的应用和 Rust 测试内路径。** 在旧驱动的返回处替换同值窗口的结果，驱动无法辨别来源。另一次只改第二段实现，有一组仍返回正确数值，有一组违反保证。两例需要不同的检查。

## 原件与资源

从仓根执行[基线命令](../../language-engineering-phase-four.md#baseline)。[第 39 章对照](../../../scripts/test-agent-review-programs.py)按实际源码核对两段规范 IR、完整 P2 和所有目标。下表列出字节数与保证 ID，均与原件相符。

| 程序 | IR / P2 字节 | 义务 | 保证 |
|---|---:|---:|---|
| tally | 3,455 / 5,274 | 14 | `sha256:ae38adc2c2c9c73535f6f75e970bdd6dfcfbd3313d2ebbaf65cb71df083d7283` |
| select | 5,836 / 5,987 | 16 | `sha256:94d6d00aa1764b98f857bd34883aa98a355140c956d5abc347993f2fe886142c` |

两段程序、第二段与单组展示的 5,150 对计数（完整 4,950、默认 4,851）、9 项宿主交接、29 项应用进程、`rax` 示例和 27 项定向 Rust 测试均通过。含两段各三次纯排版或措辞扰动，旧驱动均拒绝。百条同组仍能区分成功、求值超限和观察构造超限。未运行求解器。

再用以下命令读出 W02 用量。两段原观察摘要前缀仍为 `9734c8028ac8` 和 `c2c71dbf8867`，测试还核对预览与交接的规范观察逐字相等。[原账目](01-typed-handoff.md#budget)里第一段算到绑定完成，第二段算到取表完成，未收跨进程交付费。

```sh
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline -- surface::tests::review::windows_and_required_events --exact --nocapture
```

| 段 | WorldBytes | ValueCells（原观察 → 含交接） | EvaluationSteps | OutputBytes |
|---|---:|---:|---:|---:|
| tally | 2,352 | 13,735 → 13,793 | 2,515 → 2,549 | 1,771 → 1,956 |
| select | 885 | 5,617 → 5,690 | 1,372 → 1,380 | 1,755 → 1,817 |

<a id="cases"></a>

## 两个区分试验

**相同投影，另一窗口。** 记录 [run_tables](../../../scripts/agent_review_tables.py) 的实际调用。W01 两段输入、stdout、stderr 的字节数分别为 `516 / 210 / 163`、`475 / 82 / 163`，W02 为 `348 / 60 / 163`、`145 / 82 / 163`。将 W02 两份内存副本的窗口同时改为 W99，重新核对来源，两段实际调用参数逐字相等。用 W02 两份返回替换 W99 的进程调用，仍得到 J、K 两组的同一结果。这是人为替换，正常路径每窗新起两个进程，未观察到自行串窗。若仅改一份窗口号，来源核对就会拒绝。

**相同表值，另一实现。** 在临时副本中只把映射的重复数改为总次数减一，保留原保证。新保证目标 ID 为 `sha256:e2c3d04ffb3d1de24bf16139eb9ffb8b33c40544a9e9b03e88ead0db4a155e5c`。分别给第二段一行，记录子进程退出码和旧驱动对同一返回的判定。下表以 0 表示读回成功，1、2 取自 `TableError.code`。

| 输入 | 原版及仅在开头加注释 | 改实现后 | 说明 |
|---|---|---|---|
| A，总数 3、普通 3 | 0 / 0 | 0 / 2 | 两版都返回重复 2、必做 0。成功目标与登记不符，宿主拒绝 |
| B，总数 3、普通 2 | 0 / 0 | 1 / 1 | 原版重复 1、必做 1。改版违反本次保证，无行输出。不能因 ID 变化吞掉违反 |

**行体积估算。** 按现有紧凑行编码，取最长短号和三位计数，每种重复 100 行。投影、汇总、绑定输入、候选分别为 4,512、4,613、7,213、5,712 字节。重复键与计数组合仅用于算字节上界，不送入重放。未含新消息头、身份、类型、用量或控制消息，不能据此宣称新通道已满足限额。

<a id="run"></a>

## 复现两例与估算

在上述基线构建后从仓根执行。只用仓内公开合成资料，在内存中替换驱动返回，在临时目录写入单份程序副本。依赖 `8014a21` 的[原读回逻辑](../../../scripts/agent_review_tables.py)。迁移后按原版复跑。

```sh
PYTHONPATH=scripts python3 -B - <<'PY'
from copy import deepcopy
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory
from unittest.mock import patch
import agent_review_tables as t

host = runpy.run_path("scripts/agent-review.py")
invoke = t.invoke
def inspect(stage, data):
    result = invoke(stage, data)
    trace.append((stage, data, result))
    return result

for sample in ["first", "second"]:
    src, received, events = host["read_window"](t.PROGRAMS / sample)
    trace = []
    with patch.object(t, "invoke", side_effect=inspect):
        tables = t.run_tables(src, received, events)
    assert [stage for stage, _, _ in trace] == ["tally", "select"]
    for stage, data, (code, out, err) in trace:
        assert code == 0
        print(sample, stage, len(data), len(out), len(err))

a, b = deepcopy(src), deepcopy(received)
assert a["window"] == b["window"] == "W02"
a["window"] = b["window"] = "W99"
other = host["verify"](a, b)
assert t.project(other) == t.project(events)
with patch.object(t, "invoke", side_effect=[r for _, _, r in trace]) as fake:
    assert t.run_tables(a, b, other) == tables
    assert [c.args for c in fake.call_args_list] == [(s, d) for s, d, _ in trace]
print("W99 accepted injected W02 replies")

original = (t.PROGRAMS / "select.rax").read_text(encoding="utf-8")
before, after = "revisit: g.normal - g.first", "revisit: g.calls - g.first"
assert original.count(before) == 1
with TemporaryDirectory() as d:
    root = Path(d)
    for name, src in [("base", original), ("comment", "// demo\n" + original),
                      ("changed", original.replace(before, after))]:
        (root / "select.rax").write_text(src, encoding="utf-8")
        for key, n in [("A", 3), ("B", 2)]:
            data = t.bind({key: (3, n)})
            with patch.object(t, "PROGRAMS", root):
                actual = t.invoke("select", data)
            rc, raw, err = actual
            with patch.object(t, "invoke", return_value=actual):
                try:
                    t.replay("select", data)
                    code = 0
                except t.TableError as e:
                    code = e.code
            print(name, key, rc, code, err.splitlines()[1].split()[-1].decode(), raw)
            expected = (0, 0) if name != "changed" else ((0, 2) if key == "A" else (1, 1))
            assert (rc, code) == expected

for port, row in (
    ("events", dict(bucket="Z99", eid="E100", ordinary="1")),
    ("summary", dict(bucket="Z99", calls="100", normal="100")),
    ("summary", dict(bucket="Z99", calls="100", normal="100", first="1", minimum="2")),
    ("review", dict(bucket="Z99", protected_count="100", revisit="100"))):
    print(port, len(row), len(t.encode(port,[row]*100)))
PY
```

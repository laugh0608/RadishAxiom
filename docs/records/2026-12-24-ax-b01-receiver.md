---
maintenance: frozen
---

# AX-B01 接收端失败原件保全

2026-12-24，macOS arm64，Rust 1.97.1。主仓从 `4af08ad` 的[监督端修复](2026-12-24-ax-b01-output.md#streams)接续。新增[离线接收器](../../crates/solver-diagnostic-host/src/transport/bootstrap.rs)。仅处理合成字节和内存中的接收事实，未执行真实求解、Linux 系统调用或持久化交付。

**结论。** 收到 N 个正文原字节也不能确认监督端观察到第 N+1 字节。短写时即使残帧已有正文，也只能单独保留。FD2 诊断、FAILURE 类别和接收首错各有不同含义，均不能单独认证求解首因。

<a id="paired"></a>

## 监督与接收对照

在隔离副本沿用 F2 的 [`running_steps` 与完整监督循环](../../crates/solver-bootstrap-linux/src/supervisor_tests.rs)。在[脚本后端](../../crates/solver-bootstrap-linux/src/test_support.rs)核对实际写缓冲区与预期原字节相等后，只复制脚本报告写出的部分。将 FD1 每 113 字节交给预先绑定的接收器，另传 FD2。没有把监督器错误对象、预期尾帧或未写出的字节交给接收器。

stdout 与 stderr 分别运行六例。第 k 字节为 `k % 251`，从零计。先写 N−2 字节，再一次读取 3 字节，监督端确认超限。末帧为 24 字节头、160 字节绑定及 2 字节正文。

| 末帧实写字节 | 接收端 stdout 正文（N = 4,194,304） | 接收端 stderr 正文（N = 65,536） | 另留残帧字节 | 物理结束时的接收错误 |
| ---: | ---: | ---: | ---: | --- |
| 0 | 4,194,302 | 65,534 | 0 | `ControlEof` |
| 1 | 4,194,302 | 65,534 | 1 | `Truncated` |
| 24 | 4,194,302 | 65,534 | 24 | `Truncated` |
| 184 | 4,194,302 | 65,534 | 184 | `Truncated` |
| 185 | 4,194,302 | 65,534 | 185 | `Truncated` |
| 186 | 4,194,304 | 65,536 | 0 | `ControlEof` |

十二例的监督端观察量分别固定为 4,194,305 和 65,537。接收端均未见该流 EOF 或终态，未把多读的一字节计入接收量。原 FD2 诊断保留在独立字段。表中 `ControlEof` 说明帧间断开，不能据此区分尾帧根本没到或已写完后断开。

## 常规回归和边界

- [八项接收测试](../../crates/solver-diagnostic-host/tests/e3_wire/receiver.rs)覆盖 186 字节尾帧的全部 187 个写入长度，每个长度再按逐字节、113 字节和整段输入。另有最大合法帧差一字节、真实额度两流各自 N 与超额声明、错序和五项绑定漂移、错误 READY、提前 FINAL、正文末字节损坏、终态后尾随字节、独立诊断恰限及多一字节。
- [同正文错绑](../../crates/solver-diagnostic-host/tests/bootstrap_start/verification.rs)用原容量 `correct` 与 `wrong-add` 的三对同正文查询，双向六例。按各自启动声明固定请求身份。已收 `sa` 后换另一请求发送 `t\n`，在绑定末尾拒绝，未将其拼成 `sat`。错绑帧只留 184 字节，未检查正文不作本次输出。
- [原 E3 工作流](../../crates/solver-diagnostic-host/tests/common/e3_workflow.rs)仍用 962,642 字节查询。新增按每次 97 字节重放 7 个监督帧，核对 stdout 14,834 字节、stderr 22 字节、两流 EOF、退出与终态声明。原有监督、外层清理和 P4-B 合成重放断言仍独立执行。
- 只保留确认的两流正文、当前未确认的一个帧片段、接收计数及声明和有界诊断。FD2 不带帧绑定，必须由调用方另核来源。没有恢复缺失字节、把未知流改写成完整空流，或增加真实捕获与 P4 之间的转换。[后续审阅](../evidence/ax-b01-delivery-plan.md#acceptance)须判断怎样独立取得同次尝试的完整前缀、观察量和失败顺序。

## 验证

按[本机门禁](../status/current.md#验证入口与本次审阅)运行 fmt、Clippy 和工作区测试，776 项通过、2 项沿用显式导出用例的忽略设置。另跑 `cargo +1.97.1-aarch64-apple-darwin test --workspace --doc --locked --offline`，3 项通过。上述临时联测单独计数。

按[既有导出与检查命令](2026-10-17-solver-f2-validation.md)在不同新目录复建。E3 的 13 件、F1 资源和策略的 4 件、命令的 2 件在本轮改动前后逐件同字节，独立 Python 检查通过。相应 Python 回归分别通过 6、9、5 项。Linux 通道另核 53 项离线来源，输入摘要与[上一批修订](2026-12-24-ax-b01-output.md#sources)一致，仍拒绝 1,747 个截断前缀。这些清单有各自的有限范围，不能认证新增接收器或宿主。

<details>
<summary>复跑十二组两端对照</summary>

在含本次接收器的主仓根目录执行。仅将接收器带到指定基线的临时副本，并在副本中的脚本调用检查后记录返回长度内的字节。两处临时测试改动不进入正式源码清单。脚本不建立虚拟机、不调用求解器。

```bash
set -eu
mkdir -p .tmp
scratch=$(mktemp -d "$PWD/.tmp/ax-b01-paired.XXXXXXXX")
printf 'scratch=%s\n' "$scratch"
git archive 4af08ad65f5917fc8a6cc79dbc5451d5b6e0c8dd | tar -xf - -C "$scratch"
cp crates/solver-diagnostic-host/src/transport.rs "$scratch/crates/solver-diagnostic-host/src/"
mkdir "$scratch/crates/solver-diagnostic-host/src/transport"
cp crates/solver-diagnostic-host/src/transport/bootstrap.rs "$scratch/crates/solver-diagnostic-host/src/transport/"
python3 -B - "$scratch" <<'PY'
from pathlib import Path
import sys
root = Path(sys.argv[1]) / "crates/solver-bootstrap-linux/src"
path = root / "test_support.rs"
text = path.read_text()
for old,new in [
    ("pub(crate) struct Script {", "pub(crate) struct Script {\n    pub out: [Vec<u8>;2],"),
    ("steps: steps.into_iter().collect(),", "out: Default::default(),\n            steps: steps.into_iter().collect(),"),
    ("assert_eq!(actual, data);","assert_eq!(actual, data);\n                if fd==1 || fd==2 { self.out[(fd-1) as usize].extend_from_slice(&actual[..n]); }"),
]:
    assert text.count(old)==1
    text=text.replace(old,new)
path.write_text(text)
PY
cat >> "$scratch/crates/solver-bootstrap-linux/src/supervisor_tests.rs" <<'RS'

#[test]
fn paired_receiver_cuts() {
    use radishaxiom_solver_diagnostic_host::transport::bootstrap::{
        ReceiveError, SimulatedBootstrapReceiver,
    };
    use radishaxiom_solver_supervision_core::wire::Ready;
    for (kind, fd) in [(StreamKind::Stdout, 11), (StreamKind::Stderr, 12)] {
        let n = kind.limit();
        let raw = (0..=n).map(|k| (k % 251) as u8).collect::<Vec<_>>();
        for cut in [0, 1, 24, 184, 185, 186] {
            let mut p = fixture();
            let ready = Ready {
                linux_ready_ns: 1,
                preparation_deadline_ns: p.deadline.until,
                boot_digest: [8; 32],
                namespace_digest: [9; 32],
                configuration_digest: [6; 32],
            };
            let mut rx = SimulatedBootstrapReceiver::new(p.binding.clone(), ready);
            let mut enc = BootstrapEncoder::new(Direction::SupervisorToMac, p.configuration.wire);
            let mut steps = running_steps(&p, &mut enc);
            for part in raw[..n-2].chunks(BOOTSTRAP_CHUNK_LIMIT) {
                let frame = expected_chunk(&p, &mut enc, kind, part);
                let len = frame.len();
                steps.extend([Step::Poll(vec![(fd,READ)]), Step::Read(fd,part.to_vec()),
                    Step::Poll(vec![(1,WRITE)]), Step::Write(1,frame,len)]);
            }
            steps.extend([Step::Poll(vec![(fd,READ)]), Step::Read(fd,raw[n-2..].to_vec())]);
            steps.extend(stop_steps());
            let tail = expected_chunk(&p, &mut enc, kind, &raw[n-2..n]);
            assert_eq!(tail.len(), 186);
            steps.push(Step::Write(1,tail.clone(),cut));
            let diagnostic = b"AXB failure operation=output-limit errno=none\n";
            steps.push(Step::Write(2, diagnostic.to_vec(), diagnostic.len()));
            steps.extend((0..21).map(|_| Step::Scalar(abi::NR_CLOSE, None, 0)));
            p.query.clear();
            let mut linux = Linux::new(Script::new(steps));
            let failure = run(&mut linux,p).err().expect("output limit");
            linux.kernel.done();
            let SupervisorError::OutputLimit(limit) = failure.primary_error else {panic!()};
            assert_eq!(limit.observed_bytes,n as u64+1);
            assert_eq!(limit.forwarded,n-2);
            assert_eq!(&*limit.tail,&raw[n-2..n]);
            for part in linux.kernel.out[0].chunks(113) {rx.push(part).unwrap();}
            let r = rx.finish(Some(&linux.kernel.out[1]));
            let stream = r.streams.stream(kind);
            let kept = if cut == 186 {n} else {n-2};
            assert_eq!(stream.bytes(),&raw[..kept]);
            assert_eq!(stream.observed_bytes(),kept as u64);
            assert!(!stream.exceeded() && !stream.complete());
            assert_eq!(r.fragment,if cut == 186 {&[][..]} else {&tail[..cut]});
            assert_eq!(r.error,Some(ReceiveError::Wire(if cut==0 || cut==186 {
                WireError::ControlEof
            } else {WireError::Truncated})));
            assert_eq!(r.diagnostic.unwrap().bytes,diagnostic);
            println!("{kind:?} cut={cut} observed={} kept={kept} fragment={}",limit.observed_bytes,r.fragment.len());
        }
    }
}
RS
cd "$scratch"
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-solver-bootstrap-linux --lib --locked --offline paired_receiver_cuts -- --nocapture
```

</details>

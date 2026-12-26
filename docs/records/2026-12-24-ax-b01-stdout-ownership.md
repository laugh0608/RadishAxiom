---
maintenance: frozen
---

# AX-B01 重试的 stdout 归属与同摘要多用途

2026-12-24，macOS arm64。主仓从 `3ee9f0f`、RadishAxiomChecker 从 `56ff3fe` 接续。仅在现有 v0.2 模拟材料上核对[尝试归属](../evidence/ax-b01-delivery-plan.md#ownership)。没有启用自动重试、运行真实求解器、变更来源资格或扩大交换容量。

**原始流可复用，调用记录必须分别绑定。** 同一请求、同一目标和同样的输出字节不能代替本次执行的 capture。两次不同 invocation 的 capture 和 observation 均须分开。一个文件缺失时，仍有可能从余下的两条引用确定矛盾。

## 49 组跨仓对照

[合成器](../../crates/axiom-ir/src/evidence_review/backend/tests/review/ownership.rs)沿用原容量 `correct`。九个目标中第一个目标顺序尝试两次，均以 6,000 ms 的 deadline 中止，其余八个目标模拟 `unsat`。前两条执行使用同一请求、不同 invocation，目标的 `unknown / timeout` 列出两条执行。变体重新计算从原件到 Evidence 和批次的身份，重新排序尝试引用，按[七份固定指纹](../../crates/axiom-ir/src/evidence_review/backend/tests/fixtures/owner-fingerprints.json)核对。

每包先测齐全，再保持请求和清单不变，分别移除下表指定文件。A 指首次调用的 capture，B 指重试的 capture，O 指 B 所引用的 observation，S 指两次 capture 共同声明的 stdout 原件。表中“缺件”表示只有证据不足。“拒绝”在文件不全时也保留缺件列表。

| 重试情况 | 齐全 | 缺 S | 缺 O | 缺 B | 缺 A | 缺 S、O | 缺 A、O |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 同一份 1 MiB 前缀，各有自己的观察记录 | 带信任接受 | 缺件 | 缺件 | 缺件 | 缺件 | 缺件 | 缺件 |
| B 指向首次流，O 另指等长不同内容 | 拒绝 | 拒绝 | 缺件 | 缺件 | 拒绝 | 缺件 | 缺件 |
| stdout 同时作为重试的 stderr，65,536 字节 | 带信任接受 | 缺件 | 缺件 | 缺件 | 缺件 | 缺件 | 缺件 |
| 同上，65,537 字节 | 拒绝 | 拒绝 | 拒绝 | 缺件 | 拒绝 | 拒绝 | 拒绝 |
| A 与 B 指向同一份 O | 拒绝 | 拒绝 | 拒绝 | 缺件 | 拒绝 | 拒绝 | 缺件 |
| B 的启动策略也引用 S | 拒绝 | 拒绝 | 拒绝 | 缺件 | 拒绝 | 拒绝 | 拒绝 |
| 中止执行冒用其他目标的 response | 拒绝 | 拒绝 | 拒绝 | 拒绝 | 拒绝 | 拒绝 | 拒绝 |

- **27 例拒绝**，其中 22 例同时列缺件。stderr 超限按 `invalid-state-support` 拒绝，其他归属冲突按 `source-binding-mismatch` 拒绝。**20 例不足**仅列 `artifact-missing`。两类均不重算程序结论。
- **2 例带信任接受**。独立回执分别引用首次和重试的 observation 及同一目标。程序仍为 `inconclusive`。每份回执均核对实际缺件、19 项剩余信任、请求、批次、Evidence、契约和 Checker 身份。
- [主仓](../../crates/axiom-ir/src/evidence_review/backend/source.rs)在缺件时也核对同批次的记录归属和启动材料类型。原先仅报缺失的三个定向反例均复现后修正，分别为共享缺失的 capture、共享缺失的 observation、缺失的 stdout 又充当启动策略。
- 分仓在检查缺件前核对调用记录与中止执行的输出。相对 `56ff3fe`，上表中共用 O 且缺 O、共用 O 且缺 S 和 O、中止执行带 response 且缺 B 三例从不足变为拒绝，缺件列表不变。剔除已校验的 `checker`、`tcb` 后，其余 46 例、[三流 142 例](2026-12-24-ax-b01-stdout.md)和旧四包、十包回执一致。

## 共享 capture 的独立反例

两仓各自测试不同 invocation 共用一个缺失的 capture。另在隔离副本中，以 `owner-shared` 为底包，按 `missing_capture_cannot_belong_to_two_invocations` 将第二次执行和批次的 provenance 同时改指首次 capture，移除失去引用的三份专属记录并重算关联身份。

完整材料在主仓交换核对时已报 `batch-source-mismatch`。单独保留同一清单、省去共用 capture 后，外层已无法检查正文，旧 Checker 只报不足。新 Checker 确认两次调用不可能共用该记录，同时列出这一件缺失文件。此例单列，未混入上表的七份完整包。

<a id="full"></a>

## 4 MiB 前缀与实际交换上限

[本地读回测试](../../crates/axiom-ir/src/evidence_review/backend/tests/review/ownership.rs)使用既有测试预算。首目标两次均模拟 `stdout-limit`，各观察 4,194,305 字节，留存相同的 4,194,304 个 `x`，分别引用自己的记录。解析器只向原件提供方索取一次该摘要。两次尝试仍分别核对，程序保留 `unknown / resource-exhausted` 对应的 `inconclusive`。互换观察记录或把重试前缀兼作 stderr，即使缺流文件仍拒绝。使用交换限额时，在索取该大件前返回 `Limit("artifact bytes")`。这不能证明排在它前面的原件也未读取。

分仓 23 个归属子例中，5 个只在内存中将完整前缀交给来源核对函数。该函数核对引用关系，不提供求解超限的独立归因。实际 CLI 仍执行单件 1 MiB、整批 8 MiB 及请求中更严的限额。

另按[完整前缀计量方法](2026-12-24-ax-b01-stdout.md#budget)在隔离副本中封装 `retries(Run::StdoutLimit)`。同摘要去重后 104 件、9,937,078 字节，超合计 1,548,470 字节。按实测值封装的同一请求分别交付全件、缺 S、缺 B、缺 S 和 B。主仓结果消费均报 `review-input-limit`。分仓均以 1 退出，报告 `resource-limit`，未生成语义回执。原件缺失不减少声明总量。两份隔离对照的原始请求摘要如下。

| 计量材料 | request 原始 SHA-256 |
| --- | --- |
| 共用缺失的 capture | `34072bf01c91d70177041443987e5eb6dda62691fbeea1c07b049afbceaf8124` |
| 两次共用完整前缀 | `15024cfee865801a256fe79b334ca28fc227b68609da2dd56308bb74acc8bbac` |

## 验证与复跑

- 主仓按[本机门禁](../status/current.md#验证入口与本次审阅)执行 Rust 1.97.1 格式、Clippy 与工作区测试，784 项通过、2 项按原设置忽略。另有 3 项文档测试、30 项 Python 交换测试和 6 项回执测试。旧四包、十包对照 60 份机器文件一致。
- 分仓 `56ff3fe` 按干净候选去掉五份未入库的 IDE 清单项，保留此前治理提交引入的两份体量检查文件。本次在该基线上只改下列四份输入及对应清单。746 项逐项核对，清单 195,120 字节。Go 1.26.7 仓库检查、全量测试、vet、源码身份、模块闭包及 gofmt 通过，含输出来源 106 个子例。测试程序为 `0.1-test`。
- 在另一份分仓副本按下列命令复跑，35 个输入包逐文件一致。两次分别核对源码与程序身份后，191 份回执除 `checker` 和 `tcb` 外逐项一致。独立证明数为 0。

<details>
<summary>复跑固定的 49 例、三流历史对照和两仓内部归属测试</summary>

在含本批改动的主仓根目录运行。相邻分仓须保留同批候选，Go 可执行文件与 GOROOT 须对应锁定版本。只对新建的干净副本生成清单。[导出检查](../../scripts/check-evidence-stdin-exchange.py)和[回执核对](../../scripts/test-evidence-stdin-exchange.py)沿用原有交换限额。上面单列的两份隔离材料未加入常规导出。

```bash
set -eu
mkdir -p .tmp
w=$(mktemp -d "$PWD/.tmp/ax-b01-ownership.XXXXXXXX")
export w
export GOENV=off GOWORK=off GOTOOLCHAIN=local CGO_ENABLED=0 GOPROXY=off GOSUMDB=off
export GOCACHE="$w/cache" TMPDIR="$w/tmp" RADISHAXIOM_UPDATE_SOURCE_IDENTITY=0
export CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true
mkdir "$TMPDIR"
parent="$PWD/../RadishAxiomChecker"
git clone --quiet --local --no-hardlinks --revision=56ff3fe7c3db0669530403b22126ca3628ec326f "$parent" "$w/next"
for f in internal/bundle/v02_source.go internal/bundle/v02_output_test.go \
         docs/status/current.md docs/checker-exchange-v0.2-review.md
do
  cp "$parent/$f" "$w/next/$f"
done
(
  cd "$w/next"
  test "$(go env GOVERSION)" = go1.26.7
  ./scripts/update-source-identity.sh
  echo '668ac60ad6a88f822b4de57faaa7d0eb2d05c1591de6b77eb8468edf8c86dbc6  source-identity/checker-source-v0.1.jcs' | shasum -a 256 -c -
  ./scripts/check-source-identity.sh
  go test -count=1 -run '^TestV02StdoutOwnership$' ./internal/bundle
  go test -c -o "$w/next.test" ./internal/checkercli
)
rust=+1.97.1-aarch64-apple-darwin
AXIOM_OWNER_REVIEW_EXPORT="$w/packets" AXIOM_STDOUT_REVIEW_EXPORT="$w/packets" \
AXIOM_STDERR_REVIEW_EXPORT="$w/packets" AXIOM_STDIN_REVIEW_EXPORT="$w/packets" \
  cargo "$rust" test -p radishaxiom-ir --lib --locked --offline evidence_review::backend::tests::review::
for s in ownership stdout stderr stdin; do
  flag="--$s"
  if [ "$s" = stdin ]; then flag=""; fi
  python3 -I -B scripts/test-evidence-stdin-exchange.py $flag --packets "$w/packets" \
    --checker-root "$w/next" --checker-test "$w/next.test" --results "$w/$s"
done
```

</details>

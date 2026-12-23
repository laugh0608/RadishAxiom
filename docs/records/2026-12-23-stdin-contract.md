---
maintenance: frozen
---

# AX-B01 输入前缀与缺件的跨仓回归

2026-12-23，macOS arm64。主仓从 `28dfc44` 接续[分歧复现](2026-12-23-ax-b01-stdin.md)，Checker 从 `36ffaed` 接续。两仓候选按[发送中止契约](../evidence/ax-b01-stdin-v0.2.md)复核同一批合成包。经确认的正确短前缀可保留超时。未运行真实求解器、虚拟机或产品载荷。

## 对照结果

使用原容量 `AX-B01 correct`、9 次合成求解。首个目标的请求仍含 273,742 字节完整查询，首个事件为 6,000 ms 的 `deadline`，观察耗时 6,001 ms。其余八次为模拟 `unsat`。对照[原四包](../../crates/axiom-ir/src/evidence_review/backend/tests/fixtures/stdin-fingerprints.json)与[新增四包](../../crates/axiom-ir/src/evidence_review/backend/tests/fixtures/stdin-boundary-fingerprints.json)，另从其中三包分别略去已登记的前缀或完整查询文件，共 14 例。

| 输入 | 例数 | Rust | Go 回执 |
| --- | ---: | --- | --- |
| 完整发送、32 字节正确前缀、实测零字节、全量写完未确认 EOF | 4 | 保留 `unknown / timeout`，程序结论 `inconclusive` | `accepted-with-trust`，每包 22 项检查，含目标与观察原件的超时支持 |
| 第 32 字节翻转一位、短输入误标完整、已启动却标缺席、以 `captured-source` 代替流 | 4 | 来源或原件描述无效 | `rejected / source-binding-mismatch` |
| 有效短前缀包缺一件 | 2 | `MissingArtifact`，指向实际缺件 | `incomplete / artifact-missing` |
| 误标完整或原件类型错误，同时缺一件 | 4 | 已有描述足以拒绝 | `rejected`，同时保留 `source-binding-mismatch` 与 `artifact-missing` |

14 份回执均保留 18 项信任。拒绝或缺件时未重算结论。[Rust 用例](../../crates/axiom-ir/src/evidence_review/backend/tests/review/stdin.rs)另查未确认 EOF 却声称正常完成、旧入口行为，以及先缺件后出现错误摘要的处理。Go 还核对事件顺序、退出与清理形状、请求配置及工具绑定。测试进程通过分仓已有 `TestCLIProcessHelper` 调用 `check-v0.2`，校验测试文件和源码摘要，版本为 `0.1-test`。本轮不引入分仓对主仓实现的依赖。

## 兼容与身份

- 在分仓干净副本只重建源码清单。原 741 项中五项更新，另加核验和测试两个 Go 文件，总计 743 项。逐文件复核路径、类型、模式、长度及 SHA-256。新清单 194,577 字节，摘要见下方命令。保留原分仓工作目录中的本机 IDE 文件，未纳入清单。第二份干净副本仅重放本批八个文件，六项门禁及跨仓对照通过。
- Rust 1.97.1 工作区格式与 Clippy 通过，765 项测试通过，2 项显式导出测试按原设置忽略。缺少完整查询时仍核对其描述符与请求中的长度。重复导出的八包及同一测试程序生成的 14 份回执逐字节一致。[旧四包和十包](../evidence/evidence-v0.2-independent-check-review.md)重建后，生成器 `--check --packet-dir` 与 `--handoff-dir` 对照 60 份固定文件一致。
- Python 交换检查 30 项、回执测试 6 项通过。另将期望的源码、二进制和版本分别换错，三例均报 `checker-identity`。将完整、空前缀、错前缀三份回执分别交给正确短前缀包，均报 `request-binding-mismatch`。
- 原 14 个交换包分别交给 `36ffaed` 与当前候选的测试进程。各自核对源码与可执行文件摘要，再对照除 `checker`、`tcb` 身份字段外的完整回执，全部相同。原十包仍为 7 个带信任接受、2 个拒绝、1 个不足。旧四包在原预算下为 1 个带信任接受、3 个不足。未重跑历史 32 个变体。

## 离线复跑

在含本批差异的主仓根目录执行。相邻分仓保留本次八个候选文件。要求 Go 1.26.7、指定 Rust 工具链与支持 `clone --revision` 的 Git。使用[导出检查](../../scripts/check-evidence-stdin-exchange.py)和[跨仓测试](../../scripts/test-evidence-stdin-exchange.py)，只向新建的任务目录写入测试材料与回执。生产包授权不得来自包内附带的摘要。

```sh
set -eu
mkdir -p .tmp
work=$(mktemp -d "$PWD/.tmp/ax-b01-stdin-check.XXXXXXXX")
parent="$PWD/../RadishAxiomChecker"
checked="$work/checker"
rev=36ffaeda91a1923de1422ef498d4d09a82bdbd32
git -c advice.detachedHead=false clone --quiet --local --no-hardlinks --revision="$rev" "$parent" "$checked"
for file in internal/bundle/v02_source.go internal/bundle/v02_history.go internal/bundle/v02_replay.go \
            internal/bundle/v02_stdin.go internal/bundle/v02_stdin_test.go \
            docs/checker-exchange-v0.2-review.md docs/status/current.md source-identity/checker-source-v0.1.jcs; do
  cp "$parent/$file" "$checked/$file"
done
export GOTOOLCHAIN=local CGO_ENABLED=0 GOPROXY=off GOSUMDB=off GOWORK=off GOENV=off
export GOCACHE="$work/cache" TMPDIR="$work/tmp" RADISHAXIOM_UPDATE_SOURCE_IDENTITY=0
mkdir "$TMPDIR"
(
  cd "$checked"
  test "$(go env GOVERSION)" = go1.26.7
  echo '430ab35fbdd7efbd8cea8be650b59af8a453536cac6d0ee474934200dc1dd0f8  source-identity/checker-source-v0.1.jcs' | shasum -a 256 -c -
  ./scripts/check-repo.sh
  go test -count=1 ./...
  go vet ./...
  ./scripts/check-source-identity.sh
  ./scripts/check-module-closure.sh
  gofmt -l . > "$work/format.log"
  test ! -s "$work/format.log"
  go test -c -o "$work/checkercli.test" ./internal/checkercli
)
export CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true
AXIOM_STDIN_REVIEW_EXPORT="$work/packets" cargo +1.97.1-aarch64-apple-darwin test \
  -p radishaxiom-ir evidence_review::backend::tests::review::stdin:: --lib --locked --offline
python3 -I -B scripts/test-evidence-stdin-exchange.py --packets "$work/packets" \
  --checker-root "$checked" --checker-test "$work/checkercli.test" --results "$work/results"
```

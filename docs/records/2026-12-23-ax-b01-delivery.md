---
maintenance: frozen
---

# AX-B01 第一出口的原件交付与复核预算

2026-12-23，macOS arm64。供 Evidence 与 Checker 维护者审阅[真实来源接入方案](2026-12-23-checker-source.md#source-review)。以主仓 `84c44a4` 和 RadishAxiomChecker `36ffaed` 为基线。后者在干净副本通过[六项分仓门禁](2026-12-23-checker-source.md#分仓源码身份)，源码清单 741 项，未改已登记制品。

**现行 v0.2 不能覆盖首题所有需保留的执行历史。** 一条超限 stdout 的必留前缀加九份查询已超出总额。即使大件仅需核对摘要，完整 `sat` 输出的模型重建另有内存约束。本次只做离线清点、边界测试和方案审阅，未改变协议、限额或信任，未执行求解器。新候选包的实际大小仍未知。

## 14 份合成包的读取结果

用主仓既有导出入口复建 [4 份重放](../evidence/evidence-v0.2-machine-contract/independent-check-v0.2/packet-fingerprints.json)、[3 份结构化样例](../evidence/evidence-v0.2-machine-contract/backend-structured-fingerprints.json)和 [7 份交接](../evidence/evidence-v0.2-machine-contract/independent-check-v0.2/handoff-fingerprints.json)。独立固定三份索引的原始摘要、审阅契约及各包 request、batch 和 Evidence 身份，不从导出目录取授权。分仓 `InspectV02` 读回 14 份，登记原件均齐全，字节、件数和摘要计费均吻合。这里包括负例，只检查读取，未据此判定来源、语义或证明状态。

下表列代表包。按清单中唯一内容摘要计费，执行次数按历史逐项计。摘要块列只计本次制品读取，每件按 65,536 字节向上取整，空件计零。

| 样例 | solve / replay | 不同查询 | 件数 | 合计字节 | 最大单件 | 摘要块 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| attestation | 9 / 0 | 9 | 101 | 5,738,838 | 960,250 | 174 |
| correct | 9 / 9 | 9 | 132 | 5,843,966 | 960,250 | 206 |
| wrong-drop-zero | 9 / 9 | 9 | 132 | 5,883,809 | 962,850 | 206 |
| model-world-limit | 1 / 1 | 1 | 42 | 143,995 | 34,181 | 41 |
| timeout-then-attestation | 2 / 0 | 1 | 40 | 122,797 | 34,181 | 39 |
| last-compatible-attestation | 12 / 0 | 9 | 111 | 5,757,089 | 960,250 | 185 |

分仓 `internal/bundle/v02.go` 与 `verify.go` 对单件和合计分别取请求限额与 1 MiB、8 MiB 的较小值。先累计声明长度，缺件仍占额度。14 份样例的有效限额恰等于各自的最大件和合计，不能沿用原请求追加材料。`attestation` 距硬上限尚有 2,649,770 字节，原请求可追加 **0** 字节。另读的 `request.jcs` 与 `manifest.jcs` 分别为 1,072、20,517 字节，各受 64 KiB、1 MiB 限制，不计入表中登记总额。

### 从 attestation 拆分原件

| 组别 | 件数 | 合计字节 | 计量依据 |
| --- | ---: | ---: | --- |
| 查询、请求、符号、布局 | 36 | 5,513,081 | 各 9 件，依次为 4,738,302、28,818、736,097、9,864 字节。请求身份与[上一轮示例](2026-12-23-checker-source.md#先检查交换容量)不同 |
| 捕获、观察、来源、响应和流 | 38 | 24,363 | 前四类各 9 件，依次为 12,105、7,659、309、4,284 字节。两件去重后的流共 6 字节，含空流 |
| 启动材料 | 8 | 194 | 九次共用一组。acceptance 35、archive 37、cli 27、dependencies 22、host 14、policy 16、qualification 23、supervisor 20 |
| 其余 | 19 | 201,200 | 含 Evidence、批次、IR、义务、结构材料、生成器与规则 |

合成工具占用很小，真实交付不能套用这些数值。[旧 ZIP 与 CLI](cvc5-linux-arm64-preparation-2026-10-17/static-inspection.json)分别为 41,650,395、27,115,880 字节，单件均超限，旧候选未接受。[无 Poly 候选](solver-cvc5-no-poly-2026-11-22/candidate-inputs.json)的四份源码归档合计 12,739,306 字节，属于构建输入。C1 的[限定输入接受](2026-11-22-cvc5-no-poly-c1-acceptance.md)不能给出成品尺寸。新归档、CLI、监督器、资格原件、实际捕获和重试次数仍待实测。共用原件可去重，失败、重试和对应重放仍逐次保留。

<a id="boundaries"></a>

## 两种独立的边界

1. **超限后中止。** [捕获读回](../../crates/axiom-ir/src/evidence_review/backend/source.rs)要求 stdout 观察量超过 4 MiB 时保留恰好 4,194,304 字节的前缀，并记录超限。若历史同时保留九份查询和这份独立的前缀原件，仅这十件就有 `4,738,302 + 4,194,304 = 8,932,606` 字节，超过 8 MiB **543,998 字节**。本次调用分仓 `readBlobs` 时不设更低的请求限额，整件前缀触发单件拒绝。模拟分块时给四个不同摘要各声明 1 MiB，第四件触发总额拒绝。两次均在报告缺件前返回 `resource-limit`。分块仅用于计量对照，现有协议不接受这种替换。
2. **完整输出进入模型重建。** 分仓 `internal/bundle/v02_model.go` 的 `rebuildAXModel` 计入 `16 × (符号 + 布局 + stdout + 额外输入) + 查询` 字节，正常复核另含候选和世界。取重放包 `correct` 的九组输入，假设完整 stdout 恰为 4 MiB，令额外输入为零，九个逻辑内存下界为 **68,249,747 至 70,322,762 字节**。用样例请求配置并激活 `resourcebudget.Ledger`，同一所有者在 67,108,864 字节处可登记，替换为各下界均触发资源拒绝。这是公式代入和计费测试，未构造对应有效模型，未测实际峰值。中止前缀不进入此计算。

两项分别说明交付总量和语义复核的约束。它们不能预测某次真实求解的输出。样例 Checker 请求的 64 MiB / 5 s 与[求解进程](../../crates/axiom-ir/src/solver.rs)的 128 MiB / 6 s 分开核算。

<a id="raw-review"></a>

## 大件原件如何独立复核

[主仓读取器](../../crates/axiom-ir/src/evidence_review.rs)按单件与合计预检并借用完整字节。分仓 v0.2 的 `readRegular` 读入整件，`Blobs` 保留原字节。仅改分仓读法不能解决两端的容量约束。

另测分仓旧路径 `internal/bundle/verify.go` 的 `digestRegular`。三份用零填充的临时文件分别为 4,194,304、27,115,880、41,650,395 字节，摘要与预先固定的零流摘要相同，计费 64、414、636 块。声明长度各偏差一字节均报 `length-mismatch`，等长改写后摘要变化。只借用了历史长度，未读取真实工具。这一函数检查普通文件与打开前后身份，至多读取声明长度加一字节，成功读完才计摘要块。它没有证明原件不可变、读取中能按时终止或 v0.2 可交付大件。

### 供下一轮审定的方案

保留现有 `simulation` 入口及负例。建议对真实来源另审版本化的有界交付方式，先列明以下条件，再决定是否实施。

- **先核身份和授权。** 在生产者之外固定请求、批次、获准契约和工具资格。由接收方在只读交付集合中按摘要定位原件，逐件核对角色、格式、长度与完整摘要。拒绝任意路径、链接、额外文件和包内自填授权，不在线补取。缺件不得宣称完整。大件移到包外也要纳入同一清单和交付预算。
- **按用途处理原件。** 只需身份比对的归档或可执行文件可按块读取并独立计算摘要，资格、来源和执行事实仍须另核。需要解析、重放或重建的查询、符号、布局、捕获、模型和世界必须能从同一不可变快照取得完整所需字节。多角色共用时满足全部要求。前缀保留长度、实际观察量和中止原因，不能冒充完整输出。
- **先算上限，再读原件。** 分列头部、单件、唯一摘要总量、件数和执行历史上限。另计实际读取、重读、摘要块、语义步数和重建内存，逐块检查期限，外层独立限制内存与时间。遇超限停止并保留诊断，不删历史或缩短前缀。分块、去重和流式读取都不能豁免总量。
- **跨仓验收。** 用同一批原件核对每个执行和父执行、原始及文档域摘要、逐义务支持和剩余信任。先复现[部分 stdin 发送后中止的差异](2026-12-23-checker-source.md#source-review)。再覆盖恰限及超一字节、声明溢出、同长替换、读取中变化或超时、缺件、重复角色、历史删改、假冒真实来源与完整模型超预算。无法独立复核时保留具体失败或缺口，不升级五态。

本轮未批准新接口、真实来源、预算调整或执行。第一出口仍缺九项实际结果、四项结构支持与实际结果共同装配的完整 Evidence，以及同摘要独立复核。G0 暂停，C3 受阻，P6 关闭。

## 离线复跑

在主仓根目录运行，使用上述基线和本文，分仓位于相邻目录并包含指定提交。使用预置 Rust 1.97.1、Go 1.26.7 和支持 `clone --revision` 的 Git，导出目录每次新建。分仓副本和 Go 测试源码分开，先查源码身份，再通过 overlay 加载下方自编测试。本次按下列命令复跑，主仓 33 项通过，交换审阅 60 个文件一致，分仓 14 个读取子例和 3 个流式摘要子例通过。测试不向正式清单添加条目。

```sh
set -eu
record="$PWD/docs/records/2026-12-23-ax-b01-delivery.md"
mkdir -p .tmp
work=$(mktemp -d "$PWD/.tmp/ax-b01-delivery.XXXXXXXX")
probe=$(mktemp -d)
rev=36ffaeda91a1923de1422ef498d4d09a82bdbd32
git clone --quiet --local --no-hardlinks --revision="$rev" ../RadishAxiomChecker "$probe/checker"
test "$(git -C "$probe/checker" rev-parse HEAD)" = "$rev"
export GOENV=off GOWORK=off GOTOOLCHAIN=local GOPROXY=off CGO_ENABLED=0
test "$(go env GOVERSION)" = go1.26.7
(cd "$probe/checker" && ./scripts/check-source-identity.sh)
export AX_FIXTURES="$PWD/docs/evidence/evidence-v0.2-machine-contract" AX_EXPORT="$work"
export CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true
AXIOM_EXCHANGE_REVIEW_EXPORT="$work/replay" AXIOM_HANDOFF_REVIEW_EXPORT="$work/handoff" \
  cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir evidence_review::backend::tests:: --lib --locked --offline
python3 -I -B scripts/generate-evidence-exchange-review.py --check --packet-dir "$work/replay" --handoff-dir "$work/handoff"
python3 -B - "$probe" "$record" <<'PY'
import json, pathlib, re, sys
root, record = map(pathlib.Path, sys.argv[1:])
code, = re.findall(r"^`{3}go\n(.*?)^`{3}$", record.read_text(), re.M | re.S)
target = root / "checker/internal/bundle/ax_delivery_test.go"
assert not target.exists()
src = root / "delivery_test.go"
src.write_text(code)
(root / "overlay.json").write_text(json.dumps({"Replace": {str(target): str(src)}}))
PY
cd "$probe/checker"
go test -count=1 -overlay="$probe/overlay.json" -v -run '^TestDelivery(Inventory|Digest)$' ./internal/bundle
test -z "$(git status --porcelain)"
```

```go
package bundle

import (
	"encoding/json"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"testing"
	"time"

	"radishaxiom.dev/independent-checker-go/internal/protocol"
	"radishaxiom.dev/independent-checker-go/internal/rejection"
	"radishaxiom.dev/independent-checker-go/internal/resourcebudget"
)

func deliveryPin(t *testing.T, s string) protocol.Digest {
	t.Helper()
	id, err := protocol.ParseDigest(s)
	if err != nil {
		t.Fatal(err)
	}
	return id
}

func deliverySize(t *testing.T, s string) uint64 {
	t.Helper()
	n, err := strconv.ParseUint(s, 10, 64)
	if err != nil {
		t.Fatal(err)
	}
	return n
}

func TestDeliveryInventory(t *testing.T) {
	root, exports := os.Getenv("AX_FIXTURES"), os.Getenv("AX_EXPORT")
	if !filepath.IsAbs(root) || !filepath.IsAbs(exports) {
		t.Fatal("absolute fixture and export roots required")
	}
	const sub = "independent-check-v0.2/"
	contract := deliveryPin(t, "sha256:b060d887493f3d7999ad0aeb0464e669b0bd57ef445106bafe5d2b0dc1bd9317")
	for _, src := range []struct {
		path, dir, sha string
		count          int
	}{
		{sub + "packet-fingerprints.json", "replay", "f57e0083e1dab0592bc305aedafd9e5adb744f543a1144a0588f4457fa0eabd5", 4},
		{"backend-structured-fingerprints.json", "handoff", "e9e6f1921cf8a4a3d86dd2b78d847d0dc4d49fa4a33ff27af70635fe44e246b9", 3},
		{sub + "handoff-fingerprints.json", "handoff", "4b4b5bb3c49697ccb67e1781470774511db0a979d5887f29735c402ae41b35f7", 7},
	} {
		data, _, err := readRegular(filepath.Join(root, src.path), 64<<10)
		if err != nil || digestBytes(data) != deliveryPin(t, "sha256:"+src.sha) {
			t.Fatal("fixture index differs", src.path, err)
		}
		var pins map[string]map[string]string
		if err := json.Unmarshal(data, &pins); err != nil || len(pins) != src.count {
			t.Fatal(src.path, err)
		}
		var names []string
		for n := range pins {
			names = append(names, n)
		}
		slices.Sort(names)
		for _, name := range names {
			t.Run(name, func(t *testing.T) {
				p := pins[name]
				batch := deliveryPin(t, p["batch_raw"])
				ledger := resourcebudget.New(time.Now)
				dir := filepath.Join(exports, src.dir, name, "bundle")
				in, err := InspectV02(dir, V02Pins{Request: deliveryPin(t, p["request_raw"]), Batch: &batch, ReviewContract: contract}, ledger)
				if err != nil || len(in.Findings)+len(in.Missing) != 0 || in.Request.Evidence != deliveryPin(t, p["evidence_raw"]) || uint64(len(in.Blobs)) != deliverySize(t, p["artifact_count"]) {
					t.Fatal("bundle inventory", err)
				}
				var total, peak, blocks uint64
				groups := map[string]uint64{}
				var queries []protocol.Artifact
				for _, a := range in.Manifest.Artifacts {
					n := a.ByteLength
					total += n
					peak = max(peak, n)
					blocks += (n + 65535) / 65536
					groups[a.Format] += n
					if a.Format == "axiom-smtlib2-qf-uflia-query0.3" {
						queries = append(queries, a)
					}
				}
				snap := ledger.Snapshot()
				if total != deliverySize(t, p["bundle_bytes"]) || total != snap.BundleBytes || blocks != snap.DigestBlocks || total != minLimit(in.Request, "bundle-bytes", candidateBundleBytes) || peak != minLimit(in.Request, "artifact-bytes", hardArtifactBytes) {
					t.Fatal("budget drift", snap, total, peak, blocks)
				}
				var hist batchV02
				if err := json.Unmarshal(in.Blobs[batch], &hist); err != nil {
					t.Fatal(err)
				}
				var solves, replays int
				for _, row := range hist.Executions {
					if row.Upstream.Kind == "none" {
						solves++
					} else if row.Upstream.Kind == "solve" {
						replays++
					} else {
						t.Fatal("upstream")
					}
				}
				t.Logf("artifacts=%d bytes=%d peak=%d digest_blocks=%d solves=%d replays=%d queries=%d", len(in.Blobs), total, peak, blocks, solves, replays, len(queries))
				if name == "correct" {
					probeDeliveryMemory(t, in, hist)
				}
				if name == "attestation" {
					t.Log("unique bytes per format", groups)
					if len(queries) != 9 || groups["axiom-smtlib2-qf-uflia-query0.3"] != 4738302 {
						t.Fatal("query inventory")
					}
					probeDeliveryLaunch(t, in, hist)
					probeDeliveryPrefix(t, queries)
				}
			})
		}
	}
}

func probeDeliveryLaunch(t *testing.T, in V02Inspection, hist batchV02) {
	var launch map[string]string
	if len(hist.Executions) != 9 {
		t.Fatal("attestation count")
	}
	for _, row := range hist.Executions {
		var c solveSourceV02
		if err := json.Unmarshal(in.Blobs[deliveryPin(t, row.Provenance)], &c); err != nil {
			t.Fatal(err)
		}
		if len(c.Launch) != 8 || launch != nil && !maps.Equal(launch, c.Launch) {
			t.Fatal("launch drift")
		}
		launch = c.Launch
	}
	sizes := map[string]int{}
	for role, id := range launch {
		sizes[role] = len(in.Blobs[deliveryPin(t, id)])
	}
	want := map[string]int{"acceptance": 35, "archive": 37, "cli": 27, "dependencies": 22, "host": 14, "policy": 16, "qualification": 23, "supervisor": 20}
	if !maps.Equal(sizes, want) {
		t.Fatal(sizes)
	}
	t.Log("launch bytes", sizes)
}

func probeDeliveryMemory(t *testing.T, in V02Inspection, hist batchV02) {
	limits := resourceLimits(in.Request)
	if limits.WorkingMemory != 64<<20 || limits.WallClockMillis != 5000 {
		t.Fatal(limits)
	}
	size := func(pin string) uint64 {
		data, ok := in.Blobs[deliveryPin(t, pin)]
		if !ok {
			t.Fatal("missing input", pin)
		}
		return uint64(len(data))
	}
	var floors []uint64
	for _, row := range hist.Executions {
		if row.Upstream.Kind != "none" {
			continue
		}
		var r solverRequestV02
		if err := json.Unmarshal(in.Blobs[deliveryPin(t, row.Request)], &r); err != nil {
			t.Fatal(err)
		}
		// Model a complete 4 MiB stdout. Omit candidate and world for a lower bound.
		floor := 16*(size(r.Symbols)+size(r.Layout)+(4<<20)) + size(r.Query.RawDigest)
		floors = append(floors, floor)
		l := resourcebudget.New(time.Now)
		if err := l.Configure(limits); err != nil {
			t.Fatal(err)
		}
		if err := l.Activate(); err != nil {
			t.Fatal(err)
		}
		if err := l.AcquireLogical("sample", limits.WorkingMemory); err != nil {
			t.Fatal(err)
		}
		err := l.AcquireLogical("sample", floor)
		if code, _ := rejection.CodeOf(err); code != rejection.ResourceLimit || floor <= limits.WorkingMemory || l.Snapshot().WorkingMemory != floor {
			t.Fatal("expected memory limit", floor, err)
		}
	}
	if len(floors) != 9 {
		t.Fatal(floors)
	}
	t.Log("modeled scratch range", slices.Min(floors), slices.Max(floors))
}

// The split case is arithmetic only. It never represents a valid capture.
func probeDeliveryPrefix(t *testing.T, queries []protocol.Artifact) {
	if hardArtifactBytes != 1<<20 || candidateBundleBytes != 8<<20 {
		t.Fatal("reader caps changed")
	}
	root := t.TempDir()
	if err := os.MkdirAll(filepath.Join(root, "blobs", "sha256"), 0700); err != nil {
		t.Fatal(err)
	}
	for _, pieces := range []int{1, 4} {
		var in V02Inspection
		in.Manifest.Artifacts = slices.Clone(queries)
		for i := 0; i < pieces; i++ {
			in.Manifest.Artifacts = append(in.Manifest.Artifacts, protocol.Artifact{ContentDigest: digestBytes([]byte{byte(i)}), ByteLength: (4 << 20) / uint64(pieces)})
		}
		l := resourcebudget.New(time.Now)
		err := in.readBlobs(root, l)
		code, ok := rejection.CodeOf(err)
		charged := uint64(4738302)
		if pieces == 4 {
			charged += 3 << 20
		}
		if !ok || code != rejection.ResourceLimit || len(in.Missing) != 0 || l.Snapshot().BundleBytes != charged {
			t.Fatal("expected size rejection before blob reads", pieces, err)
		}
	}
}

func TestDeliveryDigest(t *testing.T) {
	for _, c := range []struct {
		n      uint64
		digest string
	}{
		{4194304, "bb9f8df61474d25e71fa00722318cd387396ca1736605e1248821cc0de3d3af8"},
		{27115880, "701392838fc68efbb217f2fb9e5f43c3710eba94f1807b8a0b7a43ec9a09d7c1"},
		{41650395, "bb57da747eef3fc431a8d380b87676dc705dacfc741ae8e24fd924847981eef5"},
	} {
		t.Run(strconv.FormatUint(c.n, 10), func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "zeros")
			f, err := os.Create(path)
			if err != nil {
				t.Fatal(err)
			}
			if err = f.Truncate(int64(c.n)); err != nil {
				t.Fatal(err)
			}
			if err = f.Close(); err != nil {
				t.Fatal(err)
			}
			ledger := resourcebudget.New(time.Now)
			id, err := digestRegular(path, c.n, ledger)
			if err != nil || id != deliveryPin(t, "sha256:"+c.digest) || ledger.Snapshot().DigestBlocks != (c.n+65535)/65536 {
				t.Fatal("stream digest", err)
			}
			for _, n := range []uint64{c.n - 1, c.n + 1} {
				_, err = digestRegular(path, n, nil)
				if code, _ := rejection.CodeOf(err); code != rejection.LengthMismatch {
					t.Fatal("length", n, err)
				}
			}
			if err = os.WriteFile(path, []byte("x"), 0600); err != nil {
				t.Fatal(err)
			}
			if err = os.Truncate(path, int64(c.n)); err != nil {
				t.Fatal(err)
			}
			changed, err := digestRegular(path, c.n, nil)
			if err != nil || changed == id {
				t.Fatal("same-length replacement", err)
			}
		})
	}
}
```

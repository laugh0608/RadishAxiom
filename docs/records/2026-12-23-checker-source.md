---
maintenance: frozen
---

# Checker 源码清单核正与 AX-B01 真实来源接入审阅

2026-12-23，macOS arm64。主仓 `4b9c529` 已完成[横向第三批本机验收](2026-12-23-stock-files.md)。分仓 `288eb49` 加清单修正的干净候选树通过完整本地门禁。**第一出口仍缺 9 项实际后端结果、完整 Evidence 与同摘要独立复核。** 下文记录两仓当前行为和待审建议，未修改来源规则、公共格式、预算或执行授权。

## 分仓源码身份

按 RadishAxiomChecker 的 `docs/checker-source-v0.1.md` 与 `CONTRIBUTING.md`，在仓外从本地 `dev` 做无硬链接的干净副本，核对 HEAD 为 `288eb49f7871959e182b8c03da745aead4b97fc1`。先用 Git 树逐件比对普通文件类型、模式和原字节，再按清单要求核对路径、长度与 SHA-256。日志、Go 缓存及临时文件均在副本外。

| 清单 | 描述符 | 字节 | 原始 SHA-256 |
| --- | ---: | ---: | --- |
| 已提交基线 | 746 | 195,067 | `f2aa030ed65eb325f65caa8396f9d094cdd9c03d4380de03e7aaaffef2de7fb1` |
| 核正候选 | 741 | 194,204 | `2b46f134dfabe84197b8f241fa887a2149c854e6874bd9a34e16c9f41c7befbb` |

1. 干净副本执行 `./scripts/check-source-identity.sh`，在 `TestRepositoryManifestMatches` 复现 [source manifest drift](2026-12-21-closeout.md#checker-source)。Git 树 742 件，扣除清单自身后 741 件。旧清单额外列出 `.idea/` 下的 `.gitignore`、`RadishAxiomChecker.iml`、`modules.xml`、`vcs.xml`、`workspace.xml`。
2. 仅在副本运行一次 `./scripts/update-source-identity.sh`。用原清单移除上述五个描述符后的规范字节与生成结果逐字节比对。所有公共条目、其他字段及排除规则一致。未提交 IDE 文件，也未改已有制品、接受记录或主仓登记。
3. 使用 `go1.26.7 darwin/arm64`，固定 `GOTOOLCHAIN=local CGO_ENABLED=0 GOPROXY=off GOWORK=off`，关闭清单更新。执行 `./scripts/check-repo.sh`、`go test -count=1 ./...`、`go vet ./...`、`./scripts/check-source-identity.sh`、`./scripts/check-module-closure.sh` 和 `gofmt -l .`。全部通过，14 个包有测试，7 个包无测试，格式无差异。
4. 只将复核过的 `source-identity/checker-source-v0.1.jcs` 原字节带回分仓。另从同一提交复制第二份干净树，以工作区的 `git diff --binary` 重放这项修正，复跑六项门禁及文件清点，结论一致。

开发目录保留本机 IDE 文件。身份枚举只排除根 `.git` 和清单自身，直接在含额外文件的目录重建会重新引入漂移。交接时以干净候选树核验。清单通过不授予二进制、运行宿主或实际证据资格。

<a id="source-review"></a>

## 真实来源接入审阅

[首题第一出口](../development-plan.md#里程碑与完成标准)以 `correct` 为对象。按[订单批次](2026-12-23-order-batch.md)复核 13 项义务、4 项结构材料和 9 份请求。每份查询仍在 1 MiB 内。合成 `macos-arm64` 请求经[诊断宿主](../../crates/solver-diagnostic-host/src/bootstrap_start.rs)逐项规划时均因 `tool.platform` 被拒。只换合成平台为 `linux-arm64` 后重建，9 份查询原件相同，9 份请求摘要全部改变，旧清单拒绝，新材料仅得到启动声明。未运行 Linux 或 solver。

### 先检查交换容量

分仓 `internal/bundle/v02.go` 的 `readBlobs` 将请求限额与单件 1 MiB、登记制品合计 8 MiB 各取较小值。它先累计声明长度，再读制品。下表包含重复材料和不同批次的对照，不能逐行相加。

| 对照 | 字节 | 判断 |
| --- | ---: | --- |
| [原容量测量](../query/compact-query-production-validation/ax-measurements.tsv)中 `correct` 的 9 份不同查询 | 4,738,302 | 最大 960,250 字节，单份均在限内 |
| 同批示例的查询、请求、符号、布局共 36 份不同原件 | 5,512,856 | 上行已含在内。其余三类各为 28,593、736,097、9,864 字节，按 8 MiB 计最多余 2,875,752 字节 |
| [合成 attestation 包](../evidence/evidence-v0.2-machine-contract/independent-check-v0.2/handoff-fingerprints.json)的 101 件制品 | 5,738,838 | 合成封套、工具和来源，不能据此估算真实包可通过 |
| [历史静态检查](cvc5-linux-arm64-preparation-2026-10-17/static-inspection.json)的 ZIP 与 CLI | 41,650,395 和 27,115,880 | 两件各自均已超限。历史候选未接受，新无 Poly 候选的实际尺寸未知 |

复算第二行时按[示例的身份与预算](../../crates/axiom-ir/examples/offline_review/batch.rs)重建计划，对 [requests()](../../crates/axiom-ir/src/verification.rs) 的 [stdin_bytes、canonical_bytes、symbol_bytes、layout_bytes](../../crates/axiom-ir/src/solver.rs) 按原字节摘要去重再计长。此处只核算离线材料。另有一个与工具尺寸无关的边界，求解器允许最多 4 MiB stdout，一条原样保存的流可能超过 Checker 单件上限。

分仓额外运行[单独的读取层对照](#capacity-test)。单件和合计恰限可读，超 1 字节、请求限额较小、两份历史长度及 4 MiB 单流均在预检阶段触发资源拒绝。只测试登记制品读取，未走完整协议或独立语义判断。

### 接入顺序与停止条件

以下是对既有 [D1–D5](../evidence/ax-b01-evidence-v0.2-backend-support-review.md) 和[独立交换约定](../evidence/evidence-v0.2-independent-check-review.md)的审阅建议。**先核实大件原件如何受限交付和复核，再审真实来源接口。** 现有模拟版本和原限额保持不变。

1. **先做容量与身份清点。** 按不同内容摘要列齐归档、实际 CLI、接受记录、依赖、监督器、宿主资格、策略、原始流、重放和历史制品。P4 请求绑定归档，Evidence 工具绑定实际可执行文件。新构建还需说明两者的对应关系。对于超出当前封套的大件，建议单独评审版本化、只读、按长度和摘要逐件复核的交付方式，计入总读取量、时限和内存预算。原件不可得或无法有界复核时停止，不用摘要代替原件，不靠调大请求限额过关。
2. **从包外取得授权与实际捕获。** 复用[执行计划中的身份与采集职责](../query/solver-execution-implementation-plan.md)。按 E0 精确工具、E4 宿主资格、独立指定的生成器和预算重建整批请求。受控调度端记录唯一 invocation、实际装载、发送与 EOF、双流及完整性、退出、资源事件和清理。未调度保留缺项，已调度未启动与已启动中止分别记录。不能从启动声明、P5 接受或模拟记录推断运行事实。
3. **明确中止映射。** [宿主模拟观察](../../crates/solver-diagnostic-host/src/observation.rs)保留阶段和多个失败事实，[后端读回](../../crates/axiom-ir/src/evidence_review/backend/source.rs)按时间和原因码排序，[响应重建](../../crates/axiom-ir/src/evidence_review/backend/solve.rs)先处理中止。跨仓先测同刻期限与内存事件、完整 `sat` 后清理失败、空流与缺失流。另有静态差异，Rust 核对 `stdin.kind = prefix` 对应的实际字节是否为查询前缀，分仓 `internal/bundle/v02_source.go` 对非空 stdin 制品引用要求与完整 query 相同。短前缀独立寻址时会遇到该检查。须用同一中止包确认两端具体落点，本轮未跑这一整包用例。
4. **封存历史，分开来源与装配。** 受控采集端按实序封存所有 solve 和 replay，重放须绑定紧邻的同目标父执行。封存批次不反向引用最终 Evidence。生产端用 4 项结构支持、9 项实际后端结果和全部信任重建文档。独立入口从 producer 之外取得 request、batch 原始摘要与获准契约身份，核对同一 Evidence 的原始和文档域摘要、逐义务支持及全部历史。负例包括删除失败后重编号、同 stdout 换请求、换父执行、换 CLI 或监督器以及包内自填预期摘要。
5. **保持现有读回边界。** [Rust 批次](../../crates/axiom-ir/src/evidence_review/backend.rs)、[主仓回执](../../scripts/evidence_exchange_review.py)和分仓 `internal/protocol/request.go`、`internal/bundle/v02_source.go`、`internal/checkresult/companion.go` 都只支持合成交换。真实入口须独立审定版本、来源和信任，保留模拟包改标签拒绝。合格 `unsat` 仍按策略保留后端、生成器和运行信任。`sat` 必须重做 WF、Pre 及精确目标重放。未执行不得补 `unknown`，允许信任的接受不能计为独立证明。

本轮另跑主仓 Rust 定向回归，`evidence_review::backend::` 36 项和诊断宿主 `bootstrap_start::verification::` 5 项通过。[交换检查](../../scripts/test-evidence-exchange-review.py) 30 项、[回执命令](../../scripts/test-evidence-exchange-result.py) 6 项通过。覆盖合成数据和拒绝路径。

[G0 恢复条件](../status/current.md#实际验证恢复条件)没有新增依据，C3 仍受阻。E5 的小查询和 E6 的单次 `wrong-add` 诊断不能计入 `correct`。未运行真实求解器、VM、产品 Checker、远端 CI 或迁移，P6 保持关闭。

<a id="capacity-test"></a>

## 容量检查的复现材料

下列测试为本轮自编的 Checker 读取层观察，只依赖分仓和 Go 标准库。通过 `go test -overlay` 从仓外加载，未写入两仓的实现或测试目录。恰限用例提供实际合成字节，拒绝用例只提供长度声明和空制品目录，以区分预检拒绝与事后报告缺件。

在上述干净副本根目录和相同 Go 环境运行，`record` 指向本文的绝对路径。测试输出应为 9 个子用例通过。此命令与上述无 overlay 的正式分仓门禁分开。

```sh
probe=$(mktemp -d)
python3 -B - "$probe" "$record" <<'PY'
from pathlib import Path
import json, re, sys
probe = Path(sys.argv[1]).resolve()
source, = re.findall(r"^`{3}go\n(.*?)^`{3}$", Path(sys.argv[2]).read_text(), re.M | re.S)
(probe / "capacity_test.go").write_text(source)
target = Path("internal/bundle/audit_capacity_test.go").resolve()
assert not target.exists()
overlay = {"Replace": {str(target): str(probe / "capacity_test.go")}}
(probe / "overlay.json").write_text(json.dumps(overlay))
PY
go test -count=1 -overlay="$probe/overlay.json" -v -run '^TestAuditExchangeCapacity$' ./internal/bundle
```

```go
package bundle

import (
	"bytes"
	"os"
	"path/filepath"
	"radishaxiom.dev/independent-checker-go/internal/protocol"
	"radishaxiom.dev/independent-checker-go/internal/rejection"
	"radishaxiom.dev/independent-checker-go/internal/resourcebudget"
	"testing"
	"time"
)

func TestAuditExchangeCapacity(t *testing.T) {
	const m = 1 << 20
	eight := []int{m, m, m, m, m, m, m, m}
	for _, tc := range []struct {
		name          string
		sizes         []int
		single, total uint64
		refused       bool
	}{
		{"exact-artifact", []int{m}, 2 * m, 16 * m, false},
		{"artifact-plus-one", []int{m + 1}, 2 * m, 16 * m, true},
		{"exact-bundle", eight, 2 * m, 16 * m, false},
		{"bundle-plus-one", append(eight, 1), 2 * m, 16 * m, true},
		{"lower-request-artifact", []int{m}, m - 1, 16 * m, true},
		{"lower-request-bundle", []int{m, 1}, m, m, true},
		{"historical-zip-length", []int{41650395}, 64 * m, 128 * m, true},
		{"historical-cli-length", []int{27115880}, 64 * m, 128 * m, true},
		{"one-full-solver-stream", []int{4 * m}, 4 * m, 8 * m, true},
	} {
		t.Run(tc.name, func(t *testing.T) {
			root := t.TempDir()
			dir := filepath.Join(root, "blobs", "sha256")
			if err := os.MkdirAll(dir, 0700); err != nil {
				t.Fatal(err)
			}
			var x V02Inspection
			x.Request.Limits = []protocol.Limit{{Name: "artifact-bytes", Unit: "byte", Value: tc.single}, {Name: "bundle-bytes", Unit: "byte", Value: tc.total}}
			for i, n := range tc.sizes {
				buf := []byte{byte(i + 1)}
				if !tc.refused {
					buf = bytes.Repeat(buf, n)
				}
				id := digestBytes(buf)
				if !tc.refused {
					if err := os.WriteFile(filepath.Join(dir, id.BlobName()), buf, 0600); err != nil {
						t.Fatal(err)
					}
				}
				x.Manifest.Artifacts = append(x.Manifest.Artifacts, protocol.Artifact{ContentDigest: id, ByteLength: uint64(n)})
			}
			err := x.readBlobs(root, resourcebudget.New(time.Now))
			if tc.refused {
				code, ok := rejection.CodeOf(err)
				if !ok || code != rejection.ResourceLimit || len(x.Missing) > 0 || len(x.Blobs) > 0 {
					t.Fatalf("expected resource preflight rejection, got %v", err)
				}
			} else if err != nil || len(x.Blobs) != len(tc.sizes) || len(x.Missing)+len(x.Findings) != 0 {
				t.Fatalf("unexpected read outcome: %v", err)
			}
		})
	}
}
```

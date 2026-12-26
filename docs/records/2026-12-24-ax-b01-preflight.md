---
maintenance: frozen
---

# AX-B01 清单末项超限、目录枚举与重复读取

2026-12-24，macOS arm64。主仓从 `c7428c7` 接续，RadishAxiomChecker 对比 `2735811` 与 `b2f7f8b`。范围为[现有 v0.2 模拟交换](../evidence/ax-b01-delivery-plan.md#preflight)。未运行求解器，单件 1 MiB、整批 8 MiB 和请求中的更严限制保持不变。

**清单末项使字节数越界时，两个仓库都在原件正文之前停止。** 外层仍须读请求和清单。分仓还先检查根目录和命名空间。验限通过后，声明字节、读取返回量与摘要工作分别计量，三者可以不同。

## 材料和测量位置

[同请求两次尝试](2026-12-24-ax-b01-stdout-ownership.md)中的 `owner-shared` 让两份 capture 共用一份 1 MiB stdout 前缀。外层请求原始 SHA-256 为 `2254ea16ff82ff89ac611cdadc1ecacdfbb21d3cce4839d62f5f27356ddd618f`。清单按摘要升序，最后一件为 14 字节的 `host-qualification`。

| 测量位置 | 旧行为 | 本次实测 |
| --- | --- | --- |
| [Rust 结构化读回](../../crates/axiom-ir/src/evidence_review.rs) | 将内部总额度降到实长减一，全部返回缺件的解析器仍被调用 100 次 | 内层 101 件共 6,711,944 字节。总额超一、末项单件超一、累加溢出时回调均为 0。恰限连续读回两次，每次按序各调 101 次 |
| [Python 结果消费](../../scripts/check-evidence-exchange-result.py) | 先列合法项、末尾再列额外项时已读完 104 件。根目录或命名空间多余文件未识别 | 先验限，再检查三层目录，最后按清单读取。任一层出现额外项均报 `unlisted-artifact`，原件读取为 0 |
| 分仓 `InspectV02` | 末项超限前已遍历摘要目录，并逐项登记前缀声明 | 先核对全部声明，失败时既不枚举摘要目录，也不登记原件字节。成功时每个在场摘要至多取一次，复核各用途时复用内存 |

外层另含 Evidence、批次和后端契约，共 104 件、6,791,315 字节。Rust 统计解析器调用，Python 记录 `scandir` 交出的项和 `read_bundle_file` 调用，Go 记录目录接口返回项、`readRegular` 成功返回的原件字节和 `Ledger.Snapshot()`。数值不包含内核预读、缓存命中或物理磁盘流量。Python 检查长度会尝试多读 1 字节。路径检查、文件元数据与正文读取分开计算。

## 18 组跨仓对照

每组单独复制原包。修改声明后用[交换工具](../../scripts/evidence_exchange_review.py)重算 `identity("manifest", manifest)`，写回请求的 `bundle_manifest`，再用 `digest(encode(request))` 固定新请求。其余调用方固定身份保持不变。量测用临时插桩，退出与回执另用未插桩的两版 CLI 测试程序核对。

### 字节超限的五组

以下五组主仓消费均报 `review-input-limit`，没有调用目录枚举。两版 Checker 均以 1 退出并报 `resource-limit`，没有回执。旧版也未读原件正文。新版均在根目录 3 项、`blobs` 1 项、请求和清单后停止，原件声明费和摘要块均为 0。

| 单独变更 | 旧版已枚举摘要项 | 旧版已登记字节 |
| --- | ---: | ---: |
| 末项改为 1,048,577 字节，请求单件仍限 1 MiB，合计限 8 MiB | 104 | 6,791,301 |
| 同上，请求单件放至 1,048,577，单独触发接收端上限 | 104 | 6,791,301 |
| 只将请求合计限为 6,791,314 | 104 | 6,791,301 |
| 同上，同时移除末件文件 | 103 | 6,791,301 |
| 从末项向前逐件补声明至最多 1 MiB，整批恰到 8,388,609，请求合计同值 | 104 | 7,340,033 |

### 目录额外项的三组

每次仅在一层添加 37 个空文件，名为 `zz0` 到 `zz36`。分仓根目录返回项从 40 降到 4，`blobs` 从 38 降到 2，`sha256` 从 141 降到 105。均以 `manifest-coverage` 停止。只有第三组已登记整批声明量。主仓按名称排序喂给枚举器，使多余项出现在最后，也至多检查 4、2、105 项。另用重复名、逆序枚举、目录和链接测试覆盖检查。

### 正常、缺件和错件的七组

表中数值取自分仓原件阶段。每件非空原件在计算摘要时分别按 65,536 字节向上取整。两版的计数与回执结论一致。空目录仍保留全部声明额度。

| 变更 | 成功返回件数 | 返回字节 | 声明字节 | 摘要块 | 回执 |
| --- | ---: | ---: | ---: | ---: | --- |
| 原包恰限 | 104 | 6,791,315 | 6,791,315 | 192 | 带信任接受 |
| 移除共用 stdout | 103 | 5,742,739 | 6,791,315 | 176 | 不足，缺 1 件 |
| 移除全部原件 | 0 | 0 | 6,791,315 | 0 | 不足，缺 104 件 |
| 末件截短 1 字节 | 104 | 6,791,314 | 6,791,315 | 191 | 拒绝，短件已读，未计算摘要 |
| 末件等长替换为 14 个 x | 104 | 6,791,315 | 6,791,315 | 192 | 拒绝，摘要不符 |
| 末件只声明 13 字节 | 103 | 6,791,301 | 6,791,314 | 191 | 拒绝，文件大小检查已能判定 |
| Evidence 实长 65,525，少声明 1 字节，请求合计同步减一 | 104 | 6,791,315 | 6,791,314 | 192 | 拒绝，在单件限内取得实测身份 |

分仓包内另将原件阶段在同一账本上重复两次。65,536 字节每次计 1 块，65,537 字节每次计 2 块。后一例两次共返回 131,074 字节，声明仍为 65,537，累计 4 块与 4 个相应语义步。正常调用只运行一次原件阶段。回执还会从内存再次计算 Evidence 摘要，不能从块数推断所有散列工作。

<a id="activation"></a>

### 解析预算的三组

原包在分仓完成输入检查时已累计 777 个集合项、2,864 个语义步，尚未进入完整语义复核。分别把请求的 `collection-items` 改为 103、104，或把 `semantic-steps` 改为 1。三组均读完 104 件，计 192 个摘要块，分仓在身份建立后执行请求预算，回执均为 `incomplete`。

主仓结果消费另以集合项限制清单件数。设为 103 时，主仓在枚举前即报 `review-input-limit`，无法消费该不足回执。另两组可核对回执绑定。后续须分清清单件数、累计解析工作和实读限额，先审阅身份无法取得时如何停止，再决定是否调整行为。本批未改变账本激活时机或回执资格。

## 验证与复跑

- 主仓 Rust 1.97.1 格式、Clippy、工作区 785 项与文档测试 3 项通过。原有两项显式导出测试按原设置忽略。Python 交换 30 项、结果消费 9 项通过，60 份机器文件一致。
- 分仓 Go 1.26.7 干净副本通过仓库检查、全量测试、vet、源码身份、模块闭包与 gofmt。新增 4 组 23 个子例，无跳过。源码清单 747 项、195,313 字节，SHA-256 为 `4f62358d6e0c2db85722a774b70fdab44ab42e988e44f01d76e81e27c2a6ee76`。
- 分别核对两版测试程序和源码身份。三流 142 例、重试归属 49 例、旧四包和十包合计 205 份回执，除 `checker` 与 `tcb` 外逐项一致。另测上述 18 组，调用失败诊断与可生成的回执结论保持一致。独立证明数为 0。

下列命令在主仓根目录执行，Go 环境指向锁定版本，分仓使用 `b2f7f8b` 的干净副本。复跑 205 份回执时沿用[重试归属记录](2026-12-24-ax-b01-stdout-ownership.md)的导出与核对命令，直接使用对应提交的副本与清单。18 组为上述临时副本变体，未加入固定指纹集。

```bash
set -eu
export CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=true CARGO_PROFILE_TEST_OVERFLOW_CHECKS=true
mkdir -p .tmp
w=$(mktemp -d "$PWD/.tmp/ax-b01-preflight.XXXXXXXX")
AXIOM_OWNER_REVIEW_EXPORT="$w/packets" cargo +1.97.1-aarch64-apple-darwin test \
  -p radishaxiom-ir --lib --locked --offline evidence_review::backend::tests::review::ownership::
python3 -I -B scripts/test-evidence-exchange-result.py
git clone --quiet --local --no-hardlinks --revision=b2f7f8b115b2bcc1c6f6d9f688b193f572072144 ../RadishAxiomChecker "$w/checker"
cd "$w/checker"
export GOENV=off GOWORK=off CGO_ENABLED=0 GOTOOLCHAIN=local GOPROXY=off GOSUMDB=off
test "$(go env GOVERSION)" = go1.26.7
./scripts/check-source-identity.sh
go test -count=1 -v -run '^TestV02(PreflightOrder|DirectoryConflictsBeforeBlobReads|PreflightHardCaps|RepeatReadCharges)$' ./internal/bundle
```

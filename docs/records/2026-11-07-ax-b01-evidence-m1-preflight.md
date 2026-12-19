# AX-B01 Evidence v0.2 M1 迁移准备记录

2026-11-07（Asia/Shanghai），基线为 `dev` 的 `4b1fcc2` 和工作区中的候选 Rust 读回。M1 已核验旧源、重建目标 IR 和 P2 集合，并复跑目标组件。完整迁移停在 Evidence 装配前。P6 为 `closed / p6-not-evaluated`。 [ADR 0009](../adr/0009-axiom-evidence-v0-drift-and-migration.md) · [M1 验收方案](../evidence/evidence-v0.2-minimal-support-review.md#adr-0009-迁移演练)

## 源包与旧策略

源为主仓 `CHK-PROOF-02` 的 `keyed-finite-table-verification / 0.1`。以下均为 SHA-256，表中省略 `sha256:` 前缀。

| 原件 | 原始摘要 | 文档域摘要 |
| --- | --- | --- |
| [request](../../contracts/keyed-finite-table-checker-bundles-v0.1/s/chk-proof-02/bundle/request.jcs) | `6f020229692fc3c1b500f569a39ed6fe2034063dcc3dfc21f754d74c5caf4a09` | `6c0f64b5b4c1111ec07081365a5f060f29620233616edcfd4c309cda7e61e75e` |
| [manifest](../../contracts/keyed-finite-table-checker-bundles-v0.1/s/chk-proof-02/bundle/manifest.jcs) | `b6918df9c0de9dbea8f0fad50f1dca69367d23cca4c11030dc4d4ed255580b58` | — |
| Evidence v0.1 | `b519aef5b208d8ef93d7559a000c56ab78eb59f99dca95ae6a7f58264c964e4d` | `eb2116912d543e7806947299c265afbb1fc9e38466a4a56855d60105819adf6e` |
| [指定态预期结果](../../contracts/keyed-finite-table-checker-bundles-v0.1/s/chk-proof-02/expected-result.jcs) | `289319da33632e25c073bbe16d7b49d7c3e87d65262200a3c0c75e8607b5df68` | — |

Go checker 工作树为干净的 `15001af778204b1a4fdc379eceeb0e26d02f7bd7`，源码摘要为 `sha256:338c65baae9ada95972f97340b44f5833ddd9507a05ac25791d62013d5e39c03`。其导入副本的 Evidence 原字节相同，但 Execution Profile 制品仍为 `sha256:f291e79b25723fad82d8a1e9e9e706ab74d40c6cac812333389519f239c6249e`，主仓当前为 `sha256:cf331d08d5c97c8edfd283531d22a6d5be4d16d77ee1283cbd82279b5533f054`。相应 request、manifest 和指定态预期结果也不同。本次测试显式读取主仓的包和预期文件。

通过临时 `go test -overlay`，使用独立仓的 `bundle.Verify` → `EvaluateVerifiedBundle` 对实际目录运行。现有源码测试的 `currentTestBoundary` 提供本机 `go1.26.3 darwin/arm64` 身份。结果匹配源策略与指定态预期。闭合 12 个 blob，形成 10 类内存检查，无缺失制品，重算源结论为 `satisfied`。在 `attestation-allowed` 下得到 `accepted-with-trust`，12 项后端支持均为 attestation-only，独立证明为 0，剩余一项 `proof-backend` trust，ID 为 `sha256:da2108aac0cc28b7971cbfaad9463f8e13e7389ed60824f24693344619b3ea5e`。该观察属于旧指定态包的源码级测试。正式 `go1.26.7` 产品入口、checker 制品与规范 companion 本次未验收。

## 目标 IR 与义务重建

从源 Evidence 的 subject 制品读取 IR 原件，调用 `axiom-ir-0.1-to-0.2 / 1`，复核 10 项 IR 身份映射。目标 IR 规范字节等于现有冻结向量，P2 结果与 Rust 和 Python 两条路径重建的 13 项定义、ID 及全集字节一致。 [迁移向量与身份映射](../../crates/axiom-ir/tests/fixtures/v0.2/mappings.tsv) · [目标 P2](../../contracts/ir-derived-obligations-v0.2/sets/ax-b01-correct.jcs)

| IR | 原始 SHA-256 | 文档域 SHA-256 | 语义 SHA-256 |
| --- | --- | --- | --- |
| 源 v0.1 | `8d6ec839cf3cf795539e121c488b3bc4be84a33f24ac8c349d5ceebb29e559e7` | `1fa8846fb3ba15937e3e4b5848e74d84d89050711086d7462eb16175510b4154` | `6b18d65eefa439956db8eebe1f4ce90e08b4def4abf7c718c2605e7528598d0d` |
| 目标 v0.2 | `9a62d3b9397f2db664786d64ad77b848a53c46e62186edc29d2c31f665db9f2a` | `90d876b9fdd533944e09f4274ba4aaa313d179454427e60eca81575707054f0b` | `a40ec7c4eecfde23a340fb61b67727b5393f01b7288d151a34168ec88a87dac7` |

目标 P2 原始 SHA-256 为 `5edf309363ddb36f219a317e2cb714ba0673669c26f1b376368f22c9d327356f`。逐项对照时，在源核心定义的 subject 上替换 IR 文档域 ID，并按 IR 迁移记录替换节点和契约 ID。13 项均唯一命中目标定义，源与目标义务 ID 全部不同。下表使用各集合中唯一的 8 位前缀，定义及完整 ID 见源 Evidence 和目标 P2。

| 目标 | 源义务 | 目标义务 | 实际准备结果 |
| --- | --- | --- | --- |
| `ir-structure` | `9a8a6c52` | `b804c936` | P1 严格读回通过 |
| `effect-empty` | `42b8fd9d` | `64bd44f0` | P3-E 记录重建并逐字节匹配 |
| `field-origin` · `net_orders.order_id` | `f52b2421` | `4f97f098` | P3-F 记录重建并逐字节匹配 |
| `field-origin` · `net_orders.net_cents` | `2038d910` | `e4b0331b` | P3-F 记录重建并逐字节匹配 |
| `totality` · filter | `a9304062` | `b0f12d6e` | 265,107 bytes |
| `totality` · map | `611f797e` | `1dcc3305` | 273,742 bytes |
| `key-cardinality` · filter | `3accfce9` | `8a608c25` | 489,539 bytes |
| `key-cardinality` · map | `9f5de6fb` | `a00fdcf3` | 496,386 bytes |
| `row-coverage` · filter | `5dcb026d` | `75e9b6af` | 722,453 bytes |
| `row-coverage` · map | `ea07f198` | `c088c2a0` | 731,531 bytes |
| `numeric-range` · map 减法 | `1314f936` | `34666d2d` | 274,860 bytes |
| `numeric-range` · guarantee 减法 | `654dac39` | `4b054af7` | 524,434 bytes |
| `contract-guarantee` | `d0411681` | `b4ad73cf` | 960,250 bytes |

九个字节数均为实际重生成的 query v0.5 输入，查询原始摘要与冻结测量逐项相同。P4-A v0.2 用既有合成 generator / tool 身份逐目标生成九份请求，复核 stdin 原字节、目标、P2 摘要和 1,048,576 bytes 上限。定向测试输出各请求的原始摘要。P3-E / F 的内部记录同样使用既有合成 generator 身份。源的第 14 项义务属于旧 `proof-backend` trust，只留在旧记录。目标信任项要从新的实际执行和适用政策重建。 [查询摘要](../query/compact-query-production-validation/ax-measurements.tsv) · [Rust 定向回归](../../crates/axiom-ir/src/solver/tests/compact.rs)

## 阻断与恢复顺序

1. S1–S3 已具备本仓重建材料。公共契约仍须审定，实际执行来源和独立 S1–S3 判定仍须按独立检查矩阵验收。
2. 九项后端义务具备查询及离线请求，均无目标的合格执行、响应或可用结果。现有 solver 的制品与执行环境资格未闭合。即使 ADR 0028 的校准获准，其一次原容量诊断也限于 wrong-add 的 guarantee，产出仍为后端观察。AX-B01 correct 九项的真实执行范围、逐结果支持和可接受信任政策须按验证线门禁单独验收。 [当前恢复顺序](../status/current.md#接下来的事项) · [ADR 0028](../adr/0028-bounded-solver-calibration-entry.md)
3. 目标的实际 trust、Evidence、request、manifest 和独立结果均未形成。M1 保留未完成状态，九项记录为缺执行。等目标材料齐备后，按 ADR 0009 进行完整读回和独立复核，再核对公共版本切换所需的拒绝矩阵。P6 保持关闭。

## 合成交接回执读回

2026-12-08 接续。用交接原件读回 `scope: simulation` 的规范回执时，从仓库根使用以下入口。命令核对请求和 Evidence 的原始与文档域摘要，并核对 `missing_artifacts` 等于全部 `identity / incomplete / artifact-missing` 检查所引用的制品摘要集合。每条缺件诊断至少引用一份制品。缺件与拒绝并存时，回执仍须报告缺件，聚合结果为 `rejected`。

```sh
python3 -I -B scripts/check-evidence-exchange-result.py \
  --result result.jcs --request request.jcs --evidence evidence.jcs
```

Evidence 原件确实缺失时省略 `--evidence`。退出码 0 表示回执与所给原件绑定一致，输出保留回执原有四态。单件模式只读所提供的 request 和 Evidence，其他制品是否实际缺失须用下述整包模式检查。真实 M1 仍按上述恢复顺序取得逐义务独立结果。 [命令回归](../../scripts/test-evidence-exchange-result.py)

交接目录齐备时使用包外登记的 request 原始摘要。后端包另传包外登记的 `--batch-pin`。入口先核对摘要与 manifest，逐件读回长度和 SHA-256，再将观察到的缺件与回执清单逐项比对。原件字节错配或出现未登记制品时，整包读回失败。

```sh
python3 -I -B scripts/check-evidence-exchange-result.py \
  --result result.jcs --bundle-root bundle --request-pin "$request_pin"
```

用 Checker `e4ff16fc6d82592932fd6a34294ff9ee5cfefaac` 的干净源码快照在本机以 Go `1.26.7` 离线构建，源码清单核对通过。以包外固定摘要复跑 14 个 AX-B01 原包及 1 个 `input-only` 包。15 份新回执均通过整包读回，分别为 8 个 `accepted-with-trust`、5 个 `incomplete` 和 2 个 `rejected`。另用 `input-only` 副本移除 Evidence 和一项其他制品，Checker 报告两项缺件。恢复其中一项后复读原回执，返回 `reported-missing-mismatch`。 [固定包范围](2026-11-22-ax-b01-checker-and-solver-path-review.md#合成-ax-b01-独立复核)

本机测试制品的 SHA-256 为 `e5682402aef1ad1f2ac7ad8e61e212d000244c5806e770fe0245c654a3531421`。15 份回执的索引 SHA-256 为 `ef236da8ebb2c0f033105ade6ea079de12ece0578630101415bede9f03762637`，保存在忽略目录 `.tmp/ax-b01-companion-interoperability-20261208.5nc5YX/results/`。本轮观察限于合成交接，实际 solver、产品 Checker 制品和 M1 仍待验收。

### 后端批次与回执范围回归

2026-12-13 在本机用 Python 3.14.5 和 Rust 1.97.1 复核。[Rust 测试](../../crates/axiom-ir/src/evidence_review/backend/tests/independent.rs)生成 AX-B01 的 `attestation` 合成包。[命令测试](../../scripts/test-evidence-exchange-result.py)先对照[包外固定指纹](../evidence/evidence-v0.2-machine-contract/independent-check-v0.2/handoff-fingerprints.json)，再在临时目录中导出 101 件制品。测试按既有协议向量构造回执，保留全部信任项。正确摘要下读回 `accepted-with-trust`，缺少批次摘要或换用 `timeout-then-attestation` 的批次摘要时返回 `source-binding-mismatch`。四态合成回执改标 `qualified` 均被拒绝。

移除 Evidence 并如实报告缺件时读回 `incomplete`。再等长破坏批次文件，同时错绑请求和批次摘要时，先报告 `request-authority-mismatch`。逐一恢复包外摘要后，依次报告 `source-binding-mismatch` 和 `digest-mismatch`。再移除批次文件，旧回执漏报第二项缺件，返回 `reported-missing-mismatch`。

另按上节的索引摘要和每份回执摘要复核 12 月 8 日留存的 15 份 Checker 回执，整包读回结果均与索引一致。本轮没有重新执行独立 Checker 或真实 solver。以下回归可在没有本机留存包的工作区运行。

```sh
python3 -I -B scripts/test-evidence-exchange-result.py
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir ax_b01_result_command_checks_the_external_batch_pin_and_missing_artifacts --lib --locked --offline
```

### 后端回执逐义务覆盖复核

2026-12-13，在 `1250f57` 上复核[独立结果约定 C4](../evidence/evidence-v0.2-independent-check-review.md#c4--历史信任与独立结果)。原命令检查了类别、摘要和引用是否存在，仍允许检查项引用别的有效目标。对留存的 `attestation` 回执副本删除九项后端支持，或互换两项目标，重算检查 ID、排序和聚合引用后，整包命令仍以 0 退出并读回 `accepted-with-trust`。单件模式下改写请求和来源检查，把同一后端文档标为 `no-backend` 也能通过。

项目所有者同意只收紧[本仓离线命令](../../scripts/check-evidence-exchange-result.py)对 v0.2 合成后端接受回执的核对。单件与整包模式都先核对请求来源分支与 Evidence 的执行模式。后端 `accepted` 和 `accepted-with-trust` 还须满足以下条件。

- 重建检查引用本案 IR 和义务集制品，覆盖的目标 ID 集合与 Evidence 的核心义务一致。仅列齐检查类别的后端形状样例改为负例。
- 结构检查引用目标、规则和输出。内核重演引用目标、IR、规则和推导。后端 attestation 的每项 `proof-support` 必须为 `trusted`，同一条检查绑定精确目标、选定执行的请求、查询、响应和该项全部信任假设。回执仍须保留 Evidence 信任全集。
- `unknown` 对应同目标尝试及引用该 Evidence 的状态检查。`failed` 对应同目标的 world、重放观察和状态检查。缺少覆盖返回 `check-coverage`，伪装来源返回 `source-binding-mismatch`。保留 `incomplete`、`rejected` 以及无后端协议向量的原有读回范围。

[命令回归](../../scripts/test-evidence-exchange-result.py)沿用上节 Rust 入口，补齐 13 项核心义务与 19 条信任的合成正例。另复核 12 月 8 日索引中的 15 份原回执，整包结果仍为 8 份 `accepted-with-trust`、5 份 `incomplete`、2 份 `rejected`。对留存副本逐项移除 13 项支持、把 9 项 `trusted` 分别改为 `passed`、对九项目标的 36 种配对分别互换目标、制品或信任引用，再对三份未决回执移除相应状态检查中的 Evidence 引用。重算 ID 和聚合引用后，这 133 个反例均通过原协议绑定检查，均被新命令拒绝。旧版和 60 份候选生成文件保持原字节。

本轮还复跑 M1 迁移准备与[本机 P5 回执核对](2026-11-07-ax-b01-p5-pairing/verify_receipt.py)。调试版拒绝工具接受测试，临时 Darwin arm64 release 的观察和合成接受两组各七案均通过，重新计算摘要的伪造开门回执被拒绝。未使用生产授权。上述读回只核对已有材料的引用关系，没有运行真实 solver 或重新执行独立 Checker。M1 仍缺九项合格执行和同一份实际 Evidence 的独立结果，P6 保持关闭。

### 后端回执的原件与结论绑定

2026-12-13 在 `20617b5` 上复核[独立结果约定 C4](../evidence/evidence-v0.2-independent-check-review.md#c4--历史信任与独立结果)。逐义务支持齐全时，旧命令仍会接受引用错误制品或目标的结论检查。先在既有 Rust 合成包上增加回归，清空 `strict-parse` 引用后命令仍返回 `accepted-with-trust`，测试以 101 退出。

[本仓读回命令](../../scripts/check-evidence-exchange-result.py)只对合成后端的 `accepted` 和 `accepted-with-trust` 增加以下核对。单件和整包共用同一路径。

- 在按 ID 索引执行和义务前，复用既有排序与唯一性检查，防止后项遮蔽同 ID 的前项。违反时返回 `noncanonical-order`。
- `strict-parse` 绑定 Evidence 原字节摘要，`subject` 绑定本案 IR 制品。每条 `conclusion-recompute` 同时绑定该 Evidence 与所选义务全集。三类检查均须为 `passed`，不得夹带相反诊断。正确检查不能抵消另一条错绑检查。
- 从核心义务的报告状态核对程序结论。有 `failed` 时为 `violated`，只列全部失败目标。否则有 `unknown` 时为 `inconclusive`，列全部未决目标。其余已获支持的情形为 `satisfied`，目标列表为空。结论或检查绑定不符返回 `check-coverage`。独立复核仍须从 IR 重建义务、核验支持和重放规则。

[命令回归](../../scripts/test-evidence-exchange-result.py)沿用[前述两个入口](#后端批次与回执范围回归)。另按 12 月 8 日留存索引和各案包外摘要只读复核，15 份回执在两种模式下均保持原判定，分别为 8 份 `accepted-with-trust`、5 份 `incomplete`、2 份 `rejected`。单独对照 `wrong-add` 和 `wrong-drop-zero` 的合成状态，各有 1 项失败和 8 项未决。`violated` 只引用失败的 `contract-guarantee`，两份回执仍为 `incomplete`。

对 8 份接受回执的内存副本重算受影响的身份与引用。下列 121 个反例在修复前均被误收，修复后全部按预期拒绝。

| 读回范围 | 变异 | 数量 |
| --- | --- | ---: |
| 单件与整包 | 结论检查缺引用、改指 IR、多列目标、单列或混入矛盾码、附加冲突检查，另对三份未决结论分别漏列或替换目标 | 54 |
| 单件与整包 | 解析和主体检查各改指另一制品或改报否定诊断 | 32 |
| 仅单件 | 改写 Evidence 结论并同步重绑请求和回执，使三者一致但与义务状态矛盾 | 19 |
| 仅单件 | 各插入同 ID 的冲突义务或执行并重新绑定 | 16 |

旧版 27 份和候选版 60 份生成文件逐字匹配。无后端协议向量及 `incomplete`、`rejected` 的读回范围不变。本轮未执行真实 solver 或独立 Checker，未取得实际 M1 结果。

## 重跑

在主仓根执行以下离线检查。Go 源码核验单独在 checker 仓使用临时 overlay，通过上述两个既有入口读取主仓场景目录，以 `expected-result.jcs` 核对四态、剩余信任与缺失制品。保留了两个负向观察。原摘要路径下替换等长 IR 原字节返回 `digest-mismatch`。用旧 Evidence parser 读取完整合成 v0.2 向量返回 `unsupported-version`。

```sh
python3 -B scripts/generate-checker-bundle-contracts.py --check
python3 -B scripts/generate-p2-profile-review.py --check
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --test migration --locked --offline
cargo +1.97.1-aarch64-apple-darwin test -p radishaxiom-ir --lib --locked --offline m1_prepares_exact_source_migration_and_nine_backend_requests -- --nocapture
```

# G0 无盘首启一次性入口交付

2026-11-29，在 macOS `27.0.1 (26A434)` 上核定了以 `_raxcg0` 进入原签名启动器的固定调用。所有者授权本批交付、核对并保留入口。**交付通过，首启等待所有者单独确认。** 上一批的真实降权和路径预检回执仍对应预检制品。[专用身份预检](2026-11-29-ax-b01-g0-credential-preflight.md#宿主验收结果)

## 入口及制品身份

| 对象 | 本批核对结果 |
| --- | --- |
| 交付位置 | `/private/var/db/radishaxiom/ax-b01-g0/run-entry/identity-run`。目录为 `root:wheel 0700`，文件为 `root:wheel 0500`、单链接、无额外 ACL。 |
| 首启入口 | Darwin arm64，35,632 bytes，SHA-256 `dc4fa1a7742a2b8e59bb1169b104344f095d592dea8b955b633cc8c61625f4d9`。标识 `org.radishaxiom.g0.identity-run`，ad hoc 加固签名、无 entitlement，CDHash `9f7834a23eb3b8f602250ee56629f8cfc49998b0`。动态依赖仅有系统 libSystem。 |
| 唯一目标与参数 | 进程以四个 UID/GID 均为 850、进程组为空或仅为 850 的身份，直接进入 `/private/var/db/radishaxiom/ax-b01-g0/boot/g0-first-boot`。固定 argv 为该绝对路径和 `--run`，工作目录为 `/`，环境仅有 `PATH=/usr/bin:/bin`、`LC_ALL=C`。 |
| 原签名启动器 | 81,728 bytes，SHA-256 `ae3391bb1639f4675fa1102f19a5290b0043780ed50b59c29604b764858a65f3`。交付时严格验签。入口在登记尝试前还会通过受保护目录的文件描述符重读其完整字节。 |
| 来宾输入 | 交付时核对 `Image` 的 36,306,944 bytes 与 SHA-256 `a2cecb9b6fdbd83e87bd43c8040de67300d5b8dde1fc50c34714faa272888f17`，以及 `initramfs.cpio.gz` 的 1,801,852 bytes 与 SHA-256 `a6fb5c3b93fe38dab1ab68e478501c723200e7ade9d8ef3af74947272b0a42cb`。原启动器在运行分支还会核对这两份输入。 |

入口只接受真实和有效 root 的无参数调用，要求自身位于上述绝对路径。它逐级核对根目录至目标与入口的所有权、模式、链接和 ACL，沿用已验收的专用账户检查及降权顺序，并读回与原守卫一致的进程组接口。交接时用 `SETEXEC` 保持 PID，`CLOEXEC_DEFAULT` 配合文件动作将 stdin 换为只读 `/dev/null`，仅传入 stdout 和 stderr 的只写回执管道。[入口源码](../../scripts/cvc5-build-support/g0-first-boot/identity_run.c)

每份交付在降权前用 `O_CREAT | O_EXCL` 独占建立并同步 `run-entry/attempt`（0400）及父目录。登记成功后，即使后续失败也保留标记并拒绝第二次调用。原启动器另行独占创建 `records/first-boot.jsonl` 并同步首行后才创建 VM。前者表示入口尝试已被占用，后者留存原启动器的配置与结果。

## 构建与验证

从仓根使用 Xcode `27.2 (27B52)`、SDK `27.2` 和 Apple clang `21.0.0 (clang-2100.4.1.1)` 构建。入口源码 SHA-256 为 `02cd9952567ede4fb05b7bd6eba8fd4e8e28796c60f8baf2a408e091ad7e66ab`。在两个独立输出目录用相同文件名重建、签名并逐字节比较，摘要一致。Clang 静态分析通过。

```sh
out=$(mktemp -d .tmp/g0-run-entry.XXXXXX)
xcrun --sdk macosx27.2 clang -target arm64-apple-macos27.0 -std=c17 -Wall -Wextra -Werror -O2 \
  scripts/cvc5-build-support/g0-first-boot/identity_run.c -o "$out/identity-run"
/usr/bin/codesign --force --sign - --timestamp=none --options runtime \
  --identifier org.radishaxiom.g0.identity-run "$out/identity-run"
/usr/bin/codesign --verify --strict "$out/identity-run"
/usr/bin/shasum -a 256 "$out/identity-run"
/usr/bin/python3 -I -S -B -m unittest discover -s scripts/cvc5-build-support/g0-first-boot -p 'test_*.py'
```

13 项测试通过，其中 4 项覆盖新入口。无特权测试制品复用入口源码，在最后一次 spawn 核对真实传入的绝对路径、argv、环境与标志，然后将交接目标固定为测试制品自身。实测 PID 保持，stdin、回执管道及额外 FD 的关闭均符合约定。负例覆盖外传参数、普通身份、非管道输出、截短、追加和等长篡改。并发两次登记只有一次成功，之后重试仍拒绝。最初测试编译将 C 的 `main` 改名，触发返回类型诊断；最终由链接器选择测试入口，生产源码与所有者确认的签名字节一致。[原生夹具](../../scripts/cvc5-build-support/g0-first-boot/test_identity_run.c) · [验证用例](../../scripts/cvc5-build-support/g0-first-boot/test_identity_run.py)

## 受保护交付与首启边界

交付脚本 SHA-256 为 `f7574f8b6a78d3f46ccef5f002c62aa50925c229da1d4cc72f37baf7b790a082`。普通开发进程先核对输入摘要。在一次获准的 macOS 认证后，脚本以精简环境核对宿主与原制品，独占创建新目录，将签名入口作为数据写入，校验后改为 0500 并移到最终名称，再次读取元数据、摘要与签名。脚本退出 0。回执中 `reservation=absent`、`delivery=verified`。普通开发进程随后独立读回目录为 `0:0 0700`。本机原始回执位于 `.tmp/g0-run-entry-20261129.lv23pu/delivery.txt`，315 bytes，SHA-256 为 `cd793a15837d34c6b47c3821a41b59faf9ce574ca5b0bd6d6c83c9ed0af28e95`。仓内回执仅移除传输层末尾的一个空行。[交付回执](2026-11-29-ax-b01-g0-run-entry-delivery.txt) · [只交付脚本](../../scripts/cvc5-build-support/g0-first-boot/deliver_run_entry.sh)

本批保留受保护入口供所有者决定，未调用它、创建首启回执或启动 VM。启动前应复核此次入口和原三份制品的身份。若另行决定撤销尚未使用的交付，先确认无 `attempt`，再逐名移除入口和空目录。若已产生尝试标记、回执或未知残留，保留现场。

授权一次首启后，按 1 vCPU、512 MiB 来宾内存和 90 秒外层窗口核对来宾单向报告、同一实例主动关机、宿主 stopped、EOF、无强停以及实际退出码。只有这些真实结果齐备才接受首启。G0 接线继续等待存储硬限、写别名与独立终止资格。[原配置与启动边界](2026-11-22-ax-b01-g0-diskless-first-boot.md#单次启动参数)

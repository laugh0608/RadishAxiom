# AX-B01 G0 专用执行身份预检复核

**本批最终结果**：在 macOS `26A434` 上，原签名启动器通过专用身份与受保护路径预检，退出 0。五个样本的成对读回、三个 boot 文件的防写、临时目录的清理均已复核。G0 的下一项是单独评审一次无盘首启。[宿主验收结果](#宿主验收结果)

2026-11-29，在主仓 `867b716` 复核已部署的 Darwin 启动器。G0 本批沿用最多 0.5 人日的投入上限，出口为同一签名制品的 `--preflight-paths` 回执或具名阻塞。已有投入缺少完整工时账。[已有部署与回执](2026-11-22-ax-b01-g0-diskless-host-deployment.md) · [投入与停止条件](../query/solver-local-cvc5-control-plane-plan.md)

## 本机读回

| 对象 | 观察 |
| --- | --- |
| 普通宿主 | macOS 27.0.1，build `26A434`。沙盒内的 `dscl` 查询返回 `eServerError`；同一只读查询在普通宿主读到 `_raxcg0` 的 UID/GID 为 `850:850`，shell 为 `/usr/bin/false`。 |
| 账户组 | `id -G _raxcg0` 返回 `850 12 61 701 100`。`dsmemberutil checkmembership` 和普通宿主的 `dseditgroup -o checkmember` 均答复该账户不属于 admin。沙盒内后者未能连接目录服务。以上均是按账户查询。 |
| 已部署制品 | 对受保护的 `boot/` 中三个文件重算 SHA-256，逐项与 11 月 22 日登记值一致。均为单链接的 `0:0` 普通文件，启动器为 81,728 bytes、0555；Image 为 36,306,944 bytes、0444；initramfs 为 1,801,852 bytes、0444。对部署路径执行 `codesign --verify --strict` 成功。 |
| 历史回执 | 按原登记重算七个留存回执的 SHA-256，逐项一致。首次部署回执记录了启动器的 `execution credentials mismatch`。原生降权探针则在执行启动器之前自行退出。 |
| 本次非交互尝试 | 从工作目录 `/`，用系统 `sudo -n -u _raxcg0 -g _raxcg0` 调用固定路径的 `--preflight-paths`。`sudo` 返回 1 并要求密码；该次调用没有进入启动器。 |
| 本次实际预检 | 所有者允许一次 macOS 系统认证。认证后从 `/` 以同一 `sudo` 参数调用同一制品，启动器报告 `execution credentials mismatch`，退出 1。该分支在检查 admin 成员关系、受保护目录和文件之前返回，早先的静态读回只覆盖各自检查项。 |

## 两种组列表的区别

用 `/usr/bin/nm -um` 检查已部署 Mach-O，启动器导入 `_getgroups`，在身份守卫中调用 `getgroups(2, supplementary)`。旧原生探针导入 `_getgroups$DARWIN_EXTSN`。本机 SDK 的 `unistd.h` 和 `getgroups(2)` 手册说明，扩展接口读取账户默认组列表，进程调用 `setgroups` 后该列表仍可包含原有组。普通接口也有 `initgroups` 特例，仅观察到主组不足以解释资源的全部访问权限。[固定守卫源码](../../scripts/cvc5-build-support/g0-first-boot/host.m) · [Apple 的接口说明](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/man/man2/getgroups.2)

因此，旧原生探针报告的五个组说明了账户默认组列表。它没有取得显式降权后固定启动器所读的进程组列表，也没有取得该次启动器的退出码。原有拒绝与部署事实分别保留。[11 月 22 日原生探针回执身份](2026-11-22-ax-b01-g0-diskless-host-deployment.md#回执与恢复条件)

## 首次预检的决定与恢复条件

本次实际预检再次拒绝现有 sudo 入口，G0 保持 `evidence-insufficient-stop-before-wiring`，暂停沿此入口重试。固定守卫把主组匹配、进程真实及有效 UID/GID、组读取返回值和组内容合为一个错误。本次拿到的是组合错误，具体失败子项仍待同一执行上下文的逐项读回。未启动虚拟机、构建或运行 solver，也未改动宿主配置。

建议所有者优先评审同宿主的专用执行身份方案。该方案可复用三个固定制品和已部署路径；评审成本集中在发起进程的身份转换、实际权限边界，以及降权到进入签名制品之间的交接。一次有限复核应取得同一执行上下文的真实及有效 UID/GID、与启动器一致的进程组读回、单列的账户默认组和非 admin 事实，再运行原签名制品的完整预检。原生探针的五组读回已保留，不能通过丢弃这项观察接受新的信任边界。

若同宿主方案需要新的特权组件、放宽组策略或替换启动器，先提交成本与信任影响供所有者单独裁定。改选宿主还需重新核对系统版本、部署、签名和权限。两种方案均未取得执行资格；同一制品的完整预检返回 0 后，才另行评审一次无盘首启。

## 同一进程的逐项诊断

承接主仓 `3412a6a`。本批增加[专用身份只读观察程序](../../scripts/cvc5-build-support/g0-first-boot/credential_review.py)，记录组查询的 ABI、容量、返回值和错误码。它只在真实及有效 UID 均为 850 时观察凭据，以固定参数 `execve` 进入已部署的签名制品。观察程序和启动器使用同一进程；第一帧观测发生在切换可执行映像之前。

| 在本次 sudo 执行身份上的检查 | 实际读回 |
| --- | --- |
| 专用账户、主组、真实及有效 UID/GID | 账户与主组均匹配，四个 ID 均为 850 |
| 启动器所用的 `getgroups(2, buf)` | 返回 −1，`errno=22`（`EINVAL`），没有可用的返回数组 |
| 同一普通接口按实际容量读取 | 5 项，依次为 `850, 12, 61, 701, 100`；超出原守卫允许的空列表或单一主组 |
| 扩展接口默认组、admin 资格 | 默认组同为上述 5 项；成员查询成功，非 admin |
| 有效身份的路径访问查询 | 专用根、boot 目录及三个制品的可写查询均为否；records 目录写入及遍历权限查询为是。此项只调用 `access`，没有写文件 |
| 启动器身份与实际出口 | 普通单链接文件、`0:0`、0555、81,728 bytes，SHA-256 与部署登记一致；同一进程进入 `--preflight-paths` 后报告 `execution credentials mismatch`，退出 1 |

**本次唯一不满足的组合条件为附加组检查。** 即使使用足够大的数组读回五项，也超出身份契约。本结论适用于这次 sudo 入口；先前原生降权路径仍缺同一接口的进程组观察。

### 复核入口与留存

普通宿主为 `26A434`。观察程序 SHA-256 为 `7a717ef64c80664a2d55e59e6a788422699645e131872029dd78f08024b23b48`；使用 Xcode `27.2 (27B52)` 所带 arm64 Python `3.9.6`，解释器 SHA-256 为 `c5a13e37785524fbc0384539d3c99aa4f888cb7c89e13e0bf0018436378b13bc`，严格验签通过。`nm -um` 在已部署启动器读到普通 `_getgroups`。观察程序直接从系统 libSystem 选择普通和扩展两个符号。解释器及标准库仅用于此次本机诊断。

下列代码说明已核对的调用链。复测需单独授权；从仓库根以普通开发身份读取固定源码，再进入专用身份。实际采集使用一次获准的 macOS 系统认证、非交互 sudo 和相同的解释器参数。观察程序在普通开发身份上的负例以 2 退出，未进入制品。

```python
import hashlib
import os
from pathlib import Path

source = Path("scripts/cvc5-build-support/g0-first-boot/credential_review.py").read_bytes()
if hashlib.sha256(source).hexdigest() != "7a717ef64c80664a2d55e59e6a788422699645e131872029dd78f08024b23b48":
    raise SystemExit("review source identity changed")
python = "/Applications/Xcode.app/Contents/Developer/Library/Frameworks/Python3.framework/Versions/3.9/bin/python3.9"
os.chdir("/")
os.execv("/usr/bin/sudo", ["sudo", "-u", "_raxcg0", "-g", "_raxcg0", "--", "/usr/bin/env", "-i",
                          "PATH=/usr/bin:/bin", "LC_ALL=C", python, "-I", "-S", "-B", "-c", source.decode()])
```

原始回执位于本机忽略目录 `.tmp/ax-b01-g0-credential-review-20261129.5ror5C/diagnostic.txt`，588 bytes，SHA-256 为 `dd5c4ad7a83ae73ef2af9f0ad1141ef51111c64f9de0460597d3eae1a641690c`。已独立解析两帧、原启动器错误和退出码，并将启动器摘要与已部署文件交叉核对。早先采集脚本的一次引号错误停在 AppleScript 编译期；修正后经 `osacompile` 校验才进行本次认证，首错留在同目录。

本次 sudo 实测恰好返回两份相同的五项列表。[合成回归](../../scripts/cvc5-build-support/g0-first-boot/test_credential_review.py)分别给普通接口和扩展接口提供不同值，核对空组、单一主组、错误单组、两个组及缓冲不足的处理。两项测试均通过，可用 `/usr/bin/python3 -I -S -B -m unittest discover -s scripts/cvc5-build-support/g0-first-boot -p test_credential_review.py` 重跑。

### 执行身份候选的评审结论

现有 sudo 入口已取得明确的负例。下一项决定是是否接受**同宿主、一次性、仅向专用账户降权的受保护入口**进入实现审阅。旧原生探针与其目录均归开发账户所有，实际检查的也是账户默认组；沿用其历史制品作为特权入口缺少所有权保护及本批验收。

候选可复用现有专用账户、三个制品与上述非特权观察。新增成本在特权代码及交付路径的来源审查、描述符与环境交接、退出后的有效访问权限负例，以及更新时重新验收这些边界。接受候选需由所有者另行裁定；若可信交付和维护投入超出原 G0 上限，保留本次负例，暂停该运行线并重估宿主。实际资格仍要求专用进程只有允许的组、有效权限检查符合边界、原签名制品完整预检退出 0。G0 保持 `evidence-insufficient-stop-before-wiring`。

### 一次性入口的源码与验收样本

本批选择在仓内实现并离线审阅同宿主候选。原启动器和诊断脚本沿用前批字节。此前的 sudo 负例用于选取对照身份，旧原生探针只作历史资料。

| 审阅项 | 范围与判定 |
| --- | --- |
| 特权入口 | [73 行 C 源码](../../scripts/cvc5-build-support/g0-first-boot/identity_preflight.c)。仅接受无参数、真实和有效 root 的调用，核对固定账户和组后切换到 850，读回四个 ID。解释器在降权完成后执行。Darwin 的 `POSIX_SPAWN_SETEXEC` 保持 PID，`CLOEXEC_DEFAULT` 配合文件动作将 stdin 接到 `/dev/null`，只继承两个写端回执管道。程序、参数和环境固定。 |
| 可信交付 | 所有者按本批摘要批准一次执行。仅在受保护的 G0 根内独占新建 `identity-review/`，先限 root 访问，核对三份交付字节、原制品及解释器的摘要、签名适用范围、逐级所有权、模式与 ACL，再开放样本的目录遍历。入口为 root:wheel 0500，无 setuid 位。管理员认证、受保护落盘、校验与清理同属本批可信操作；开发工作区里的候选仅供离线检查。 |
| 降权后观察 | [实际访问检查](../../scripts/cvc5-build-support/g0-first-boot/group_access_review.py)用现有 Xcode Python 的 `-I -S -B` 模式运行，沿用原诊断的两个组接口。五个空的单链接普通文件均由 root 持有，模式为 0040，无额外 ACL；所属组分别为 850、12、61、701、100。对照进程须能打开全部五个文件。候选进程须能打开主组样本，另外四个须实际返回 `EACCES`。两帧逐项核对设备号和 inode；缺文件、路径错误、对照失败或额外组仍可读均停止。 |
| 原制品出口 | 候选进程对三个 boot 文件依次作无截断、无写入的写打开，三次均须返回 `EACCES`。随后复用原诊断核对非 admin、路径和启动器摘要，并以同一 PID 进入原签名制品的 `--preflight-paths`。以外层取得的实际退出 0 为路径预检出口。 |
| 单批成本与维护 | 仓内新增特权入口 73 行、非特权观察 84 行，另含定向回归。建议仅投入一次受保护交付，对照和候选各运行一次。结束时逐名清理本批八个文件，再移除空目录。机器执行预计约 1 分钟，人工审核和认证另计。后续复用须有维护人承接，宿主 build、工具、源码、交付摘要、账户或 ACL 变化时重新核定。历史工时不完整，仍以 G0 原投入上限决定是否续做。 |

在 Darwin arm64 `26A434`、Xcode `27B52`、SDK `27.2` 上，用 Apple clang `21.0.0 (clang-2100.4.1.1)` 编译。以下命令从仓根执行，两个独立输出目录须使用同一制品文件名。两次编译和 ad hoc 加固签名得到相同的 34,832 bytes，严格验签通过，动态链接仅见系统 libSystem。签名绑定本机构建字节，源码及批准摘要承担来源核对。

```sh
xcrun --sdk macosx27.2 clang -target arm64-apple-macos27.0 -std=c17 -Wall -Wextra -Werror -O2 \
  scripts/cvc5-build-support/g0-first-boot/identity_preflight.c -o "$out/identity-preflight"
/usr/bin/codesign --force --sign - --timestamp=none --options runtime \
  --identifier org.radishaxiom.g0.identity-preflight "$out/identity-preflight"
/usr/bin/codesign --verify --strict "$out/identity-preflight"
/usr/bin/python3 -I -S -B -m unittest discover -s scripts/cvc5-build-support/g0-first-boot -p 'test_*.py'
```

| 材料 | SHA-256 |
| --- | --- |
| `identity_preflight.c` | `1fcb2700cba7d66b420b8b0f95b2eed1cfed6294ea2bc0144172b0e3f8f472af` |
| 签名后的 `identity-preflight` | `251c0a3457e48b6d8785bc8c10c5213eeeb0050b913ca3a6c72fc5c9487757e7` |
| `group_access_review.py` | `af1749d7e0f1336db9cb9cb35df8e233fc6950834486a4f4a62d94166b9417a5` |

Clang 静态分析退出 0，九项组接口与访问判定的合成测试通过。普通开发身份实际调用新入口和非特权观察均以 2 拒绝。重算原 boot 三份制品与解释器摘要均匹配前批登记。

### 宿主验收结果

所有者授权一次宿主验收和清理。普通开发进程读入并核对三份候选制品，将字节作为数据传入一次 macOS 系统认证。受保护交付批次使用精简环境和系统工具，核对宿主、路径、摘要与签名，独占建立 `identity-review/`，只在核定的受保护副本上执行候选。脚本 SHA-256 为 `75698846e257ac9f121537084efc2d4a31a9a54e7f54055ff2f7d4281b020c08`。[交付、对照与清理脚本](../../scripts/cvc5-build-support/g0-first-boot/review_identity_host.sh)

| 同一宿主上的实测 | sudo 对照 | 一次性降权入口 |
| --- | --- | --- |
| 真实及有效 UID/GID | 四项均为 850 | 四项均为 850 |
| 进程组 | `850,12,61,701,100` | 仅 `850`。原守卫使用的两项缓冲返回 1，errno 为 0 |
| 账户默认组 | `850,12,61,701,100` | 同左。独立 admin 成员查询为否 |
| 主组 850 的样本 | 读打开成功 | 读打开成功 |
| 组 12、61、701、100 各自的样本 | 四次读打开均成功 | 四次读打开逐项返回 `EACCES` |
| 该进程的实际出口 | 完成对照后退出 0 | 三个 boot 文件的无截断写打开均返回 `EACCES`。观察程序核对启动器摘要后以同一 PID 进入原签名制品的 `--preflight-paths`，整条调用退出 0 |

从本批回执独立比对，两次访问逐项命中相同设备号和 inode，五个样本彼此不同。候选进程的专用根、boot 目录及三份制品可写查询均为否，records 目录写入与遍历权限查询为是。启动器预检核对了路径、身份、ACL 和两个来宾输入的固定字节。三个 boot 文件的摘要在验收前后逐项一致，启动器在清理后仍通过严格验签。

八个临时文件逐名清理返回 0，空目录移除返回 0。普通开发进程随后对精确目录执行 `lstat` 得到 `ENOENT`。本机原始回执 `.tmp/g0-host-preflight-20261129.f9xGso/host-receipt.txt` 为 1,686 bytes，SHA-256 为 `6b48fb28340360b2cea009d3f9c47b87350a34c7c93106a0b2ec15483eae5192`。仓内副本仅移除传输层最后一个空行，保留两帧访问记录、凭据、路径和各退出码。[本批实测回执](2026-11-29-ax-b01-g0-host-preflight.txt)

**决定**：该宿主、专用身份、三个固定制品的路径预检限定通过。一次性入口只调用预检且已清理。下一批单独审阅首启的受保护执行入口、精确配置、资源、回执和退出条件，并取得首启授权。本批没有启动虚拟机或运行 solver。G0 仍为 `evidence-insufficient-stop-before-wiring`，实际首启、块与 inode 硬限、写别名及独立终止仍待验收。

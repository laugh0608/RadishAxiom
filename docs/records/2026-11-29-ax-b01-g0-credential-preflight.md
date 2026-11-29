# AX-B01 G0 专用执行身份预检复核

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

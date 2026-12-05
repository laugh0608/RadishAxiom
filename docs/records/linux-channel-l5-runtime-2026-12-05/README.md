# L5 采集脚本实际使用的 BusyBox 与 musl（2026-12-05）

**评审结论。** 固定 Alpine 3.23.5 镜像里的 BusyBox 和 musl 加载器，已分别对回 Alpine 签名的 APK 载荷。包元数据给出了固定的源配方提交，两个源归档以及配方列出的 61 个补丁均已按 SHA-512 核对。所有者已审阅一次本机只读诊断的限定用途，选择“保留待接受”。镜像维持 `not-accepted`，L5 暂缓创建和启动。此次复核基线为 `dev` 的 `69f3847`。 [分项回执](receipt.json) · [镜像发布与已验签根归档](../2026-12-05-linux-channel-l5-source-review.md)

## 实际执行哪些文件

L4 启动器对子进程调用 `execveat`，路径是 `/bin/busybox`，参数是 `busybox sh -c <固定正文>`。采集正文调用同一路径的 `awk`、`head`、`od`、`readlink`、`stat` 和 `uname`。本次对回 L4 的 6,263,080 字节 ELF，其中完整正文只出现一次。以上七个入口均在普通动态构建的固定配置中启用。脚本中的 `printf`、`test` 等由该 shell 提供。 [启动器](../../../crates/solver-bootstrap-linux/src/channel_init.rs) · [采集正文](../../../scripts/cvc5-build-support/inspect_linux_host.sh)

| 根文件系统对象 | 包与实测绑定 |
| --- | --- |
| `/bin/busybox` | `busybox 1.37.0-r30`。919,304 bytes，SHA-256 为 `dd10691d81c84f0182f5af5f1583d566ddc0b9d0d9fc46b41b99b83c398306dd`。ELF 的解释器是 `/lib/ld-musl-aarch64.so.1`，唯一的动态依赖为 `libc.musl-aarch64.so.1`。 |
| `/lib/ld-musl-aarch64.so.1` | `musl 1.2.5-r23`。723,480 bytes，SHA-256 为 `fc61b6e11fd8c6bfee3235865249cd78eea34aa36d88277e6008038031160993`。`/lib/libc.musl-aarch64.so.1` 指向这个实际文件。其 ELF 的解释器和动态依赖列表均为空。 |
| `/bin/sh` | `busybox-binsh 1.37.0-r30` 只提供指向 `/bin/busybox` 的别名。三个包的归属已分别核对，L4 直接调用第一行的路径。 |

## 包签名与镜像字节

从已经过 Alpine 发布主钥验签的固定 minirootfs 读出包公钥 `alpine-devel@lists.alpinelinux.org-616ae350.rsa.pub`。用 OpenSSL 4.0.3 验证三个 APK v2 压缩控制段上的 RSA PKCS#1 v1.5 / SHA-1 签名，再验证其中记录的数据段 SHA-256。两个 ELF 的字节和两个符号链接的目标分别与根归档一致。前批已将该归档与固定 OCI 层的 514 项相对路径对齐。SHA-1 是这些包实际使用的历史签名算法。 [包格式](https://man.archlinux.org/man/apk-v2.5.en) · [前批树比较](../cvc5-control-plane-2026-11-01/image-source-comparison.json)

发布目录对固定 musl APK 返回 HTTP 404。通过 HTTP Range 从同版官方标准 ISO 的目录和包区段取得 416,104 字节原包，再从同一 ISO 取回签名 APKINDEX。两次读取分别传输了 438,632 和 35,565 字节，均检查了 Content-Range 与同一 ETag。验签对象为 APK 和 APKINDEX，ISO 整盘签名未复核。索引和 minirootfs 安装记录中，三个包的控制段标识、版本、配方提交和架构分别对得上。`busybox-binsh` 已签包内声明为 `noarch`，已签 aarch64 索引和安装记录均写为 `aarch64`，两种标记指向同一控制段。每个包均通过篡改控制段和篡改数据段的拒绝检查，篡改索引也被拒绝。 [Alpine 3.23.5 官方发布目录](https://dl-cdn.alpinelinux.org/alpine/v3.23/releases/aarch64/) · [独立重放入口](check-apks.py)

## 补丁与许可归属

| 构建输入 | 复核结果 |
| --- | --- |
| BusyBox | 源归档的 LICENSE 将整体列为 GPL-2.0-only。所用七项实现文件的许可头另有各自归属，`ash.c` 与 `od.c` 还保留加州大学 Regents 的原始声明。44 个补丁的 SHA-512 与固定配方一致，顺序与 aarch64 构建日志逐项一致。其中 3 个直接修改 `shell/ash.c`，2 个直接修改 `editors/awk.c`，另有 5 个仅改测试目录。其余条目按实际修改路径留档，共用代码仍属于同一 BusyBox ELF。 [固定配方](https://github.com/alpinelinux/aports/blob/1e823a60eb85606954b3a5af5f8e5bbd1ea680cf/main/busybox/APKBUILD) · [构建日志](https://build.alpinelinux.org/buildlogs/build-3-23-aarch64/main/busybox/busybox-1.37.0-r30.log) · [上游许可说明](https://busybox.net/license.html) |
| BusyBox 链接输入 | 构建日志显示安装了 `utmps-static 0.1.3.1-r0` 和 `skalibs-static 2.14.4.0-r0`，检查阶段的链接命令明确传入 `-Bstatic -lutmps -lskarnet`。两份对应版本的配方均声明 ISC，已按配方核对源包，并记录其中 COPYING、AUTHORS 的摘要。两份 COPYING 均列有 Laurent Bercot。具体归档成员对最终 ELF 的贡献仍缺生产链接 map。 [utmps 源归档](https://skarnet.org/software/utmps/utmps-0.1.3.1.tar.gz) · [skalibs 源归档](https://skarnet.org/software/skalibs/skalibs-2.14.4.0.tar.gz) |
| musl | 主包声明 MIT，原包 COPYRIGHT 与前批留存原文逐字节一致，列有 Rich Felker 等贡献者以及各组成部分的归属。构建日志包含 AArch64 的 `memcpy.S`、`memset.S`（文件头列 Arm Limited、MIT）和 TRE 的 `regcomp.c`（版权归 Ville Laurikari，COPYRIGHT 记载 BSD 两条款）。17 个补丁按配方摘要和应用顺序对齐，其中有补丁涉及加载器的 `ldso/dynlink.c` 和 TLS 初始化。配方将 libc 实体放到加载器路径，`musl-utils` 的工具与复合许可另属子包。 [固定配方](https://github.com/alpinelinux/aports/blob/8aef0c37b0ad23dc4137f0e4755b97a59dc698b8/main/musl/APKBUILD) · [构建日志](https://build.alpinelinux.org/buildlogs/build-3-23-aarch64/main/musl/musl-1.2.5-r23.log) · [上游源归档](https://musl.libc.org/releases/musl-1.2.5.tar.gz) |

累计复核十份配方的 139 个 SHA-512 条目，现有材料匹配 100 项，前批为 38 项。本轮新增的是上述 61 个补丁和 musl 源归档。61 个补丁中有 56 个带邮件作者字段。另 5 个记录固定配方提交之前或当时最近一次变更该路径的 aports 提交与作者，原补丁的独立权利人和逐项授权仍未确认。清单逐行给出配方顺位、SHA-512 和上游日志中的修改路径。 [补丁清单](patches.tsv) · [来源与归属回执](receipt.json)

## 镜像输入决定

候选仅覆盖 `docker.io/library/alpine@sha256:d858bb5442632a31bd4bca6c5e601dbe6b536fd7942092ea6a08a0a95805693c` 的 Linux arm64/v8 镜像，拟用于本机一次 L5 只读诊断。可依赖的事实为官方发布登记、已签名源归档与层内容的匹配，以及上述三个已签包的载荷。2026-12-05，所有者在了解以下剩余边界后选择“保留待接受”。若取得可验证的 OCI 签署身份，或与当前缺项直接相关的新组成材料，可据此重新评审。

- OCI manifest 及 SLSA、SBOM 声明的签署身份仍未建立。包签名、上游 HTTPS 构建日志和配方提交各自覆盖对应对象，构建未逐字节复现。
- 镜像其余 13 个已安装包仍可访问。其来源与许可采用前次包矩阵所列范围。本次对象级链接归属及五份补丁的授权缺项见上文。软件分发、嵌入项目运行时及构建 solver 超出此次本地用途。
- 宿主有效 seccomp、proc 与普通 UID 权限、共享路径独占、资源和单 CID 清理仍待核定。容器创建与启动须另行授权。 [前次 16 包矩阵](../2026-12-05-linux-channel-l5-source-review.md) · [宿主验收条件](../2026-12-05-linux-channel-l5-execution-review.md)

## 重放

从仓库根目录运行下列命令。脚本只读固定原包，在临时目录中验证签名后输出 JSON。输出应与回执中的 `apk_review` 一致。原始下载、构建日志、分段读取记录及组合核对程序 `assemble.py` 均留存在本机忽略目录 `.tmp/linux-channel-l5-runtime-sources-20261205/`。

```sh
python3 -B docs/records/linux-channel-l5-runtime-2026-12-05/check-apks.py \
  .tmp/linux-channel-image-audit-2026-11-01/sources/original-minirootfs.tar.gz \
  .tmp/linux-channel-l5-runtime-sources-20261205/apk \
  .tmp/linux-channel-l5-runtime-sources-20261205/APKINDEX.tar.gz
```

原包重放结果与回执一致，补丁清单可逐字节重算。替换成错误根归档时，重放入口在读取 APK 前拒绝。镜像检查的 20 项测试、诊断通道的 16 项测试及仓库基线检查均通过。

## 全部安装包与镜像路径

在 `28e45e5` 基线上，复用已验签的 3.23.5 发布索引和三个原包，从同版 aarch64 标准 ISO 分段取得其余 13 个 APK（共 3,095,489 字节）。逐段检查 HTTP 206、Content-Range、固定 ETag 和索引声明的包大小。16 个包均通过同一根归档公钥的控制段签名及数据段 SHA-256 校验。每个包的控制段标识、包名、版本、来源、许可声明和 aports 提交均对回已签索引与安装数据库。5 个包的控制段声明为 `noarch`，同一标识在发布索引及安装数据库中均记为 `aarch64`。每包详情、ISO 区段与摘要见[全量回执](installed-packages.json)。 [Alpine 官方发布目录](https://dl-cdn.alpinelinux.org/alpine/v3.23/releases/aarch64/) · [APK v2 格式](https://man.archlinux.org/man/apk-v2.5.en)

16 个数据段合并后有 207 条不同路径，其中 109 项是普通文件或符号链接。逐包对回安装数据库的文件归属与校验和后，又将每条路径与已签 minirootfs 作比较。对固定 OCI 层重放原树比较，仍为 514 项相对路径一致。下表按根归档内实际存在的路径计数。 [镜像层比较回执](../cvc5-control-plane-2026-11-01/image-source-comparison.json)

| 路径数 | 核对结果 |
| ---: | --- |
| 204 | 类型、权限、UID、GID 以及普通文件内容或符号链接目标与签名包直接相同。其中 96 个目录，108 个文件或链接。 |
| 1 | 对 `etc/shadow` 的签名包原文仅执行一次发布脚本所列的账户锁定变换，即与镜像字节相同。权限均为 `0640`，GID 从 0 变为 42。回执仅保留摘要及 GID。 |
| 303 | 数据段之外的 BusyBox 链接逐项与已签包的 applet 路径清单一致，字面目标均为 `/bin/busybox`。清单中的第 304 项 `bin/sh` 已由 `busybox-binsh` 直接交付，计入第一行。发布脚本在安装时指定 `--no-script`，随后单独创建缺少的链接。 |
| 6 | APK 状态文件。核对了架构、仓库列表、world 中的 6 个已安装包名，以及安装数据库中的包身份与文件归属。脚本库内的 7 个安装钩子均与已签控制段逐字节匹配，唯一一条 trigger 登记与 BusyBox 控制段一致。 |
| **514** | 根归档与固定镜像层的全部相对路径均已纳入比较。 |

包中另有 `dev/pts` 和 `dev/shm` 两个目录，同版成像脚本的 `dev/*` 排除规则与它们在发布归档中缺席一致。此次从原包正向比较，也解释了历史检查保留的 `etc/shadow` 差异。历史检查的退出码及原回执继续保留。 [固定版本成像脚本](https://raw.githubusercontent.com/alpinelinux/aports/v3.23.5/scripts/genrootfs.sh)

新增材料补足了其余 13 个二进制包与镜像的关系。已签 APK 的许可字段属于包方声明，源码输入的 100 / 139 项匹配以及链接成员和补丁归属仍按前批范围。OCI 发布者及构建声明的签署身份仍待确认，所有者的“保留待接受”决定继续生效。宿主资格和 L5 实际运行未验收。

从仓库根目录重放，标准输出与全量回执中的 `replay` 对照。原三包命令的输出逐字节一致。对新增包分别篡改控制段和数据段，以及替换 applet 链接目标、安装钩子摘要或 trigger 登记，五个负例均被拒绝。整个复核仅读包，未执行其中的脚本或程序。

```sh
python3 -B docs/records/linux-channel-l5-runtime-2026-12-05/check-apks.py \
  .tmp/linux-channel-image-audit-2026-11-01/sources/original-minirootfs.tar.gz \
  .tmp/linux-channel-l5-runtime-sources-20261205/apk \
  .tmp/linux-channel-l5-runtime-sources-20261205/APKINDEX.tar.gz \
  --remaining-apks .tmp/linux-channel-l5-installed-20261205/apk
```

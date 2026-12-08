# L5 固定镜像的发布者、构建与包来源复核（2026-12-05）

Alpine 发布主钥的分离签名通过，覆盖 Docker 配方实际引用的 `alpine-minirootfs-3.23.5-aarch64.tar.gz`。Docker Official Images 登记、平台发布记录和本地镜像导出也对上了同一 arm64/v8 manifest。镜像继续为 `not-accepted`。现有签名覆盖源归档，OCI manifest、构建者身份及两份镜像声明的签名身份仍待确认。此次只读查询公开来源并检查本地留存材料。 [分项回执](2026-12-05-linux-channel-l5-source-receipt.json) · [本次复核前的执行决定](2026-12-05-linux-channel-l5-execution-review.md)

## 从发布记录到本地镜像

| 对象 | 实际核对与范围 |
| --- | --- |
| Docker Official Images | 在固定提交 `fe29341e…` 重算 Git commit、根树、`library` 子树及 `library/alpine` blob。该条目将标签 `3.23.5` 的 `arm64v8` 指向 `alpinelinux/docker-alpine@4ad948cc…` 的 `aarch64/`。GitHub 对登记提交报告 `verified=true / valid`。本地复核了 Git 对象关系，提交签名状态取自 GitHub。 [固定发布登记](https://github.com/docker-library/official-images/blob/fe29341ed3ad4b1ee75e63a74e3b629aee4502c0/library/alpine) |
| Alpine 构建输入 | 重算源提交所指的根树、`aarch64` 子树及其中两个 blob。Dockerfile 以 `scratch` 为基底，将唯一的源归档加入根目录，设置默认命令 `/bin/sh`。归档为 4,021,949 bytes，SHA-256 为 `d9a77cb31f715c56afa4f0a5aa42c04cfde813b70ad74a64725902b09c29a6cc`。GitHub 将该源提交标记为 `unsigned`。 [固定源目录](https://github.com/alpinelinux/docker-alpine/tree/4ad948cca27e7a605aa63ae1c59c22081a2c6d13/aarch64) |
| Alpine 发布者 | 用前批留存并对照过 Alpine 发布页的公钥验签。签署主钥指纹为 `0482D84022F52DF1C4E7CD43293ACD0907D9495A`，签署时间为 `2026-06-22T08:56:46Z`，算法为 RSA-4096 / SHA-512。内存中翻转归档首字节、替换成 3.24.4 的签名，两次均返回密码学签名不匹配。撤销检查限于留存公钥。 [3.23.5 分离签名](https://dl-cdn.alpinelinux.org/alpine/v3.23/releases/aarch64/alpine-minirootfs-3.23.5-aarch64.tar.gz.asc) · [公钥与工具来源](2026-11-22-ax-b01-g0-alpine-release-signatures.md) |
| 平台、配置和镜像层 | Docker Hub 标签 index 为 `fd791d74…`，其唯一 Linux arm64/v8 项为 `sha256:d858bb5442632a31bd4bca6c5e601dbe6b536fd7942092ea6a08a0a95805693c`。固定的 Docker Library 历史记录也列有该 index 和 manifest，目标平台段的 config、压缩层摘要与本地导出一致。该历史记录的提交为 `unsigned`。源归档与镜像层有 514 项相对路径在八个字段上一致，运行时根目录元数据和挂载另计。 [标签查询](https://hub.docker.com/v2/namespaces/library/repositories/alpine/tags/3.23.5) · [固定历史记录](https://github.com/docker-library/repo-info/blob/f5d45a2849a028bf1713441aca5ba9362558c25a/repos/alpine/remote/3.23.5.md) · [树比较](cvc5-control-plane-2026-11-01/image-source-comparison.json) |
| 构建声明与签名查找 | 导出中的 SLSA 声明写有上述源提交和构建目录，SLSA 与 SBOM 的 subject 都是目标平台摘要，两者均为 `authentication=not-established`。对 Docker Hub 的 index 和 manifest 两个摘要分别查询 OCI referrers，响应均为 HTTP 200、描述符列表为空。对两个摘要的传统 Cosign `sha256-<hex>.sig` 标签查询均为 HTTP 404。结论限于此次查询的仓库、入口和日期。 [声明原回执](cvc5-control-plane-2026-11-01/image-offline-inspection.json) · [查询回执](2026-12-05-linux-channel-l5-source-receipt.json) |

## 16 个安装包的来源与许可缺项

按安装数据库的 origin 将 16 个包对回 10 份固定 APKBUILD，重算配方 SHA-256。下表的“匹配”以配方的每个 SHA-512 条目计一次，在留存来源目录的文件和已验签 minirootfs 的普通文件中按原始字节查找。139 项中 38 项匹配，其中 2 项来自独立留存文件，36 项来自归档成员。101 项在这两个范围内没有匹配，包括 64 个以 `.patch` 结尾的输入。配方可含其他架构或子包所用材料，这些数目用于定位来源，不衡量本地诊断的许可充分性。 [各包固定提交、版本及声明](cvc5-control-plane-2026-11-01/image-offline-materials.json) · [逐配方匹配名称](2026-12-05-linux-channel-l5-source-receipt.json)

| 安装包 | 许可声明 | 匹配 / 条目 | 对本地材料的观察 |
| --- | --- | ---: | --- |
| alpine-release | MIT | 无外部校验条目 | `alpine-base` 配方的 `release()` 直接生成版本标识等文件。 |
| alpine-baselayout、alpine-baselayout-data | GPL-2.0-only | 12 / 14 | 12 个配置输入在归档内匹配。其余为 `usr_merge_nag.sh` 和 `hier.7`。 |
| alpine-keys | MIT | 18 / 18 | 归档内可对回 18 份公钥字节。APK 包签名验证仍是独立事项。 |
| apk-tools、libapk | GPL-2.0-only | 0 / 3 | 缺固定源归档、补丁及 `_apk`。 |
| busybox、busybox-binsh、ssl_client | GPL-2.0-only | 7 / 75 | 匹配上游源包、BusyBox 配置和 5 个归档成员。已留存源包内 LICENSE。68 项未匹配，其中 44 项为补丁。 |
| ca-certificates-bundle | MPL-2.0 AND MIT | 0 / 1 | 缺配方指定的证书来源归档及其中的许可、归属材料。 |
| musl、musl-utils | musl 为 MIT，musl-utils 为 MIT AND BSD-2-Clause AND GPL-2.0-or-later | 1 / 23 | 匹配 `ldconfig`，另有上游 musl COPYRIGHT。缺配方指定的源归档、17 个补丁及 4 份 C 源文件，子包许可另见原矩阵。 |
| libcrypto3、libssl3 | Apache-2.0 | 0 / 2 | 缺 OpenSSL 源归档和 `auxv.patch`。 |
| scanelf | GPL-2.0-only | 0 / 2 | 缺 pax-utils 源归档和 `unsigned.patch`。 |
| zlib | Zlib | 0 / 1 | 缺配方指定的固定源归档。 |

## 复查与接续

验签使用 Go 1.26.7、本地缓存的 `golang.org/x/crypto v0.50.0` 和前批验签程序的同一套检查，替换为本次固定文件、摘要和签署日期窗口。来源目录沿用 `.tmp/linux-channel-image-audit-2026-11-01/sources/`。新取得的 13 份公开响应正文共 73,870 bytes。它们与本批验签源码、组合检查程序和原始输出均在本机忽略目录 `.tmp/linux-channel-l5-source-20261205/`。从仓库根目录运行 `python3 .tmp/linux-channel-l5-source-20261205/assemble.py` 可从留存输入重算 Git 对象、平台绑定和逐配方匹配并输出回执。分离签名也可用固定公钥和固定归档独立复核。 [输入摘要及验签结果](2026-12-05-linux-channel-l5-source-receipt.json)

下一步先依据 L4 采集正文，定位实际会执行的 BusyBox 与 musl loader，再按固定配方补查影响这些文件的补丁、子包来源及归属。其余可访问包的用途和缺项按上表保留。若采用发布登记、已验签源归档及相对树匹配来信任这一次本地诊断镜像，须由所有者确认固定 manifest、用途及剩余的 OCI 签名与包材料缺口。宿主权限、资源与单实例清理仍按原执行决定验收。 [L4 采集正文](../../scripts/cvc5-build-support/inspect_linux_host.sh) · [单次执行的宿主条件](2026-12-05-linux-channel-l5-execution-review.md#单次执行需要哪些观察)

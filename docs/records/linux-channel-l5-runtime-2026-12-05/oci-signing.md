# L5 固定 OCI manifest 的发布者签署复核（2026-12-05）

**发布者签署身份仍为 `not-established`。** Docker Hub 的三个索引都能按字节绑定到同一个 Linux arm64/v8 manifest。Sigstore 透明日志中确有针对该摘要的记录，现有材料仍缺少可验签的发布声明正文，以及签署密钥获准发布 `docker.io/library/alpine` 的依据。所有者对本机一次 L5 诊断选择的“保留待接受”继续生效。基线为 `dev` 的 `ce98655`。 [分项回执](oci-signing.json) · [镜像输入决定](README.md#镜像输入决定)

## 固定了哪些字节

目标为 `sha256:d858bb5442632a31bd4bca6c5e601dbe6b536fd7942092ea6a08a0a95805693c`，1,025 字节。分别按标签和摘要取回下表三个索引，重算原始响应的 SHA-256。每个索引的 Linux arm64/v8 描述符都给出该摘要和长度。三个仓库按摘要取回的平台 manifest 与留存镜像导出逐字节一致。 [Docker 官方发布流程](https://github.com/docker-library/faq#an-images-source-changed-in-git-now-what)

| 发布位置 | 索引 SHA-256 | 字节 |
| --- | --- | ---: |
| `docker.io/library/alpine:3.23.5` | `fd791d74b68913cbb027c6546007b3f0d3bc45125f797758156952bc2d6daf40` | 9,218 |
| `docker.io/arm64v8/alpine:3.23.5` | `a1ca79b43f3bb4ea33276c47c38522dfe3a31aed2df415a794ed5f32f10cb6ee` | 1,412 |
| `docker.io/oisupport/staging-arm64v8`，按声明中的构建标签取回 | `f2c4e5881c021d4eb88f19595e255464759739e91810d6daed61399fb5170e12` | 1,462 |

三个索引还列有同一份 838 字节的声明 manifest（`3484adf2…`），其引用注解指向目标平台。按该 manifest 的两个层描述符重算 SPDX 和 SLSA v0.2 正文的长度、摘要，两个正文的所有 subject 都指向目标。两份正文均为原始 in-toto Statement，来源声明自述的 builder 是 `https://github.com/docker-library`。导出的原始字节中没有随附签名封装。前次验过的 Alpine 发布签名覆盖 minirootfs，16 个包签名分别覆盖 APK。 [声明摘要与 subject](oci-signing.json) · [导出检查](../cvc5-control-plane-2026-11-01/image-offline-inspection.json) · [已签发布归档](../2026-12-05-linux-channel-l5-source-review.md)

## 查到了哪些签署材料

| 来源 | 实测结果与覆盖范围 |
| --- | --- |
| Docker Hub OCI 引用 | 在每个仓库分别查其父索引、平台 manifest、声明 manifest，共 9 组。按摘要查询的 referrers 均为 HTTP 200、空列表，无下一页。对应 `sha256-<hex>`、`.sig` 和 `.att` 三种标签均为 HTTP 404 `MANIFEST_UNKNOWN`。 |
| Docker Content Trust / Notary v1 | `library/alpine` 返回 root v2 和 targets v1540。同服务 root 自签及其授权 targets 密钥的 ECDSA 签名均验证成功。解码全部 198 个目标的 SHA-256，未匹配本批平台、三个父索引或声明 manifest。列表最高三段版本为 3.22.1，没有 3.23.5，也没有委派角色。timestamp 与 snapshot 返回 HTTP 500，当前元数据的新鲜度未能验证。架构仓库的 root 和 targets 返回 HTTP 404。Docker 公告将服务整体下线定在 2026-12-08。 [退役时间表](https://www.docker.com/blog/docker-content-trust-retirement-and-migration-guidance/) |
| GitHub Artifact Attestations | 通过已认证的只读 API，在 `docker-library`、`docker`、`alpinelinux` 三个组织下，按平台、通用父索引、架构父索引及声明 manifest 摘要查询，12 次均为 HTTP 404。同一接口对已发布的 GitHub CLI 制品返回 HTTP 200、两份声明。结论限于这些组织、本次可见范围及四个摘要。 [组织查询接口](https://docs.github.com/en/rest/orgs/attestations#list-attestations) |
| Docker Scout | 对 `library/alpine` 三个摘要的外部 referrers 及匿名令牌请求均为 HTTP 401，查询结果未知。Docker 公布的 DHI 签署钥适用范围为 Hardened Images 和 charts，其公钥指纹也与本次 Rekor 裸公钥均不相同。 [DHI 密钥与适用范围](https://docs.docker.com/dhi/how-to/verify/) |

### Rekor 日志命中

按平台摘要查到 51 条，按通用父索引查到 668 条，按声明 manifest 查到 51 条。按架构父索引、暂存父索引及两份声明正文的摘要均返回空列表。合计 770 个不同 UUID，逐一取回了条目。Rekor v1 的摘要搜索为尽力索引，这些数量只描述本次响应。 [公开查询接口](https://github.com/sigstore/rekor/blob/main/openapi.yaml) · [逐次计数、UUID 集合摘要及样例](oci-signing.json)

- **收录可验证。** 从 Sigstore 固定版本的信任根文件取出日志公钥，核对其指纹、有效期和条目的日志 ID。全部 770 条的签名时间戳（SET）、从原始条目到树根的 Merkle 包含证明及树检查点签名均通过。日志钥来源固定到下列 Git 版本，本批未重放 Sigstore 自身的 TUF 根更新历史。 [固定日志公钥来源](https://github.com/sigstore/root-signing/blob/c704a1a4b08a35e3c5d6d6a15af8117e4d8daa43/targets/trusted_root.json)
- **发布者归属仍缺依据。** 这 770 条均为 DSSE v0.0.1。直接命中平台的 51 条只有两把裸公钥，SPKI SHA-256 为 `4896acea…`（26 条）和 `7cfbaea4…`（25 条）。条目保留签名、公钥、封装摘要和载荷摘要，缺少签名覆盖的原始正文。所有载荷摘要与三份索引、平台 manifest、声明 manifest、导出的两份声明正文均无匹配。带证书的 6 条均来自通用父索引查询，其中 5 条证书列出其他 GitHub 工作流，1 条列出 CircleCI 项目标识。现有证据无法把这些身份或裸公钥归属到该镜像的授权发布者。 [DSSE 条目格式](https://pkg.go.dev/github.com/sigstore/rekor@v1.5.5/pkg/types/dsse) · [单条平台记录](https://rekor.sigstore.dev/api/v1/log/entries/108e9186e8c5677a24147bc5fe40fe362eae62e51d8d71683ed2fb135f955b12f71cee1103c17a83)

## 重放与恢复条件

从仓库根运行下列命令，用本机留存的公开响应、日志条目和镜像导出重算本批回执。中间材料在忽略目录中，仓内回执保留完整目标摘要、查询地址或查询键、时间、数量和用于比对的指纹。离线检查还验证了翻转一个 manifest 字节、改写 Notary 签名正文或改写日志时间戳正文均会被拒绝。

```sh
python3 -B .tmp/linux-channel-l5-oci-signer-20261205/review.py
cmp .tmp/linux-channel-l5-oci-signer-20261205/receipt.json \
    docs/records/linux-channel-l5-runtime-2026-12-05/oci-signing.json
```

可重开镜像复审的材料是发布者的原始签名包或签署元数据，带可独立核定的授权公钥或证书身份，并覆盖固定平台摘要，或覆盖能按原始字节追到该平台的父索引。若取得上述两把公钥之一的发布授权及对应 DSSE 正文，可直接按回执中的公钥指纹和载荷摘要复查。宿主的 seccomp、proc、共享源独占和单 CID 清理仍按既有条件单独验收。 [L5 宿主条件](../2026-12-05-linux-channel-l5-execution-review.md#单次执行需要哪些观察)

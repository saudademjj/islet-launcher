# 安全问题报告 / Security Policy

## 支持的版本 / Supported versions

只为最新发布的版本修复安全问题。
Security fixes go into the latest release only.

## 报告方式 / Reporting a vulnerability

请**不要**在公开 Issue 里报告安全问题。到仓库的 [Security → Report a vulnerability](https://github.com/saudademjj/islet-launcher/security/advisories/new) 私下提交，写清楚：

- 受影响的版本和系统；
- 复现步骤或概念验证；
- 可能造成的影响。

一般会在一周内回复。修复发布之前请不要公开细节；修复后会在 Release 说明里致谢（如果你愿意）。

Please **do not** report security problems in public issues. Use [Security → Report a vulnerability](https://github.com/saudademjj/islet-launcher/security/advisories/new) with the affected version and system, steps to reproduce and the impact. Expect a reply within a week; please keep details private until a fix is released.

## 范围 / Scope

特别关心的问题 / Of particular interest:

- 账号令牌泄露（写进文件、日志或上传的日志） / sign-in tokens leaking into files, logs or uploaded logs
- 下载内容的校验被绕过（游戏文件、Java、EasyTier、更新包） / bypassing verification of downloaded game files, Java, EasyTier or updates
- 界面能读写数据目录以外的文件，或执行任意命令 / the UI reading or writing outside the data folder, or running arbitrary commands
- P2P 联机房间被未授权的人加入或窃听 / unauthorized access to or eavesdropping on P2P rooms

模组、整合包和服务器本身的安全问题请报告给它们的作者。
Problems in third-party mods, modpacks or servers belong with their authors.

## 发布完整性与签名 / Release Integrity & Signing

- **更新清单 Ed25519 签名**：应用内更新在解析 `latest.json` 前强制校验 `latest.json.sig` 的 Ed25519 签名（域分隔前缀 `islet-update-v1\n`），随后再校验下载包的 SHA-256。官方构建内置公钥为 `e+MCX42PdGRjRDPOY0H58Es1fnIaKejPj8OMEoAW1KA=`，私钥仅保存于受保护的发布机密 `UPDATE_SIGNING_KEY`。
- **SLSA 构建溯源证明**：发布工作流通过 `actions/attest-build-provenance` 为全部三端产物与校验文件签发 Sigstore 溯源证明，可通过 `gh attestation verify <file> -R saudademjj/islet-launcher` 验证。
- **可选代码签名**：Windows（`WINDOWS_CERTIFICATE`）与 macOS（`APPLE_CERTIFICATE` + 公证）发布链路均已内置可选代码签名支持，配置证书机密后自动启用。

- **Ed25519-signed update manifests**: In-app updates verify `latest.json.sig` (domain-separated with `islet-update-v1\n`) against the compiled-in official Ed25519 public key (`e+MCX42PdGRjRDPOY0H58Es1fnIaKejPj8OMEoAW1KA=`) before parsing `latest.json`, then verify the downloaded package's SHA-256.
- **SLSA build provenance**: Release builds emit GitHub Sigstore build provenance attestations (`actions/attest-build-provenance`) for all release packages, verifiable via `gh attestation verify <file> -R saudademjj/islet-launcher`.
- **Optional OS code signing**: Both Windows (`WINDOWS_CERTIFICATE`) and macOS (`APPLE_CERTIFICATE` + notarization) release pipelines support optional code signing certificates via repository secrets.

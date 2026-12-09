# 安装说明

[English](INSTALL.en.md)

安装包在 [Releases](https://github.com/saudademjj/islet-launcher/releases/latest) 页面。安装包目前没有代码签名，第一次打开时系统可能会提示风险，下面写了各系统的处理方法。

想确认下载的文件完整无误，除了核对 Release 页 `SHA256SUMS.txt` 里的 SHA-256，也可以用 GitHub CLI 验证该安装包由本仓库公开工作流构建（SLSA Build Provenance）：

```powershell
Get-FileHash .\Islet-0.5.11-x64-setup.exe -Algorithm SHA256   # Windows
```

```bash
shasum -a 256 Islet-0.5.11-arm64.dmg                        # macOS / Linux
gh attestation verify Islet-0.5.11-arm64.dmg -R saudademjj/islet-launcher
```

应用内自动更新在解析 `latest.json` 前会强制使用内置 Ed25519 公钥校验 `latest.json.sig` 数字签名（公钥：`e+MCX42PdGRjRDPOY0H58Es1fnIaKejPj8OMEoAW1KA=`），签名无效或缺失时会直接拒绝更新。

## Windows

系统要求：64 位 Windows 10 或 11。ARM 电脑（骁龙等）请下载文件名里带 `arm64` 的版本。

- **安装版** `Islet-<版本>-x64-setup.exe`：双击安装，不需要管理员权限。之后在启动器里点更新会自动完成覆盖并重启。
- **免安装版** `Islet-<版本>-x64-portable.exe`：放到任意可写文件夹双击运行；数据仍然保存在 `%APPDATA%\com.saudade.mclauncher`，同样支持在启动器里原地更新。

如果出现「Windows 已保护你的电脑」，点「更多信息 → 仍要运行」。

启动器用系统的 WebView2 显示界面。Windows 11 和更新过的 Windows 10 自带；安装版在缺少时会自动下载，免安装版打不开时请先安装 [WebView2 运行时](https://developer.microsoft.com/microsoft-edge/webview2/)。

## macOS

系统要求：macOS 12 或更新。Apple 芯片下载 `arm64`，Intel 芯片下载 `x86_64`。

1. 打开 `Islet-<版本>-arm64.dmg`（Intel 为 `Islet-<版本>-x86_64.dmg`），按窗口提示把左侧的「Islet」拖进右侧的「应用程序」（Applications）文件夹，再从「应用程序」中打开（不要直接从 DMG 镜像里运行）。
2. 第一次打开如果提示「无法验证开发者」：在「应用程序」里右键点它 →「打开」→「打开」。较新的 macOS 上需要到「系统设置 → 隐私与安全性」底部点「仍要打开」。

从「应用程序」运行时可以在启动器里直接更新。

## Linux（实验性）

需要 x86_64 或 ARM64 系统和 WebKitGTK 4.1（Ubuntu 22.04 / Debian 12 及更新的发行版自带）。ARM64 请把下面文件名里的 `x86_64` 换成 `aarch64`、`amd64` 换成 `arm64`。

- **AppImage**：`chmod +x Islet-<版本>-x86_64.AppImage` 后运行。以 AppImage 运行时可以在启动器里直接更新。
- **deb**：`sudo apt install ./Islet-<版本>-amd64.deb`。

微软账号令牌保存在 Secret Service（GNOME 钥匙圈、KWallet 等），没有运行这类服务时无法保存登录状态。

## 卸载

- Windows：在「设置 → 应用」里卸载；免安装版直接删除 exe。
- macOS：把「Islet」移到废纸篓。
- Linux：删除 AppImage；deb 安装的在软件管理器里卸载。

卸载不会删除游戏数据。需要彻底清除时，先备份想留的存档（各世界目录下的 `minecraft/saves`），再删除数据目录：

| 系统 | 数据目录 |
|---|---|
| Windows | `%APPDATA%\com.saudade.mclauncher` |
| macOS | `~/Library/Application Support/com.saudade.mclauncher` |
| Linux | `~/.local/share/com.saudade.mclauncher` |

微软账号令牌另存在系统凭据库，服务名为 `com.saudade.mclauncher.auth`，可以在 Windows 凭据管理器或 macOS「钥匙串访问」里删除。

## 遇到问题

- 游戏崩溃时启动器会自动分析原因，多数情况下可以一键修复。
- 启动器自己的日志在数据目录下的 `logs/`。
- 仍然解决不了，请[提交 Issue](https://github.com/saudademjj/islet-launcher/issues/new/choose)，附上日志面板里「上传日志求助」得到的链接。

---

非 Minecraft 官方产品，未经 Mojang 或 Microsoft 批准，亦无关联（NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.）。

<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="104" alt="">

# 草岛 Islet

**小而快的独立第三方 Minecraft Java 版启动器。**<br>
草岛采用 Rust 内核与系统原生 WebView，独立管理每个世界。

[![Release](https://img.shields.io/github/v/release/saudademjj/islet-launcher?style=flat-square&label=release&color=7fb238&labelColor=17321f)](https://github.com/saudademjj/islet-launcher/releases/latest)
[![Platforms](https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-7fb238?style=flat-square&labelColor=17321f)](#下载)
[![License](https://img.shields.io/github/license/saudademjj/islet-launcher?style=flat-square&color=7fb238&labelColor=17321f)](LICENSE)

**[官网](https://saudade.me/islet-launcher/?lang=zh)** · **[下载](https://github.com/saudademjj/islet-launcher/releases/latest)** · [安装说明](docs/INSTALL.md) · [微软登录配置](docs/azure-setup.md) · [问题反馈](https://github.com/saudademjj/islet-launcher/issues) · [English](README.md)

<sub>非 Minecraft 官方产品，未经 Mojang 或 Microsoft 批准，亦无关联。</sub>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/zh/home-dark.png">
  <img src="docs/images/zh/home-light.png" alt="草岛首页：当前世界的像素风景和大号「开始游戏」按钮">
</picture>

</div>

<br>

<table>
<tr>
<td width="33%" valign="top">
<img src="docs/images/icons/drop.svg" width="40" alt=""><br>
<b>体积小巧</b><br>
草岛使用 Rust 内核和系统自带的 WebView。Windows 安装包大小为 5&nbsp;MB，程序启动后直接显示主界面。
</td>
<td width="33%" valign="top">
<img src="docs/images/icons/signal.svg" width="40" alt=""><br>
<b>自建节点联机与开服</b><br>
支持填写自建 EasyTier 节点进行加密 Scaffolding（<code>U/</code>）点对点联机，也支持自有服务器 SSH 隧道转发与一键导出/部署独立服务端。
</td>
<td width="33%" valign="top">
<img src="docs/images/icons/mod.svg" width="40" alt=""><br>
<b>模组管理</b><br>
在同一界面搜索 Modrinth 与 CurseForge，支持中文名称检索。草岛自动安装所需的前置依赖，并支持一键更新全部模组。
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/images/icons/aid.svg" width="40" alt=""><br>
<b>崩溃诊断</b><br>
草岛读取游戏崩溃日志并识别最可能的原因。对于常见错误，草岛提供按钮直接执行修复。
</td>
<td valign="top">
<img src="docs/images/icons/play.svg" width="40" alt=""><br>
<b>自动下载</b><br>
首次启动时，草岛从 Mojang 官方服务器下载游戏文件和对应版本的 Java。设置中支持 BMCLAPI 镜像、断点续传与哈希校验。
</td>
<td valign="top">
<img src="docs/images/icons/block.svg" width="40" alt=""><br>
<b>世界隔离</b><br>
每个世界使用独立目录存放游戏版本、加载器、模组和存档。每个世界还会显示独立的像素风景。
</td>
</tr>
</table>

## 截图

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/images/zh/worlds.png" alt="世界页：每个世界一张卡片，各有各的生物群系">
<p align="center"><b>世界</b><br>此页面用独立卡片显示每个世界。每个世界单独保存游戏版本、加载器、存档与像素生物群系。</p>
</td>
<td width="50%" valign="top">
<img src="docs/images/zh/multiplayer.png" alt="联机页：房间码、已连接的玩家和网络体检">
<p align="center"><b>联机</b><br>此页面显示当前房间码、已连接玩家和网络状态。</p>
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/images/zh/mods.png" alt="模组下载页：按世界的版本和加载器筛选的 Modrinth 结果">
<p align="center"><b>模组</b><br>此页面按当前世界的 Minecraft 版本和加载器自动筛选兼容模组。</p>
</td>
<td valign="top">
<img src="docs/images/zh/crash.png" alt="崩溃弹窗：列出两条可能原因，各带修复按钮">
<p align="center"><b>崩溃诊断</b><br>此弹窗读取崩溃日志，列出可能原因，并为常见错误提供直接修复按钮。</p>
</td>
</tr>
</table>

## 下载

| 系统 | 安装包 |
| :-- | :-- |
| **Windows** 10 / 11 · x64 | `Islet-<版本>-x64-setup.exe` 安装版<br>`Islet-<版本>-x64-portable.exe` 免安装版 |
| **Windows** 11 · ARM | `Islet-<版本>-arm64-setup.exe` · `Islet-<版本>-arm64-portable.exe` |
| **macOS** 12+ · Apple 芯片 | `Islet-<版本>-arm64.dmg` |
| **macOS** 12+ · Intel | `Islet-<版本>-x86_64.dmg` |
| **Linux** x64 · 实验性 | `Islet-<版本>-x86_64.AppImage` · `Islet-<版本>-amd64.deb` |
| **Linux** ARM64 · 实验性 | `Islet-<版本>-aarch64.AppImage` · `Islet-<版本>-arm64.deb` |

请前往[最新版本](https://github.com/saudademjj/islet-launcher/releases/latest)页面下载安装包。安装包暂未添加代码签名。首次打开时，Windows 与 macOS 会显示安全提示，请按[安装说明](docs/INSTALL.md)操作。

> [!NOTE]
> 草岛仅通过官方 Microsoft OAuth 2.0（外部浏览器 PKCE 或设备代码）与 Xbox Live 登录，并在每次启动游戏前通过 Mojang 官方接口校验 Minecraft Java 版正版所有权；不支持离线账号与第三方替代认证。正式发行版已内置通过 Mojang 审核的 Azure App ID，下载后可直接使用微软正版登录；从源码自行构建时，详见 [docs/azure-setup.md](docs/azure-setup.md)。

## 更多功能

- **加载器**：支持 Fabric、Quilt、Forge、NeoForge、OptiFine（本地 `.jar` 导入）、Legacy Fabric、LiteLoader 和 Cleanroom。
- **整合包与服务端导出**：浏览 Modrinth 与 CurseForge，支持导入 `.mrpack` 和 `.zip` 文件。可将世界导出为整合包，或导出为可直接运行的服务端（启用 `online-mode=true`，自动移除仅客户端模组，保留单人存档与背包数据）。
- **云服务器部署**：通过 SSH 一键将世界部署到 Linux 云服务器并自动安装 Java。可在草岛内启停、备份、查看控制台和同步模组。导出的好友整合包预填服务器地址，进服前自动补齐缺失模组。
- **服务端创建**：从零创建服务端项目，支持原版、Fabric、Quilt、Forge、NeoForge，以及插件端 Paper 和 Purpur。支持从 Modrinth 添加模组或插件并配置介绍、难度与白名单，随后可导出部署目录（执行 `sh islet.sh setup` 启动）或通过 SSH 一键部署。草岛按目标主机配置自动设置内存、JVM 参数和视距。
- **资源包与光影**：支持在启动器内调整资源包顺序。光影缺少 Iris 或 Oculus 时，草岛会提示依赖需求。
- **存档与地图**：每次游玩结束后自动备份存档，并支持手动备份、恢复、导入和导出。支持从 CurseForge 下载地图，Minecraft 1.20 及以上版本可直接启动进入指定存档。
- **模组配置**：可在草岛内直接编辑 `config/` 目录中的配置文件。每次保存时，草岛自动保留上一版本备份。
- **服务器列表**：同步游戏内服务器列表，显示实时延迟并支持一键加入。
- **账号**：使用官方 Microsoft OAuth 2.0（PKCE 与设备代码）登录，完成 Xbox Live 及 Minecraft Java 版正版所有权校验，支持官方皮肤上传与正版披风切换。
- **世界导入**：支持从官方启动器、HMCL、PCL、Prism Launcher 和 MultiMC 导入世界。
- **快捷操作与集成**：支持 ⌘K / Ctrl+K 命令面板、拖入文件安装、桌面快捷方式和 Discord 状态显示。
- **隐私**：不收集任何遥测数据，登录令牌仅保存在系统钥匙串中。
- **语言与主题**：支持简体中文、繁体中文（v0.5.14 起）与 English，提供浅色和深色主题。

若发行版未配置只读 CurseForge 代理，可在「设置 → 下载」填入个人免费的 API Key 以启用 CurseForge 搜索。

## 从源码构建

需要 Rust stable、Node.js 20+，以及 [Tauri 的系统依赖](https://tauri.app/start/prerequisites/)。

```bash
npm install
npm run tauri dev   # 完整的应用，真实后端
npm run dev         # 只看界面：演示数据，浏览器打开 http://localhost:5173
```

欢迎通过 [GitHub Issues](https://github.com/saudademjj/islet-launcher/issues) 反馈问题或提交 Pull Request，详见 [CONTRIBUTING.md](CONTRIBUTING.md)；安全问题请按 [SECURITY.md](SECURITY.md) 私下报告，或联系维护者 [@saudademjj](https://github.com/saudademjj)。

## 致谢

[BMCLAPI](https://bmclapidoc.bangbang93.com/) 提供可选下载镜像 · [Modrinth](https://modrinth.com/) 与 [CurseForge](https://www.curseforge.com/) 提供模组和整合包 · [EasyTier](https://github.com/EasyTier/EasyTier) 支撑 P2P 联机 · [Fusion Pixel](https://github.com/TakWolf/fusion-pixel-font) 像素字体 · [mclo.gs](https://mclo.gs/) 日志分享 · [Tauri](https://tauri.app/)，以及 [THIRD-PARTY.md](docs/THIRD-PARTY.md) 里的所有开源项目

## 许可

[GPL-3.0](LICENSE)。非 Minecraft 官方产品，未经 Mojang 或 Microsoft 批准，亦无关联（NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.）。

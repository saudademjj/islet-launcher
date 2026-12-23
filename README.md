<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="104" alt="">

# Islet

**A small, fast, independent third-party launcher for Minecraft: Java Edition.**<br>
Islet uses a Rust core and your system WebView to keep each world isolated.

[![Release](https://img.shields.io/github/v/release/saudademjj/islet-launcher?style=flat-square&label=release&color=7fb238&labelColor=17321f)](https://github.com/saudademjj/islet-launcher/releases/latest)
[![Platforms](https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-7fb238?style=flat-square&labelColor=17321f)](#download)
[![License](https://img.shields.io/github/license/saudademjj/islet-launcher?style=flat-square&color=7fb238&labelColor=17321f)](LICENSE)

**[Website](https://saudade.me/islet-launcher/?lang=en)** · **[Download](https://github.com/saudademjj/islet-launcher/releases/latest)** · [Install guide](docs/INSTALL.en.md) · [Microsoft sign-in](docs/azure-setup.en.md) · [Issues](https://github.com/saudademjj/islet-launcher/issues) · [简体中文](README.zh-CN.md)

<sub>NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.</sub>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en/home-dark.png">
  <img src="docs/images/en/home-light.png" alt="Islet's home screen: the current world on its pixel-art landscape, with a big Play button">
</picture>

</div>

<br>

<table>
<tr>
<td width="33%" valign="top">
<img src="docs/images/icons/drop.svg" width="40" alt=""><br>
<b>Compact size</b><br>
Islet uses a Rust core and the system WebView. The Windows installer is 5&nbsp;MB, and the launcher opens directly to the main window.
</td>
<td width="33%" valign="top">
<img src="docs/images/icons/signal.svg" width="40" alt=""><br>
<b>Self-hosted multiplayer &amp; servers</b><br>
Configure your own EasyTier node for encrypted Scaffolding (<code>U/</code>) P2P rooms, forward over SSH, or export and deploy a dedicated <code>online-mode=true</code> server to your own host.
</td>
<td width="33%" valign="top">
<img src="docs/images/icons/mod.svg" width="40" alt=""><br>
<b>Mod management</b><br>
Search Modrinth and CurseForge from one interface. Islet installs required dependencies automatically and updates all installed mods in one step.
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/images/icons/aid.svg" width="40" alt=""><br>
<b>Crash diagnosis</b><br>
Islet reads the game crash log and identifies the probable cause. For common errors, Islet shows a button to correct the error.
</td>
<td valign="top">
<img src="docs/images/icons/play.svg" width="40" alt=""><br>
<b>Automatic download</b><br>
On first launch, Islet downloads the game files and the required Java version from Mojang. Settings include an optional BMCLAPI mirror, resume support, and hash checks.
</td>
<td valign="top">
<img src="docs/images/icons/block.svg" width="40" alt=""><br>
<b>World isolation</b><br>
Each world uses a separate directory for its game version, loader, mods, and save files. Each world also shows an independent pixel landscape.
</td>
</tr>
</table>

## Screenshots

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/images/en/worlds.png" alt="Worlds page: a card for each world, each with its own biome">
<p align="center"><b>Worlds</b><br>This page shows each world on a separate card. Each world keeps its own game version, loader, save files, and pixel biome.</p>
</td>
<td width="50%" valign="top">
<img src="docs/images/en/multiplayer.png" alt="Multiplayer page: a room code, connected players and network health">
<p align="center"><b>Multiplayer</b><br>This page shows the active room code, connected players, and network status.</p>
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/images/en/mods.png" alt="Mod browser showing Modrinth results for the world's version and loader">
<p align="center"><b>Mods</b><br>This page filters mod results by the active world's Minecraft version and loader.</p>
</td>
<td valign="top">
<img src="docs/images/en/crash.png" alt="Crash dialog listing two likely causes, each with a fix button">
<p align="center"><b>Crash diagnosis</b><br>This dialog reads the crash log, lists probable causes, and shows buttons to correct common errors.</p>
</td>
</tr>
</table>

## Download

| System | Package |
| :-- | :-- |
| **Windows** 10 / 11 · x64 | `Islet-<version>-x64-setup.exe` installer<br>`Islet-<version>-x64-portable.exe` portable |
| **Windows** 11 · ARM | `Islet-<version>-arm64-setup.exe` · `Islet-<version>-arm64-portable.exe` |
| **macOS** 12+ · Apple silicon | `Islet-<version>-arm64.dmg` |
| **macOS** 12+ · Intel | `Islet-<version>-x86_64.dmg` |
| **Linux** x64 · experimental | `Islet-<version>-x86_64.AppImage` · `Islet-<version>-amd64.deb` |
| **Linux** ARM64 · experimental | `Islet-<version>-aarch64.AppImage` · `Islet-<version>-arm64.deb` |

Download the packages from the **[latest release](https://github.com/saudademjj/islet-launcher/releases/latest)**. The packages do not have code signatures yet. Before the first launch, Windows and macOS show a security prompt. Follow the [install guide](docs/INSTALL.en.md) to open the application.

> [!NOTE]
> Islet authenticates exclusively through official Microsoft OAuth 2.0 (external-browser PKCE or device code) and Xbox Live sign-in, and verifies Minecraft: Java Edition ownership via Mojang's official APIs before every launch. Offline accounts and third-party authentication servers are not supported. Official releases include a Mojang-approved Azure App ID for Microsoft sign-in out of the box; for source builds, see [docs/azure-setup.en.md](docs/azure-setup.en.md).

## Additional features

- **Loaders**: Fabric, Quilt, Forge, NeoForge, OptiFine (local `.jar` import), Legacy Fabric, LiteLoader, and Cleanroom.
- **Modpacks and server export**: Browse Modrinth and CurseForge, and import `.mrpack` and `.zip` files. Export a world as a modpack or as a ready-to-run server (`online-mode=true`, client-only mods removed, save data and inventory included).
- **Cloud server deployment**: Deploy a world to a Linux server over SSH in one step, with automatic Java installation. Start, stop, back up, view the console, and sync mods from Islet. Export a client pack with the server address pre-filled so players download missing mods before they join.
- **Server creation**: Create a server project from scratch with Vanilla, Fabric, Quilt, Forge, NeoForge, Paper, or Purpur. Add mods or plugins from Modrinth, configure MOTD, difficulty, and whitelist, then export a folder (`sh islet.sh setup`) or deploy over SSH. Islet sets memory, JVM flags, and view distance to match the host machine.
- **Resource packs and shaders**: Reorder resource packs inside the launcher. Islet notifies you when a shader requires Iris or Oculus.
- **Saves and maps**: Islet creates automatic backups after each session and supports manual backup, restore, import, and export. Download maps from CurseForge, and launch directly into a save on Minecraft 1.20 or newer.
- **Mod configuration**: Edit files in `config/` inside Islet. Islet keeps the previous version on every save.
- **Server list**: Access the Minecraft server list with live latency checks and one-click join.
- **Accounts**: Sign in with official Microsoft OAuth 2.0 (PKCE or device code), Xbox Live, and Minecraft: Java Edition ownership verification. Manage official skins and owned capes.
- **World import**: Import worlds from the official Minecraft Launcher, HMCL, PCL, Prism Launcher, and MultiMC.
- **Shortcuts and integrations**: Use the ⌘K / Ctrl+K command palette, drag-and-drop file installation, desktop shortcuts, and Discord Rich Presence.
- **Privacy**: Islet collects no telemetry and stores sign-in tokens only in your system keychain.
- **Localization and themes**: Supports English, Simplified Chinese, and Traditional Chinese (v0.5.14 and later), in light and dark themes.

CurseForge search works automatically when built with a read-only CurseForge HTTPS proxy (`MC_LAUNCHER_CURSEFORGE_URL`), or after entering a free personal API key in Settings → Download.

## Build from source

You need Rust (stable), Node.js 20+ and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```bash
npm install
npm run tauri dev   # the app with its real backend
npm run dev         # just the interface, with demo data, at http://localhost:5173
```

Bug reports, questions, and pull requests are welcome via [GitHub Issues](https://github.com/saudademjj/islet-launcher/issues) (see [CONTRIBUTING.md](CONTRIBUTING.md)). For security reports or maintainer contact, see [SECURITY.md](SECURITY.md) or GitHub profile [@saudademjj](https://github.com/saudademjj).

## Thanks

[BMCLAPI](https://bmclapidoc.bangbang93.com/) for the optional download mirror · [Modrinth](https://modrinth.com/) and [CurseForge](https://www.curseforge.com/) for mods and modpacks · [EasyTier](https://github.com/EasyTier/EasyTier) for peer-to-peer rooms · [Fusion Pixel](https://github.com/TakWolf/fusion-pixel-font) for the pixel font · [mclo.gs](https://mclo.gs/) for log sharing · [Tauri](https://tauri.app/), and every project in [THIRD-PARTY.md](docs/THIRD-PARTY.md)

## License

[GPL-3.0](LICENSE). NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.

<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="104" alt="">

# Islet

**A tiny, fast, independent third-party launcher for Minecraft: Java Edition.**<br>
Every world is its own little island. Friends are one room code away.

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
<b>Tiny</b><br>
A Rust core on the WebView your system already has. The Windows installer is 5&nbsp;MB.
</td>
<td width="33%" valign="top">
<img src="docs/images/icons/signal.svg" width="40" alt=""><br>
<b>Play together</b><br>
Open your world to LAN and share a room code. Friends join over an encrypted peer-to-peer link with no port forwarding, using standard Scaffolding (`U/`) room codes.
</td>
<td width="33%" valign="top">
<img src="docs/images/icons/mod.svg" width="40" alt=""><br>
<b>Mods without the hunt</b><br>
Search Modrinth and CurseForge. Dependencies come along, and updating everything takes one click.
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/images/icons/aid.svg" width="40" alt=""><br>
<b>Crashes, explained</b><br>
Islet reads the crash log, tells you what went wrong in plain words, and fixes the common causes in one click.
</td>
<td valign="top">
<img src="docs/images/icons/play.svg" width="40" alt=""><br>
<b>Just press Play</b><br>
The game and the right Java download on first launch from Mojang's official servers (optional BMCLAPI mirror in Settings): fast, resumable, every file verified.
</td>
<td valign="top">
<img src="docs/images/icons/block.svg" width="40" alt=""><br>
<b>One world, one island</b><br>
Each world keeps its own version, loader, mods and saves, and gets a pixel landscape of its own.
</td>
</tr>
</table>

## Screenshots

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/images/en/worlds.png" alt="Worlds page: a card for each world, each with its own biome">
<p align="center"><b>Worlds</b> · every world on its own card</p>
</td>
<td width="50%" valign="top">
<img src="docs/images/en/multiplayer.png" alt="Multiplayer page: a room code, connected players and network health">
<p align="center"><b>Multiplayer</b> · share a code, see who's in</p>
</td>
</tr>
<tr>
<td valign="top">
<img src="docs/images/en/mods.png" alt="Mod browser showing Modrinth results for the world's version and loader">
<p align="center"><b>Mods</b> · only what fits your version and loader</p>
</td>
<td valign="top">
<img src="docs/images/en/crash.png" alt="Crash dialog listing two likely causes, each with a fix button">
<p align="center"><b>Crash help</b> · what went wrong, and how to fix it</p>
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

Get them from the **[latest release](https://github.com/saudademjj/islet-launcher/releases/latest)**. The packages aren't code-signed yet, so Windows and macOS will check with you before the first launch; the [install guide](docs/INSTALL.en.md) shows what to click.

> [!NOTE]
> Islet authenticates exclusively through official Microsoft OAuth 2.0 (external-browser PKCE or device code) and Xbox Live sign-in, and verifies Minecraft: Java Edition ownership via Mojang's official APIs before every launch. Offline accounts and third-party authentication servers are not supported. Built-in Microsoft sign-in activates once Mojang approves Islet's Azure App ID (see [docs/azure-setup.en.md](docs/azure-setup.en.md)).

## Everything else

- **Loaders**: Fabric, Quilt, Forge, NeoForge, OptiFine, Legacy Fabric, LiteLoader, Cleanroom
- **Modpacks and servers**: browse Modrinth and CurseForge, import `.mrpack` and `.zip`; export a world as a modpack, or as a server ready to run (`online-mode=true`, client-only mods left out, your save and inventory brought along)
- **From singleplayer to your own server**: deploy a world to a Linux cloud server over SSH in one step (Java installed for you), then start, stop, back up, use the console and sync mods from the launcher; friends get a pack with the address filled in, and missing mods are fetched before they join
- **Server page**: start a server project from scratch (vanilla, Fabric, Quilt, Forge, NeoForge, or Paper and Purpur for plugins), add mods or plugins from Modrinth, set the MOTD, difficulty and whitelist, then export a folder with `sh islet.sh setup` or deploy over SSH; memory, JVM flags and view distance fit the machine it runs on
- **Packs and shaders**: reorder resource packs; Islet tells you when a shader needs Iris or Oculus
- **Saves and maps**: automatic backups after you play, plus manual backup, restore, import and export; maps from CurseForge; jump straight into a save on 1.20+
- **Mod configs**: edit the files in `config/` inside the launcher, with the previous version kept on every save
- **Servers**: the game's own list, with live ping and one-click join
- **Accounts**: official Microsoft OAuth 2.0 (PKCE and device code) with Xbox Live and Minecraft: Java Edition ownership verification, plus official skin and owned-cape management
- **Moving in**: bring worlds over from the official launcher, HMCL, PCL, Prism and MultiMC
- **Shortcuts**: ⌘K / Ctrl+K command palette, drag-and-drop installs, desktop shortcuts, Discord status
- **Private**: no telemetry, and sign-in tokens stay in your system keychain
- English and Simplified Chinese, light and dark

CurseForge search works out of the box when built with a CurseForge key (or proxy), or with a free API key in Settings → Download.

## Build it yourself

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

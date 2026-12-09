/* Islet (草岛) promotional website runtime.
   - Procedural pixel terrain, hills, clouds, stars, sun & moon ported from web/src/lib/pixel.ts & biome.ts
   - Bilingual ZH/EN switcher synced with all 5 real screenshots
   - Light/Dark theme toggle synced with home-light.png / home-dark.png
   - Smart OS/architecture detection + silent GitHub Releases API hydration with v0.5.11 static fallback
   - Interactive screenshot tabs + keyboard-accessible lightbox */

(function () {
  "use strict";

  const REPO = "saudademjj/islet-launcher";
  const RELEASE_API = `https://api.github.com/repos/${REPO}/releases/latest`;
  const RELEASE_CACHE_KEY = "islet-site-release-v1";
  const LANG_KEY = "islet-site-lang";
  const THEME_KEY = "islet-site-theme";
  const BIOME_KEY = "islet-site-biome";

  /* ---------- static v0.5.11 release fallback ---------- */

  const FALLBACK_RELEASE = {
    tag: "v0.5.11",
    version: "0.5.11",
    date: "2026-12-10",
    htmlUrl: `https://github.com/${REPO}/releases/tag/v0.5.11`,
    checksumsUrl: `https://github.com/${REPO}/releases/download/v0.5.11/SHA256SUMS.txt`,
    packages: {
      "win-x64-setup": {
        url: `https://github.com/${REPO}/releases/download/v0.5.11/Islet-0.5.11-x64-setup.exe`,
        size: 5850871,
      },
      "win-x64-portable": {
        url: `https://github.com/${REPO}/releases/download/v0.5.11/Islet-0.5.11-x64-portable.exe`,
        size: 18034688,
      },
      "win-arm64-setup": {
        url: `https://github.com/${REPO}/releases/download/v0.5.11/Islet-0.5.11-arm64-setup.exe`,
        size: 5147567,
      },
      "win-arm64-portable": {
        url: `https://github.com/${REPO}/releases/download/v0.5.11/Islet-0.5.11-arm64-portable.exe`,
        size: 15874048,
      },
      "mac-arm64-dmg": {
        url: `https://github.com/${REPO}/releases/download/v0.5.11/Islet-0.5.11-arm64.dmg`,
        size: 7245658,
      },
      "mac-x64-dmg": {
        url: `https://github.com/${REPO}/releases/download/v0.5.11/Islet-0.5.11-x86_64.dmg`,
        size: 8091366,
      },
      "linux-x64-appimage": {
        url: `https://github.com/${REPO}/releases/download/v0.5.11/Islet-0.5.11-x86_64.AppImage`,
        size: 88771064,
      },
      "linux-x64-deb": {
        url: `https://github.com/${REPO}/releases/download/v0.5.11/Islet-0.5.11-amd64.deb`,
        size: 11139690,
      },
      "linux-arm64-appimage": {
        url: `https://github.com/${REPO}/releases/download/v0.5.11/Islet-0.5.11-aarch64.AppImage`,
        size: 86260232,
      },
      "linux-arm64-deb": {
        url: `https://github.com/${REPO}/releases/download/v0.5.11/Islet-0.5.11-arm64.deb`,
        size: 10507222,
      },
    },
  };

  /* ---------- copy dictionary (ZH / EN, zero em dashes) ---------- */

  const COPY = {
    zh: {
      pageTitle: "草岛 Islet · 小而快的 Minecraft Java 版启动器",
      pageDesc: "小而快的独立第三方 Minecraft Java 版启动器。采用 Rust 内核与系统原生 WebView，每个世界独立运行。",
      brandName: "草岛",
      navFeatures: "核心特性",
      navScreenshots: "界面预览",
      navDownload: "下载",
      langToggle: "EN",
      langAria: "Switch to English",
      themeToDark: "切换到深色主题",
      themeToLight: "切换到浅色主题",
      heroEyebrowMid: "Windows · macOS · Linux",
      heroEyebrowRight: "5 MB 安装包",
      heroTitle: "每个世界都是一座小岛",
      heroLead: "小而快的独立第三方 Minecraft Java 版启动器。采用 Rust 内核与系统原生 WebView，每个世界独立管理。",
      heroAllPlatforms: "全部平台",
      heroGithub: "GitHub 源码",
      heroSubnote: "GPL-3.0 开源 · 零遥测",
      heroHomeAlt: "草岛首页：当前世界的像素风景和大号开始游戏按钮",
      biomeCaption: "群系",
      biomes: {
        plains: "平原",
        cherry: "樱花林",
        taiga: "针叶林",
        mushroom: "蘑菇岛",
      },
      dlPrimaryLabels: {
        "win-x64": "下载 Windows 版",
        "win-arm64": "下载 Windows ARM64 版",
        "mac-arm64": "下载 macOS (Apple 芯片)",
        "mac-x64": "下载 macOS (Intel)",
        "linux-x64": "下载 Linux (x64 AppImage)",
        "linux-arm64": "下载 Linux (ARM64 AppImage)",
        fallback: "下载最新版本",
      },
      featuresEyebrow: "核心特性",
      featuresHeading: "轻快上手，把精力留给游戏",
      features: [
        {
          title: "体积小巧",
          desc: "草岛使用 Rust 内核和系统自带的 WebView。Windows 安装包大小为 5 MB，程序启动后直接显示主界面。",
        },
        {
          title: "自建节点联机与开服",
          desc: "支持填写自建 EasyTier 节点进行加密 Scaffolding (U/) 点对点联机，也支持自有服务器 SSH 隧道转发与一键导出/部署独立服务端。",
        },
        {
          title: "模组管理",
          desc: "在同一界面搜索 Modrinth 与 CurseForge，支持中文名称检索。草岛自动安装所需的前置依赖，并支持一键更新全部模组。",
        },
        {
          title: "崩溃诊断",
          desc: "草岛读取游戏崩溃日志并识别最可能的原因。对于常见错误，草岛提供按钮直接执行修复。",
        },
        {
          title: "自动下载",
          desc: "首次启动时，草岛从 Mojang 官方服务器下载游戏文件和对应版本的 Java。设置中支持 BMCLAPI 镜像、断点续传与哈希校验。",
        },
        {
          title: "世界隔离",
          desc: "每个世界使用独立目录存放游戏版本、加载器、模组和存档。每个世界还会显示独立的像素风景。",
        },
      ],
      alsoItems: [
        "支持 Fabric / Forge / NeoForge 等 8 种加载器",
        "一键 SSH 云端开服",
        "支持从 HMCL / PCL / Prism / MultiMC 导入世界",
        "零遥测，令牌仅存系统钥匙串",
      ],
      perfLink: "查看性能实测 →",
      shotsEyebrow: "界面预览",
      shotsHeading: "每个页面都为常用场景而做",
      zoomHint: "点击查看大图",
      shots: {
        worlds: {
          tab: "世界",
          title: "世界",
          caption: "此页面用独立卡片显示每个世界。每个世界单独保存游戏版本、加载器、存档与像素生物群系。",
          alt: "世界页：每个世界一张卡片，各有各的生物群系",
        },
        multiplayer: {
          tab: "联机",
          title: "联机",
          caption: "此页面显示当前房间码、已连接玩家和网络状态。你可以查看连接延迟与点对点链路状态。",
          alt: "联机页：房间码、已连接的玩家和网络体检",
        },
        mods: {
          tab: "模组",
          title: "模组",
          caption: "此页面按当前世界的 Minecraft 版本和加载器自动筛选模组。列表仅显示与该世界兼容的模组。",
          alt: "模组下载页：按世界的版本和加载器筛选的 Modrinth 结果",
        },
        crash: {
          tab: "崩溃诊断",
          title: "崩溃诊断",
          caption: "此弹窗读取崩溃日志并列出可能的原因。对于常见问题，每条诊断结果都附带直接执行修复的按钮。",
          alt: "崩溃弹窗：列出两条可能原因，各带修复按钮",
        },
      },
      dlEyebrow: "下载",
      dlHeading: "获取草岛",
      dlAllReleases: "所有历史版本与更新日志 →",
      dlDetectedBadge: "当前系统",
      dlExperimentalBadge: "实验性",
      osRows: {
        "win-x64": { name: "Windows 10 / 11", sub: "64 位 · x64" },
        "win-arm64": { name: "Windows 11", sub: "ARM64 (骁龙等)" },
        "mac-arm64": { name: "macOS 12+", sub: "Apple 芯片 (M1 / M2 / M3 / M4)" },
        "mac-x64": { name: "macOS 12+", sub: "Intel 芯片 (x86_64)" },
        "linux-x64": { name: "Linux x64", sub: "需要 WebKitGTK 4.1" },
        "linux-arm64": { name: "Linux ARM64", sub: "需要 WebKitGTK 4.1" },
      },
      pkgLabels: {
        setup: "安装版 (.exe)",
        portable: "免安装版 (.exe)",
        dmgArm: "下载 .dmg (arm64)",
        dmgX64: "下载 .dmg (x86_64)",
        appimage: "AppImage",
        deb: ".deb 安装包",
      },
      noticeAuthBefore: "草岛仅通过官方 Microsoft OAuth 2.0 与 Xbox Live 登录并校验 Minecraft Java 版正版所有权，不支持离线账号；正式发行版已内置通过 Mojang 审核的 Azure App ID 可直接登录，源码构建详见",
      noticeAuthLink: "微软登录配置",
      noticeAuthEnd: "。",
      noticeAuthHref: `https://github.com/${REPO}/blob/main/docs/azure-setup.md`,
      noticeSignBefore: "安装包暂未代码签名，Windows 与 macOS 首次打开时请按",
      noticeSignLink: "安装说明",
      noticeSignHref: `https://github.com/${REPO}/blob/main/docs/INSTALL.md`,
      noticeSignMid: "放行，也可核对 ",
      noticeSignEnd: " 校验文件完整性。",
      footerLicense: "GPL-3.0 开源软件",
      footerInstall: "安装说明",
      footerInstallHref: `https://github.com/${REPO}/blob/main/docs/INSTALL.md`,
      footerPerf: "性能测试",
      footerIssues: "问题反馈",
      footerThirdParty: "第三方许可",
      footerDisclaimer: "非 Minecraft 官方产品，未经 Mojang 或 Microsoft 批准，亦无关联。NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.",
      lbPrev: "上一张",
      lbNext: "下一张",
      lbClose: "关闭",
    },
    en: {
      pageTitle: "Islet · A small, fast launcher for Minecraft: Java Edition",
      pageDesc: "A small, fast, independent third-party launcher for Minecraft: Java Edition built with Rust and Tauri. Each world runs in isolation.",
      brandName: "Islet",
      navFeatures: "Features",
      navScreenshots: "Screenshots",
      navDownload: "Download",
      langToggle: "中文",
      langAria: "切换到简体中文",
      themeToDark: "Switch to dark theme",
      themeToLight: "Switch to light theme",
      heroEyebrowMid: "Windows · macOS · Linux",
      heroEyebrowRight: "5 MB installer",
      heroTitle: "Every world is its own little island.",
      heroLead: "A small, fast, independent third-party launcher for Minecraft: Java Edition. It uses a Rust core and your system WebView to keep each world isolated.",
      heroAllPlatforms: "All platforms",
      heroGithub: "View on GitHub",
      heroSubnote: "GPL-3.0 open source · No telemetry",
      heroHomeAlt: "Islet home screen showing the current world on its pixel-art landscape with a large Play button",
      biomeCaption: "Biome",
      biomes: {
        plains: "Plains",
        cherry: "Cherry Grove",
        taiga: "Taiga",
        mushroom: "Mushroom Island",
      },
      dlPrimaryLabels: {
        "win-x64": "Download for Windows",
        "win-arm64": "Download for Windows ARM64",
        "mac-arm64": "Download for macOS (Apple Silicon)",
        "mac-x64": "Download for macOS (Intel)",
        "linux-x64": "Download for Linux (x64 AppImage)",
        "linux-arm64": "Download for Linux (ARM64 AppImage)",
        fallback: "Download latest",
      },
      featuresEyebrow: "HIGHLIGHTS",
      featuresHeading: "Out of your way, into your world",
      features: [
        {
          title: "Compact size",
          desc: "Islet uses a Rust core and the system WebView. The Windows installer is 5 MB, and the launcher opens directly to the main window.",
        },
        {
          title: "Self-hosted multiplayer & servers",
          desc: "Configure your own EasyTier node for encrypted Scaffolding (U/) peer-to-peer rooms, forward over SSH, or export and deploy a dedicated online-mode=true server to your own host.",
        },
        {
          title: "Mod management",
          desc: "Search Modrinth and CurseForge from one interface. Islet installs required dependencies automatically and updates all installed mods in one step.",
        },
        {
          title: "Crash diagnosis",
          desc: "Islet reads the game crash log and identifies the probable cause. For common errors, Islet shows a button to correct the error.",
        },
        {
          title: "Automatic download",
          desc: "On first launch, Islet downloads the game files and the required Java version from Mojang. Settings include an optional BMCLAPI mirror, resume support, and hash checks.",
        },
        {
          title: "World isolation",
          desc: "Each world uses a separate directory for its game version, loader, mods, and save files. Each world also shows an independent pixel landscape.",
        },
      ],
      alsoItems: [
        "8 loaders incl. Fabric, Quilt, Forge & NeoForge",
        "One-step SSH cloud server deploy",
        "Import worlds from Official, HMCL, PCL, Prism & MultiMC",
        "No telemetry, tokens stay in system keychain",
      ],
      perfLink: "Performance notes →",
      shotsEyebrow: "SCREENSHOTS",
      shotsHeading: "Built for what you actually do",
      zoomHint: "Click to enlarge",
      shots: {
        worlds: {
          tab: "Worlds",
          title: "Worlds",
          caption: "This page shows each world on a separate card. Each world keeps its own game version, loader, save files, and pixel biome.",
          alt: "Worlds page showing a card for each world with its own pixel biome",
        },
        multiplayer: {
          tab: "Multiplayer",
          title: "Multiplayer",
          caption: "This page shows the active room code, connected players, and network status. You can check connection latency and peer-to-peer link health here.",
          alt: "Multiplayer page showing a room code, connected players, and network health",
        },
        mods: {
          tab: "Mods",
          title: "Mods",
          caption: "This page filters mod results by the active world's Minecraft version and loader. The list shows only compatible mods for that world.",
          alt: "Mod browser showing Modrinth results for the world's version and loader",
        },
        crash: {
          tab: "Crash help",
          title: "Crash help",
          caption: "This dialog reads the crash log and lists the probable causes. For common issues, each entry includes a button to correct the error.",
          alt: "Crash dialog listing likely causes, each with a fix button",
        },
      },
      dlEyebrow: "DOWNLOAD",
      dlHeading: "Get Islet",
      dlAllReleases: "All releases & changelog →",
      dlDetectedBadge: "Your system",
      dlExperimentalBadge: "Experimental",
      osRows: {
        "win-x64": { name: "Windows 10 / 11", sub: "64-bit · x64" },
        "win-arm64": { name: "Windows 11", sub: "ARM64" },
        "mac-arm64": { name: "macOS 12+", sub: "Apple silicon" },
        "mac-x64": { name: "macOS 12+", sub: "Intel (x86_64)" },
        "linux-x64": { name: "Linux x64", sub: "Requires WebKitGTK 4.1" },
        "linux-arm64": { name: "Linux ARM64", sub: "Requires WebKitGTK 4.1" },
      },
      pkgLabels: {
        setup: "Installer (.exe)",
        portable: "Portable (.exe)",
        dmgArm: "Download .dmg (arm64)",
        dmgX64: "Download .dmg (x86_64)",
        appimage: "AppImage",
        deb: ".deb package",
      },
      noticeAuthBefore: "Islet signs in exclusively through official Microsoft OAuth 2.0 and verifies Minecraft: Java Edition ownership via Mojang APIs (no offline accounts). Official releases include a Mojang-approved Azure App ID out of the box; for source builds, see ",
      noticeAuthLink: "Microsoft sign-in setup",
      noticeAuthEnd: ".",
      noticeAuthHref: `https://github.com/${REPO}/blob/main/docs/azure-setup.en.md`,
      noticeSignBefore: "Packages are not code-signed yet; check the ",
      noticeSignLink: "install guide",
      noticeSignHref: `https://github.com/${REPO}/blob/main/docs/INSTALL.en.md`,
      noticeSignMid: " for first-launch prompts, or verify downloads against ",
      noticeSignEnd: ".",
      footerLicense: "GPL-3.0 open source",
      footerInstall: "Install guide",
      footerInstallHref: `https://github.com/${REPO}/blob/main/docs/INSTALL.en.md`,
      footerPerf: "Performance",
      footerIssues: "Issues",
      footerThirdParty: "Third-party",
      footerDisclaimer: "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.",
      lbPrev: "Previous",
      lbNext: "Next",
      lbClose: "Close",
    },
  };

  /* ---------- authentic Islet biome definitions (from web/src/lib/biome.ts) ---------- */

  const DIRT = ["#8b5a33", "#74482a", "#a06b40"];

  const BIOMES = {
    plains: {
      id: "plains",
      seed: "islet-home-plains",
      sky: "#1e4027",
      top: ["#7fb238", "#64952a", "#9ccb52"],
      soil: DIRT,
      wood: "#6b4423",
      leaf: ["#3f7d31", "#326827"],
      flower: "#f2cf4a",
      flora: "oak",
    },
    cherry: {
      id: "cherry",
      seed: "islet-home-cherry",
      sky: "#33213a",
      top: ["#86b84c", "#6b9a3a", "#a2cf62"],
      soil: DIRT,
      wood: "#5b3a2f",
      leaf: ["#eba4c3", "#d684a9"],
      flower: "#f6c9dc",
      flora: "cherry",
    },
    taiga: {
      id: "taiga",
      seed: "islet-home-taiga",
      sky: "#162f2b",
      top: ["#6c9a4a", "#577f3b", "#83b05c"],
      soil: ["#7a5232", "#634127", "#8f6440"],
      wood: "#4e3423",
      leaf: ["#2e5a3e", "#244a32"],
      flower: "#c0473a",
      flora: "spruce",
    },
    mushroom: {
      id: "mushroom",
      seed: "islet-home-mushroom",
      sky: "#2a2240",
      top: ["#8f7c99", "#786784", "#a794b0"],
      soil: ["#7c5a3e", "#664830", "#8f6a4a"],
      wood: "#e6dccb",
      leaf: ["#b93c35", "#f1e7d6"],
      flower: "#b93c35",
      flora: "mushroom",
    },
  };

  function mixHex(a, b, t) {
    const pa = parseInt(a.slice(1), 16);
    const pb = parseInt(b.slice(1), 16);
    const ch = (shift) => Math.round(((pa >> shift) & 255) * (1 - t) + ((pb >> shift) & 255) * t);
    return `#${((ch(16) << 16) | (ch(8) << 8) | ch(0)).toString(16).padStart(6, "0")}`;
  }

  /* ---------- procedural pixel art engine (from web/src/lib/pixel.ts) ---------- */

  const PAINT_ORDER = [
    "x1", "x2", "s1", "s2", "m1", "m2", "c", "h1", "h2",
    "k", "k2", "o1", "o2", "o3", "v",
    "d", "d2", "d3", "g", "g2", "g3", "w", "l", "l2", "f",
  ];

  function hashSeed(seed) {
    let hash = 0x811c9dc5;
    for (let i = 0; i < seed.length; i++) {
      hash ^= seed.charCodeAt(i);
      hash = Math.imul(hash, 0x01000193);
    }
    return hash >>> 0;
  }

  function mulberry32(seed) {
    let a = seed;
    return function () {
      a = (a + 0x6d2b79f5) | 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  function createPainter() {
    const parts = {};
    return {
      rect(paint, x, y, w, h) {
        if (w <= 0 || h <= 0) return;
        if (!parts[paint]) parts[paint] = [];
        parts[paint].push(`M${x} ${y}h${w}v${h}h${-w}z`);
      },
      done(width, height) {
        const paths = {};
        for (const [paint, list] of Object.entries(parts)) {
          paths[paint] = list.join("");
        }
        return { width, height, paths };
      },
    };
  }

  function paintGrid(rows, legend) {
    const p = createPainter();
    rows.forEach((row, y) => {
      let x = 0;
      while (x < row.length) {
        const ch = row[x];
        let end = x + 1;
        while (end < row.length && row[end] === ch) end++;
        if (legend[ch]) p.rect(legend[ch], x, y, end - x, 1);
        x = end;
      }
    });
    return p.done(rows[0].length, rows.length);
  }

  function renderPixelSvg(art, unit, extraClass) {
    const svgNS = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(svgNS, "svg");
    svg.setAttribute("class", extraClass ? `pixel ${extraClass}` : "pixel");
    svg.setAttribute("width", String(art.width * unit));
    svg.setAttribute("height", String(art.height * unit));
    svg.setAttribute("viewBox", `0 0 ${art.width} ${art.height}`);
    svg.setAttribute("shape-rendering", "crispEdges");
    svg.setAttribute("aria-hidden", "true");
    for (const paint of PAINT_ORDER) {
      if (!art.paths[paint]) continue;
      const path = document.createElementNS(svgNS, "path");
      path.setAttribute("class", `px-${paint}`);
      path.setAttribute("d", art.paths[paint]);
      svg.appendChild(path);
    }
    return svg;
  }

  const B = 4;

  function drawStone(p, left, y, blocks, r) {
    p.rect("k", left, y, B, blocks * B);
    for (let b = 0; b < blocks; b++) {
      const by = y + b * B;
      if (r() < 0.5) p.rect("k2", left + Math.floor(r() * 3), by + Math.floor(r() * 3), 2, 1);
      const ore = r();
      const paint = ore < 0.05 ? "o1" : ore < 0.075 ? "o2" : ore < 0.085 && b >= blocks - 2 ? "o3" : null;
      if (paint) {
        p.rect(paint, left + 1, by + 1, 2, 1);
        p.rect(paint, left + (r() < 0.5 ? 0 : 2), by + 2, 2, 1);
      }
    }
  }

  function drawCave(p, heights, depth, height, r) {
    const cols = heights.length;
    const start = Math.floor(cols * (0.58 + r() * 0.2));
    const width = 6 + Math.floor(r() * 4);
    for (let i = 0; i < width && start + i < cols; i++) {
      const stoneBlocks = heights[start + i] - depth;
      if (stoneBlocks < 3) continue;
      const edge = Math.min(i, width - 1 - i);
      const tall = Math.min(stoneBlocks - 2, edge === 0 ? 1 : 2);
      const floor = height - B;
      p.rect("v", (start + i) * B, floor - tall * B - (edge === 0 ? 0 : 1), B, tall * B + (edge === 0 ? 0 : 1));
    }
  }

  function drawPlant(p, flora, left, top, r) {
    if (flora === "spruce") {
      const trunk = (2 + (r() < 0.5 ? 1 : 0)) * B;
      p.rect("w", left + 1, top - trunk, 2, trunk);
      let y = top - trunk + 2;
      for (const w of [12, 8, 10, 6, 8, 4, 2]) {
        p.rect("l", left + 2 - w / 2, y - 3, w, 3);
        y -= 3;
      }
      for (let i = 0; i < 5; i++) {
        p.rect("l2", left - 3 + Math.floor(r() * 10), top - trunk - 12 + Math.floor(r() * 14), 1, 1);
      }
      return;
    }
    if (flora === "mushroom") {
      const stem = 3 * B;
      p.rect("w", left + 1, top - stem, 2, stem);
      const cap = top - stem - B + 1;
      p.rect("l", left - 2 * B + 2, cap, 5 * B - 4, B);
      p.rect("l", left - B, cap - 2, 3 * B, 2);
      for (let i = 0; i < 5; i++) {
        p.rect("l2", left - 2 * B + 3 + Math.floor(r() * (5 * B - 6)), cap - 1 + Math.floor(r() * 4), 1, 1);
      }
      return;
    }
    if (flora === "cherry") {
      const trunk = 3 * B;
      p.rect("w", left + 1, top - trunk, 2, trunk);
      const canopy = top - trunk + 2;
      p.rect("l", left - 2 * B + 2, canopy - 2 * B, 5 * B - 4, 2 * B);
      p.rect("l", left - B, canopy - 3 * B, 3 * B, B);
      for (let i = 0; i < 9; i++) {
        p.rect("l2", left - 2 * B + 2 + Math.floor(r() * (5 * B - 4)), canopy - 3 * B + Math.floor(r() * 3 * B), 1, 1);
      }
      for (let i = 0; i < 3; i++) {
        p.rect("f", left - 2 * B + Math.floor(r() * 5 * B), top - 1, 1, 1);
      }
      return;
    }
    // oak
    const trunk = (2 + (r() < 0.5 ? 1 : 0)) * B;
    p.rect("w", left + 1, top - trunk, 2, trunk);
    const canopy = top - trunk + 2;
    p.rect("l", left - B, canopy - 2 * B, 3 * B, 2 * B);
    p.rect("l", left - B / 2, canopy - 3 * B, 2 * B, B);
    for (let i = 0; i < 7; i++) {
      p.rect("l2", left - B + Math.floor(r() * 3 * B), canopy - 3 * B + Math.floor(r() * 3 * B), 1, 1);
    }
  }

  function generateTerrain(seed, opts) {
    const r = mulberry32(hashSeed(seed));
    const height = (opts.maxHeight + opts.sky) * B;
    const p = createPainter();
    const heights = [];
    let h = Math.round((opts.minHeight + opts.maxHeight) / 2);
    for (let x = 0; x < opts.cols; x++) {
      if (r() < 0.28) h = Math.min(opts.maxHeight, Math.max(opts.minHeight, h + (r() < 0.5 ? -1 : 1)));
      heights.push(h);
    }
    for (let x = 1; x < opts.cols - 1; x++) {
      if (heights[x - 1] === heights[x + 1] && heights[x] !== heights[x - 1]) heights[x] = heights[x - 1];
    }

    let lastTree = -99;
    for (let x = 0; x < opts.cols; x++) {
      const ground = heights[x];
      const top = height - ground * B;
      const left = x * B;
      const soil = opts.soilDepth ? Math.min(ground, opts.soilDepth) : ground;
      if (soil < ground) drawStone(p, left, top + soil * B, ground - soil, r);

      p.rect("d", left, top, B, soil * B);
      for (let b = 0; b < soil; b++) {
        const rows = b === 0 ? [3] : [0, 1, 2, 3];
        p.rect("d2", left + Math.floor(r() * B), top + b * B + rows[Math.floor(r() * rows.length)], 1, 1);
        if (r() < 0.55) {
          p.rect("d3", left + Math.floor(r() * B), top + b * B + rows[Math.floor(r() * rows.length)], 1, 1);
        }
      }

      p.rect("g", left, top, B, 1);
      for (let s = 0; s < B; s++) {
        const drip = r();
        if (drip < 0.55) p.rect("g2", left + s, top + 1, 1, drip < 0.2 ? 2 : 1);
      }
      if (r() < 0.45) p.rect("g3", left + Math.floor(r() * B), top, 1, 1);

      const flat = x > 1 && x < opts.cols - 2 && heights[x - 1] === ground && heights[x + 1] === ground;
      if (flat && x - lastTree >= 6 && r() < opts.treeChance) {
        lastTree = x;
        drawPlant(p, opts.flora, left, top, r);
      } else if (r() < 0.2) {
        const s = Math.floor(r() * B);
        const tall = r() < 0.4 ? 2 : 1;
        p.rect("g", left + s, top - tall, 1, tall);
        if (r() < 0.32) p.rect("f", left + s, top - tall - 1, 1, 1);
      }
    }
    if (opts.soilDepth) drawCave(p, heights, opts.soilDepth, height, r);
    return p.done(opts.cols * B, height);
  }

  function generateHills(seed, opts) {
    const r = mulberry32(hashSeed(`${seed}:${opts.paint}`));
    const p = createPainter();
    const height = (opts.maxHeight + 1) * B;
    let h = opts.minHeight + Math.floor(r() * (opts.maxHeight - opts.minHeight + 1));
    let run = 0;
    for (let x = 0; x < opts.cols; x++) {
      if (run-- <= 0) {
        h = Math.min(opts.maxHeight, Math.max(opts.minHeight, h + Math.floor(r() * (2 * opts.step + 1)) - opts.step));
        run = 1 + Math.floor(r() * 4);
      }
      const top = height - h * B - (opts.bumps && r() < 0.4 ? B / 2 : 0);
      p.rect(opts.paint, x * B, top, B, height - top);
    }
    return p.done(opts.cols * B, height);
  }

  function generateClouds(seed, cols, rows) {
    const r = mulberry32(hashSeed(`${seed}:sky`));
    const p = createPainter();
    const count = Math.max(4, Math.round(cols / 26));
    for (let i = 0; i < count; i++) {
      const w = 4 + Math.floor(r() * 4);
      const x = Math.floor(((i + r() * 0.55) / count) * cols);
      const y = 1 + Math.floor(r() * (rows - 2));
      p.rect("c", x * B, y * B, w * B, B);
      p.rect("c", (x + 1) * B, (y - 1) * B + B / 2, (w - 2 - Math.floor(r() * 2)) * B, B / 2);
    }
    return p.done(cols * B, rows * B);
  }

  function generateStars(seed, cols, rows) {
    const r = mulberry32(hashSeed(`${seed}:stars`));
    const p = createPainter();
    const width = cols * B;
    const height = rows * B;
    for (let i = 0; i < cols; i++) {
      p.rect(r() < 0.22 ? "x2" : "x1", Math.floor(r() * width), Math.floor(r() * height), 1, 1);
    }
    return p.done(width, height);
  }

  const SUN_ART = paintGrid(
    Array.from({ length: 16 }, (_, y) =>
      Array.from({ length: 16 }, (_, x) =>
        x < 2 || x > 13 || y < 2 || y > 13 ? "a" : (x + y) % 7 === 0 && x > 3 && x < 12 ? "a" : "b"
      ).join("")
    ),
    { a: "s1", b: "s2" }
  );

  const MOON_ART = paintGrid(
    [
      "aaaaaaaaaaaaaaaa",
      "aaaaaaaaaaaaaaaa",
      "aabbaaaaaaaaaaaa",
      "aabbaaaaaabbbaaa",
      "aaaaaaaaaabbbaaa",
      "aaaaaaaaaabbbaaa",
      "aaaaabbaaaaaaaaa",
      "aaaaabbaaaaaaaaa",
      "aaaaaaaaaaaaaaaa",
      "abbbaaaaaaaabbaa",
      "abbbaaaaaaaabbaa",
      "abbbaaaaaaaaaaaa",
      "aaaaaaaabbaaaaaa",
      "aaaaaaaabbaaaaaa",
      "aaaaaaaaaaaaaaaa",
      "aaaaaaaaaaaaaaaa",
    ],
    { a: "m1", b: "m2" }
  );

  /* ---------- state ---------- */

  const state = {
    lang: "zh",
    theme: "light",
    biome: "plains",
    shot: "worlds",
    detectedOs: "win-x64",
    release: FALLBACK_RELEASE,
    lightboxList: [],
    lightboxIndex: 0,
  };

  /* ---------- OS & arch detection ---------- */

  function detectBasicOs() {
    const ua = navigator.userAgent || "";
    const plat = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
    const lower = `${ua} ${plat}`.toLowerCase();

    if (lower.includes("win")) {
      if (lower.includes("arm64") || lower.includes("aarch64") || lower.includes("wow64") === false && lower.includes("arm")) {
        return "win-arm64";
      }
      return "win-x64";
    }
    if (lower.includes("mac") || lower.includes("darwin")) {
      // Most modern Macs are Apple Silicon; refine asynchronously with UA-CH or WebGL renderer.
      try {
        const canvas = document.createElement("canvas");
        const gl = canvas.getContext("webgl");
        if (gl) {
          const dbg = gl.getExtension("WEBGL_debug_renderer_info");
          if (dbg) {
            const renderer = String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || "").toLowerCase();
            if (renderer.includes("intel")) return "mac-x64";
            if (renderer.includes("apple")) return "mac-arm64";
          }
        }
      } catch (_) {}
      return "mac-arm64";
    }
    if (lower.includes("linux") && !lower.includes("android")) {
      if (lower.includes("aarch64") || lower.includes("arm64")) return "linux-arm64";
      return "linux-x64";
    }
    return "fallback";
  }

  async function refineOsWithHighEntropy() {
    if (!navigator.userAgentData || !navigator.userAgentData.getHighEntropyValues) return;
    try {
      const info = await navigator.userAgentData.getHighEntropyValues(["architecture", "platform"]);
      const arch = String(info.architecture || "").toLowerCase();
      const platform = String(info.platform || "").toLowerCase();
      let refined = state.detectedOs;
      if (platform.includes("win")) {
        refined = arch === "arm" ? "win-arm64" : "win-x64";
      } else if (platform.includes("mac")) {
        refined = arch === "x86" ? "mac-x64" : "mac-arm64";
      } else if (platform.includes("linux")) {
        refined = arch === "arm" ? "linux-arm64" : "linux-x64";
      }
      if (refined !== state.detectedOs) {
        state.detectedOs = refined;
        renderDownloadBindings();
      }
    } catch (_) {}
  }

  /* ---------- GitHub Releases API hydration ---------- */

  function formatSize(bytes) {
    if (!bytes || typeof bytes !== "number") return "";
    const mb = bytes / (1024 * 1024);
    return `${mb >= 20 ? mb.toFixed(1) : mb.toFixed(1)} MB`;
  }

  function mapReleasePayload(data) {
    if (!data || !data.tag_name || !Array.isArray(data.assets)) return null;
    const pkgs = {};
    let checksumsUrl = FALLBACK_RELEASE.checksumsUrl;

    for (const asset of data.assets) {
      const name = String(asset.name || "");
      const url = asset.browser_download_url;
      const size = asset.size;
      if (!url) continue;

      if (name === "SHA256SUMS.txt") checksumsUrl = url;
      else if (/-x64-setup\.exe$/i.test(name)) pkgs["win-x64-setup"] = { url, size };
      else if (/-x64-portable\.exe$/i.test(name)) pkgs["win-x64-portable"] = { url, size };
      else if (/-arm64-setup\.exe$/i.test(name)) pkgs["win-arm64-setup"] = { url, size };
      else if (/-arm64-portable\.exe$/i.test(name)) pkgs["win-arm64-portable"] = { url, size };
      else if (/-arm64\.dmg$/i.test(name)) pkgs["mac-arm64-dmg"] = { url, size };
      else if (/-x86_64\.dmg$/i.test(name)) pkgs["mac-x64-dmg"] = { url, size };
      else if (/-x86_64\.AppImage$/i.test(name)) pkgs["linux-x64-appimage"] = { url, size };
      else if (/-amd64\.deb$/i.test(name)) pkgs["linux-x64-deb"] = { url, size };
      else if (/-aarch64\.AppImage$/i.test(name)) pkgs["linux-arm64-appimage"] = { url, size };
      else if (/-arm64\.deb$/i.test(name)) pkgs["linux-arm64-deb"] = { url, size };
    }

    if (Object.keys(pkgs).length < 4) return null;

    return {
      tag: data.tag_name,
      version: data.tag_name.replace(/^v/i, ""),
      date: data.published_at ? String(data.published_at).slice(0, 10) : FALLBACK_RELEASE.date,
      htmlUrl: data.html_url || `https://github.com/${REPO}/releases/latest`,
      checksumsUrl,
      packages: { ...FALLBACK_RELEASE.packages, ...pkgs },
    };
  }

  async function hydrateLatestRelease() {
    try {
      const cached = sessionStorage.getItem(RELEASE_CACHE_KEY);
      if (cached) {
        const parsed = JSON.parse(cached);
        if (parsed && parsed.ts && Date.now() - parsed.ts < 10 * 60 * 1000 && parsed.release) {
          state.release = parsed.release;
          renderDownloadBindings();
          return;
        }
      }
    } catch (_) {}

    try {
      const res = await fetch(RELEASE_API, {
        headers: { Accept: "application/vnd.github+json" },
      });
      if (!res.ok) return;
      const data = await res.json();
      const mapped = mapReleasePayload(data);
      if (!mapped) return;
      state.release = mapped;
      renderDownloadBindings();
      try {
        sessionStorage.setItem(RELEASE_CACHE_KEY, JSON.stringify({ ts: Date.now(), release: mapped }));
      } catch (_) {}
    } catch (_) {
      // Static v0.5.11 fallback remains active silently.
    }
  }

  /* ---------- renderers ---------- */

  const SHOT_KEYS = ["worlds", "multiplayer", "mods", "crash"];

  function applyBiomeAndSky() {
    const hero = document.getElementById("hero");
    if (!hero) return;
    const b = BIOMES[state.biome] || BIOMES.plains;
    const isDark = state.theme === "dark";
    const sky = isDark ? mixHex(b.sky, "#000000", 0.24) : b.sky;
    const cream = "#eef4e4";

    const vars = {
      "--hero": sky,
      "--hero-2": mixHex(sky, "#ffffff", 0.09),
      "--hero-3": mixHex(sky, "#ffffff", 0.15),
      "--hero-edge": mixHex(sky, "#000000", 0.4),
      "--hero-cloud": mixHex(sky, "#ffffff", 0.055),
      "--hill-far": mixHex(sky, "#000000", 0.16),
      "--hill-near": mixHex(sky, "#000000", 0.3),
      "--star": mixHex(sky, "#ffffff", 0.24),
      "--on-dark-muted": mixHex(sky, cream, 0.7),
      "--on-dark-faint": mixHex(sky, cream, 0.48),
      "--t-grass": isDark ? mixHex(b.top[0], "#000000", 0.12) : b.top[0],
      "--t-grass-dark": isDark ? mixHex(b.top[1], "#000000", 0.12) : b.top[1],
      "--t-grass-light": isDark ? mixHex(b.top[2], "#000000", 0.12) : b.top[2],
      "--t-dirt": isDark ? mixHex(b.soil[0], "#000000", 0.15) : b.soil[0],
      "--t-dirt-dark": isDark ? mixHex(b.soil[1], "#000000", 0.15) : b.soil[1],
      "--t-dirt-light": isDark ? mixHex(b.soil[2], "#000000", 0.15) : b.soil[2],
      "--t-wood": isDark ? mixHex(b.wood, "#000000", 0.15) : b.wood,
      "--t-leaf": isDark ? mixHex(b.leaf[0], "#000000", 0.14) : b.leaf[0],
      "--t-leaf-dark": isDark ? mixHex(b.leaf[1], "#000000", 0.14) : b.leaf[1],
      "--t-flower": isDark ? mixHex(b.flower, "#000000", 0.12) : b.flower,
      "--t-stone": mixHex("#5a5d55", sky, 0.32),
      "--t-stone-dark": mixHex("#484b44", sky, 0.32),
      "--t-cave": mixHex("#1c1d1a", sky, 0.3),
      "--t-coal": mixHex("#262622", sky, 0.15),
    };
    for (const [k, v] of Object.entries(vars)) {
      hero.style.setProperty(k, v);
    }

    // Update biome buttons pressed state
    document.querySelectorAll("[data-biome]").forEach((btn) => {
      btn.setAttribute("aria-pressed", String(btn.getAttribute("data-biome") === b.id));
    });

    // Render sky (Clouds in light mode, Stars in dark mode) & Celestial (Sun / Moon)
    const skyEl = document.getElementById("heroSky");
    const celEl = document.getElementById("heroCelestial");
    const landEl = document.getElementById("heroLandscape");
    const unit = 3;
    const cols = 190;

    if (skyEl) {
      skyEl.innerHTML = "";
      const skyArt = isDark ? generateStars(b.seed, cols, 22) : generateClouds(b.seed, cols, 14);
      skyEl.appendChild(renderPixelSvg(skyArt, unit));
    }

    if (celEl) {
      celEl.innerHTML = "";
      celEl.appendChild(renderPixelSvg(isDark ? MOON_ART : SUN_ART, unit));
    }

    if (landEl) {
      landEl.innerHTML = "";
      const far = generateHills(b.seed, { cols, minHeight: 11, maxHeight: 17, paint: "h1", step: 2 });
      const near = generateHills(b.seed, { cols, minHeight: 7, maxHeight: 12, paint: "h2", step: 1, bumps: true });
      const ground = generateTerrain(b.seed, {
        cols,
        minHeight: 5,
        maxHeight: 7,
        sky: 8,
        treeChance: 0.22,
        flora: b.flora,
        soilDepth: 2,
      });

      const layers = [
        ["far", far],
        ["near", near],
        ["ground", ground],
      ];
      for (const [cls, art] of layers) {
        const div = document.createElement("div");
        div.className = `land-layer ${cls}`;
        div.appendChild(renderPixelSvg(art, unit));
        landEl.appendChild(div);
      }
    }
  }

  function renderHomeScreenshot() {
    const img = document.getElementById("heroHomeImg");
    if (!img) return;
    const variant = state.theme === "dark" ? "home-dark" : "home-light";
    img.src = `images/${state.lang}/${variant}.png`;
    img.alt = COPY[state.lang].heroHomeAlt;
  }

  function renderGallery() {
    const dict = COPY[state.lang];
    const active = dict.shots[state.shot] || dict.shots.worlds;

    document.querySelectorAll("[data-shot-tab]").forEach((btn) => {
      const key = btn.getAttribute("data-shot-tab");
      const isSelected = key === state.shot;
      btn.setAttribute("aria-selected", String(isSelected));
      btn.setAttribute("tabindex", isSelected ? "0" : "-1");
      if (dict.shots[key]) {
        btn.textContent = dict.shots[key].tab;
      }
    });

    const img = document.getElementById("galleryImg");
    if (img) {
      img.src = `images/${state.lang}/${state.shot}.png`;
      img.alt = active.alt;
    }

    const titleEl = document.getElementById("galleryCaptionTitle");
    const descEl = document.getElementById("galleryCaptionDesc");
    if (titleEl) titleEl.textContent = active.title;
    if (descEl) descEl.textContent = active.caption;
  }

  function getPrimaryPackageForOs(osKey) {
    const p = state.release.packages;
    switch (osKey) {
      case "win-x64": return p["win-x64-setup"];
      case "win-arm64": return p["win-arm64-setup"];
      case "mac-arm64": return p["mac-arm64-dmg"];
      case "mac-x64": return p["mac-x64-dmg"];
      case "linux-x64": return p["linux-x64-appimage"];
      case "linux-arm64": return p["linux-arm64-appimage"];
      default: return null;
    }
  }

  function renderDownloadBindings() {
    const dict = COPY[state.lang];
    const rel = state.release;

    // Version badges
    document.querySelectorAll("[data-version-tag]").forEach((el) => {
      el.textContent = rel.tag;
    });

    // Hero primary CTA
    const heroBtn = document.getElementById("heroDownloadBtn");
    const heroBtnText = document.getElementById("heroDownloadText");
    const heroBtnSize = document.getElementById("heroDownloadSize");
    const primaryPkg = getPrimaryPackageForOs(state.detectedOs);

    if (heroBtn && heroBtnText && heroBtnSize) {
      const label = dict.dlPrimaryLabels[state.detectedOs] || dict.dlPrimaryLabels.fallback;
      heroBtnText.textContent = label;
      if (primaryPkg) {
        heroBtn.href = primaryPkg.url;
        heroBtnSize.textContent = formatSize(primaryPkg.size);
        heroBtnSize.hidden = false;
      } else {
        heroBtn.href = "#download";
        heroBtnSize.hidden = true;
      }
    }

    // Highlight detected OS row
    document.querySelectorAll("[data-os-row]").forEach((row) => {
      const key = row.getAttribute("data-os-row");
      const isMatch = key === state.detectedOs;
      row.classList.toggle("is-detected", isMatch);
      const badge = row.querySelector("[data-detected-badge]");
      if (badge) {
        badge.hidden = !isMatch;
        badge.textContent = dict.dlDetectedBadge;
      }
      const primaryLink = row.querySelector("[data-row-primary]");
      if (primaryLink) {
        primaryLink.classList.toggle("btn-primary", isMatch);
      }
    });

    // Hydrate package URLs & sizes
    document.querySelectorAll("[data-pkg]").forEach((anchor) => {
      const key = anchor.getAttribute("data-pkg");
      const pkg = rel.packages[key];
      if (!pkg) return;
      anchor.href = pkg.url;
      const sizeEl = anchor.querySelector(".pkg-size");
      if (sizeEl) sizeEl.textContent = formatSize(pkg.size);
    });

    const checksumsLink = document.getElementById("checksumsLink");
    if (checksumsLink) checksumsLink.href = rel.checksumsUrl;
  }

  function applyTheme(theme, persist) {
    state.theme = theme === "dark" ? "dark" : "light";
    document.documentElement.setAttribute("data-theme", state.theme);
    const meta = document.getElementById("themeColorMeta");
    if (meta) meta.setAttribute("content", state.theme === "dark" ? "#13271a" : "#17321f");

    const sunIcon = document.getElementById("themeIconSun");
    const moonIcon = document.getElementById("themeIconMoon");
    if (sunIcon && moonIcon) {
      // SVGElement lacks HTMLElement.hidden; use toggleAttribute so [hidden] applies reliably.
      sunIcon.toggleAttribute("hidden", state.theme !== "dark");
      moonIcon.toggleAttribute("hidden", state.theme === "dark");
    }

    const themeBtn = document.getElementById("themeToggle");
    if (themeBtn) {
      const dict = COPY[state.lang];
      themeBtn.setAttribute("aria-label", state.theme === "dark" ? dict.themeToLight : dict.themeToDark);
      themeBtn.setAttribute("title", state.theme === "dark" ? dict.themeToLight : dict.themeToDark);
    }

    renderHomeScreenshot();
    applyBiomeAndSky();

    if (persist) {
      try {
        localStorage.setItem(THEME_KEY, state.theme);
      } catch (_) {}
    }
  }

  function applyLanguage(lang, persist, updateUrl) {
    state.lang = lang === "en" ? "en" : "zh";
    const dict = COPY[state.lang];

    document.documentElement.lang = state.lang === "zh" ? "zh-CN" : "en";
    document.title = dict.pageTitle;
    const descMeta = document.querySelector('meta[name="description"]');
    if (descMeta) descMeta.setAttribute("content", dict.pageDesc);

    // Simple text nodes bound via data-i18n
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const path = el.getAttribute("data-i18n");
      const val = path.split(".").reduce((acc, k) => (acc && acc[k] !== undefined ? acc[k] : undefined), dict);
      if (typeof val === "string") el.textContent = val;
    });

    // Dynamic hrefs bound via data-i18n-href
    document.querySelectorAll("[data-i18n-href]").forEach((el) => {
      const key = el.getAttribute("data-i18n-href");
      if (dict[key]) el.setAttribute("href", dict[key]);
    });

    // Language button aria
    const langBtn = document.getElementById("langToggle");
    if (langBtn) {
      langBtn.textContent = dict.langToggle;
      langBtn.setAttribute("aria-label", dict.langAria);
      langBtn.setAttribute("title", dict.langAria);
    }

    // Theme button aria
    const themeBtn = document.getElementById("themeToggle");
    if (themeBtn) {
      themeBtn.setAttribute("aria-label", state.theme === "dark" ? dict.themeToLight : dict.themeToDark);
      themeBtn.setAttribute("title", state.theme === "dark" ? dict.themeToLight : dict.themeToDark);
    }

    // 6 feature cards
    const cards = document.querySelectorAll("[data-feature-idx]");
    cards.forEach((card) => {
      const idx = Number(card.getAttribute("data-feature-idx"));
      const item = dict.features[idx];
      if (!item) return;
      const t = card.querySelector(".feature-title");
      const d = card.querySelector(".feature-desc");
      if (t) t.textContent = item.title;
      if (d) d.textContent = item.desc;
    });

    // "Also included" compact strip
    const alsoList = document.getElementById("alsoList");
    if (alsoList) {
      alsoList.innerHTML = "";
      dict.alsoItems.forEach((text, i) => {
        if (i > 0) {
          const sep = document.createElement("span");
          sep.className = "also-sep";
          sep.setAttribute("aria-hidden", "true");
          alsoList.appendChild(sep);
        }
        const span = document.createElement("span");
        span.textContent = text;
        alsoList.appendChild(span);
      });
    }

    // Biome labels
    document.querySelectorAll("[data-biome]").forEach((btn) => {
      const id = btn.getAttribute("data-biome");
      const label = btn.querySelector(".biome-name");
      if (label && dict.biomes[id]) label.textContent = dict.biomes[id];
    });

    // OS rows labels
    document.querySelectorAll("[data-os-row]").forEach((row) => {
      const key = row.getAttribute("data-os-row");
      const info = dict.osRows[key];
      if (!info) return;
      const nameEl = row.querySelector("[data-os-name]");
      const subEl = row.querySelector("[data-os-sub]");
      if (nameEl) nameEl.textContent = info.name;
      if (subEl) subEl.textContent = info.sub;
    });

    // Experimental badges
    document.querySelectorAll("[data-exp-badge]").forEach((el) => {
      el.textContent = dict.dlExperimentalBadge;
    });

    renderHomeScreenshot();
    renderGallery();
    renderDownloadBindings();

    if (persist) {
      try {
        localStorage.setItem(LANG_KEY, state.lang);
      } catch (_) {}
    }

    if (updateUrl && window.history && window.history.replaceState) {
      try {
        const url = new URL(window.location.href);
        url.searchParams.set("lang", state.lang);
        window.history.replaceState(null, "", url.toString());
      } catch (_) {}
    }
  }

  /* ---------- lightbox ---------- */

  function openLightbox(items, startIndex) {
    const dialog = document.getElementById("lightbox");
    if (!dialog) return;
    state.lightboxList = items;
    state.lightboxIndex = startIndex;
    renderLightboxFrame();
    dialog.hidden = false;
    document.body.style.overflow = "hidden";
    const closeBtn = document.getElementById("lbClose");
    if (closeBtn) closeBtn.focus();
  }

  function closeLightbox() {
    const dialog = document.getElementById("lightbox");
    if (!dialog || dialog.hidden) return;
    dialog.hidden = true;
    document.body.style.overflow = "";
  }

  function renderLightboxFrame() {
    const item = state.lightboxList[state.lightboxIndex];
    if (!item) return;
    const img = document.getElementById("lbImg");
    const title = document.getElementById("lbTitle");
    const prevBtn = document.getElementById("lbPrev");
    const nextBtn = document.getElementById("lbNext");
    if (img) {
      img.src = item.src;
      img.alt = item.alt;
    }
    if (title) {
      title.textContent = state.lightboxList.length > 1
        ? `${item.title} (${state.lightboxIndex + 1} / ${state.lightboxList.length})`
        : item.title;
    }
    const multi = state.lightboxList.length > 1;
    if (prevBtn) prevBtn.hidden = !multi;
    if (nextBtn) nextBtn.hidden = !multi;
  }

  function stepLightbox(delta) {
    const n = state.lightboxList.length;
    if (n <= 1) return;
    state.lightboxIndex = (state.lightboxIndex + delta + n) % n;
    renderLightboxFrame();
  }

  function buildAllShotsList() {
    const dict = COPY[state.lang];
    const homeVariant = state.theme === "dark" ? "home-dark" : "home-light";
    const list = [
      {
        src: `images/${state.lang}/${homeVariant}.png`,
        title: dict.brandName,
        alt: dict.heroHomeAlt,
      },
    ];
    for (const key of SHOT_KEYS) {
      const s = dict.shots[key];
      list.push({
        src: `images/${state.lang}/${key}.png`,
        title: `${s.title} · ${s.caption}`,
        alt: s.alt,
      });
    }
    return list;
  }

  /* ---------- bootstrap ---------- */

  function resolveInitialLang() {
    const params = new URLSearchParams(window.location.search);
    const q = (params.get("lang") || "").toLowerCase();
    if (q === "en" || q === "zh") return q;
    try {
      const saved = localStorage.getItem(LANG_KEY);
      if (saved === "en" || saved === "zh") return saved;
    } catch (_) {}
    const nav = (navigator.language || "zh").toLowerCase();
    return nav.startsWith("zh") ? "zh" : "en";
  }

  function resolveInitialTheme() {
    const attr = document.documentElement.getAttribute("data-theme");
    if (attr === "dark" || attr === "light") return attr;
    return window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }

  function resolveInitialBiome() {
    try {
      const saved = localStorage.getItem(BIOME_KEY);
      if (saved && BIOMES[saved]) return saved;
    } catch (_) {}
    return "plains";
  }

  function init() {
    state.lang = resolveInitialLang();
    state.theme = resolveInitialTheme();
    state.biome = resolveInitialBiome();
    state.detectedOs = detectBasicOs();

    applyTheme(state.theme, false);
    applyLanguage(state.lang, false, false);

    // Language toggle
    const langBtn = document.getElementById("langToggle");
    if (langBtn) {
      langBtn.addEventListener("click", () => {
        applyLanguage(state.lang === "zh" ? "en" : "zh", true, true);
      });
    }

    // Theme toggle
    const themeBtn = document.getElementById("themeToggle");
    if (themeBtn) {
      themeBtn.addEventListener("click", () => {
        applyTheme(state.theme === "dark" ? "light" : "dark", true);
      });
    }

    // Biome switcher
    document.querySelectorAll("[data-biome]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const id = btn.getAttribute("data-biome");
        if (!BIOMES[id] || id === state.biome) return;
        state.biome = id;
        applyBiomeAndSky();
        try {
          localStorage.setItem(BIOME_KEY, id);
        } catch (_) {}
      });
    });

    // Gallery tabs + arrow key navigation
    const tabBtns = Array.from(document.querySelectorAll("[data-shot-tab]"));
    tabBtns.forEach((btn, idx) => {
      btn.addEventListener("click", () => {
        const key = btn.getAttribute("data-shot-tab");
        if (!key) return;
        state.shot = key;
        renderGallery();
      });
      btn.addEventListener("keydown", (e) => {
        if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
          e.preventDefault();
          const nextIdx = (idx + (e.key === "ArrowRight" ? 1 : -1) + tabBtns.length) % tabBtns.length;
          const nextBtn = tabBtns[nextIdx];
          state.shot = nextBtn.getAttribute("data-shot-tab");
          renderGallery();
          nextBtn.focus();
        }
      });
    });

    // Lightbox triggers
    const heroFrame = document.getElementById("heroShotFrame");
    if (heroFrame) {
      heroFrame.addEventListener("click", () => openLightbox(buildAllShotsList(), 0));
      heroFrame.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          openLightbox(buildAllShotsList(), 0);
        }
      });
    }

    const galleryBtn = document.getElementById("galleryZoomBtn");
    if (galleryBtn) {
      galleryBtn.addEventListener("click", () => {
        const idx = SHOT_KEYS.indexOf(state.shot);
        openLightbox(buildAllShotsList(), idx >= 0 ? idx + 1 : 1);
      });
    }

    const lb = document.getElementById("lightbox");
    if (lb) {
      lb.addEventListener("click", (e) => {
        if (e.target === lb) closeLightbox();
      });
    }
    const lbClose = document.getElementById("lbClose");
    const lbPrev = document.getElementById("lbPrev");
    const lbNext = document.getElementById("lbNext");
    if (lbClose) lbClose.addEventListener("click", closeLightbox);
    if (lbPrev) lbPrev.addEventListener("click", () => stepLightbox(-1));
    if (lbNext) lbNext.addEventListener("click", () => stepLightbox(1));

    document.addEventListener("keydown", (e) => {
      const dialog = document.getElementById("lightbox");
      if (!dialog || dialog.hidden) return;
      if (e.key === "Escape") closeLightbox();
      else if (e.key === "ArrowLeft") stepLightbox(-1);
      else if (e.key === "ArrowRight") stepLightbox(1);
    });

    refineOsWithHighEntropy();
    hydrateLatestRelease();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();

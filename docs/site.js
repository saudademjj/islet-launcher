/* Islet (草岛) website: what the other scripts share, and the screenshots.
   - Release data: GitHub Releases API hydration with v0.5.12 static fallback
   - Operating system and architecture detection
   - Screenshot tabs + keyboard-accessible lightbox
   Loaded first. hero.js owns language, theme and biome and draws the first screen;
   sections.js draws the crash demo, speed, import and download sections. */

const Site = (function () {
  "use strict";

  const REPO = "saudademjj/islet-launcher";
  const RELEASE_API = `https://api.github.com/repos/${REPO}/releases/latest`;
  const RELEASE_CACHE_KEY = "islet-site-release-v1";

  /* ---------- static v0.5.12 release fallback ---------- */

  const FALLBACK_RELEASE = {
    tag: "v0.5.12",
    version: "0.5.12",
    date: "2026-12-10",
    htmlUrl: `https://github.com/${REPO}/releases/tag/v0.5.12`,
    checksumsUrl: `https://github.com/${REPO}/releases/download/v0.5.12/SHA256SUMS.txt`,
    packages: {
      "win-x64-setup": {
        url: `https://github.com/${REPO}/releases/download/v0.5.12/Islet-0.5.12-x64-setup.exe`,
        size: 5850871,
      },
      "win-x64-portable": {
        url: `https://github.com/${REPO}/releases/download/v0.5.12/Islet-0.5.12-x64-portable.exe`,
        size: 18034688,
      },
      "win-arm64-setup": {
        url: `https://github.com/${REPO}/releases/download/v0.5.12/Islet-0.5.12-arm64-setup.exe`,
        size: 5147567,
      },
      "win-arm64-portable": {
        url: `https://github.com/${REPO}/releases/download/v0.5.12/Islet-0.5.12-arm64-portable.exe`,
        size: 15874048,
      },
      "mac-arm64-dmg": {
        url: `https://github.com/${REPO}/releases/download/v0.5.12/Islet-0.5.12-arm64.dmg`,
        size: 7245658,
      },
      "mac-x64-dmg": {
        url: `https://github.com/${REPO}/releases/download/v0.5.12/Islet-0.5.12-x86_64.dmg`,
        size: 8091366,
      },
      "linux-x64-appimage": {
        url: `https://github.com/${REPO}/releases/download/v0.5.12/Islet-0.5.12-x86_64.AppImage`,
        size: 88771064,
      },
      "linux-x64-deb": {
        url: `https://github.com/${REPO}/releases/download/v0.5.12/Islet-0.5.12-amd64.deb`,
        size: 11139690,
      },
      "linux-arm64-appimage": {
        url: `https://github.com/${REPO}/releases/download/v0.5.12/Islet-0.5.12-aarch64.AppImage`,
        size: 86260232,
      },
      "linux-arm64-deb": {
        url: `https://github.com/${REPO}/releases/download/v0.5.12/Islet-0.5.12-arm64.deb`,
        size: 10507222,
      },
    },
  };

  /* ---------- copy for the page head, the screenshots and the lightbox ---------- */

  const COPY = {
    zh: {
      pageTitle: "草岛 Islet · 小而快的 Minecraft Java 版启动器",
      pageDesc: "小而快的独立第三方 Minecraft Java 版启动器。采用 Rust 内核与系统原生 WebView，每个世界独立运行。",
      brandName: "草岛",
      heroHomeAlt: "草岛首页：当前世界的像素风景和大号开始游戏按钮",
      shotsEyebrow: "界面预览",
      shotsHeading: "每个页面都为常用场景而做",
      zoomHint: "点击查看大图",
      lbPrev: "上一张",
      lbNext: "下一张",
      lbClose: "关闭",
      footerInstall: "安装说明",
      alsoItems: [
        "支持 Fabric / Forge / NeoForge 等 8 种加载器",
        "一键 SSH 云端开服",
        "支持从 HMCL / PCL / Prism / MultiMC 导入世界",
        "零遥测，令牌仅存系统钥匙串",
      ],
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
    },
    en: {
      pageTitle: "Islet · A small, fast launcher for Minecraft: Java Edition",
      pageDesc: "A small, fast, independent third-party launcher for Minecraft: Java Edition built with Rust and Tauri. Each world runs in isolation.",
      brandName: "Islet",
      heroHomeAlt: "Islet home screen showing the current world on its pixel-art landscape with a large Play button",
      shotsEyebrow: "SCREENSHOTS",
      shotsHeading: "Built for what you actually do",
      zoomHint: "Click to enlarge",
      lbPrev: "Previous",
      lbNext: "Next",
      lbClose: "Close",
      footerInstall: "Install guide",
      alsoItems: [
        "8 loaders incl. Fabric, Quilt, Forge & NeoForge",
        "One-step SSH cloud server deploy",
        "Import worlds from Official, HMCL, PCL, Prism & MultiMC",
        "No telemetry, tokens stay in system keychain",
      ],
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
    },
  };

  /* ---------- state ---------- */

  const state = {
    shot: "worlds",
    detectedOs: "fallback",
    release: FALLBACK_RELEASE,
    lightboxList: [],
    lightboxIndex: 0,
  };

  /* Tells hero.js and sections.js to draw again. */
  function changed() {
    document.dispatchEvent(new Event("islet-release"));
  }

  /* Usually the newest release is the one written above, and then nothing has to be drawn again. */
  function useRelease(release) {
    const same = release.tag === state.release.tag && JSON.stringify(release.packages) === JSON.stringify(state.release.packages);
    state.release = release;
    if (!same) changed();
  }

  /* ---------- OS & arch detection ---------- */

  function detectBasicOs() {
    const ua = navigator.userAgent || "";
    const plat = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
    const lower = `${ua} ${plat}`.toLowerCase();
    // iPhones name "Mac OS X" and Android names "Linux", but Islet has no download for either.
    if (/iphone|ipad|android/.test(lower)) return "fallback";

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
        changed();
      }
    } catch (_) {}
  }

  /* ---------- GitHub Releases API hydration ---------- */

  function formatSize(bytes) {
    if (!bytes || typeof bytes !== "number") return "";
    const mb = bytes / (1024 * 1024);
    return `${mb.toFixed(1)} MB`;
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
          useRelease(parsed.release);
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
      useRelease(mapped);
      try {
        sessionStorage.setItem(RELEASE_CACHE_KEY, JSON.stringify({ ts: Date.now(), release: mapped }));
      } catch (_) {}
    } catch (_) {
      // Static v0.5.12 fallback remains active silently.
    }
  }

  /* ---------- screenshots ---------- */

  const SHOT_KEYS = ["worlds", "multiplayer", "mods", "crash"];
  const lang = () => (document.documentElement.lang === "en" ? "en" : "zh");

  function render() {
    const dict = COPY[lang()];
    document.title = dict.pageTitle;
    document.querySelector('meta[name="description"]').setAttribute("content", dict.pageDesc);
    document.getElementById("themeColorMeta").setAttribute("content", document.documentElement.dataset.theme === "dark" ? "#13271a" : "#17321f");
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      el.textContent = dict[el.getAttribute("data-i18n")];
    });
    document.getElementById("alsoList").innerHTML = dict.alsoItems
      .map((text) => `<span>${text}</span>`)
      .join('<span class="also-sep" aria-hidden="true"></span>');
    renderGallery();
  }

  function renderGallery() {
    const shots = COPY[lang()].shots;
    const active = shots[state.shot];
    document.querySelectorAll("[data-shot-tab]").forEach((btn) => {
      const key = btn.getAttribute("data-shot-tab");
      btn.setAttribute("aria-selected", String(key === state.shot));
      btn.setAttribute("tabindex", key === state.shot ? "0" : "-1");
      btn.textContent = shots[key].tab;
    });
    const img = document.getElementById("galleryImg");
    img.src = `images/${lang()}/${state.shot}.png`;
    img.alt = active.alt;
    document.getElementById("galleryCaptionTitle").textContent = active.title;
    document.getElementById("galleryCaptionDesc").textContent = active.caption;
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
    const dict = COPY[lang()];
    const homeVariant = document.documentElement.dataset.theme === "dark" ? "home-dark" : "home-light";
    const list = [
      {
        src: `images/${lang()}/${homeVariant}.png`,
        title: dict.brandName,
        alt: dict.heroHomeAlt,
      },
    ];
    for (const key of SHOT_KEYS) {
      const s = dict.shots[key];
      list.push({
        src: `images/${lang()}/${key}.png`,
        title: `${s.title} · ${s.caption}`,
        alt: s.alt,
      });
    }
    return list;
  }

  /* ---------- bootstrap ---------- */

  state.detectedOs = detectBasicOs();

  document.addEventListener("DOMContentLoaded", () => {
    render();
    document.addEventListener("islet", render);

    const tabBtns = Array.from(document.querySelectorAll("[data-shot-tab]"));
    tabBtns.forEach((btn, idx) => {
      btn.addEventListener("click", () => {
        state.shot = btn.getAttribute("data-shot-tab");
        renderGallery();
      });
      btn.addEventListener("keydown", (e) => {
        if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
        e.preventDefault();
        const next = tabBtns[(idx + (e.key === "ArrowRight" ? 1 : -1) + tabBtns.length) % tabBtns.length];
        state.shot = next.getAttribute("data-shot-tab");
        renderGallery();
        next.focus();
      });
    });

    document.getElementById("galleryZoomBtn").addEventListener("click", () => {
      openLightbox(buildAllShotsList(), SHOT_KEYS.indexOf(state.shot) + 1);
    });
    const dialog = document.getElementById("lightbox");
    dialog.addEventListener("click", (e) => {
      if (e.target === dialog) closeLightbox();
    });
    document.getElementById("lbClose").addEventListener("click", closeLightbox);
    document.getElementById("lbPrev").addEventListener("click", () => stepLightbox(-1));
    document.getElementById("lbNext").addEventListener("click", () => stepLightbox(1));
    document.addEventListener("keydown", (e) => {
      if (dialog.hidden) return;
      if (e.key === "Escape") closeLightbox();
      else if (e.key === "ArrowLeft") stepLightbox(-1);
      else if (e.key === "ArrowRight") stepLightbox(1);
    });

    refineOsWithHighEntropy();
    hydrateLatestRelease();
  });

  return {
    repo: `https://github.com/${REPO}`,
    formatSize,
    get os() { return state.detectedOs; },
    get release() { return state.release; },
  };
})();

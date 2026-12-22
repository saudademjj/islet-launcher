{
  const $ = (id) => document.getElementById(id), root = document.documentElement;
  const REPO = Site.repo;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const keep = (k, v) => { try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch { return null; } };

  /* ---------- copy ---------- */

  /* No last line of one or two characters: the last five characters of a Chinese text stay together. */
  const tail = (s) => s.replace(/[\u4e00-\u9fff，]{2,5}[。]?$/, (m) => [...m].join("\u2060"));

  const COPY = {
    en: {
      brand: "Islet", navFeatures: "Features", navShots: "Screenshots", navDownload: "Download",
      eyebrow: "5 MB installer", title: "Every world is its own little island.",
      lead: "A small, fast, independent third-party launcher for Minecraft: Java Edition. It uses a Rust core and your system WebView to keep each world isolated.",
      all: "All platforms", github: "View on GitHub", subnote: "GPL-3.0 open source · No telemetry", biome: "Biome",
      redrawn: "This is a drawing of the app. It is not a screenshot.",
      featEyebrow: "HIGHLIGHTS", featTitle: "Out of your way, into your world",
      license: "GPL-3.0 open source", perf: "Performance", issues: "Issues", third: "Third-party",
      disclaimer: "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.",
      other: "中文", otherAria: "切换到简体中文", toDark: "Switch to dark theme", toLight: "Switch to light theme",
      biomes: { plains: "Plains", cherry: "Cherry Grove", taiga: "Taiga", mushroom: "Mushroom Island" },
      isles: {
        plains: "A pixel island that floats. It has a meadow, a wheat field, a cottage and a lighthouse. Water falls from its edge.",
        cherry: "A pixel island that floats. It has a large cherry tree and a lighthouse. A bridge connects it to a smaller island.",
        taiga: "A pixel island that floats. It has a mountain with snow, spruce trees, a cabin and a lighthouse.",
        mushroom: "A pixel island that floats. It has large red mushrooms and a lighthouse. Roots with bright ends hang below it.",
      },
      dl: { "win-x64": "Download for Windows", "win-arm64": "Download for Windows ARM64", "mac-arm64": "Download for macOS (Apple Silicon)", "mac-x64": "Download for macOS (Intel)", "linux-x64": "Download for Linux (x64 AppImage)", "linux-arm64": "Download for Linux (ARM64 AppImage)", fallback: "Download latest" },
      app: {
        hello: ["Good morning", "Good evening"], comma: ", ", packs: "Browse modpacks", import: "Import", create: "New world", current: "Current world",
        ready: "Ready", missing: "Not installed", play: "Play", install: "Install and play", manage: "Manage", folder: "Folder", log: "Log",
        resume: "Continue", save: "New World", search: "Search", home: "Home", worlds: "Worlds", multi: "Multiplayer", server: "Server", account: "Microsoft account",
        saves: "Saves", latest: "Latest: New World", noSaves: "No saves", memory: "Memory", auto: "Automatic", mods: "Mods", off: "1 disabled", java: "Java", autoWord: "Auto",
        shots: "Recent screenshots", allServers: "All 4 →", allShots: "All 7 →", town: "Blocktown", pick: "Worlds", unit: "",
      },
      features: [
        ["signal", "Self-hosted multiplayer & servers", "Configure your own EasyTier node for encrypted Scaffolding (U/) peer-to-peer rooms, forward over SSH, or export and deploy a dedicated online-mode=true server to your own host."],
        ["mod", "Mod management", "Search Modrinth and CurseForge from one interface. Islet installs required dependencies automatically and updates all installed mods in one step."],
        ["play", "Automatic download", "On first launch, Islet downloads the game files and the required Java version from Mojang. Settings include an optional BMCLAPI mirror, resume support, and hash checks."],
        ["block", "World isolation", "Each world uses a separate directory for its game version, loader, mods, and save files. Each world also shows an independent pixel landscape."],
      ],
    },
    zh: {
      brand: "草岛", navFeatures: "核心特性", navShots: "界面预览", navDownload: "下载",
      eyebrow: "5 MB 安装包", title: "每个世界都是一座小岛",
      lead: "小而快的独立第三方 Minecraft Java 版启动器。采用 Rust 内核与系统原生 WebView，每个世界独立管理。",
      all: "全部平台", github: "GitHub 源码", subnote: "GPL-3.0 开源 · 零遥测", biome: "群系",
      redrawn: "这是重绘的界面。它不是截图。",
      featEyebrow: "核心特性", featTitle: "轻快上手，把精力留给游戏",
      license: "GPL-3.0 开源软件", perf: "性能测试", issues: "问题反馈", third: "第三方许可",
      disclaimer: "非 Minecraft 官方产品，未经 Mojang 或 Microsoft 批准，亦无关联。NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.",
      other: "EN", otherAria: "Switch to English", toDark: "切换到深色主题", toLight: "切换到浅色主题",
      biomes: { plains: "平原", cherry: "樱花林", taiga: "针叶林", mushroom: "蘑菇岛" },
      isles: {
        plains: "漂浮的像素小岛。岛上有草地、麦田、小屋和灯塔。水从岛的边缘落下。",
        cherry: "漂浮的像素小岛。岛上有一棵大樱花树和灯塔。一座桥连接旁边较小的岛。",
        taiga: "漂浮的像素小岛。岛上有雪山、云杉、木屋和灯塔。",
        mushroom: "漂浮的像素小岛。岛上有大型红蘑菇和灯塔。根须悬在岛的下方，末端发亮。",
      },
      dl: { "win-x64": "下载 Windows 版", "win-arm64": "下载 Windows ARM64 版", "mac-arm64": "下载 macOS (Apple 芯片)", "mac-x64": "下载 macOS (Intel)", "linux-x64": "下载 Linux (x64 AppImage)", "linux-arm64": "下载 Linux (ARM64 AppImage)", fallback: "下载最新版本" },
      app: {
        hello: ["早上好", "晚上好"], comma: "，", packs: "浏览整合包", import: "导入", create: "新建世界", current: "当前世界",
        ready: "已就绪", missing: "未安装", play: "开始游戏", install: "安装并开始", manage: "管理", folder: "目录", log: "日志",
        resume: "继续存档", save: "新的世界", search: "搜索与命令", home: "开始", worlds: "世界", multi: "联机", server: "开服", account: "微软账号",
        saves: "存档", latest: "最近：新的世界", noSaves: "暂无存档", memory: "内存", auto: "自动分配", mods: "模组", off: "1 个已禁用", java: "Java", autoWord: "自动",
        shots: "最近的截图", allServers: "全部 4 个 →", allShots: "全部 7 张 →", town: "方块小镇", pick: "世界", unit: "个",
      },
      features: [
        ["signal", "自建节点联机与开服", "支持填写自建 EasyTier 节点进行加密 Scaffolding (U/) 点对点联机，也支持自有服务器 SSH 隧道转发与一键导出/部署独立服务端。"],
        ["mod", "模组管理", "在同一界面搜索 Modrinth 与 CurseForge，支持中文名称检索。草岛自动安装所需的前置依赖，并支持一键更新全部模组。"],
        ["play", "自动下载", "首次启动时，草岛从 Mojang 官方服务器下载游戏文件和对应版本的 Java。设置中支持 BMCLAPI 镜像、断点续传与哈希校验。"],
        ["block", "世界隔离", "每个世界使用独立目录存放游戏版本、加载器、模组和存档。每个世界还会显示独立的像素风景。"],
      ],
    },
  };

  COPY.zh.lead = tail(COPY.zh.lead);
  COPY.zh.features = COPY.zh.features.map(([i, t, d]) => [i, t, tail(d)]);

  /* ---------- biomes: palettes from the launcher (web/src/lib/biome.ts), plus a horizon glow ---------- */

  const DIRT = ["#8b5a33", "#74482a", "#a06b40"];
  const BIOMES = {
    plains: { sky: "#1e4027", glow: "#528c4a", sun: [161, 20], top: ["#7fb238", "#64952a", "#9ccb52"], soil: DIRT, wood: "#6b4423", leaf: ["#3f7d31", "#326827"], flower: "#f2cf4a", flora: "oak" },
    cherry: { sky: "#33213a", glow: "#c0647f", sun: [124, 118], top: ["#86b84c", "#6b9a3a", "#a2cf62"], soil: DIRT, wood: "#5b3a2f", leaf: ["#eba4c3", "#d684a9"], flower: "#f6c9dc", flora: "cherry" },
    taiga: { sky: "#162f2b", glow: "#3f9486", sun: [160, 14], top: ["#6c9a4a", "#577f3b", "#83b05c"], soil: ["#7a5232", "#634127", "#8f6440"], wood: "#4e3423", leaf: ["#2e5a3e", "#244a32"], flower: "#c0473a", flora: "spruce" },
    mushroom: { sky: "#2a2240", glow: "#7d5bc0", sun: [108, 4], top: ["#8f7c99", "#786784", "#a794b0"], soil: ["#7c5a3e", "#664830", "#8f6a4a"], wood: "#e6dccb", leaf: ["#b93c35", "#f1e7d6"], flower: "#b93c35", flora: "mushroom" },
  };
  /* The launcher's demo worlds, one per biome. */
  const WORLDS = {
    mushroom: { id: "i-create", name: { en: "Create", zh: "机械动力" }, version: "1.20.1", loader: "Forge", played: { en: ["Last played 9 d ago", "Played 5.4 h"], zh: ["上次游玩 9 天前", "已玩 5.4 小时"] }, when: { en: "9 d ago", zh: "9 天前" } },
    cherry: { id: "i-survival", name: { en: "Survival 1.21", zh: "生存 1.21" }, version: "1.21.4", loader: "Fabric", played: { en: ["Last played 2 h ago", "Played 3 min"], zh: ["上次游玩 2 小时前", "已玩 3 分钟"] }, when: { en: "2 h ago", zh: "2 小时前" } },
    taiga: { id: "i-skyblock", name: { en: "Skyblock", zh: "空岛整合包" }, version: "1.20.1", loader: "Fabric", played: { en: ["Never played"], zh: ["尚未游玩"] }, missing: true },
    plains: { id: "i-vanilla", name: { en: "Vanilla 26.3", zh: "原版 26.3" }, version: "26.3", loader: { en: "Vanilla", zh: "原版" }, played: { en: ["Last played 2 d ago", "Played 1.3 h"], zh: ["上次游玩 2 天前", "已玩 1.3 小时"] }, when: { en: "2 d ago", zh: "2 天前" } },
  };
  const ORDER = ["plains", "cherry", "taiga", "mushroom"], SLOTS = Object.keys(WORLDS);

  const mix = (a, b, t) => {
    const p = (h, s) => (parseInt(h.slice(1), 16) >> s) & 255;
    return "#" + [16, 8, 0].map((s) => Math.round(p(a, s) * (1 - t) + p(b, s) * t).toString(16).padStart(2, "0")).join("");
  };
  const skyOf = (b, night) => (night ? mix(b.sky, "#000000", 0.24) : b.sky);
  function paints(b, night) {
    const sky = skyOf(b, night), dim = (c, t) => (night ? mix(c, "#000000", t) : c);
    return {
      "--hero": sky, "--hero-2": mix(sky, "#ffffff", 0.09), "--hero-3": mix(sky, "#ffffff", 0.15), "--hero-edge": mix(sky, "#000000", 0.4),
      "--hero-cloud": mix(sky, "#ffffff", 0.07), "--hill-far": mix(sky, "#000000", 0.16), "--hill-near": mix(sky, "#000000", 0.3),
      "--star": mix(sky, "#ffffff", 0.24), "--on-dark-muted": mix(sky, "#eef4e4", 0.8), "--on-dark-faint": mix(sky, "#eef4e4", 0.56),
      "--t-grass": dim(b.top[0], 0.12), "--t-grass-dark": dim(b.top[1], 0.12), "--t-grass-light": dim(b.top[2], 0.12),
      "--t-dirt": dim(b.soil[0], 0.15), "--t-dirt-dark": dim(b.soil[1], 0.15), "--t-dirt-light": dim(b.soil[2], 0.15),
      "--t-wood": dim(b.wood, 0.15), "--t-leaf": dim(b.leaf[0], 0.14), "--t-leaf-dark": dim(b.leaf[1], 0.14), "--t-flower": dim(b.flower, 0.12),
      "--t-stone": mix("#5a5d55", sky, 0.32), "--t-stone-dark": mix("#484b44", sky, 0.32), "--t-cave": mix("#1c1d1a", sky, 0.3), "--t-coal": mix("#262622", sky, 0.15),
      "--sun-x": b.sun[0], "--sun-y": b.sun[1],
    };
  }

  /* ---------- small drawing helpers ---------- */

  const svg = (art, unit, cls = "") => `<svg class="${cls}" ${typeof unit === "number" ? `width="${art.width * unit}" height="${art.height * unit}"` : `style="width:calc(${art.width} * ${unit});height:calc(${art.height} * ${unit})"`} viewBox="0 0 ${art.width} ${art.height}" shape-rendering="crispEdges" aria-hidden="true">${Scenery.PAINT_ORDER.map((p) => (art.paths[p] ? `<path class="px-${p}" d="${art.paths[p]}"/>` : "")).join("")}</svg>`;
  const icon = (name, size = 16) => { const [ink, tone] = ICONS[name]; return `<svg style="width:calc(${size} * var(--u));height:calc(${size} * var(--u))" viewBox="0 0 16 16" shape-rendering="crispEdges" fill="currentColor">${tone ? `<path opacity=".4" d="${tone}"/>` : ""}<path d="${ink}"/></svg>`; };
  const emblem = (id, size) => `<svg style="width:calc(${size} * var(--u));height:calc(${size} * var(--u))" viewBox="0 0 12 12" shape-rendering="crispEdges">${EMBLEMS[id].map(([f, d]) => `<path fill="${f}" d="${d}"/>`).join("")}</svg>`;
  const grid = (rows, colors, attrs) => `<svg ${attrs} viewBox="0 0 ${rows[0].length} ${rows.length}" shape-rendering="crispEdges" aria-hidden="true">${rows.map((r, y) => [...r].map((c, x) => (colors[c] ? `<path fill="${colors[c]}" d="M${x} ${y}h1v1h-1z"/>` : "")).join("")).join("")}</svg>`;

  const SUN = Scenery.paintGrid(Array.from({ length: 16 }, (_, y) => Array.from({ length: 16 }, (_, x) => (x < 2 || x > 13 || y < 2 || y > 13 || ((x + y) % 7 === 0 && x > 3 && x < 12) ? "a" : "b")).join("")), { a: "s1", b: "s2" });
  const MOON = Scenery.paintGrid(["aaaaaaaaaaaaaaaa", "aaaaaaaaaaaaaaaa", "aabbaaaaaaaaaaaa", "aabbaaaaaabbbaaa", "aaaaaaaaaabbbaaa", "aaaaaaaaaabbbaaa", "aaaaabbaaaaaaaaa", "aaaaabbaaaaaaaaa", "aaaaaaaaaaaaaaaa", "abbbaaaaaaaabbaa", "abbbaaaaaaaabbaa", "abbbaaaaaaaaaaaa", "aaaaaaaabbaaaaaa", "aaaaaaaabbaaaaaa", "aaaaaaaaaaaaaaaa", "aaaaaaaaaaaaaaaa"], { a: "m1", b: "m2" });

  /* Picker icons: a 12 by 12 island each, in the manner of the Islet mark. */
  const ISLET = [".GgggggggGg.", "gggGggggggGg", ".dDddDdddDd.", "..kddkdkkd..", "....kkkk...."];
  const TINY = {
    plains: ["............", "...lll......", "..lLlll.....", "..llllL.....", "...lLl......", "....w....f..", "....w...gg.."],
    cherry: ["...llll.....", "..lllLll....", ".llLlllll...", ".lllllLll...", "..Ll.lll....", "....ww......", "....ww...f.."],
    /* Each tree has a light side and a dark side, so it stands out on the dark and on the pale button. */
    taiga: ["...s........", "..slL...s...", "..slL..slL..", ".sllLL.slL..", ".sllLLsllLL.", "...w..sllLL.", "...w....w..."],
    mushroom: ["...rrrr.....", "..rrWrrr....", ".rWrrrrWr...", ".rrrrWrrr...", "....pP......", "....pP..rr..", "....pP...P.."],
  };
  const tiny = (id) => { const b = BIOMES[id], c = Island.palette[id]; const spruce = id === "taiga"; return grid([...TINY[id], ...ISLET], { l: spruce ? "#5fa377" : c.leaf[0], L: spruce ? "#2e6a45" : c.leaf[1], s: "#a9d6b4", r: c.leaf[0], W: "#f1e7d6", p: "#e6dccb", P: "#a8967f", w: b.wood, f: b.flower, g: b.top[0], G: b.top[2], d: b.soil[0], D: b.soil[1], k: "#6a6f66" }, 'width="24" height="24"'); };

  /* ---------- state ---------- */

  const saved = keep("islet-site-biome");
  const s = {
    /* The address decides first (?lang=en), then the last choice, then the browser. */
    lang: [new URLSearchParams(location.search).get("lang"), keep("islet-site-lang"), (navigator.language || "zh").slice(0, 2)].map((l) => (l || "").toLowerCase()).find((l, i) => (i === 2 ? l : l === "zh" || l === "en")) === "zh" ? "zh" : "en",
    biome: BIOMES[saved] ? saved : "plains",
    get night() { return root.dataset.theme === "dark"; },
  };
  const isle = Island.mount($("isle"));
  let warming = 0;

  /* ---------- sky: solid bands with a stepped pixel edge, no gradients ---------- */

  function drawSky() {
    const b = BIOMES[s.biome], hero = $("hero"), c = document.createElement("canvas"), g = c.getContext("2d");
    const w = (c.width = Math.ceil(hero.clientWidth / 3)), h = (c.height = Math.ceil(hero.clientHeight / 3)), sky = skyOf(b, s.night);
    c.style.cssText = `width:${w * 3}px;height:${h * 3}px`;
    const from = 78, step = 26, most = s.night ? 0.26 : 0.4;
    for (let i = 1; i <= 7; i++) {
      const y = from + (i - 1) * step;
      g.fillStyle = mix(sky, b.glow, (i / 7) * most);
      g.fillRect(0, y, w, h - y);
      for (let x = (i % 2) * 4; x < w; x += 8) g.fillRect(x, y - 2, 4, 2);
      for (let x = (i % 2) * 4 + 1; x < w; x += 16) g.fillRect(x, y - 5, 2, 1);
    }
    if (s.night) {
      let n = 7; const r = () => (n = (n * 16807) % 2147483647) / 2147483647;
      const text = document.querySelector(".hero-header").getBoundingClientRect(); // no stars behind the words
      for (let i = 0; i < w / 4; i++) { const x = (r() * w) | 0, y = (r() * 190) | 0; g.fillStyle = r() < 0.25 ? "#d3e6b4" : mix(sky, "#ffffff", 0.3); if (y < 5 || x * 3 < text.left - 6 || x * 3 > text.right + 6) g.fillRect(x, y, 1, 1); }
    }
    const old = [...$("sky").children];
    $("sky").append(c);
    setTimeout(() => old.forEach((o) => o.remove()), 650);
  }

  function drawHero() {
    const b = BIOMES[s.biome], seed = "islet-home-" + s.biome, cols = 190;
    for (const [k, v] of Object.entries(paints(b, s.night))) $("hero").style.setProperty(k, v);
    $("sun").innerHTML = svg(s.night ? MOON : SUN, 3);
    $("clouds").innerHTML = svg(Scenery.clouds(seed, cols, 24), 3);
    $("land").innerHTML = [
      ["far", Scenery.hills(seed, { cols, minHeight: 22, maxHeight: 34, paint: "h1", step: 2 })],
      ["near", Scenery.hills(seed, { cols, minHeight: 12, maxHeight: 20, paint: "h2", step: 1, bumps: true })],
      ["ground", Scenery.terrain(seed, { cols, minHeight: 5, maxHeight: 7, sky: 8, trees: true, treesFrom: 2, treeChance: 0.24, flora: b.flora, soilDepth: 2 })],
    ].map(([cls, art]) => `<div class="land-layer ${cls}">${svg(art, 3)}</div>`).join("");
    drawSky();
    isle.show(s.biome, s.night, calm.matches);
    clearTimeout(warming); warming = setTimeout(() => isle.warm(ORDER, s.night), 1800);
    $("isle").setAttribute("aria-label", COPY[s.lang].isles[s.biome]);
  }

  /* ---------- the app preview ---------- */

  const FACE = ["hhhhhhhh", "hssssssh", "hssssssh", "hssssssh", "swessews", "sssnnsss", "sshhhhss", "shhhhhhs"];
  const scenes = new Map();
  const landOf = (id) => {
    if (!scenes.has(id)) {
      const seed = WORLDS[id].id, cols = 150, flora = BIOMES[id].flora;
      scenes.set(id, svg(Scenery.hills(seed, { cols, minHeight: 12, maxHeight: 16, paint: "h1", step: 2 }), "calc(3 * var(--u))")
        + svg(Scenery.hills(seed, { cols, minHeight: 9, maxHeight: 12, paint: "h2", step: 1, bumps: true }), "calc(3 * var(--u))")
        + svg(Scenery.terrain(seed, { cols, minHeight: 6, maxHeight: 8, sky: 8, trees: true, treesFrom: 50, treeChance: 0.4, flora, soilDepth: 2 }), "calc(3 * var(--u))"));
    }
    return scenes.get(id);
  };
  const thumb = (id, sky, seed) => {
    const b = BIOMES[id], v = { ...paints(b, false), "--hill-far": mix(sky, b.leaf[0], 0.4), "--hero-cloud": "#dcebf4" };
    return `<div class="thumb" style="background:${sky};${Object.entries(v).map(([k, c]) => `${k}:${c}`).join(";")}">${svg(Scenery.clouds(seed, 40, 6), "calc(2.6 * var(--u))")}${svg(Scenery.hills(seed, { cols: 40, minHeight: 3, maxHeight: 5, paint: "h1", step: 1 }), "calc(2.6 * var(--u))")}</div>`;
  };

  function drawApp() {
    const c = COPY[s.lang], a = c.app, w = WORLDS[s.biome], name = w.name[s.lang], loader = w.loader[s.lang] || w.loader, dot = '<i class="dot"></i>';
    const date = new Date().toLocaleDateString(s.lang === "zh" ? "zh-CN" : "en-US", { weekday: "long", month: "long", day: "numeric" });
    const fact = (label, num, sub, extra = "") => `<div class="fact"><div class="sq px">${label}${icon("chevronRight")}</div><div><strong>${num}</strong>${extra}</div><small>${sub}</small></div>`;
    const focus = document.activeElement?.closest?.("#app") ? document.activeElement.dataset.biome : null;
    $("shotWorld").textContent = `${name} · ${c.biomes[s.biome]}`;
    $("app").innerHTML = `
      <div class="side" aria-hidden="true">
        <div class="row name"><img src="assets/favicon.svg" alt="" style="width:calc(32 * var(--u));image-rendering:pixelated">${c.brand}</div>
        <div class="row find">${icon("search")}${a.search}<span class="mono" style="margin-left:auto">⌘K</span></div>
        <div class="row on">${icon("play")}${a.home}</div><div class="row">${icon("block")}${a.worlds}</div><div class="row">${icon("signal")}${a.multi}</div><div class="row">${icon("server")}${a.server}</div>
        <div class="row me">${grid(FACE, { h: "#c8a45a", s: "#f6d8bd", w: "#ffffff", e: "#3a5fa8", n: "#c0a893" }, 'style="width:calc(32 * var(--u));height:calc(32 * var(--u))"')}<span><b>Alex_Builds</b>${a.account}</span>${icon("settings")}</div>
      </div>
      <div class="view">
        <div class="stage">
          <div class="scene" style="top:calc(8 * var(--u));left:0">${svg(Scenery.clouds(w.id, 150, 8), "calc(3 * var(--u))")}</div>
          <div class="scene" style="top:calc(112 * var(--u));right:calc(120 * var(--u))">${svg(s.night ? MOON : SUN, "calc(3 * var(--u))")}</div>
          <div class="scene lands">${landOf(s.biome)}</div>
          <div aria-hidden="true">
            <div class="stage-top"><div><b>${a.hello[+s.night]}${a.comma}Alex_Builds</b><small>${date}</small></div>
              <div class="row"><span class="hb">${icon("download")}${a.packs}</span><span class="hb">${icon("archive")}${a.import}</span><span class="hb">${icon("plus")}${a.create}</span></div></div>
            <div class="row eyebrow px">${emblem(w.id, 24)}${a.current} · ${c.biomes[s.biome]}<span class="pill${w.missing ? " warn" : ""}">${w.missing ? a.missing : a.ready}</span></div>
            <h3>${name}</h3>
            <div class="row meta"><b>${w.version}</b>${[loader, ...w.played[s.lang]].map((t) => dot + `<span>${t}</span>`).join("")}</div>
            <div class="row acts"><span class="play">${icon(w.missing ? "download" : "play")}${w.missing ? a.install : a.play}</span><span class="hb">${icon("settings")}${a.manage}</span><span class="hb">${icon("folder")}${a.folder}</span><span class="hb">${icon("log")}${a.log}</span></div>
            ${w.missing ? "" : `<div class="cont"><span class="hb">${icon("play")}${a.resume}${icon("map")}<b>${a.save}</b>${w.when[s.lang]}</span></div>`}
          </div>
          <div class="hotbar" role="group" aria-label="${a.pick}">${SLOTS.map((id) => `<button type="button" data-biome="${id}" aria-pressed="${id === s.biome}" aria-label="${WORLDS[id].name[s.lang]} · ${c.biomes[id]}">${emblem(WORLDS[id].id, 36)}</button>`).join("")}</div>
        </div>
        <div aria-hidden="true">
          <div class="facts">
            ${fact(a.saves, w.missing ? 0 : 3, w.missing ? a.noSaves : a.latest, a.unit)}
            ${fact(a.memory, 4, a.auto, 'GB<span class="bar"><i></i><i></i><i></i><i></i></span>')}
            ${s.biome === "plains" ? fact(a.java, a.autoWord, a.auto) : fact(a.mods, w.missing ? 0 : 6, w.missing ? a.missing : a.off, a.unit)}
          </div>
          <div class="pair">
            <div><div class="sq px">${a.multi}<em>${a.allServers}</em></div><div class="srv"><b>${a.town}</b><span class="mono">35 ms</span><span style="color:var(--on-dark-accent)">${icon("signal")}</span></div></div>
            <div><div class="sq px">${a.shots}<em>${a.allShots}</em></div><div class="thumbs">${thumb(s.biome, "#80b4e2", w.id)}${thumb(s.biome, "#e39a6c", w.id + "2")}</div></div>
          </div>
        </div>
      </div>
      <div class="status px" aria-hidden="true"><span class="sq">${a.ready}</span><span>${Site.release.tag}</span></div>`;
    if (focus) $("app").querySelector(`[data-biome="${s.biome}"]`).focus();
  }

  /* ---------- words, download button ---------- */

  const PRIMARY = { "win-x64": "win-x64-setup", "win-arm64": "win-arm64-setup", "mac-arm64": "mac-arm64-dmg", "mac-x64": "mac-x64-dmg", "linux-x64": "linux-x64-appimage", "linux-arm64": "linux-arm64-appimage" };
  function drawDownload() {
    const file = Site.release.packages[PRIMARY[Site.os]];
    document.querySelectorAll("[data-version-tag]").forEach((el) => { el.textContent = Site.release.tag; });
    $("downloadText").textContent = COPY[s.lang].dl[Site.os];
    $("downloadSize").hidden = !file;
    $("heroDownload").href = file ? file.url : "#download";
    if (file) $("downloadSize").textContent = Site.formatSize(file.size);
  }
  document.addEventListener("islet-release", () => { drawDownload(); drawApp(); changed(); });

  function drawWords() {
    const c = COPY[s.lang];
    root.lang = s.lang === "zh" ? "zh-CN" : "en";
    document.querySelectorAll("[data-t]").forEach((el) => { el.textContent = c[el.dataset.t]; });
    document.querySelectorAll("[data-install]").forEach((el) => { el.href = `${REPO}/blob/main/docs/INSTALL${s.lang === "en" ? ".en" : ""}.md`; });
    $("lang").textContent = c.other; $("lang").setAttribute("aria-label", c.otherAria);
    $("theme").setAttribute("aria-label", s.night ? c.toLight : c.toDark);
    $("theme").querySelector("path").setAttribute("d", s.night ? "M7 1h2v2H7zM7 13h2v2H7zM1 7h2v2H1zM13 7h2v2h-2zM3 3h2v2H3zM11 3h2v2h-2zM3 11h2v2H3zM11 11h2v2h-2zM5 5h6v6H5z" : "M6 2h4v1H8v2H7v4h1v2h2v1h2v1H6v-1H4v-2H3V6h1V4h2z");
    $("picker").innerHTML = ORDER.map((id) => `<button type="button" data-biome="${id}" aria-pressed="${id === s.biome}">${tiny(id)}<span>${c.biomes[id]}</span></button>`).join("");
    $("featureGrid").innerHTML = c.features.map(([i, t, d]) => `<article class="feature-card"><img class="feature-icon" src="images/icons/${i}.svg" width="40" height="40" alt=""><h3 class="feature-title">${t}</h3><p class="feature-desc">${d}</p></article>`).join("");
    $("isle").setAttribute("aria-label", c.isles[s.biome]);
    drawDownload();
  }

  /* ---------- wiring ---------- */

  const changed = () => document.dispatchEvent(new Event("islet"));
  function choose(id) {
    if (id === s.biome) return;
    s.biome = id; keep("islet-site-biome", id);
    for (const b of $("picker").children) b.setAttribute("aria-pressed", b.dataset.biome === id);
    drawHero(); drawApp(); changed();
  }
  $("hero").addEventListener("click", (e) => { const b = e.target.closest("[data-biome]"); if (b) choose(b.dataset.biome); });
  $("lang").onclick = () => { s.lang = s.lang === "zh" ? "en" : "zh"; keep("islet-site-lang", s.lang); const url = new URL(location.href); url.searchParams.set("lang", s.lang); history.replaceState(null, "", url); drawWords(); drawApp(); changed(); };
  $("theme").onclick = () => { const t = s.night ? "light" : "dark"; keep("islet-site-theme", t); root.dataset.theme = t; };

  /* The theme can also be set from outside the page, so follow the attribute. */
  let theme = root.dataset.theme;
  const themeWatch = new MutationObserver(() => {
    if (!root.dataset.theme) root.dataset.theme = matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
    if (root.dataset.theme === theme) return;
    theme = root.dataset.theme; drawHero(); drawWords(); drawApp(); changed();
  });
  themeWatch.observe(root, { attributes: true, attributeFilter: ["data-theme"] });
  calm.addEventListener("change", drawHero);
  let width = 0, wait = 0;
  const sizeWatch = new ResizeObserver(([e]) => { if (!width) { width = e.contentRect.width; return; } if (e.contentRect.width === width) return; width = e.contentRect.width; clearTimeout(wait); wait = setTimeout(drawSky, 150); });
  sizeWatch.observe($("hero"));

  /* What sections.js needs, and a signal whenever language, biome or theme changes. */
  self.Islet = { svg, grid, emblem, paints, mix, BIOMES, REPO, state: s };
  drawWords(); drawApp(); drawHero();
}

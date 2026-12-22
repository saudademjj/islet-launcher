{
  const $ = (id) => document.getElementById(id), { svg, grid, emblem, paints, mix, BIOMES, REPO, state } = Islet;
  const DOCS = `${REPO}/blob/main/docs/`;
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const glyph = (name) => { const [ink, tone] = ICONS[name]; return `<svg width="16" height="16" viewBox="0 0 16 16" shape-rendering="crispEdges" fill="currentColor" aria-hidden="true">${tone ? `<path opacity=".4" d="${tone}"/>` : ""}<path d="${ink}"/></svg>`; };

  /* ---------- copy ----------
     House style: short sentences, active voice,
     one term for one thing, no contractions, no semicolons. Chinese says the same, sentence by sentence.
     Titles and buttons in the crash window are the launcher's own (CrashDialog.tsx, src/core/crash.rs);
     first-open steps come from docs/INSTALL.md and INSTALL.en.md; figures from PERFORMANCE.md. */

  const COPY = {
    en: {
      crashEyebrow: "Crash diagnosis", crashTitle: "Islet finds the probable cause of a crash",
      crashLead: "Islet reads the crash log and identifies the probable cause. For common errors, Islet shows a button to correct the error. The world in this demo has two errors. Correct them.",
      logHead: "Game log", crashNote: "This is a demo and the log is an example. The demo does not start a game or download files.",
      world: "Survival 1.21", crashed: "The game crashed", starting: "Starting", running: "Running", exit: "Exit code 1", causes: (n) => (n === 1 ? "1 likely cause found" : `${n} likely causes found`),
      java: ["Needs Java 21", "The Java version is too old. This game or mod must have Java 21. Islet installs Java 21 and sets it for this world.", "Get Java 21"],
      api: ["Missing dependency fabric-api", "The game cannot start without the mod fabric-api. Find fabric-api on the Download tab and install it. Then start the game again.", "Download fabric-api"],
      busy: "Working…", done: "Done", opened: "Opened", tab: ["Fabric API", "Download tab · Fabric 1.21.4"], install: "Install", again: "Play again",
      hint: ["Correct one of the errors.", "You corrected one error. Start the game, or correct the other error.", "You corrected the two errors. Start the game.", "There is one more error. Correct it."],
      startText: "Islet starts Survival 1.21.", runTitle: "The game started correctly", runText: "Islet found two errors in the log. You corrected them.", reset: "Start the demo again",
      speedEyebrow: "Speed", speedTitle: "Islet starts in approximately half a second", sec: "s",
      speedCap: "This is the time between the start command and the window on the screen. The first frame shows the full home page.",
      raceAria: "Time for each stage of the start. The total is approximately 0.5 seconds. Create the window and WebView: 300 milliseconds. Load the interface code: 60 milliseconds. Read the data and draw the first frame: 15 milliseconds. Show the window: 120 milliseconds.",
      stages: ["Create the window and WebView", "Load the interface code", "Read the data and draw the first frame", "Show the window"], replay: "Play at the real speed",
      f1: "Size of the app", f2n: "Approximately 136 MB", f2: "Memory use when the home page is idle", f3: "CPU use when the app is idle. Background work stops approximately 30 seconds after the start.",
      speedNote: "We measured a release build of Islet 0.5.0 on October 27, 2026. The test computer had an Apple M4 and macOS 27. We measured each item 2 or 3 times. We timed the stages from the first log line. Thus, their total is slightly less than the full time.",
      speedNote2: "The program files were in the system cache before the test. This was not a cold start after a computer restart. The results on other computers will be different.",
      speedLink: "Read the full test notes (in Chinese).",
      moveEyebrow: "Import worlds", moveTitle: "Import your worlds from other launchers",
      moveLead: "Islet copies each game into a separate world. The Minecraft version and the loader stay the same. Islet does not move the original files. You can continue to use your old launcher.",
      moveList: [["Islet copies these items", "Saves, mods, resource packs and settings"], ["Islet does not copy these items", "Accounts, logs and caches of your old launcher. Sign in to Islet with your Microsoft account."]],
      from: "Select your old launcher", official: "Official launcher", moveNote: "This game is an example. In the app, click Import on the home page.",
      auto: (p) => `Islet finds this folder automatically: <code>${p}</code>. If your games are in a different folder, select that folder.`, pick: (n) => `Select the folder that contains your ${n} games. Islet shows a list of the games in that folder.`,
      game: (k) => ["My Survival", `1.20.1 · Fabric 0.15.11 · ${k} · 2\u00a0saves · 37\u00a0mods`], kinds: { official: "Official launcher", isolated: "Isolated version", prism: "Prism / MultiMC" }, import: "Import", importing: "Import in progress", imported: "Imported",
      getEyebrow: "DOWNLOAD", getTitle: "Get Islet", allReleases: "All releases & changelog →", yours: "Your system", systems: "System", exp: "Experimental",
      after: "After the download", unsigned: "The packages do not have code signatures yet. When you open Islet for the first time, your system can show a security warning.", noWarn: "The Linux version is experimental.",
      started: "The download starts now. Do these steps to open Islet.", check: "Make sure that the file is correct", run: "Run this command:", compare: (a) => `Compare the result with the value in ${a}. The two values must be the same.`, copy: "Copy", copied: "Copied",
      guide: "Read the full install guide.", sign: "Islet uses only official Microsoft accounts. Islet makes sure that you own Minecraft: Java Edition. You cannot use an offline account.", source: (a) => `If you build Islet from source, read the ${a}Microsoft sign-in setup</a>.`,
      os: {
        win: { need: "64-bit Windows 10 or 11", packs: [["Most computers (x64)", [["Installer (.exe)", "win-x64-setup"], ["Portable (.exe)", "win-x64-portable"]]], ["ARM computers (for example, Snapdragon)", [["Installer (.exe)", "win-arm64-setup"], ["Portable (.exe)", "win-arm64-portable"]]]],
          steps: ["Double-click the installer. Administrator rights are not necessary.", "If Windows shows <b>Windows protected your PC</b>, click <b>More info</b>. Then click <b>Run anyway</b>.", "If the portable version does not open, install the Microsoft WebView2 Runtime. The installer does this step automatically."], cmd: "Get-FileHash .\\Islet-{v}-x64-setup.exe -Algorithm SHA256" },
        mac: { need: "macOS 12 or later", packs: [["Apple silicon", [["Download .dmg (arm64)", "mac-arm64-dmg"]]], ["Intel", [["Download .dmg (x86_64)", "mac-x64-dmg"]]]],
          steps: ["Open the .dmg file. Drag <b>Islet</b> into the <b>Applications</b> folder.", "Open Islet from <b>Applications</b>. Do not open it from the disk image.", "If macOS cannot verify the developer, right-click Islet and click <b>Open</b>. Then click <b>Open</b> again.", "On later macOS versions, open <b>System Settings → Privacy &amp; Security</b>. Click <b>Open Anyway</b> near the bottom."], cmd: "shasum -a 256 Islet-{v}-arm64.dmg" },
        linux: { need: "WebKitGTK 4.1. Ubuntu 22.04, Debian 12 and later versions include it.", packs: [["x64", [["AppImage", "linux-x64-appimage"], [".deb package", "linux-x64-deb"]]], ["ARM64", [["AppImage", "linux-arm64-appimage"], [".deb package", "linux-arm64-deb"]]]],
          steps: [["For the AppImage, run this command. Then open the file.", "chmod +x Islet-{v}-x86_64.AppImage"], ["For the .deb package, run this command.", "sudo apt install ./Islet-{v}-amd64.deb"], "Start GNOME Keyring, KWallet or an equivalent service. Without this service, Islet cannot keep your sign-in."], cmd: "shasum -a 256 Islet-{v}-x86_64.AppImage" },
      },
    },
    zh: {
      crashEyebrow: "崩溃诊断", crashTitle: "草岛找出可能的崩溃原因",
      crashLead: "草岛读取崩溃日志，并识别可能的原因。对于常见错误，草岛显示按钮来修复错误。演示中的世界有两个错误。请修复它们。",
      logHead: "游戏日志", crashNote: "这是演示，日志是示例。演示不会启动游戏，也不会下载文件。",
      world: "生存 1.21", crashed: "游戏意外退出", starting: "启动中", running: "运行中", exit: "退出码 1", causes: (n) => `找到 ${n} 个可能的原因`,
      java: ["需要 Java 21", "当前 Java 版本过低。该游戏或模组需要 Java 21。草岛会安装 Java 21，并将它设为此世界使用的 Java。", "准备 Java 21"],
      api: ["缺少前置模组 fabric-api", "没有模组 fabric-api，游戏无法启动。请在「下载」页搜索 fabric-api 并安装。然后重新启动游戏。", "下载 fabric-api"],
      busy: "处理中…", done: "已处理", opened: "已打开", tab: ["Fabric API", "「下载」页 · Fabric 1.21.4"], install: "安装", again: "重新开始游戏",
      hint: ["请修复其中一个错误。", "你修复了一个错误。请启动游戏，或修复另一个错误。", "你修复了两个错误。请启动游戏。", "还有一个错误。请修复它。"],
      startText: "草岛正在启动生存 1.21。", runTitle: "游戏已正常启动", runText: "草岛在日志中找到两个错误。你修复了它们。", reset: "重新开始演示",
      speedEyebrow: "启动速度", speedTitle: "草岛启动约需半秒", sec: "秒",
      speedCap: "这是从启动命令到窗口出现的时间。第一帧显示完整的首页。",
      raceAria: "启动过程中每个阶段的时间。总时间约 0.5 秒。创建窗口和 WebView：300 毫秒。加载界面代码：60 毫秒。读取数据并绘制第一帧：15 毫秒。显示窗口：120 毫秒。",
      stages: ["创建窗口和 WebView", "加载界面代码", "读取数据并绘制第一帧", "显示窗口"], replay: "按真实速度播放",
      f1: "应用大小", f2n: "约 136 MB", f2: "首页空闲时的内存占用", f3: "应用空闲时的 CPU 占用。启动约 30 秒后，后台工作停止。",
      speedNote: "我们在 2026 年 10 月 27 日测量了草岛 0.5.0 的 release 构建。测试电脑使用 Apple M4 和 macOS 27。每项测量 2 到 3 次。各阶段从第一行日志开始计时。因此，各阶段的总和略小于完整时间。",
      speedNote2: "测试前，程序文件已在系统缓存中。这不是电脑重启后的冷启动。其他电脑的结果会不同。",
      speedLink: "阅读完整的测试说明。",
      moveEyebrow: "导入世界", moveTitle: "从其他启动器导入世界",
      moveLead: "草岛将每个游戏复制到一个独立的世界。Minecraft 版本和加载器保持不变。草岛不移动原文件。你可以继续使用原启动器。",
      moveList: [["草岛复制以下内容", "存档、模组、资源包和设置"], ["草岛不复制以下内容", "原启动器的账号、日志和缓存。请用微软账号登录草岛。"]],
      from: "选择原启动器", official: "官方启动器", moveNote: "这个游戏是示例。在草岛中，请点击首页的「导入」。",
      auto: (p) => `草岛自动找到此文件夹：<code>${p}</code>。如果游戏在其他文件夹中，请选择该文件夹。`, pick: (n) => `请选择存放 ${n} 游戏的文件夹。草岛显示该文件夹中的游戏列表。`,
      game: (k) => ["我的生存", `1.20.1 · Fabric 0.15.11 · ${k} · 2\u00a0个存档 · 37\u00a0个模组`], kinds: { official: "官方启动器", isolated: "版本隔离", prism: "Prism / MultiMC" }, import: "导入", importing: "正在导入", imported: "已导入",
      getEyebrow: "下载", getTitle: "获取草岛", allReleases: "所有历史版本与更新日志 →", yours: "当前系统", systems: "系统", exp: "实验性",
      after: "下载之后", unsigned: "安装包暂无代码签名。首次打开草岛时，系统可能显示安全提示。", noWarn: "Linux 版是实验性版本。",
      started: "下载现在开始。请按以下步骤打开草岛。", check: "确认文件正确", run: "运行此命令：", compare: (a) => `将结果与 ${a} 中的值比较。两个值必须相同。`, copy: "复制", copied: "已复制",
      guide: "阅读完整的安装说明。", sign: "草岛只使用微软官方账号。草岛会校验 Minecraft Java 版所有权。你不能使用离线账号。", source: (a) => `如果从源码构建草岛，请阅读${a}微软登录配置</a>。`,
      os: {
        win: { need: "64 位 Windows 10 或 11", packs: [["大多数电脑 (x64)", [["安装版 (.exe)", "win-x64-setup"], ["免安装版 (.exe)", "win-x64-portable"]]], ["ARM 电脑（例如骁龙）", [["安装版 (.exe)", "win-arm64-setup"], ["免安装版 (.exe)", "win-arm64-portable"]]]],
          steps: ["双击安装版。不需要管理员权限。", "如果 Windows 显示<b>「Windows 已保护你的电脑」</b>，请点击<b>「更多信息」</b>。然后点击<b>「仍要运行」</b>。", "如果免安装版无法打开，请安装微软 WebView2 运行时。安装版会自动执行此步骤。"], cmd: "Get-FileHash .\\Islet-{v}-x64-setup.exe -Algorithm SHA256" },
        mac: { need: "macOS 12 或更新版本", packs: [["Apple 芯片", [["下载 .dmg (arm64)", "mac-arm64-dmg"]]], ["Intel 芯片", [["下载 .dmg (x86_64)", "mac-x64-dmg"]]]],
          steps: ["打开 .dmg 文件。将 <b>Islet</b> 拖入<b>「应用程序」</b>文件夹。", "从<b>「应用程序」</b>打开 Islet。不要从磁盘映像打开。", "如果 macOS 无法验证开发者，请右键点击 Islet，并点击<b>「打开」</b>。然后再次点击<b>「打开」</b>。", "在较新的 macOS 版本上，请打开<b>「系统设置 → 隐私与安全性」</b>。点击底部附近的<b>「仍要打开」</b>。"], cmd: "shasum -a 256 Islet-{v}-arm64.dmg" },
        linux: { need: "WebKitGTK 4.1。Ubuntu 22.04、Debian 12 及更新版本自带它。", packs: [["x64", [["AppImage", "linux-x64-appimage"], [".deb 安装包", "linux-x64-deb"]]], ["ARM64", [["AppImage", "linux-arm64-appimage"], [".deb 安装包", "linux-arm64-deb"]]]],
          steps: [["对于 AppImage，请运行此命令。然后打开该文件。", "chmod +x Islet-{v}-x86_64.AppImage"], ["对于 .deb 安装包，请运行此命令。", "sudo apt install ./Islet-{v}-amd64.deb"], "启动 GNOME 钥匙圈、KWallet 或同类服务。没有此服务，草岛无法保存登录状态。"], cmd: "shasum -a 256 Islet-{v}-x86_64.AppImage" },
      },
    },
  };
  /* No last line of one or two characters: the last five characters of a Chinese text stay together. */
  const keep = (s) => (s.length < 10 ? s : s.replace(/[\u4e00-\u9fff「」，]{2,5}[。：]?$/, (m) => [...m].join("\u2060")));
  const tidy = (o) => { for (const k in o) { const v = o[k]; if (k === "raceAria" || k === "cmd" || k === "packs") continue; if (typeof v === "string") o[k] = keep(v); else if (typeof v === "function") o[k] = (...a) => { const r = v(...a); return Array.isArray(r) ? r.map(keep) : keep(r); }; else tidy(v); } };
  tidy(COPY.zh);
  const c = () => COPY[state.lang];

  /* ---------- crash demo ----------
     crashed → fix Java, get fabric-api → play again → running. Playing with one
     cause left crashes again with that one, as the app would. */

  const demo = { phase: "crashed", java: "", api: "", lines: 0, run: 0 };
  const LOG = {
    start: ["[main/INFO]: Loading Minecraft 1.21.4 with Fabric Loader"],
    java: "[main/ERROR]: java.lang.UnsupportedClassVersionError: <mark>class file version 65.0</mark>, this version of the Java Runtime only recognizes class file versions up to 61.0",
    api: "[main/ERROR]: Mod 'Mini Map' (mini-map) requires version 0.110 or later of mod 'Fabric API' (<mark>fabric-api</mark>), <mark>which is missing!</mark>",
    end: "[main/ERROR]: Process exited with code 1",
    boot: ["[main/INFO]: Loading Minecraft 1.21.4 with Fabric Loader", "[main/INFO]: Java 21", "[main/INFO]: Found mod fabric-api", "[Render thread/INFO]: Sound engine started", "[Server thread/INFO]: Preparing spawn area: 100%", "[Server thread/INFO]: Alex_Builds joined the game"],
  };
  const left = () => ["java", "api"].filter((k) => demo[k] !== "done");

  function drawLog() {
    const p = (t, cls = "") => `<p class="${cls}">${t}</p>`;
    $("log").innerHTML = demo.phase === "crashed"
      ? p(LOG.start[0]) + demo.shown.map((k) => p(LOG[k], demo[k] === "done" ? "fixed" : "")).join("") + p(LOG.end)
      : LOG.boot.slice(0, demo.lines).map((t) => p(t, "ok")).join("");
    $("log").scrollTop = demo.phase === "crashed" ? 0 : 1e4;
  }
  function sceneHead(night, label) {
    const b = BIOMES.cherry, seed = "i-survival", cols = 110;
    const style = Object.entries(paints(b, night)).map(([k, v]) => `${k}:${v}`).join(";");
    const land = [Scenery.hills(seed, { cols, minHeight: 6, maxHeight: 10, paint: "h1", step: 2 }), Scenery.hills(seed, { cols, minHeight: 4, maxHeight: 7, paint: "h2", step: 1, bumps: true }), Scenery.terrain(seed, { cols, minHeight: 2, maxHeight: 4, sky: 6, trees: true, treesFrom: 26, treeChance: 0.35, flora: b.flora })];
    return [style, `<div class="scene-head">${svg(night ? Scenery.stars(seed, cols, 10) : Scenery.clouds(seed, cols, 6), 3, "air")}${land.map((a) => svg(a, 3)).join("")}<span class="badge">${emblem("i-survival", 36)}</span><div><span class="pixel-label">${label}</span><b>${c().world}</b><span class="mono">1.21.4</span></div></div>`];
  }
  function drawDialog(focus) {
    const t = c(), box = $("dialog"), had = box.contains(document.activeElement);
    const [style, head] = sceneHead(demo.phase === "crashed", t[demo.phase]);
    const n = left().length;
    box.className = `dialog ${demo.phase}`; box.style.cssText = style;
    const strip = `<div class="strip" role="status">${demo.phase === "crashed" ? `<span>${t.exit}</span><i></i><span>${t.causes(demo.shown.length)}</span>` : `<span>${demo.phase === "running" ? t.running : t.startText}</span>`}</div>`;
    const act = (k) => {
      const v = demo[k];
      if (v === "busy") return `<span class="state busy">${t.busy}</span>`;
      if (v === "done") return `<span class="state">${t.done}</span>`;
      if (v === "open" || v === "installing") return `<span class="state">${t.opened}</span>`;
      return `<button class="btn" type="button" data-act="${k}">${t[k][2]}</button>`;
    };
    const tab = demo.api === "open" || demo.api === "installing" ? `<div class="tab-row"><span><b>${t.tab[0]}</b><small>${t.tab[1]}</small></span>${demo.api === "open" ? `<button class="btn btn-primary" type="button" data-act="install">${t.install}</button>` : `<span class="state busy">${t.busy}</span>`}</div>` : "";
    const body = demo.phase === "crashed"
      ? demo.shown.map((k, i) => `<div class="cause ${demo[k]}"><span class="n mono">0${i + 1}</span><div><b>${t[k][0]}</b><p>${t[k][1]}</p></div><div class="act">${act(k)}</div>${k === "api" ? tab : ""}</div>`).join("")
      : demo.phase === "running" ? `<div class="playing"><h3>${t.runTitle}</h3><p>${t.runText}</p><ul><li class="state">Java 21</li><li class="state">fabric-api</li></ul></div>` : `<div class="playing"><h3 class="state busy">${t.startText}</h3></div>`;
    const fixedOne = demo.shown.some((k) => demo[k] === "done"), busy = [demo.java, demo.api].some((v) => v === "busy" || v === "installing");
    const hint = n === 0 ? t.hint[2] : fixedOne ? t.hint[1] : demo.shown.length === 1 ? t.hint[3] : t.hint[0];
    const foot = demo.phase === "running" ? `<span></span><button class="btn" type="button" data-act="reset">${t.reset}</button>`
      : demo.phase === "crashed" ? `<span>${hint}</span>${fixedOne ? `<button class="btn btn-primary" type="button" data-act="again" ${busy ? "disabled" : ""}>${glyph("play")}${t.again}</button>` : ""}` : "";
    box.innerHTML = head + strip + `<div class="dialog-body">${body}</div><div class="dialog-foot">${foot}</div>`;
    if (had || focus) (box.querySelector(`[data-act="${focus}"]`) || box.querySelector("[data-act]:not([disabled])"))?.focus({ preventScroll: true });
    drawLog();
  }
  function crash() { demo.phase = "crashed"; demo.shown = left(); for (const k of demo.shown) demo[k] = ""; }
  async function act(name) {
    const run = demo.run;
    if (name === "java" || name === "install") {
      const k = name === "java" ? "java" : "api";
      demo[k] = name === "java" ? "busy" : "installing"; drawDialog();
      await wait(name === "java" ? 1200 : 900); if (run !== demo.run) return;
      demo[k] = "done"; drawDialog(left().length ? "" : "again");
    } else if (name === "api") { demo.api = "open"; drawDialog("install"); }
    else if (name === "again") {
      const ok = left().length === 0; demo.run++; const mine = demo.run;
      demo.phase = "starting"; demo.lines = 1; drawDialog();
      for (let i = 1; i <= (ok ? LOG.boot.length : 2); i++) { await wait(260); if (mine !== demo.run) return; demo.lines = ok ? i : 1; drawLog(); }
      if (ok) demo.phase = "running"; else crash();
      drawDialog(ok ? "reset" : left()[0]);
    } else { demo.run++; demo.java = demo.api = ""; crash(); drawDialog("java"); }
  }
  $("dialog").addEventListener("click", (e) => { const b = e.target.closest("[data-act]"); if (b) { b.focus({ preventScroll: true }); act(b.dataset.act); } });

  /* ---------- speed: stages from the start-up breakdown, in milliseconds ---------- */

  const STAGES = [[300, "#3d7216", "#4f7a2a"], [60, "#7fb238", "#86bb3c"], [15, "#efc63f", "#efc63f"], [120, "#276b7e", "#3f8a9c"]];
  function drawRace(go) {
    const bar = $("race"), total = STAGES.reduce((sum, [ms]) => sum + ms, 0); let at = 0;
    bar.className = "race-bar";
    bar.innerHTML = STAGES.map(([ms, day, night]) => `<i style="width:${(ms / total) * 100}%;background:${state.night ? night : day}"></i>`).join("");
    if (go) {
      void bar.offsetWidth; bar.className = "race-bar go";
      [...bar.children].forEach((el, i) => { el.style.animationDuration = STAGES[i][0] + "ms"; el.style.animationDelay = at + "ms"; at += STAGES[i][0]; });
    }
    $("raceKey").innerHTML = STAGES.map(([ms, day, night], i) => `<span><i style="background:${state.night ? night : day}"></i>${c().stages[i]}<b>~${ms} ms</b></span>`).join("");
  }
  $("replay").querySelector("path").setAttribute("d", ICONS.play[0]);
  $("replay").onclick = () => drawRace(true);

  /* ---------- import ---------- */

  const HOMES = {
    win: { official: "%APPDATA%\\.minecraft", prism: "%APPDATA%\\PrismLauncher\\instances", hmcl: "%APPDATA%\\.hmcl\\.minecraft" },
    mac: { official: "~/Library/Application Support/minecraft", prism: "~/Library/Application Support/PrismLauncher/instances", hmcl: "~/Library/Application Support/hmcl/.minecraft" },
    linux: { official: "~/.minecraft", prism: "~/.local/share/PrismLauncher/instances" },
  };
  const FROM = [["official", ""], ["hmcl", "HMCL"], ["pcl", "PCL"], ["prism", "Prism Launcher"], ["multimc", "MultiMC"]];
  const move = { from: "hmcl", phase: "", run: 0 };
  const family = () => (Site.os.startsWith("mac") ? "mac" : Site.os.startsWith("linux") ? "linux" : "win");
  const BOAT = ["......m.........", "......mss.......", "......msss......", "......mssss.....", "......msssss....", "..cCc.m.........", "..CcC.m.cCc.....", "bbbbbbbbbbbbbbb.", ".BbbbbbbbbbbbB..", "..BBBBBBBBBBB..."];

  /* Two islands on the same 3-pixel grid as the boat and the waves: 32 by 40 cells, foot in the water.
     Without a biome it is the bare grey rock that the worlds leave. */
  function skerry(id, cls) {
    const W = 32, H = 40, cells = Array.from({ length: H }, () => Array(W).fill("")), night = state.night;
    const put = (x, y, f) => { if (x >= 0 && y >= 0 && x < W && y < H) cells[y][x] = f; };
    const spot = (x, y, k = 0) => { const h = Math.imul(x * 374761393 + y * 668265263 + k * 97531, 1274126177); return ((h ^ (h >>> 15)) >>> 0) / 4294967296; };
    const ROCK = ["#767b70", "#6a6f66", "#5a5f57", "#484e49"], b = id && BIOMES[id], shade = (x, y, k) => (spot(x, y, k) < 0.16 ? 1 : 0);
    /* Height of the ground in each column. */
    const top = (x) => {
      const t = Math.abs(x - 15.5) / 15.5;
      if (!id) return Math.round([33, 32, 31, 30, 27, 26, 25, 22, 20, 19, 19, 21, 24, 25, 26, 25, 25, 27, 28, 28, 26, 23, 22, 22, 24, 27, 29, 30, 31, 32, 33, 34][x]);
      return t > 0.94 ? 32 : t > 0.8 ? 30 : t > 0.55 || (x > 18 && t > 0.3) ? 28 : 27;
    };
    for (let x = 0; x < W; x++) {
      const y0 = top(x);
      for (let y = y0; y < H; y++) {
        const d = y - y0, edge = Math.abs(x - 15.5) + Math.max(0, y - 34) * 1.6;
        if (edge > 15.6) continue;
        const light = x < 15 ? 0 : 1; let f = ROCK[Math.min(3, light + 1 + shade(x >> 1, y >> 1, 2) - (spot(x, y, 5) < 0.12 ? 1 : 0) + (y > 36 ? 1 : 0))];
        if (!id && (d === 0 || (x > 0 && top(x - 1) > y + 1 && d < 5))) f = ROCK[0];
        if (id) { if (d < 2) f = b.top[d === 1 ? 1 : spot(x, y) < 0.3 ? 2 : 0]; else if (d < 6 + (spot(x >> 1, 3) < 0.4 ? 1 : 0)) f = b.soil[spot(x, y) < 0.2 ? 2 : light && spot(x, y, 1) < 0.5 ? 1 : 0]; }
        put(x, y, f);
      }
    }
    if (!id) { for (const [x, y, n] of [[8, 24, 5], [14, 29, 6], [22, 27, 6], [18, 31, 4]]) for (let k = 0; k < n; k++) put(x + (k >> 1), y + k, ROCK[3]); }
    else {
      const [L, D] = b.leaf, hi = mix(L, "#ffffff", 0.2), foot = (x) => top(x) - 1;
      const row = (x, y, n, f) => { for (let i = 0; i < n; i++) put(x + i, y, f); };
      const crown = (x, y, rows) => rows.forEach(([o, n], j) => { for (let i = 0; i < n; i++) put(x + o + i, y + j, j < 2 && i < n * 0.6 ? hi : i > n * 0.68 || j > rows.length - 3 ? (spot(x + i, y + j) < 0.8 ? D : L) : spot(x + i, y + j, 4) < 0.14 ? hi : L); });
      const trunk = (x, h, w = 2) => { for (let k = 0; k < h; k++) for (let i = 0; i < w; i++) put(x + i, foot(x) - k, i ? mix(b.wood, "#000000", 0.2) : b.wood); };
      if (id === "plains") { trunk(10, 8); crown(4, 11, [[4, 6], [2, 10], [1, 12], [0, 14], [0, 14], [0, 14], [0, 14], [1, 12], [1, 12], [3, 7]]); trunk(23, 4); crown(20, 20, [[2, 4], [1, 7], [0, 8], [0, 8], [1, 6]]); }
      if (id === "cherry") { trunk(11, 9); put(13, 18, b.wood); put(14, 17, b.wood); crown(2, 8, [[6, 7], [4, 12], [2, 16], [1, 18], [0, 20], [0, 20], [0, 20], [1, 19], [1, 8], [12, 7], [13, 5]]); trunk(25, 3); crown(22, 22, [[2, 4], [0, 8], [0, 8], [1, 6]]); }
      if (id === "taiga") for (const [x, n, base] of [[10, 5, 0], [22, 3, 1]]) { trunk(x, 4); let y = foot(x) - 3; for (let t = n; t > 0; t--) { const w = 4 + t * 2; for (let j = 0; j < 4; j++) { const q = Math.max(2, w - j * 2); for (let i = 0; i < q; i++) put(x + 1 - q / 2 + i, y - j, j === 3 && i < q / 2 ? "#dde8ea" : i < q * 0.4 ? mix(L, "#ffffff", 0.24) : i > q * 0.7 ? D : L); } y -= 4; } }
      if (id === "mushroom") { for (const [x, h, w, r] of [[10, 9, 4, 9], [23, 4, 2, 4]]) { for (let k = 0; k < h; k++) row(x, foot(x) - k, w, "#e6dccb"), put(x + w - 1, foot(x) - k, "#c4b59c"); const cy = foot(x) - h, mid = x + w / 2, hgt = Math.round(r * 0.9); for (let j = 0; j < hgt; j++) { const half = Math.round(r * Math.sqrt(1 - Math.pow(j / hgt, 2.4))); for (let i = -half; i < half; i++) put(mid + i, cy - j, i > half * 0.5 || j === 0 ? mix(L, "#000000", 0.18) : j > hgt - 3 ? mix(L, "#ffffff", 0.12) : L); } const dots = r > 5 ? [[-6, 2], [-2, 4], [3, 2], [1, 6], [-4, 5], [5, 4]] : [[-2, 1], [1, 2]]; for (const [i, j] of dots) { put(mid + i, cy - j, "#f1e7d6"); if (r > 5) { put(mid + i + 1, cy - j, "#f1e7d6"); put(mid + i, cy - j - 1, "#f1e7d6"); put(mid + i + 1, cy - j - 1, "#f1e7d6"); } } } }
      for (const x of [3, 17, 19, 28]) if (!cells[foot(x)][x]) { put(x, foot(x), b.top[1]); if (x % 2) put(x, foot(x) - 1, b.flower); }
    }
    /* Foam where the rock meets the water. */
    for (let x = 1; x < W - 1; x++) if (x % 7 < 4) put(x, 36, night ? "#3f8a9c" : "#a5dbe3");
    const runs = cells.map((r, y) => { let o = ""; for (let x = 0; x < W;) { let e = x + 1; while (e < W && r[e] === r[x]) e++; if (r[x]) o += `<path fill="${night ? mix(r[x], "#000000", 0.18) : r[x]}" d="M${x} ${y}h${e - x}v1h${x - e}z"/>`; x = e; } return o; }).join("");
    return `<svg class="${cls}" width="${W * 3}" height="${H * 3}" viewBox="0 0 ${W} ${H}" shape-rendering="crispEdges">${runs}</svg>`;
  }

  function drawSea() {
    const b = BIOMES[state.biome], sea = $("sea"), there = move.phase === "done" || move.phase === "busy";
    for (const [k, v] of Object.entries(paints(b, state.night))) sea.style.setProperty(k, v);
    const old = sea.querySelector(".boat");
    if (old && sea.dataset.key === state.biome + state.night) { old.classList.toggle("jump", !there); old.classList.toggle("there", there); return; }
    sea.dataset.key = state.biome + state.night;
    sea.innerHTML = `${svg(state.night ? Scenery.stars("sea", 60, 9) : Scenery.clouds("sea", 60, 8), 3)}<div class="waves"></div>${skerry(null, "isle-a")}${skerry(state.biome, "isle-b")}${grid(BOAT, { m: "#6b4423", s: "#eef2e6", c: "#b3773c", C: "#8b5a33", b: "#a87a48", B: "#6b4423" }, `class="boat${there ? " there" : ""}" width="48" height="30"`)}`;
  }
  function drawMove() {
    const t = c(), name = FROM.find(([k]) => k === move.from)[1] || t.official, path = HOMES[family()][move.from];
    $("moveList").innerHTML = t.moveList.map(([a, b]) => `<div><dt>${a}</dt><dd>${b}</dd></div>`).join("");
    const at = document.activeElement?.dataset?.from;
    $("from").innerHTML = FROM.map(([k, n]) => `<button class="btn" type="button" data-from="${k}" aria-pressed="${k === move.from}">${n || t.official}</button>`).join("");
    if (at) $("from").querySelector(`[data-from="${at}"]`).focus();
    $("where").innerHTML = path ? t.auto(path.split(/(?<=[^~][\\/])/).map((p) => `<span>${p}</span>`).join("<wbr>")) : t.pick(name);
    const kind = move.from === "official" ? "official" : move.from === "hmcl" || move.from === "pcl" ? "isolated" : "prism", [g, info] = t.game(t.kinds[kind]);
    $("found").innerHTML = `<span><b>${g}</b><small>${info}</small></span><span role="status">${move.phase === "done" ? `<span class="state">${t.imported}</span>` : move.phase === "busy" ? `<span class="state busy">${t.importing}</span>` : `<button class="btn btn-primary" type="button">${glyph("download")}${t.import}</button>`}</span>`;
    drawSea();
  }
  $("from").addEventListener("click", (e) => { const b = e.target.closest("[data-from]"); if (b) { move.from = b.dataset.from; move.phase = ""; move.run++; drawMove(); } });
  $("found").addEventListener("click", async (e) => {
    if (!e.target.closest("button")) return;
    const run = ++move.run; move.phase = "busy"; drawMove();
    await wait(1500); if (run !== move.run) return;
    move.phase = "done"; drawMove();
  });

  /* ---------- download ---------- */

  const get = { os: null, started: false };
  const OS = [["win", "Windows"], ["mac", "macOS"], ["linux", "Linux"]];
  /* Commands name the file for the computer in use. Lines break between words only, never inside a file name. */
  const FIT = { "win-arm64": ["x64-setup", "arm64-setup"], "mac-x64": ["arm64.dmg", "x86_64.dmg"], "linux-arm64": ["x86_64.AppImage", "aarch64.AppImage", "amd64.deb", "arm64.deb"] };
  const command = (text, t) => {
    const f = FIT[Site.os] || []; text = text.replace("{v}", Site.release.version); for (let i = 0; i < f.length; i += 2) text = text.replace(f[i], f[i + 1]);
    return `<div class="cmd"><code>${text.split(" ").map((w) => `<span>${w}</span>`).join(" ")}</code><button class="btn" type="button" data-copy aria-label="${t.copy}: ${text}">${t.copy}</button></div>`;
  };
  function drawGet() {
    const t = c(), on = get.os || family(), o = t.os[on], mine = Site.os === "fallback" ? "" : family();
    $("systems").setAttribute("aria-label", t.systems);
    $("systems").innerHTML = OS.map(([k, n]) => `<button class="gallery-tab" type="button" role="tab" id="tab-${k}" aria-controls="get" data-os="${k}" aria-selected="${k === on}" tabindex="${k === on ? 0 : -1}">${n}</button>`).join("");
    $("get").setAttribute("aria-labelledby", "tab-" + on);
    const best = { win: `${Site.os}-setup`, mac: `${Site.os}-dmg`, linux: `${Site.os}-appimage` }[mine], files = Site.release.packages;
    $("get").innerHTML = `
      <div>
        <h3>${OS.find(([k]) => k === on)[1]}${on === mine ? ` <span class="dl-badge pixel-label" style="vertical-align:3px">${t.yours}</span>` : ""}${on === "linux" ? ` <span class="dl-badge dl-badge-exp pixel-label" style="vertical-align:3px">${t.exp}</span>` : ""}</h3>
        <p class="need">${o.need}</p>
        <div class="packs">${o.packs.map(([h, list]) => `<div><h4>${h}</h4><div class="row">${list.map(([l, f]) => `<a class="btn${f === best ? " btn-primary" : ""}" data-file href="${files[f].url}"><span>${l}</span><span class="pkg-size">${Site.formatSize(files[f].size)}</span></a>`).join("")}</div></div>`).join("")}</div>
      </div>
      <div class="after">
        ${get.started ? `<div class="started" role="status">${t.started}</div>` : ""}
        <h3>${t.after}</h3>
        <p>${on === "linux" ? t.noWarn : t.unsigned}</p>
        <ol>${o.steps.map((s) => (Array.isArray(s) ? `<li>${s[0]}${command(s[1], t)}</li>` : `<li>${s}</li>`)).join("")}</ol>
        <details><summary>${t.check}</summary><p>${t.run}</p>${command(o.cmd, t)}<p>${t.compare(`<a href="${Site.release.checksumsUrl}" target="_blank" rel="noopener noreferrer">SHA256SUMS.txt</a>`)}</p></details>
        <p class="notice"><a href="${DOCS}INSTALL${state.lang === "en" ? ".en" : ""}.md" target="_blank" rel="noopener noreferrer">${t.guide}</a> ${t.sign} ${t.source(`<a href="${DOCS}azure-setup${state.lang === "en" ? ".en" : ""}.md" target="_blank" rel="noopener noreferrer">`)}</p>
      </div>`;
  }
  const pickOs = (k, focus) => { get.os = k; get.started = false; drawGet(); if (focus) $("tab-" + k).focus(); };
  $("systems").addEventListener("click", (e) => { const b = e.target.closest("[data-os]"); if (b) pickOs(b.dataset.os, true); });
  $("systems").addEventListener("keydown", (e) => {
    const step = { ArrowRight: 1, ArrowLeft: 2 }[e.key]; if (!step) return;
    e.preventDefault(); const i = OS.findIndex(([k]) => k === (get.os || family())); pickOs(OS[(i + step) % 3][0], true);
  });
  $("get").addEventListener("click", (e) => {
    if (e.target.closest("[data-file]")) { get.started = true; setTimeout(drawGet, 0); }
    const b = e.target.closest("[data-copy]");
    if (b) navigator.clipboard?.writeText(b.previousElementSibling.textContent).then(() => { b.textContent = c().copied; }).catch(() => getSelection().selectAllChildren(b.previousElementSibling));
  });
  /* The big button on the first screen starts the file and brings its steps into view. */
  $("heroDownload").addEventListener("click", (e) => {
    if (e.currentTarget.getAttribute("href") === "#download") return;
    get.os = null; get.started = true;
    setTimeout(() => { drawGet(); $("download").scrollIntoView(); }, 60);
  });

  /* ---------- shared ---------- */

  function drawAll() {
    const t = c(), sky = paints(BIOMES[state.biome], state.night)["--hero"];
    document.querySelectorAll("[data-s]").forEach((el) => { el.textContent = t[el.dataset.s]; });
    document.querySelectorAll("[data-s-label]").forEach((el) => el.setAttribute("aria-label", t[el.dataset.sLabel]));
    $("crash").style.setProperty("--under", mix("#1c1d1a", sky, 0.3));
    $("underEdge").innerHTML = svg(Scenery.hills("under-" + state.biome, { cols: 190, minHeight: 0, maxHeight: 1, paint: "h1", step: 1, bumps: true }), 3);
    drawDialog(); drawRace(); drawMove(); drawGet();
  }
  crash();
  document.addEventListener("islet", drawAll);
  drawAll();
}

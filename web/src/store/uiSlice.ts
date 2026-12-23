import { backend, call, toError } from "../api/backend";
import type { BootstrapSnapshot, Instance, LauncherEvent, Release, RunningWork, Snapshot, SystemMemory } from "../api/types";
import { copyToClipboard } from "../lib/clipboard";
import { isEnglish, lang, preference, rememberLanguage, resolve, t } from "../lib/i18n";
import { emptySearch, findInstance, MOTION_KEY, newInstall, noInsights, storeRuntime, type Actions, type SliceGet, type SliceSet, type State } from "./types";

let toastSeq = 0;

type UiActionKeys =
  | "init"
  | "launchFromShortcut"
  | "checkUpdate"
  | "loadSystemMemory"
  | "checkLogin"
  | "applySnapshot"
  | "refresh"
  | "setPage"
  | "toast"
  | "toastError"
  | "dismissToast"
  | "copy"
  | "open"
  | "openUrl"
  | "setReduceMotion"
  | "run"
  | "mutate"
  | "openModal"
  | "openSettings"
  | "closeModal"
  | "setFormGuard"
  | "setPageGuard"
  | "leavePage"
  | "setManageTab"
  | "leave"
  | "resumeQuit"
  | "cancelScheduledQuit"
  | "openCreate"
  | "openManage"
  | "openRecycle"
  | "openLogs"
  | "reloadLogs"
  | "closeLogs"
  | "toggleLogs";

/** The state of work that was already going on as the page loaded. */
function resumed(snapshot: Snapshot, work: RunningWork): Partial<State> {
  const [download] = Object.entries(work.installing);
  const [login] = work.logins;
  const started = snapshot.instances.filter((i) => work.running.includes(i.id)).map((i): [string, number] => [i.id, i.lastLaunchedAt ?? Date.now()]);
  return {
    install: download ? newInstall(download[1], download[0]) : null,
    launchPending: work.starting[0] ?? null,
    running: work.running[work.running.length - 1] ?? null,
    runningIds: work.running,
    launchSince: Object.fromEntries([...started, ...work.starting.map((id): [string, number] => [id, Date.now()])]),
    finishing: work.finishing,
    operations: Object.fromEntries(Object.entries(work.operations).map(([key, task]) => [key, { task, cancelling: false }])),
    // Its window opens again, with what it showed if that is known already.
    loginPending: login?.loginId ?? null,
    auth: login?.started ?? null,
    authBusy: login !== undefined && !login.started,
  };
}

export function createUiSlice(set: SliceSet, get: SliceGet): Pick<Actions, UiActionKeys> {
  return {
    async init() {
      // Events first, so nothing that happens after the snapshot is missed.
      // They wait until it is applied: together they then give what goes on
      // now, also when the page was loaded again in the middle of work.
      const early: LauncherEvent[] = [];
      let caughtUp = false;
      await backend().subscribe((event) => (caughtUp ? get().handleEvent(event) : early.push(event)));
      // One startup IPC call fetches snapshot + startup state and syncs
      // language/unsaved flags, avoiding a multi-call waterfall before first paint.
      const snapshot = await call<BootstrapSnapshot>("bootstrap", { language: lang, startup: true });
      // The saved language wins; the page started with the cached one, so
      // reload once if they differ (a reset WebView, or a first run).
      if (snapshot.settings.language !== preference) {
        rememberLanguage(snapshot.settings.language);
        if (resolve(snapshot.settings.language) !== lang && !sessionStorage.getItem("mc-launcher.language-reload")) {
          sessionStorage.setItem("mc-launcher.language-reload", "1");
          window.location.reload();
          return;
        }
      }
      if (lang !== "zh") backend().setWindowTitle(isEnglish ? "Islet" : "草島");
      get().applySnapshot(snapshot);
      set({
        ready: true,
        ...(snapshot.quitScheduled !== undefined ? { quitScheduled: snapshot.quitScheduled } : {}),
        ...(snapshot.loginConfigured !== undefined ? { loginConfigured: snapshot.loginConfigured } : {}),
        ...(snapshot.systemMemory !== undefined ? { systemMemory: snapshot.systemMemory } : {}),
        ...(snapshot.installWarning !== undefined ? { installWarning: snapshot.installWarning } : {}),
        ...(snapshot.work ? resumed(snapshot, snapshot.work) : {}),
      });
      storeRuntime.resumedLaunch = get().launchPending;
      caughtUp = true;
      for (const event of early) get().handleEvent(event);
      // Fall back to individual commands only for test stubs returning a bare Snapshot.
      if (snapshot.quitScheduled === undefined) {
        void call("set_language", { language: lang }).catch(() => {});
        void call("set_unsaved_changes", { unsaved: false }).catch(() => {});
        void call<boolean>("quit_scheduled").then((quitScheduled) => set({ quitScheduled })).catch(() => {});
      }
      if (snapshot.loginConfigured === undefined) void get().checkLogin();
      if (snapshot.systemMemory === undefined) get().loadSystemMemory();
      // Defer background update check until after first paint and window reveal
      // so OS TLS root loading does not compete with startup.
      if (snapshot.settings.checkUpdates) {
        const delay = import.meta.env.MODE === "test" ? 0 : 1200;
        window.setTimeout(() => void get().checkUpdate(true), delay);
      }
      // Started from a world's desktop shortcut.
      const shortcut =
        snapshot.startupLaunch !== undefined
          ? snapshot.startupLaunch
          : await call<string | null>("take_startup_launch").catch(() => null);
      if (shortcut) get().launchFromShortcut(shortcut);
    },

    launchFromShortcut(id) {
      const s = get();
      if (!s.instances.some((i) => i.id === id)) return s.toast(t("快捷方式对应的世界已经不在了", "The world for this shortcut no longer exists"), "error");
      s.setActiveInstance(id);
      s.setPage("home");
      if (!s.runningIds.includes(id)) s.primaryAction(id);
    },

    async checkUpdate(quiet) {
      try {
        const release = await call<Release | null>("check_update");
        set({ update: release });
        if (release) get().toast(t(`有新版本 ${release.version}，在状态栏右下角查看`, `Version ${release.version} is available; see the bottom right of the status bar`), "info");
        else if (!quiet) get().toast(t("已经是最新版本", "You're on the latest version"), "success");
      } catch (error) {
        if (!quiet) get().toastError(error);
      }
    },

    loadSystemMemory() {
      if (get().systemMemory) return;
      void call<SystemMemory>("system_memory")
        .then((memory) => set({ systemMemory: memory }))
        .catch(() => {});
    },

    async checkLogin() {
      const ok = await call<boolean>("login_configured").catch(() => true);
      set({ loginConfigured: ok });
    },

    applySnapshot(snapshot) {
      if (snapshot.revision !== undefined) {
        if (snapshot.revision < storeRuntime.revision) return;
        storeRuntime.revision = snapshot.revision;
      }
      set({
        settings: snapshot.settings,
        accounts: snapshot.accounts,
        instances: snapshot.instances.filter((i) => !i.server),
        serverProjects: snapshot.instances.filter((i) => i.server),
        appInfo: snapshot.appInfo,
      });
    },

    async refresh() {
      try {
        get().applySnapshot(await call<Snapshot>("bootstrap"));
      } catch (error) {
        get().toastError(error);
      }
    },

    setPage(page) {
      const { pageGuard, page: current } = get();
      if (pageGuard && page !== current) return set({ leavingPage: page });
      if (page === "settings") {
        if (get().javaRuntimes.length === 0) get().scanJava();
        get().loadSystemMemory();
      }
      set({ page });
    },

    toast(message, kind = "info", action, detail = null) {
      const id = ++toastSeq;
      const trimmed = detail?.trim() ? detail.trim() : null;
      // Each toast times itself out (see Toasts), holding while pointed at.
      set({ toasts: [...get().toasts.slice(-2), { id, message, detail: trimmed, kind, action }] });
    },

    toastError(error, action) {
      const e = toError(error);
      get().toast(e.message, "error", action, e.detail);
    },

    dismissToast(id) {
      set({ toasts: get().toasts.filter((toast) => toast.id !== id) });
    },

    async copy(text, label) {
      if (!text) return get().toast(t("没有可复制的内容", "Nothing to copy"));
      const ok = await copyToClipboard(text);
      get().toast(ok ? t(`${label}已复制`, `${label} copied`) : t("复制失败", "Couldn't copy"), ok ? "success" : "error");
    },

    async open(location) {
      await get().run("open_location", { location });
    },

    async openUrl(url) {
      await get().run("open_url", { url });
    },

    setReduceMotion(value) {
      try {
        localStorage.setItem(MOTION_KEY, value ? "1" : "0");
      } catch {
        // per-viewer preference only
      }
      set({ reduceMotion: value });
    },

    async run<T>(command: string, args?: Record<string, unknown>) {
      try {
        return await call<T>(command, args);
      } catch (error) {
        get().toastError(error);
        return undefined;
      }
    },

    async mutate(command, args, success) {
      const snapshot = await get().run<Snapshot>(command, args);
      if (!snapshot) return false;
      get().applySnapshot(snapshot);
      if (success) get().toast(success, "success");
      return true;
    },

    openModal(modal) {
      set({ modal });
    },

    openSettings(section) {
      set({ page: "settings", settingsSection: section ?? null });
    },

    closeModal() {
      const { modal, formGuard, leaving } = get();
      // A second Esc while the question shows means "keep editing".
      if (leaving) return set({ leaving: null });
      if (modal?.kind === "manage" && formGuard) return set({ leaving: "close" });
      set({ modal: modal?.kind === "shot" && modal.back ? modal.back : null, formGuard: null });
    },

    setFormGuard(formGuard) {
      set({ formGuard, ...(formGuard ? {} : { leaving: null }) });
    },

    setPageGuard(pageGuard) {
      set({ pageGuard, ...(pageGuard ? {} : { leavingPage: null }) });
    },

    async leavePage(save) {
      const { leavingPage, pageGuard } = get();
      if (!leavingPage) return;
      // A failed save has already said why; the edits stay on screen.
      if (save && pageGuard && !(await pageGuard.save())) return set({ leavingPage: null });
      // The page stays up while quitting asks about running work, so the
      // discarded edits must leave the form too.
      if (!save && leavingPage === "quit") pageGuard?.discard?.();
      set({ pageGuard: null, leavingPage: null });
      if (leavingPage === "quit") get().resumeQuit();
      else get().setPage(leavingPage);
    },

    setManageTab(tab) {
      const { modal, formGuard } = get();
      if (modal?.kind !== "manage" || modal.tab === tab) return;
      if (formGuard) return set({ leaving: tab });
      set({ modal: { ...modal, tab } });
    },

    async leave(save) {
      const { leaving, formGuard } = get();
      if (!leaving) return;
      // A failed save has already said why; the edits stay on screen.
      if (save && formGuard && !(await formGuard.save())) return set({ leaving: null });
      set({ formGuard: null, leaving: null });
      const modal = get().modal;
      if (leaving === "quit") get().resumeQuit();
      else if (leaving === "close") get().closeModal();
      else if (modal?.kind === "manage") set({ modal: { ...modal, tab: leaving } });
    },

    resumeQuit() {
      const { formGuard, pageGuard } = get();
      void call("request_quit", { unsaved: Boolean(formGuard || pageGuard) }).catch(() => {});
    },

    cancelScheduledQuit() {
      set({ quitScheduled: false });
      void call("cancel_scheduled_quit").catch(() => {});
    },

    openCreate(version) {
      const s = get();
      if (!s.versionsLoaded) s.loadVersions(false);
      set({ modal: { kind: "create", version: typeof version === "string" ? version : undefined }, loader: { key: "", versions: [], loading: false, error: null } });
    },

    openManage(id, tab = "general", query = "", kind) {
      const instance = findInstance(get(), id);
      // Vanilla cannot load mods, so its downloads start at resource packs.
      const search = tab === "mods" ? "" : query.trim();
      const browseKind = kind ?? (instance?.loader === "vanilla" ? "resourcepack" : "mod");
      set({
        modal: { kind: "manage", id, tab },
        formGuard: null,
        leaving: null,
        localMods: [],
        localPacks: null,
        modInsights: noInsights,
        modQuery: search,
        modFilter: tab === "mods" ? query.trim() : "",
        modSearch: emptySearch(browseKind),
        modVersions: { key: "", project: null, versions: [], loading: false },
      });
      if (instance?.loader !== "vanilla" || tab === "mods" || tab === "packs" || tab === "browse") {
        void get().reloadLocalMods();
      }
      if (tab === "packs" || tab === "browse") {
        void get().reloadPacks();
      }
      if (tab === "general" && get().javaRuntimes.length === 0) get().scanJava();
      if (search) get().searchMods(id, search, 0, browseKind);
    },

    async openRecycle() {
      const list = await get().run<Instance[]>("recycled_instances");
      set({ recycled: list ?? [], modal: { kind: "recycle" } });
    },

    async openLogs(id) {
      const s = get();
      const live = s.runningIds.includes(id) || s.launchPending === id;
      if (!live || s.logsInstance !== id) {
        const lines = await s.run<string[]>("read_log", { id });
        if (!lines) return;
        set({ logs: lines });
      }
      set({ logsInstance: id, logsOpen: true });
    },

    async reloadLogs() {
      const id = get().logsInstance;
      if (!id) return;
      const lines = await get().run<string[]>("read_log", { id });
      if (lines) set({ logs: lines });
    },

    closeLogs() {
      set({ logsOpen: false });
    },

    toggleLogs() {
      const s = get();
      if (s.logsOpen) return s.closeLogs();
      if (s.modal || s.auth || s.authBusy) return;
      const target = s.running ?? s.settings.activeInstanceId;
      if (target) void s.openLogs(target);
    },
  };
}

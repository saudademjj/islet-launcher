import type { LauncherEvent } from "../api/types";
import { t } from "../lib/i18n";
import { startQueuedInstall, startQueuedLaunch } from "./launchSlice";
import { findInstance, MAX_LOG_LINES, STORAGE_MIGRATION, storeRuntime, without, type SliceGet, type SliceSet } from "./types";

export function createEventHandler(set: SliceSet, get: SliceGet) {
  return function handleEvent(event: LauncherEvent) {
    const s = get();
    switch (event.type) {
      case "quitRequested":
        // Unsaved edits are asked about first, where they are; quitting
        // goes on from `resumeQuit` once they are saved or discarded.
        if (s.formGuard) set({ leaving: "quit" });
        else if (s.pageGuard) set({ leavingPage: "quit", modal: null });
        else set({ modal: { kind: "quit" } });
        break;
      case "quitScheduled":
        set({ quitScheduled: event.data.scheduled });
        break;
      case "launchRequest":
        s.launchFromShortcut(event.data.instanceId);
        break;
      case "remoteProgress":
        set({ remoteProgress: { ...s.remoteProgress, [event.data.instanceId]: event.data } });
        break;
      case "wrappingUp": {
        const { instanceId, active } = event.data;
        const others = s.finishing.filter((id) => id !== instanceId);
        set({ finishing: active ? [...others, instanceId] : others });
        break;
      }
      case "launchProgress":
        if (s.launchPending === event.data.instanceId) set({ launchStage: event.data });
        break;
      case "operationComplete": {
        const { key, task, result } = event.data;
        const early = storeRuntime.earlyOperationEnds.get(key);
        if (early) {
          early.push(event);
          break;
        }
        // The end of earlier work can arrive when the next has begun.
        const current = s.operations[key];
        const other = current !== undefined && task !== undefined && task !== current.task;
        set({ filesChanged: s.filesChanged + 1 });
        if (!other) {
          const join = s.joinAfterFix[key];
          set({
            operations: without(s.operations, key),
            operationResults: { ...s.operationResults, [key]: "Ok" in result },
            remoteProgress: without(s.remoteProgress, key),
            joinAfterFix: without(s.joinAfterFix, key),
          });
          if (join && "Ok" in result && !current?.cancelling) void s.launchInstance(key, undefined, join, true);
        }
        void s.refresh().then(() => {
          const { modal } = get();
          if (modal?.kind === "manage") {
            if (!findInstance(get(), modal.id)) set({ modal: null });
            else if (modal.id === key) {
              void get().reloadLocalMods();
              void get().reloadPacks();
              // Files changed, so names and updates may have too.
              if (get().modInsights.checked) void get().inspectMods();
            }
          }
          if (modal?.kind === "recycle") void get().openRecycle();
        });
        if ("Ok" in result) s.toast(result.Ok, "success");
        else if (result.Err.code === "cancelled") s.toast(result.Err.message);
        else s.toastError(result.Err);
        break;
      }
      case "versions": {
        if ("Ok" in event.data) {
          const list = event.data.Ok;
          set({ versionsLoading: false, versions: list.versions, latest: list.latest, versionsLoaded: true, versionsFromCache: list.fromCache });
        } else {
          set({ versionsLoading: false });
          s.toastError(event.data.Err);
        }
        break;
      }
      case "javaRuntimes":
        set({ javaRuntimes: event.data, javaScanning: false });
        break;
      case "loaderVersions": {
        if (event.data.key !== s.loader.key) break;
        const r = event.data.result;
        set({ loader: { ...s.loader, loading: false, versions: "Ok" in r ? r.Ok : [], error: "Ok" in r ? null : r.Err.message } });
        break;
      }
      case "modSearch": {
        if (event.data.key !== s.modSearch.key) break;
        const r = event.data.result;
        set({
          modSearch: "Ok" in r
            ? { ...s.modSearch, loading: false, hits: r.Ok.hits, total: r.Ok.total_hits, error: null }
            : { ...s.modSearch, loading: false, hits: [], error: r.Err.message },
        });
        break;
      }
      case "modVersions": {
        if (event.data.key !== s.modVersions.key) break;
        const r = event.data.result;
        set({ modVersions: { ...s.modVersions, loading: false, versions: "Ok" in r ? r.Ok : [] } });
        if ("Err" in r) set({ modSearch: { ...get().modSearch, error: r.Err.message } });
        break;
      }
      case "storageChanged": {
        const early = storeRuntime.earlyOperationEnds.get(STORAGE_MIGRATION);
        if (early) {
          early.push(event);
          break;
        }
        set({ operations: without(s.operations, STORAGE_MIGRATION) });
        if ("Ok" in event.data) {
          void s.refresh();
          set({ javaRuntimes: [] });
          s.scanJava();
          s.toast(t("已切换存储目录。原目录保留为备份。", "Storage folder switched. The old folder is kept as a backup."), "success");
        } else s.toastError(event.data.Err);
        break;
      }
      case "installProgress": {
        const install = s.install;
        const p = event.data;
        if (!install || install.taskId !== p.taskId) break;
        const now = performance.now();
        let { speed, sample } = install.stage === p.stage ? install : { speed: null, sample: null };
        if (!sample) sample = { at: now, bytes: p.bytes };
        else if (now - sample.at >= 900) {
          const current = Math.max(0, p.bytes - sample.bytes) / ((now - sample.at) / 1000);
          speed = speed == null ? current : speed * 0.6 + current * 0.4;
          sample = { at: now, bytes: p.bytes };
        }
        set({ install: { ...install, stage: p.stage, done: p.done, total: p.total, bytes: p.bytes, totalBytes: p.totalBytes, speed, sample } });
        break;
      }
      case "installComplete": {
        if (s.install?.taskId !== event.data.taskId) {
          // Of a download being started here, or of one this page never had.
          if (!s.install && storeRuntime.installStarting) storeRuntime.earlyInstallEnds.set(event.data.taskId, event);
          else void s.refresh();
          break;
        }
        const launchNext = s.launchAfterInstall === event.data.instanceId;
        set({
          install: null,
          lastError: s.lastError?.instanceId === event.data.instanceId ? null : s.lastError,
          launchAfterInstall: null,
          installOutcome: { instanceId: event.data.instanceId, ok: true },
        });
        void s.refresh();
        if (launchNext) void s.launchInstance(event.data.instanceId);
        else s.toast(t(`${event.data.versionId} 已准备就绪`, `${event.data.versionId} is ready`), "success");
        startQueuedInstall(set, get);
        break;
      }
      case "installError": {
        if (s.install?.taskId !== event.data.taskId) {
          if (!s.install && storeRuntime.installStarting) storeRuntime.earlyInstallEnds.set(event.data.taskId, event);
          else void s.refresh();
          break;
        }
        set({
          install: null,
          launchAfterInstall: null,
          installOutcome: { instanceId: event.data.instanceId, ok: false },
        });
        if (event.data.error.code === "cancelled") s.toast(t("下载已取消", "Download cancelled"));
        else {
          set({ lastError: { instanceId: event.data.instanceId, message: event.data.error.message, code: event.data.error.code, detail: event.data.error.detail, what: "install" } });
          s.toastError(event.data.error);
        }
        // One world failing doesn't hold up the others in line.
        startQueuedInstall(set, get);
        break;
      }
      case "launchStarted": {
        const id = event.data.instanceId;
        const pending = s.launchPending === id;
        // `stopping` stays: a launch cancelled just as the game came up is
        // closed by the backend, and that exit is no crash.
        set({
          launchPending: pending ? null : s.launchPending,
          launchStage: pending ? null : s.launchStage,
          running: id,
          runningIds: [...s.runningIds.filter((other) => other !== id), id],
          launchSince: { ...s.launchSince, [id]: s.launchSince[id] ?? Date.now() },
        });
        void s.refresh();
        startQueuedLaunch(set, get);
        break;
      }
      case "launchLogs": {
        if (s.logsInstance !== event.data.instanceId) break;
        let logs = s.logs.concat(event.data.lines.map((l) => (l.stream === "stderr" ? `[stderr] ${l.line}` : l.line)));
        if (logs.length > MAX_LOG_LINES) logs = logs.slice(logs.length - MAX_LOG_LINES + 1000);
        set({ logs });
        break;
      }
      case "launchExit": {
        const id = event.data.instanceId;
        if (!s.runningIds.includes(id)) break;
        const stopped = s.stopping.includes(id);
        const since = s.launchSince[id] ?? 0;
        const runningIds = s.runningIds.filter((other) => other !== id);
        const launchSince = without(s.launchSince, id);
        set({
          running: runningIds[runningIds.length - 1] ?? null,
          runningIds,
          stopping: s.stopping.filter((other) => other !== id),
          launchSince,
          lastExits: { ...s.lastExits, [id]: stopped || event.data.success },
        });
        void s.refresh();
        if (stopped) {
          s.toast(t("游戏已停止", "Game stopped"));
          break;
        }
        if (event.data.success) {
          s.toast(t("游戏已退出", "Game closed"));
          break;
        }
        const message = event.data.code != null ? t(`游戏异常退出（代码 ${event.data.code}）`, `The game quit unexpectedly (code ${event.data.code})`) : t("游戏异常退出", "The game quit unexpectedly");
        set({ lastError: { instanceId: id, message, what: "crash" } });
        void s.showCrashDialog(event.data.instanceId, event.data.code, since);
        break;
      }
      case "launchError": {
        const id = event.data.instanceId;
        if (s.launchPending === id) set({ launchPending: null, launchStage: null });
        const launchSince = without(s.launchSince, id);
        const { message, code, detail } = event.data.error;
        if (code === "cancelled") {
          set({ stopping: s.stopping.filter((other) => other !== id), launchSince });
          s.toast(t("已取消启动", "Launch cancelled"));
          startQueuedLaunch(set, get);
          break;
        }
        set({
          lastError: { instanceId: id, message, code, detail, what: "launch" },
          stopping: s.stopping.filter((other) => other !== id),
          launchSince,
        });
        s.toast(
          message,
          "error",
          s.launchFix(id, code) ?? { label: t("查看日志", "Show log"), run: () => void get().openLogs(id) },
          detail,
        );
        startQueuedLaunch(set, get);
        break;
      }
      case "launchDropped": {
        const id = event.data.instanceId;
        // A launch this page asked for ends with the answer to its call.
        if (storeRuntime.resumedLaunch !== id || s.launchPending !== id) break;
        storeRuntime.resumedLaunch = null;
        set({ launchPending: null, launchStage: null, stopping: s.stopping.filter((other) => other !== id), launchSince: without(s.launchSince, id) });
        startQueuedLaunch(set, get);
        break;
      }
      case "accountsChanged":
        set({ accounts: event.data });
        break;
      case "loginStarted": {
        // A login cancelled while it was starting must not come back.
        if (!s.authBusy && s.loginPending !== event.data.loginId) break;
        set({ authBusy: false, loginPending: event.data.loginId, auth: event.data });
        const url = event.data.authorizeUrl ?? event.data.verificationUri;
        if (url) void s.openUrl(url);
        break;
      }
      case "loginComplete":
        if (s.loginPending === event.data.loginId || s.auth?.loginId === event.data.loginId) {
          storeRuntime.endedLogins.add(event.data.loginId);
          set({ auth: null, loginPending: null, authBusy: false, launchAfterLogin: null });
          void s.refresh();
          s.toast(t(`登录成功：${event.data.account.username}`, `Signed in as ${event.data.account.username}`), "success");
          // Signed in again because a game couldn't start: start it now.
          const relaunch = s.launchAfterLogin;
          if (relaunch && s.instances.some((i) => i.id === relaunch) && !s.runningIds.includes(relaunch)) void s.launchInstance(relaunch);
        } else if (s.authBusy && !s.loginPending) {
          storeRuntime.earlyLoginEnds.set(event.data.loginId, event);
        } else {
          // Finished as it was being cancelled: the account was stored anyway.
          void s.refresh();
        }
        break;
      case "loginError":
        if (s.loginPending === event.data.loginId || s.auth?.loginId === event.data.loginId) {
          storeRuntime.endedLogins.add(event.data.loginId);
          set({ auth: null, loginPending: null, authBusy: false, launchAfterLogin: null });
          if (event.data.error.code !== "cancelled") s.toastError(event.data.error);
        } else if (s.authBusy && !s.loginPending) {
          storeRuntime.earlyLoginEnds.set(event.data.loginId, event);
        }
        break;
    }
  };
}
